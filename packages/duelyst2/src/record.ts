// Random games of Duelyst II, recorded from the game itself, for the Rust kernel to replay.
//
//   DUELYST2=<checkout> node packages/duelyst2/src/record.ts <file> <first seed> <games> [card...]
//       DUELYST2_COMMANDS is the most commands in a game, 200 if left out
//   DUELYST2=<checkout> node packages/duelyst2/src/record.ts --puzzles <games>
//       recorded/puzzles.jsonl again: the solution of each puzzle, and so many random games from where it starts.
//       Also recorded/scenes.jsonl, from scenes.ts
//   DUELYST2=<checkout> node packages/duelyst2/src/record.ts --positions <file> <first seed, from 1> <games> [card...]
//       a few turns from random crowded positions, where rare pairs of cards meet. recorded/positions.jsonl is seeds 1 to 400.
//       To look for mistakes, record a few thousand others elsewhere and give the file to duelyst-parity
//       --marked in place of --positions also wounds and buffs minions, gives them keywords, and adds tiles
//   DUELYST2=<checkout> node packages/duelyst2/src/record.ts --why <file> <line> <command>
//       what the Rust kernel does differently there, as `cargo run -p duelyst-parity` names it

import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync, writeSync } from 'node:fs';
import { availableParallelism, freemem } from 'node:os';
import { dirname, join } from 'node:path';
import type { Recording } from '../../parity/src/recording.ts';
import type { Played, Puzzle } from './reference.ts';

const { DUELYST2, DUELYST2_COMMANDS = '200' } = process.env;
if (!DUELYST2) throw new Error('Set DUELYST2 to a checkout of Duelyst II');
const ROOT = join(import.meta.dirname, '../../..');
const env = { ...process.env, DUELYST_REFERENCE: DUELYST2, DUELYST_GAME_TYPE: 'Ranked' };
const args = process.argv.slice(2);
const isMarked = args[0] === '--marked';
const isPositions = isMarked || args[0] === '--positions';
if (isPositions) args.shift();

/** Text without quotes around its keys, as both sides write it. */
const parse = (text: string): unknown => JSON.parse(text.replace(/"(?:[^"\\]|\\.)*"|([A-Za-z]\w*):/g, (all, key?: string) => (key ? `"${key}":` : all)));

function differences(reference: unknown, rust: unknown, path = ''): string[] {
  if (Object.is(reference, rust)) return [];
  if (reference && rust && typeof reference === 'object' && typeof rust === 'object') {
    const [a, b] = [reference, rust] as Record<string, unknown>[];
    return [...new Set([...Object.keys(a!), ...Object.keys(b!)])].flatMap((key) => differences(a![key], b![key], `${path}.${key}`));
  }
  return [`${path}: reference ${JSON.stringify(reference)?.slice(0, 200)} / rust ${JSON.stringify(rust)?.slice(0, 200)}`];
}

// The game swallows errors that nobody catches, and then all looks well.
process.on('uncaughtExceptionMonitor', (error) => { writeSync(2, `${error.stack}\n`); process.exit(1); });
const say = console.log;
console.log = () => {}; // some cards write what they do, which would end up among the games

const puzzles = () => ['puzzles', 'unsolved-puzzles', 'changed-puzzles'].flatMap((name) => JSON.parse(readFileSync(join(import.meta.dirname, `../${name}.json`), 'utf8')) as Puzzle[]);

if (args[0] === '--scene-worker') {
  const [{ playScene }, { SCENES }] = [await import('./reference.ts'), await import('./scenes.ts')];
  for (const scene of SCENES) process.stdout.write(`${JSON.stringify(playScene(scene).recording)}\n`);
} else if (args[0] === '--puzzle-worker') {
  const { playPuzzle } = await import('./reference.ts');
  const [first, step, games] = args.slice(1).map(Number) as [number, number, number];
  for (const [i, puzzle] of puzzles().entries()) {
    if (i % step !== first) continue;
    // Seeds are different for each puzzle, and in its order.
    for (let n = 0; n <= games; n += 1) process.stdout.write(`${JSON.stringify({ ...playPuzzle(puzzle, n && i * 1000 + n), at: i * 1000 + n })}\n`);
  }
} else if (args[0] === '--worker' || args[0] === '--position-worker' || args[0] === '--marked-worker') {
  const { playPosition, playRandomly } = await import('./reference.ts');
  const [first, step, end, ...only] = args.slice(1).map(Number) as [number, number, number, ...number[]];
  for (let seed = first; seed < end; seed += step) process.stdout.write(`${JSON.stringify(args[0] === '--worker' ? playRandomly(seed, only, Number(DUELYST2_COMMANDS)) : playPosition(seed, only, args[0] === '--marked-worker'))}\n`);
} else if (args[0] === '--why') {
  const [, file = '', line = '1', at = '0'] = args;
  if (env.DUELYST_REFERENCE !== process.env.DUELYST_REFERENCE) {
    execFileSync(process.execPath, ['--stack-size=8000', import.meta.filename, ...args], { env, stdio: 'inherit' });
    process.exit();
  }
  const { seenAt } = await import('./reference.ts');
  const script = JSON.parse(readFileSync(file, 'utf8').split('\n')[Number(line) - 1]!) as Recording;
  const seen = parse(seenAt(script, Number(at)));
  say('command:', JSON.stringify(script.commands[Number(at) - 1]));
  const show = ['--show', file, line, at];
  const rust = parse(execFileSync(join(ROOT, 'target/release/duelyst-parity'), show, { env: { ...env, CARDS: join(ROOT, 'out/duelyst2.json') }, encoding: 'utf8', maxBuffer: 1e9 }));
  const steps = (all: unknown) => ((all as unknown[])[1] as { event?: { type: string; source?: { id: number }; target?: { id: number } } }[]);
  if (Array.isArray(steps(seen))) {
    const names = (all: unknown) => steps(all).map(({ event }) => `${event?.type}(${event?.source?.id ?? ''}>${event?.target?.id ?? ''})`).join(' ');
    say(`reference: ${names(seen)}\nrust:      ${names(rust)}`);
  }
  if (Number(at) > 1) {
    const [, , , before] = parse(seenAt(script, Number(at) - 1)) as [unknown, unknown, unknown, { currentPlayer?: number; players: { hand: unknown[] }[] }];
    say('hands before:', JSON.stringify(before.players.map(({ hand }) => hand)));
  }
  const [[mine, theirs]] = [[seen, rust].map((all) => (all as unknown[])[0])];
  if (Array.isArray(mine) && Array.isArray(theirs)) {
    const only = (a: unknown[], b: unknown[]) => a.filter((move) => !b.includes(move)).slice(0, 10).join(' ');
    say(`moves only the reference allows: ${only(mine, theirs)}\nmoves only rust allows:          ${only(theirs, mine)}`);
    theirs.splice(0, theirs.length, ...mine);
  }
  say(differences(seen, rust).slice(0, 12).join('\n'));
} else {
  const isPuzzles = args[0] === '--puzzles';
  if (isPuzzles) {
    const scenes = execFileSync(process.execPath, ['--stack-size=8000', import.meta.filename, '--scene-worker'], { env });
    writeFileSync(join(import.meta.dirname, '../recorded/scenes.jsonl'), scenes);
  }
  const [file = '', first = '1', games = '100', ...only] = isPuzzles ? [join(import.meta.dirname, '../recorded/puzzles.jsonl'), '0', args[1] ?? '3'] : args;
  const end = Number(first) + Number(games);
  const EACH = 1e9; // bytes that a worker can come to need
  const workers = Math.max(1, Math.min(availableParallelism() - 2, isPuzzles ? puzzles().length : Number(games), Math.floor((freemem() * 0.9) / EACH)));
  const found: (Played & { at?: number })[] = [];
  await Promise.all(Array.from({ length: workers }, (_, i) => new Promise<void>((done, fail) => {
    const range = [isPuzzles ? '--puzzle-worker' : isMarked ? '--marked-worker' : isPositions ? '--position-worker' : '--worker', ...[Number(first) + i, workers, isPuzzles ? Number(games) : end].map(String)];
    const run = spawn(process.execPath, ['--stack-size=8000', import.meta.filename, ...range, ...only], { env, stdio: ['ignore', 'pipe', 'inherit'] });
    let text = '';
    run.stdout.on('data', (data) => { text += data; });
    run.on('close', (status) => {
      if (status !== 0) { fail(new Error(`A worker failed, with status ${status}`)); return; }
      found.push(...text.split('\n').filter(Boolean).map((line) => JSON.parse(line) as Played & { at?: number }));
      done();
    });
  })));
  found.sort((a, b) => (a.at ?? a.recording.seed) - (b.at ?? b.recording.seed));
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, found.map(({ recording }) => `${JSON.stringify(recording)}\n`).join(''));
  for (const { recording, crash } of found) if (crash) say(`seed ${recording.seed}: the reference crashed after ${recording.commands.length} commands: ${crash}`);
  say(`${found.length} games, ${found.reduce((sum, { recording }) => sum + recording.commands.length, 0)} commands, in ${file}`);
}
