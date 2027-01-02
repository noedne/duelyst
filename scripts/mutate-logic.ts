// npm run mutate:logic                         plant every bug listed in scripts/mutations/logic/
// npm run mutate:logic -- copies               only those in copies.json
// npm run mutate:logic -- copies "both cards"  only this one
//
// Plants one bug at a time in the constraints of the logic solver (crates/logic) and checks that its rule tests notice: first those
// whose names contain one of the list's `tests`, then all of them. Needs OR-Tools, as README.md says, and out/ from `npm run test:rust`.
//
// Each of a few copies of the project in target/mutate-logic builds only what a bug changes, and keeps that for the next time. Answers of
// CP-SAT are remembered: see crates/logic/src/answers.rs. Before any bug, the same tests have to pass without one.

import { execFile } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { dirname, join } from 'node:path';
import { logicLists, plant, ROOT } from './plant.ts';

const COPIES = Math.max(1, Math.min(4, Math.floor(availableParallelism() / 4)));
const THREADS = String(Math.max(1, Math.floor(availableParallelism() / COPIES)));
const PLACE = join(ROOT, 'target/mutate-logic');
const ortools = process.env.ORTOOLS ?? join(ROOT, 'target/ortools/ortools/.libs/libortools_core.so.10');
if (!existsSync(ortools)) throw new Error(`No OR-Tools at ${ortools}. Without it the tests notice nothing: set ORTOOLS`);
const env = { ...process.env, ORTOOLS: ortools, ANSWERS: process.env.ANSWERS ?? join(ROOT, 'target/answers'), CARGO_INCREMENTAL: '1', CARGO_BUILD_JOBS: THREADS };

const [only, ...names] = process.argv.slice(2);
const queue = Object.entries(logicLists()).filter(([list]) => !only || list === only).flatMap(([list, { tests, mutations }]) =>
  mutations.filter(({ name }) => names.length === 0 || names.includes(name)).map((mutation) => ({ ...mutation, list, tests })));
if (queue.length === 0) throw new Error('No such list or bug in scripts/mutations/logic');

/** Makes the copy as the project is now. A file that is the same isn't written, or Cargo would build it again. */
function bringUpToDate(copy: string): void {
  mkdirSync(copy, { recursive: true });
  for (const part of ['packages', 'out']) if (!existsSync(join(copy, part))) symlinkSync(join(ROOT, part), join(copy, part));
  const filesIn = (root: string) => readdirSync(join(root, 'crates'), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile()).map((entry) => join(entry.parentPath, entry.name).slice(root.length + 1));
  const wanted = ['Cargo.toml', 'Cargo.lock', ...filesIn(ROOT)];
  if (existsSync(join(copy, 'crates'))) for (const file of filesIn(copy)) if (!wanted.includes(file)) rmSync(join(copy, file));
  for (const file of wanted) {
    const now = readFileSync(join(ROOT, file));
    const path = join(copy, file);
    if (existsSync(path) && now.equals(readFileSync(path))) continue;
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, now);
  }
}

/** The names of the tests that fail, or null if none does. */
const trouble = (cwd: string, tests: string[]) => new Promise<string | null>((done) => {
  const args = ['test', '--release', '-p', 'duelyst-logic', '--test', 'rules', '--', ...tests, `--test-threads=${THREADS}`];
  execFile('cargo', args, { cwd, env, timeout: 900_000, maxBuffer: 2 ** 28 }, (error, stdout, stderr) => {
    const ran = Number(/^running (\d+) tests?$/m.exec(stdout)?.[1] ?? NaN);
    if (Number.isNaN(ran)) return done(`INVALID: it doesn't build\n${stderr.slice(-1500)}`);
    if (ran === 0) return done(`INVALID: no test has a name with ${tests.join(' or ')}`);
    if (!error) return done(null);
    if (error.killed) return done('never finished');
    const failed = [...stdout.matchAll(/^test (\S+) \.\.\. FAILED$/gm)].map(([, name]) => name);
    return done(failed.join(', ') || 'crashed');
  });
});

const counts = { caught: 0, known: 0, missed: 0, stale: 0 };
const copies = Array.from({ length: Math.min(COPIES, queue.length) }, (_, i) => join(PLACE, String(i)));
copies.forEach(bringUpToDate);
const wanted = [...new Set(queue.flatMap(({ tests }) => tests))];
const control = await trouble(copies[0]!, wanted);
if (control) throw new Error(`Without any bug these fail already: ${control}`);

await Promise.all(copies.map(async (copy) => {
  for (let bug = queue.shift(); bug !== undefined; bug = queue.shift()) {
    const { list, name, known } = bug;
    const report = (count: keyof typeof counts, text: string) => {
      counts[count] += 1;
      console.log(`${count === 'caught' || count === 'known' ? ' ' : '!'} ${list} / ${name}: ${text}`);
    };
    const path = join(copy, bug.file);
    const good = readFileSync(path, 'utf8');
    const bad = plant(good, bug);
    if (bad === null) {
      report('stale', 'the code it changes is not there exactly once');
      continue;
    }
    writeFileSync(path, bad);
    const found = await trouble(copy, bug.tests) ?? await trouble(copy, []);
    writeFileSync(path, good);
    if (found?.startsWith('INVALID')) report('stale', found);
    else if (found) report('caught', known ? `${found} (no longer needs to be marked known)` : found);
    else report(known ? 'known' : 'missed', known ? `not noticed, as expected: ${known}` : 'NOT NOTICED');
  }
}));
console.log(`${counts.caught} caught, ${counts.known} known to go unnoticed, ${counts.missed} missed, ${counts.stale} out of date`);
process.exitCode = counts.missed + counts.stale > 0 ? 1 : 0;
