// npm test             everything
// npm run test:quick   all but the slow files, in under a minute. For use while working
//
// Finds the test files in scripts and in each package's test folder, so a new one is in both runs
// unless it is added to SLOW. Runs them on every core. By default Node leaves
// one idle, which halves the speed on two.

import { spawnSync } from 'node:child_process';
import { globSync } from 'node:fs';
import { availableParallelism } from 'node:os';

/**
 * Left out of the quick run, which keeps the files that cover the most of the engine for their time.
 * These take 13 to 40 seconds each on one core.
 */
const SLOW = [
  'packages/oracle/test/oracle.test.js',
  ...['artifacts', 'cards', 'choices', 'coreshatter', 'coreshatter-minions', 'coreshatter-spells', 'corespells', 'costs', 'grandmasters', 'pools', 'trials', 'wartech']
    .map((name) => `packages/parity/test/${name}.test.ts`),
];

const quick = process.argv.includes('--quick');
const found = globSync(['scripts/*.test.ts', 'packages/*/test/**/*.test.{ts,js}']);
const missing = SLOW.filter((file) => !found.includes(file));
if (missing.length) throw new Error(`No such test file: ${missing.join(', ')}. Update SLOW in scripts/test.ts`);
const files = quick ? found.filter((file) => !SLOW.includes(file)) : found;

const run = (...args: string[]) => {
  const { status } = spawnSync(process.execPath, args, { stdio: 'inherit' });
  if (status !== 0) process.exit(status ?? 1);
};
run('node_modules/typescript/bin/tsc');
run('node_modules/@biomejs/biome/bin/biome', 'lint', '--error-on-warnings');
run('--test', '--test-reporter=dot', `--test-concurrency=${availableParallelism()}`, ...files);
if (!quick) run('packages/parity/src/cli.ts', 'check');
