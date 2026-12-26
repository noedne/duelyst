// npm test             everything
// npm run test:quick   recorded games in place of comparisons, in under a minute. For use while working
//
// Finds the test files in scripts and in each package's test folder. The quick run leaves out those that spend their
// time on the original engine: scripts and saved games, which it replays as recorded, puzzles, extra turns, and the original's own. So it
// doesn't run a script that is new or has changed: run that file by itself. Runs them on every core. By default Node leaves
// one idle, which halves the speed on two.

import { spawnSync } from 'node:child_process';
import { globSync, readFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';

const quick = process.argv.includes('--quick');
const found = globSync(['scripts/*.test.ts', 'packages/*/test/**/*.test.{ts,js}']);
const usesOriginal = (file: string) => /from '\.\/(scenario|corpus)\.ts'/.test(readFileSync(file, 'utf8')) || /\/(puzzles|extra-turns)\.test\.ts$/.test(file) || file.startsWith('packages/oracle/');
const files = quick ? found.filter((file) => !usesOriginal(file)) : found;

const run = (...args: string[]) => {
  const { status } = spawnSync(process.execPath, args, { stdio: 'inherit' });
  if (status !== 0) process.exit(status ?? 1);
};
run('node_modules/typescript/bin/tsc');
run('node_modules/@biomejs/biome/bin/biome', 'lint', '--error-on-warnings');
run('packages/parity/src/recorded.ts'); // first, as it takes seconds and covers the most
run('--test', '--test-reporter=dot', `--test-concurrency=${availableParallelism()}`, ...files);
if (!quick) run('packages/parity/src/cli.ts', 'check');
