// npm run mutate:logic                         plant every bug listed in scripts/mutations/logic/
// npm run mutate:logic -- copies               only those in copies.json
// npm run mutate:logic -- copies "both cards"  only this one
//
// Plants one bug at a time in the constraints of the logic solver (crates/logic) and checks that its rule tests notice: first those
// whose names contain one of the list's `tests`, then all of them. Needs OR-Tools, as README.md says, and out/ from `npm run test:rust`.
//
// Each of a few copies of the project in target/mutate-logic builds only what a bug changes, and keeps that for the next time. Answers of
// CP-SAT are remembered: see crates/logic/src/answers.rs. Before any bug, the same tests have to pass without one, and so do all of them
// before they are asked about a bug that those didn't notice. Only one run at a time can use the copies.

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { dirname, join } from 'node:path';
import { logicLists, plant, ROOT } from './plant.ts';

const COPIES = Math.max(1, Math.min(4, Math.floor(availableParallelism() / 4)));
const THREADS = String(Math.max(1, Math.floor(availableParallelism() / COPIES)));
const LONGEST = 900_000;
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
  if (existsSync(join(copy, 'crates'))) {
    for (const file of filesIn(copy)) if (!wanted.includes(file)) rmSync(join(copy, file));
    // Cargo takes each folder there for a crate, also an empty one.
    for (const crate of readdirSync(join(copy, 'crates'))) if (!existsSync(join(ROOT, 'crates', crate))) rmSync(join(copy, 'crates', crate), { recursive: true });
  }
  for (const file of wanted) {
    const now = readFileSync(join(ROOT, file));
    const path = join(copy, file);
    if (existsSync(path) && now.equals(readFileSync(path))) continue;
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, now);
  }
}

/** Stops if another run is using the copies. What a run that was killed left behind doesn't count. */
function takeCopies(): void {
  const lock = join(PLACE, 'pid');
  mkdirSync(PLACE, { recursive: true });
  for (;;) {
    try {
      writeFileSync(lock, String(process.pid), { flag: 'wx' });
      break;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error;
    }
    const other = Number(readFileSync(lock, 'utf8'));
    if (isRunning(other)) throw new Error(`Another run is using ${PLACE}: process ${other}. If that is something else, delete ${lock}`);
    rmSync(lock, { force: true });
  }
  process.on('exit', () => rmSync(lock, { force: true }));
}
function isRunning(pid: number): boolean {
  try {
    return pid > 0 && process.kill(pid, 0);
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === 'EPERM';
  }
}

// Cargo doesn't stop the tests it has started when it is stopped, so each has a process group, which is stopped as a whole.
const groups = new Set<number>();
function stop(group: number): void {
  try { process.kill(-group, 'SIGKILL'); } catch { /* it has ended */ }
}
process.on('exit', () => groups.forEach(stop));
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP'] as const) process.on(signal, () => process.exit(1));

/** The names of the tests that fail, or null if none does. */
const trouble = (cwd: string, tests: string[]) => new Promise<string | null>((done, fail) => {
  const args = ['test', '--release', '-p', 'duelyst-logic', '--test', 'rules', '--', ...tests, `--test-threads=${THREADS}`];
  const cargo = spawn('cargo', args, { cwd, env, detached: true, stdio: ['ignore', 'pipe', 'pipe'] });
  const group = cargo.pid;
  if (group !== undefined) groups.add(group);
  let [stdout, stderr, late] = ['', '', false];
  cargo.stdout.setEncoding('utf8').on('data', (text: string) => { stdout += text; });
  cargo.stderr.setEncoding('utf8').on('data', (text: string) => { stderr += text; });
  const timer = setTimeout(() => {
    late = true;
    if (group !== undefined) stop(group);
  }, LONGEST);
  cargo.on('error', fail);
  cargo.on('close', (code) => {
    clearTimeout(timer);
    if (group !== undefined) groups.delete(group);
    if (late) return done('never finished');
    const ran = Number(/^running (\d+) tests?$/m.exec(stdout)?.[1] ?? NaN);
    if (Number.isNaN(ran)) return done(`INVALID: it doesn't build\n${stderr.slice(-1500)}`);
    if (ran === 0) return done(`INVALID: no test has a name with ${tests.join(' or ')}`);
    if (code === 0) return done(null);
    const failed = [...stdout.matchAll(/^test (\S+) \.\.\. FAILED$/gm)].map(([, name]) => name);
    return done(failed.join(', ') || 'crashed');
  });
});

const counts = { caught: 0, known: 0, missed: 0, stale: 0 };
const copies = Array.from({ length: Math.min(COPIES, queue.length) }, (_, i) => join(PLACE, String(i)));
takeCopies();
copies.forEach(bringUpToDate);
const wanted = [...new Set(queue.flatMap(({ tests }) => tests))];
const control = await trouble(copies[0]!, wanted);
if (control) throw new Error(`Without any bug these fail already: ${control}`);

/** What is wrong with all the tests without a bug. Only asked if it is needed, and once. */
let all: Promise<string | null> | undefined;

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
    let found = await trouble(copy, bug.tests);
    writeFileSync(path, good);
    if (!found) {
      all ??= trouble(copy, []);
      const before = await all;
      if (before) {
        report('missed', `NOT NOTICED by ${bug.tests.join(', ')}. The other tests can't tell, as these fail without any bug: ${before}`);
        continue;
      }
      writeFileSync(path, bad);
      found = await trouble(copy, []);
      writeFileSync(path, good);
    }
    if (found?.startsWith('INVALID')) report('stale', found);
    else if (found) report('caught', known ? `${found} (no longer needs to be marked known)` : found);
    else report(known ? 'known' : 'missed', known ? `not noticed, as expected: ${known}` : 'NOT NOTICED');
  }
}));
console.log(`${counts.caught} caught, ${counts.known} known to go unnoticed, ${counts.missed} missed, ${counts.stale} out of date`);
process.exitCode = counts.missed + counts.stale > 0 ? 1 : 0;
