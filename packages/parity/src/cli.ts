// npm run parity                         compare 100 random games
// npm run parity -- 500 2000             compare 500, starting from seed 2000
// npm run parity -- themes 100           decks built around one mechanic (see themes.ts)
// npm run parity -- "shapeshifting" 50   only that theme
// npm run parity -- check                one game for each theme and six random ones, as npm test does
//
// Uses every core. A difference is saved to out/ so that `npm run replay` can show it, and described
// in out/difference.json for the nightly workflow.

import { mkdirSync, writeFileSync } from 'node:fs';
import { shrink, type Mismatch, type Script } from './compare.ts';
import { CORES, playAll, type Job, type Played } from './pool.ts';
import { THEMES } from './themes.ts';

const args = process.argv.slice(2).filter((arg) => arg !== '--brief');
const brief = process.argv.includes('--brief'); // for mutate.ts: one core, and no looking for a shorter example
const name = args[0] !== undefined && Number.isNaN(Number(args[0])) ? args.shift()! : null;
const count = Number(args[0] ?? 100);
const first = Number(args[1] ?? 1);
const known = name === null || name === 'themes' || name === 'check' || name in THEMES;
if (!known || !Number.isInteger(count) || !Number.isInteger(first) || count < 1) {
  console.error(`Usage: npm run parity -- [check | themes | <theme>] [games] [first seed]\nThemes: ${Object.keys(THEMES).join(', ')}`);
  process.exit(1);
}

const seeds = Array.from({ length: count }, (_, i) => first + i);
const jobs: Job[] = name === 'check'
  ? [...Object.keys(THEMES).map((theme, i) => ({ seed: i + 1, theme })), ...[1, 2, 3, 4, 5, 6].map((seed) => ({ seed }))]
  : seeds.map((seed) => (name === null ? { seed } : { seed, theme: name === 'themes' ? true : name }));

const total = { commands: 0, actions: 0, draws: 0, legalMoves: 0, finished: 0, drawn: 0, burned: 0, crashed: 0 };
const types: Record<string, number> = {};
const failure: { played?: Played } = {};
await playAll(jobs, (played) => {
  const { mismatch, coverage } = played;
  if (mismatch) {
    failure.played = played;
    return false;
  }
  total.commands += coverage.commands;
  total.actions += coverage.actions;
  total.draws += coverage.draws;
  total.legalMoves += coverage.legalMoves;
  total.finished += Number(coverage.finished);
  total.drawn += Number(coverage.drawnGame);
  total.burned += coverage.burned;
  total.crashed += Number(coverage.crashed);
  for (const [type, n] of Object.entries(coverage.types)) types[type] = (types[type] ?? 0) + n;
  return true;
}, brief ? 1 : CORES);

const save = (file: string, script: Script): string => {
  mkdirSync('out', { recursive: true });
  writeFileSync(`out/${file}`, JSON.stringify(script));
  return `out/${file}`;
};
const show = ({ what, differences }: Mismatch) => {
  console.error(`${what}:`);
  for (const line of differences.slice(0, 12)) console.error(`  ${line.slice(0, 400)}`);
};
if (failure.played) {
  const { job, theme, script, mismatch } = failure.played;
  console.error(`Seed ${job.seed}${theme ? ` (${theme})` : ''} differs at command ${mismatch!.command}`);
  if (brief) process.exit(1);
  show(mismatch!);
  const report = { seed: job.seed, theme: theme ?? null, game: save(`${job.seed}.json`, script), mismatch, short: null as string | null };
  console.error(`See it with: npm run replay -- ${report.game}\nLooking for a shorter example. This can take minutes.`);
  const small = shrink(script, mismatch!);
  if (small) {
    report.short = save(`${job.seed}-short.json`, small.script);
    console.error(`${small.script.commands.length} commands, saved as ${report.short}:`);
    for (const command of small.script.commands) console.error(`  ${JSON.stringify(command)}`);
    show(small.mismatch!);
    console.error('Once it is fixed, keep it: copy it to packages/parity/corpus, with a "found" field saying what it found.');
  } else {
    console.error('Replaying it does not show the same difference.');
  }
  writeFileSync('out/difference.json', JSON.stringify(report, null, 1));
  process.exit(1);
}

const n = (value: number) => value.toLocaleString('en');
console.log(`${n(jobs.length)} games identical (${n(total.finished)} played to a finish, ${n(total.drawn)} of them drawn)`);
if (total.crashed > 0) console.log(`${n(total.crashed)} of them cut short because the original crashed`);
console.log(`${n(total.commands)} commands, ${n(total.actions)} actions, ${n(total.draws)} random draws, ${n(total.legalMoves)} legal moves compared, ${n(total.burned)} cards burned`);
if (name !== 'check') {
  for (const [type, seen] of Object.entries(types).sort((a, b) => b[1] - a[1])) console.log(`  ${type.padEnd(30)}${n(seen).padStart(9)}`);
}
