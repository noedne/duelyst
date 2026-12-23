// npm run record                     record every game in packages/parity/recorded again
// npm run record -- minions corpus   only those files: a test file of scripts, `corpus` or `themes`
//
// Plays each game on both engines, and keeps it only if they agree. Needed after adding scripts, or when a fix to the
// rules changes a recorded game. If anything differs, that file is left as it was.

import { spawn } from 'node:child_process';
import { globSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Script } from './compare.ts';
import { CORES, playAll, type Job } from './pool.ts';
import { FOLDER, record, scripted } from './recording.ts';
import { THEMES } from './themes.ts';

const ROOT = join(import.meta.dirname, '../../..');

const save = (name: string, lines: string[]) => {
  mkdirSync(FOLDER, { recursive: true });
  writeFileSync(join(FOLDER, `${name}.jsonl`), lines.map((line) => `${line}\n`).join(''));
  console.log(`${name}: ${lines.length} games`);
};
const failed = (name: string, why: string) => {
  process.exitCode = 1;
  console.error(`! ${name}: not recorded. ${why}`);
};

async function recordGames(name: string, jobs: Job[]): Promise<void> {
  const lines = new Map<string, string>(); // by job, since they finish in any order
  const differs: number[] = [];
  await playAll(jobs, ({ job, script, mismatch, coverage }) => {
    // What the original crashed on can't be compared, so the game stops before it.
    if (coverage.crashed) script.commands.pop();
    if (mismatch) differs.push(job.seed);
    else lines.set(JSON.stringify(job), JSON.stringify(record(script)));
    return true;
  });
  if (differs.length) failed(name, `The engines differ with seed ${differs.join(', ')}. See npm run parity.`);
  else save(name, jobs.map((job) => lines.get(JSON.stringify(job))!));
}

const themes = () => recordGames('themes', Object.keys(THEMES).map((theme, i) => ({ seed: i + 1, theme })));

const corpus = () => recordGames('corpus', globSync('packages/parity/corpus/*.json', { cwd: ROOT }).sort().map((file) => {
  const { found: _, ...script } = JSON.parse(readFileSync(join(ROOT, file), 'utf8')) as Script & { found: string };
  return { seed: script.seed, script };
}));

/** Runs a test file, in which scenario.ts writes down each script that both engines agreed on. */
const scripts = (name: string, folder: string) => new Promise<void>((done) => {
  const to = join(folder, name);
  const run = spawn(process.execPath, ['--test', '--test-reporter=dot', `packages/parity/test/${name}.test.ts`], {
    cwd: ROOT, env: { ...process.env, RECORD_TO: to }, stdio: 'ignore',
  });
  run.on('exit', (status) => {
    if (status !== 0) failed(name, 'Its tests fail.');
    else save(name, readFileSync(to, 'utf8').split('\n').filter(Boolean));
    done();
  });
});

const SCRIPTED = scripted();
const args = process.argv.slice(2);
const unknown = args.filter((name) => !['themes', 'corpus', ...SCRIPTED].includes(name));
if (unknown.length) throw new Error(`Can't record ${unknown.join(', ')}. There are: themes, corpus, ${SCRIPTED.join(', ')}`);
const wanted = (name: string) => args.length === 0 || args.includes(name);

const folder = mkdtempSync(join(tmpdir(), 'record-'));
try {
  const queue = SCRIPTED.filter(wanted);
  await Promise.all(Array.from({ length: CORES }, async () => {
    for (let name = queue.shift(); name; name = queue.shift()) await scripts(name, folder);
  }));
} finally {
  rmSync(folder, { recursive: true, force: true });
}
if (wanted('corpus')) await corpus();
if (wanted('themes')) await themes();
