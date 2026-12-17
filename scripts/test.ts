// npm test             everything
// npm run test:quick   what covers most of the engine in under a minute. For use while working
//
// Runs test files on every core. By default Node leaves one idle, which halves the speed on two.

import { spawnSync } from 'node:child_process';
import { globSync } from 'node:fs';
import { availableParallelism } from 'node:os';

const quick = process.argv.includes('--quick');
const files = quick
  ? ['packages/kernel/test/*.test.ts', 'packages/parity/test/{abilities,keywords,mechaz0r,minions,spells}.test.ts']
  : ['packages/kernel/test/*.test.ts', 'packages/oracle/test/*.test.js', 'packages/parity/test/*.test.ts'];

const run = (...args: string[]) => {
  const { status } = spawnSync(process.execPath, args, { stdio: 'inherit' });
  if (status !== 0) process.exit(status ?? 1);
};
run('node_modules/typescript/bin/tsc');
run('--test', '--test-reporter=dot', `--test-concurrency=${availableParallelism()}`, ...files.flatMap((pattern) => globSync(pattern)));
if (!quick) run('packages/parity/src/cli.ts', 'check');
