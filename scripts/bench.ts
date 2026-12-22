// npm run bench             time the kernel by itself on 60 games
// npm run bench -- 20 500   20 games, starting from seed 500
//
// Bots play themed decks at random, without the original engine. The fingerprint covers every legal command,
// event and final state, so a change that is only meant to be faster must leave it as it was. It says nothing about
// whether the rules are right: that is what `npm run parity` is for.

import { createHash } from 'node:crypto';
import { ALL_CARDS, PLAIN_UNITS, POOL } from '../packages/cards/src/index.ts';
import { createEngine, FINAL_RULES, type Command, type GameState } from '../packages/kernel/src/index.ts';
import { nextRandom } from '../packages/kernel/src/rng.ts';
import { THEMES } from '../packages/parity/src/themes.ts';

const [games = 60, first = 1] = process.argv.slice(2).map(Number);
if (!Number.isInteger(games) || !Number.isInteger(first) || games < 1) {
  console.error('Usage: npm run bench -- [games] [first seed]');
  process.exit(1);
}

const MAX_COMMANDS = 300;
const WEIGHTS: Record<Command['type'], number> = {
  attack: 6, play: 8, move: 5, replace: 1, endTurn: 2, followup: 9, cancelFollowup: 1, spell: 6, mulligan: 0,
};
const GENERALS = PLAIN_UNITS.filter((u) => u.general).map((u) => u.id);
const DECKS = Object.values(THEMES);

const engine = createEngine({ cards: ALL_CARDS, pool: POOL, rules: { ...FINAL_RULES, startingMana: 9 } });
const fingerprint = createHash('sha256');
const times = { legalCommands: [] as number[], step: [] as number[] };

function timed<T>(what: keyof typeof times, run: () => T): T {
  const start = performance.now();
  const result = run();
  times[what].push(performance.now() - start);
  return result;
}

function play(seed: number): void {
  let rng = seed;
  const random = () => {
    const { state, value } = nextRandom(rng);
    rng = state;
    return value;
  };
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]!;
  const cards = DECKS[seed % DECKS.length]!;
  const deck = () => [pick(GENERALS), ...Array.from({ length: 39 }, () => pick(cards))];
  /** A kind of command first, or moves would crowd out the rest. */
  const choose = (commands: Command[]): Command => {
    const types = [...new Set(commands.map((c) => c.type))];
    let roll = random() * types.reduce((sum, type) => sum + WEIGHTS[type], 0);
    const type = types.find((t) => { roll -= WEIGHTS[t]; return roll < 0; }) ?? types.at(-1);
    return pick(commands.filter((c) => c.type === type));
  };
  const step = (state: GameState, command: Command): GameState => {
    const result = timed('step', () => engine.step(state, command));
    if (!result.ok) throw new Error(`Seed ${seed}: ${JSON.stringify(command)} was listed but refused: ${result.reason}`);
    fingerprint.update(JSON.stringify(result.events));
    return result.state;
  };

  let state = engine.createGame({ decks: [deck(), deck()], seed });
  for (const player of [1, 2] as const) state = step(state, { type: 'mulligan', player, indices: [] });
  for (let i = 0; i < MAX_COMMANDS && state.status === 'active'; i += 1) {
    const commands = timed('legalCommands', () => engine.legalCommands(state));
    fingerprint.update(JSON.stringify(commands));
    state = step(state, choose(commands));
  }
  fingerprint.update(JSON.stringify(state));
}

for (let seed = first; seed < first + games; seed += 1) play(seed);

console.log(`${games} games, ${times.step.length.toLocaleString('en')} commands. Milliseconds each:`);
for (const [what, taken] of Object.entries(times)) {
  const sorted = taken.toSorted((a, b) => a - b);
  const at = (part: number) => sorted[Math.floor(part * (sorted.length - 1))]!.toFixed(2);
  const mean = sorted.reduce((sum, t) => sum + t, 0) / sorted.length;
  console.log(`  ${what.padEnd(14)} mean ${mean.toFixed(2)}   median ${at(0.5)}   99th percentile ${at(0.99)}`);
}
console.log(`Fingerprint ${fingerprint.digest('hex').slice(0, 16)}`);
