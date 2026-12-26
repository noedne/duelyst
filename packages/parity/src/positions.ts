// Random positions to play on from, for checking that both engines set them up alike.

import type { PlacedCard, PlayerSetup, Position, PositionSetup } from '../../kernel/src/index.ts';
import { ALL_CARDS, CORE_MINIONS, PLAIN_UNITS, POOL } from '../../cards/src/index.ts';
import { SeededRng } from './oracle.ts';
import { playOut, WEIGHTS, type Result } from './compare.ts';
import { THEMES } from './themes.ts';

const MANA_TILE = 40001;
const GENERALS = PLAIN_UNITS.filter((u) => u.general).map((u) => u.id);
const DEFINITIONS = new Map(ALL_CARDS.map((card) => [card.id, card]));
const kindOf = (id: number) => DEFINITIONS.get(id)?.kind ?? 'unit';
/** The Gate to the Undervault has none. */
const hasHealth = (id: number) => { const card = DEFINITIONS.get(id); return card !== undefined && 'hp' in card && card.hp > 0; };
const TILES = ALL_CARDS.filter((card) => card.kind === 'tile').map((card) => card.id);
const ARTIFACTS = POOL.filter((card) => card.kind === 'artifact' && !card.hidden && DEFINITIONS.has(card.id)).map((card) => card.id);
const MINIONS = CORE_MINIONS.map((card) => card.id);

/** A crowded board, mostly from one theme, as a puzzle might have. */
export function randomPosition(bot: InstanceType<typeof SeededRng>, theme: number[]): PositionSetup {
  const free: Position[] = Array.from({ length: 45 }, (_, i) => ({ x: Math.floor(i / 5), y: i % 5 }));
  const spot = () => free.splice(bot.int(free.length), 1)[0]!;
  const maybe = (chance: number) => bot.next() < chance;
  const card = () => bot.pick(maybe(0.8) ? theme : MINIONS);
  const cards = (most: number) => Array.from({ length: bot.int(most + 1) }, card);

  const player = (): PlayerSetup => ({
    general: bot.pick(GENERALS), at: spot(), mana: 3 + bot.int(7), hand: cards(6), deck: cards(12), spellReady: maybe(0.5),
    artifacts: Array.from({ length: bot.int(3) }, () => ({ id: bot.pick(ARTIFACTS), ...(maybe(0.5) ? { durability: 1 + bot.int(3) } : {}) })),
    ...(maybe(0.7) ? { health: 1 + bot.int(20) } : {}),
    ...(maybe(0.2) ? { maxHealth: 20 + bot.int(20) } : {}),
  });
  const units = [...theme.filter((id) => kindOf(id) === 'unit'), ...MINIONS.slice(0, 5)];
  const unit = (): PlacedCard => {
    const id = maybe(0.8) ? bot.pick(units) : bot.pick(MINIONS);
    return {
      id, player: maybe(0.5) ? 1 : 2, at: spot(),
      ...(maybe(0.3) ? { buffs: { atk: bot.int(4), health: bot.int(4) } } : {}),
      ...(maybe(0.3) && hasHealth(id) ? { health: 1 } : {}),
      ...(maybe(0.2) ? { exhausted: true } : {}),
      ...(maybe(0.1) ? { provoke: true } : {}),
      ...(maybe(0.1) ? { rooted: true } : {}),
    };
  };
  const tile = (): PlacedCard => {
    const id = bot.pick(TILES);
    return { id, at: spot(), ...(id !== MANA_TILE ? { player: maybe(0.5) ? 1 : 2 } : maybe(0.3) ? { spent: true } : {}) };
  };
  return {
    players: [player(), player()],
    board: [...Array.from({ length: bot.int(9) }, unit), ...Array.from({ length: bot.int(4) }, tile)],
  };
}

/** Plays a few turns from a random position. */
export function positionGame(seed: number): Result {
  const bot = new SeededRng(seed ^ 0x2545f491);
  const position = randomPosition(bot, bot.pick(Object.values(THEMES)));
  return playOut({ seed, decks: [[], []], position }, bot, { weights: { ...WEIGHTS, play: 14 }, sensible: false, maxTurns: 6 });
}
