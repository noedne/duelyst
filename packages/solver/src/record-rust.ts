// npm run record:rust
//
// Records what solve() tries, for the search in crates/solver to be compared with: on the puzzles, and on small
// positions with cards of every kind, since the puzzles use few. Each search ends after so many commands.

import { writeFileSync } from 'node:fs';
import { ALL_CARDS, CARD } from '../../cards/src/index.ts';
import type { Command, Engine, PlacedCard, Position, PositionSetup } from '../../kernel/src/index.ts';
import { nextRandom } from '../../kernel/src/rng.ts';
import { engine, PUZZLES } from './puzzles.ts';
import { solve, STYLES } from './solve.ts';

const FILE = new URL('../../../crates/solver/recorded/searches.jsonl', import.meta.url);

/** One number for every command tried, in order. FNV-1a. */
function trailOf(): { step: Engine['step']; trail(): number } {
  let hash = 0x811c9dc5;
  const add = (text: string) => { for (const char of text) hash = Math.imul(hash ^ char.charCodeAt(0), 0x01000193) >>> 0; };
  const tile = (at?: Position) => (at ? `${at.x},${at.y}` : '');
  return {
    step(state, command, observer) {
      const { type, hand, from, to, at } = command as { type: Command['type']; hand?: number; from?: Position; to?: Position; at?: Position };
      add(`${type} ${hand ?? ''} ${tile(from)} ${tile(to ?? at)};`);
      return engine.step(state, command, observer);
    },
    trail: () => hash,
  };
}

function record(name: string, position: PositionSetup, commands: number): string {
  const start = engine.createPosition(position);
  const runs = STYLES.map((style) => {
    const { step, trail } = trailOf();
    const { result, steps, positions } = solve({ ...engine, step }, start, { style, commands, milliseconds: Infinity });
    return { result, steps, positions, trail: trail() };
  });
  return `${JSON.stringify({ name, commands, position, runs })}\n`;
}

/** Few units, and a hand of anything. With one card and little mana, it can be searched to the end. */
function smallPosition(seed: number, isTiny = false): PositionSetup {
  let rng = seed;
  const below = (n: number) => {
    const { state, value } = nextRandom(rng);
    rng = state;
    return Math.floor(value * n);
  };
  const pick = <T>(from: readonly T[]): T => from[below(from.length)]!;
  const playable = ALL_CARDS.filter((card) => !('general' in card) && !('kind' in card && card.kind === 'tile')).map(({ id }) => id);
  const minions = ALL_CARDS.filter((card) => !('kind' in card) && !('general' in card)).map(({ id }) => id);
  const generals = ALL_CARDS.filter((card) => 'general' in card && 'spell' in card).map(({ id }) => id);
  const tiles = [3, 4, 5, 6].flatMap((x) => [0, 1, 2, 3, 4].map((y) => ({ x, y }))).filter(({ x, y }) => y !== 2 || (x !== 3 && x !== 6));
  const place = (player: 1 | 2): PlacedCard => ({ id: pick(minions), player, at: tiles.splice(below(tiles.length), 1)[0]! });
  if (isTiny) {
    return {
      players: [
        { general: pick(generals), at: { x: 3, y: 2 }, mana: 3, hand: [pick(playable)], deck: [pick(playable), pick(playable)] },
        { general: pick(generals), at: { x: 6, y: 2 }, mana: 3, health: 1 + below(12) },
      ],
      board: [place(2)],
    };
  }
  return {
    players: [
      { general: pick(generals), at: { x: 3, y: 2 }, mana: 9, hand: [pick(playable), pick(playable), pick(playable)], deck: [pick(playable), pick(playable)] },
      { general: pick(generals), at: { x: 6, y: 2 }, mana: 9, health: 4 + below(8), hand: [pick(playable)], deck: [pick(playable)] },
    ],
    board: [place(1), place(2), place(1), place(2)],
  };
}

/** Two of the three minions are hit at random. */
const LUCK: PositionSetup = {
  players: [
    { general: CARD.KaleosXaan, at: { x: 3, y: 2 }, mana: 3, hand: [CARD.TwinStrike] },
    { general: CARD.ArgeonHighmayne, at: { x: 4, y: 2 }, mana: 3, health: 2 },
  ],
  board: [
    { id: CARD.IroncliffeGuardian, player: 2, at: { x: 3, y: 1 }, health: 2 },
    { id: CARD.SilverguardSquire, player: 2, at: { x: 8, y: 0 } },
  ],
};

const lines = [
  ...PUZZLES.map(({ name, position }) => record(name, position, 1500)),
  record('luck', LUCK, 1500),
  ...Array.from({ length: 60 }, (_, i) => record(`tiny ${i}`, smallPosition(1000 + i, true), 2500)),
  ...Array.from({ length: 150 }, (_, i) => record(`small ${i}`, smallPosition(i + 1), 400)),
];
writeFileSync(FILE, lines.join(''));
console.log(`${lines.length} positions, each searched in ${STYLES.length} styles`);
