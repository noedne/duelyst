// npm run bench             time the kernel by itself on 60 games
// npm run bench -- 20 500   20 games, starting from seed 500
//
// Bots play themed decks at random, without the original engine. The fingerprint covers every legal command,
// event and final state, so a change that is only meant to be faster must leave it as it was. It says nothing about
// whether the rules are right: that is what `npm run parity` is for.

import { createHash } from 'node:crypto';
import type { GameState } from '../packages/kernel/src/index.ts';
import { botEngine, botGame, type Played } from '../packages/parity/src/bot.ts';

const [games = 60, first = 1] = process.argv.slice(2).map(Number);
if (!Number.isInteger(games) || !Number.isInteger(first) || games < 1) {
  console.error('Usage: npm run bench -- [games] [first seed]');
  process.exit(1);
}

const engine = botEngine();
const fingerprint = createHash('sha256');
const times = { legalCommands: [] as number[], step: [] as number[] };

function timed<T>(what: keyof typeof times, run: () => T): T {
  const start = performance.now();
  const result = run();
  times[what].push(performance.now() - start);
  return result;
}

let last: GameState | undefined;
const watched: Played = {
  createGame: (setup) => engine.createGame(setup),
  legalCommands(state) {
    const commands = timed('legalCommands', () => engine.legalCommands(state));
    fingerprint.update(JSON.stringify(commands));
    return commands;
  },
  step(state, command) {
    const result = timed('step', () => engine.step(state, command));
    if (result.ok) {
      fingerprint.update(JSON.stringify(result.events));
      last = result.state;
    }
    return result;
  },
};
for (let seed = first; seed < first + games; seed += 1) {
  botGame(watched, seed);
  fingerprint.update(JSON.stringify(last));
}

console.log(`${games} games, ${times.step.length.toLocaleString('en')} commands. Milliseconds each:`);
for (const [what, taken] of Object.entries(times)) {
  const sorted = taken.toSorted((a, b) => a - b);
  const at = (part: number) => sorted[Math.floor(part * (sorted.length - 1))]!.toFixed(2);
  const mean = sorted.reduce((sum, t) => sum + t, 0) / sorted.length;
  console.log(`  ${what.padEnd(14)} mean ${mean.toFixed(2)}   median ${at(0.5)}   99th percentile ${at(0.99)}`);
}
console.log(`Fingerprint ${fingerprint.digest('hex').slice(0, 16)}`);
