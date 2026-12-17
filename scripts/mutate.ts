// npm run mutate                        plant every bug listed in scripts/mutations/
// npm run mutate -- corespells          only those in corespells.json
// npm run mutate -- corespells "wisp limit" "half"     only these
//
// Plants one bug at a time in a throwaway copy of the project and checks that something notices:
// first the test file the list is named after, then 20 games from its themes. A bug nothing
// notices means a rule nothing checks. Write a script that shows it, or if no card can, mark it
// `known` and say so in the README. A full run takes hours on two cores.

import { execFile } from 'node:child_process';
import { cpSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

interface Mutation {
  name: string;
  /** In packages/kernel/src. */
  file: string;
  /** Replaced once by `to`. */
  from: string;
  to: string;
  /** Can't be noticed with the cards there are, as the README explains. */
  known?: true;
}
interface List { themes: string[]; mutations: Mutation[] }

const ROOT = resolve(import.meta.dirname, '..');
const LISTS = join(ROOT, 'scripts/mutations');
const [only, ...names] = process.argv.slice(2);
const queue = readdirSync(LISTS).map((file) => file.replace('.json', '')).filter((test) => !only || test === only).flatMap((test) => {
  const { themes, mutations } = JSON.parse(readFileSync(join(LISTS, `${test}.json`), 'utf8')) as List;
  return mutations.filter(({ name }) => names.length === 0 || names.includes(name)).map((mutation) => ({ ...mutation, test, themes }));
});
if (queue.length === 0) throw new Error('No such list or bug in scripts/mutations');

/** Resolves to the first sign of trouble, or null if the command succeeded. */
const trouble = (cwd: string, args: string[]) => new Promise<string | null>((done) => {
  execFile(process.execPath, args, { cwd, timeout: 240_000, maxBuffer: 2 ** 28 }, (error, stdout, stderr) => {
    if (!error) return done(null);
    if (error.killed) return done('never finished');
    const output = stdout + stderr;
    return done(/SyntaxError/.test(output) ? 'INVALID: the changed code does not parse'
      : /^not ok \d+ - (.*)/m.exec(output)?.[1] ?? /^Seed .*/m.exec(output)?.[0] ?? 'crashed');
  });
});

const counts = { caught: 0, known: 0, missed: 0, stale: 0 };
async function work(): Promise<void> {
  const copy = mkdtempSync(join(tmpdir(), 'mutate-'));
  for (const part of ['package.json', 'node_modules', 'packages/oracle']) {
    if (part === 'packages/oracle') cpSync(join(ROOT, 'packages'), join(copy, 'packages'), { recursive: true, filter: (from) => !from.startsWith(join(ROOT, part)) });
    symlinkSync(join(ROOT, part), join(copy, part));
  }
  try {
    for (let bug = queue.shift(); bug; bug = queue.shift()) {
      const path = join(copy, 'packages/kernel/src', bug.file);
      const good = readFileSync(path, 'utf8');
      const report = (count: keyof typeof counts, text: string) => {
        counts[count] += 1;
        console.log(`${count === 'caught' || count === 'known' ? ' ' : '!'} ${bug!.test} / ${bug!.name}: ${text}`);
      };
      if (!good.includes(bug.from)) {
        report('stale', 'the code it changes is no longer there');
        continue;
      }
      writeFileSync(path, good.replace(bug.from, () => bug!.to));
      let found = await trouble(copy, ['--test', '--test-reporter=tap', `packages/parity/test/${bug.test}.test.ts`]);
      for (const theme of bug.themes) found ??= await trouble(copy, ['packages/parity/src/cli.ts', theme, String(Math.ceil(20 / bug.themes.length)), '--brief']);
      writeFileSync(path, good);
      if (found?.startsWith('INVALID')) report('stale', found);
      else if (found) report('caught', bug.known ? `${found} (no longer needs to be marked known)` : found);
      else report(bug.known ? 'known' : 'missed', bug.known ? 'not noticed, as expected' : 'NOT NOTICED');
    }
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}
await Promise.all(Array.from({ length: Math.min(availableParallelism(), queue.length) }, work));
console.log(`${counts.caught} caught, ${counts.known} known to go unnoticed, ${counts.missed} missed, ${counts.stale} out of date`);
process.exitCode = counts.missed + counts.stale > 0 ? 1 : 0;
