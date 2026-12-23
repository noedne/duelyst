// Throwaway copies of the project to plant bugs in, and how to tell that a bug was noticed.

import { execFile } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync, symlinkSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join } from 'node:path';
import { ROOT } from './plant.ts';

export const RECORDED = 'packages/parity/src/recorded.ts';

/** Resolves to the first sign of trouble, or null if the command succeeded. */
export const trouble = (cwd: string, args: string[]) => new Promise<string | null>((done) => {
  execFile(process.execPath, args, { cwd, timeout: 240_000, maxBuffer: 2 ** 28 }, (error, stdout, stderr) => {
    if (!error) return done(null);
    if (error.killed) return done('never finished');
    const output = stdout + stderr;
    return done(/SyntaxError/.test(output) ? 'INVALID: the changed code does not parse'
      : /^not ok \d+ - (.*)/m.exec(output)?.[1] ?? /^Seed .*/m.exec(output)?.[0] ?? /^ {2}(.*, line \d+, at command \d+)$/m.exec(output)?.[1] ?? 'crashed');
  });
});

/** Works through a queue on every core, each with a copy of its own. `work` must leave the copy as it found it. */
export async function inCopies<T>(queue: T[], work: (copy: string, item: T) => Promise<void>): Promise<void> {
  await Promise.all(Array.from({ length: Math.min(availableParallelism(), queue.length) }, async () => {
    const copy = mkdtempSync(join(tmpdir(), 'mutate-'));
    try {
      cpSync(join(ROOT, 'packages'), join(copy, 'packages'), { recursive: true, filter: (from) => !from.startsWith(join(ROOT, 'packages/oracle')) });
      for (const part of ['package.json', 'node_modules', 'packages/oracle']) symlinkSync(join(ROOT, part), join(copy, part));
      for (let item = queue.shift(); item !== undefined; item = queue.shift()) await work(copy, item);
    } finally {
      rmSync(copy, { recursive: true, force: true });
    }
  }));
}
