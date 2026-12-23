// npm run mutate                        plant every bug listed in scripts/mutations/
// npm run mutate -- corespells          only those in corespells.json
// npm run mutate -- corespells "wisp limit" "half"     only these
// npm run mutate -- --part 2/8          the second of eight equal shares, as the weekly workflow does
//
// Plants one bug at a time in a throwaway copy of the project and checks that something notices:
// first the recorded games of the test file the list is named after, then every recorded game, then that test file,
// then 20 games from the list's themes. Recorded games come first because they leave the slow original out.
// A bug nothing notices means a rule nothing checks. Write a script that shows it, or if no card can, mark it
// `known` and say so in docs/unproven.md.

import { execFile } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join } from 'node:path';
import { lists, plant, ROOT } from './plant.ts';

const args = process.argv.slice(2);
const [part, parts] = args[0] === '--part' ? (args.splice(0, 2)[1] ?? '').split('/').map(Number) : [1, 1];
if (!Number.isInteger(part) || !Number.isInteger(parts) || part! < 1 || part! > parts!) throw new Error('Give a part as 2/8');
const [only, ...names] = args;
const queue = Object.entries(lists()).filter(([test]) => !only || test === only).flatMap(([test, { themes, mutations }]) =>
  mutations.filter(({ name }) => names.length === 0 || names.includes(name)).map((mutation) => ({ ...mutation, test, themes }))).filter((_, i) => i % parts! === part! - 1);
if (queue.length === 0) throw new Error('No such list or bug in scripts/mutations');

/** Resolves to the first sign of trouble, or null if the command succeeded. */
const trouble = (cwd: string, args: string[]) => new Promise<string | null>((done) => {
  execFile(process.execPath, args, { cwd, timeout: 240_000, maxBuffer: 2 ** 28 }, (error, stdout, stderr) => {
    if (!error) return done(null);
    if (error.killed) return done('never finished');
    const output = stdout + stderr;
    return done(/SyntaxError/.test(output) ? 'INVALID: the changed code does not parse'
      : /^not ok \d+ - (.*)/m.exec(output)?.[1] ?? /^Seed .*/m.exec(output)?.[0] ?? /^ {2}(.*, line \d+, at command \d+)$/m.exec(output)?.[1] ?? 'crashed');
  });
});

const RECORDED = 'packages/parity/src/recorded.ts';

const counts = { caught: 0, known: 0, missed: 0, stale: 0 };
async function work(): Promise<void> {
  const copy = mkdtempSync(join(tmpdir(), 'mutate-'));
  for (const part of ['package.json', 'node_modules', 'packages/oracle']) {
    if (part === 'packages/oracle') cpSync(join(ROOT, 'packages'), join(copy, 'packages'), { recursive: true, filter: (from) => !from.startsWith(join(ROOT, part)) });
    symlinkSync(join(ROOT, part), join(copy, part));
  }
  try {
    for (let bug = queue.shift(); bug; bug = queue.shift()) {
      const path = join(copy, bug.file);
      const good = readFileSync(path, 'utf8');
      const report = (count: keyof typeof counts, text: string) => {
        counts[count] += 1;
        console.log(`${count === 'caught' || count === 'known' ? ' ' : '!'} ${bug!.test} / ${bug!.name}: ${text}`);
      };
      const bad = plant(good, bug);
      if (bad === null) {
        report('stale', 'the code it changes is not there exactly once');
        continue;
      }
      writeFileSync(path, bad);
      let found = await trouble(copy, [RECORDED, bug.test, '--brief']);
      found ??= await trouble(copy, [RECORDED, '--brief']);
      found ??= await trouble(copy, ['--test', '--test-reporter=tap', `packages/parity/test/${bug.test}.test.ts`]);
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
