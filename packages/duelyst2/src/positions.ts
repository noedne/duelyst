// Small, crowded positions of any cards that a deck can have. Rare pairs of cards meet in these far more often than in whole games.

import type { PlacedCard, PlayerSetup, Position, PositionSetup } from '../../kernel/src/index.ts';
import type { SeededRng } from '../../parity/src/oracle.ts';
import { CARDS } from './cards.ts';
import { ALL } from './decks.ts';

const kinds = new Map(CARDS.map((card) => [card.id, 'kind' in card ? card.kind : 'unit']));
const ofKind = (kind: string) => ALL.ours.filter((id) => kinds.get(id) === kind);
const UNITS = [...ofKind('unit'), ...CARDS.filter((card) => 'token' in card && kinds.get(card.id) === 'unit').map((card) => card.id)];
const ARTIFACTS = ofKind('artifact');
const health = new Map(CARDS.map((card) => [card.id, 'hp' in card ? card.hp : 0]));
/** Exhuming Sand and both kinds of Shadow Creep. */
const TILES = [40006, 40011, 40019];
const MANA_TILE = 40001;
const [WIDTH, HEIGHT] = [5, 5];

/** Half of the cards are out of `only`, if there are any. */
export function randomPosition(bot: InstanceType<typeof SeededRng>, only: number[]): PositionSetup {
  const pick = (from: number[], kind?: string) => {
    const wanted = only.filter((id) => !kind || kinds.get(id) === kind);
    return bot.pick(wanted.length && bot.next() < 0.5 ? wanted : from);
  };
  const left = bot.int(5);
  const free: Position[] = Array.from({ length: WIDTH * HEIGHT }, (_, i) => ({ x: left + Math.floor(i / HEIGHT), y: i % HEIGHT }));
  const spot = () => free.splice(bot.int(free.length), 1)[0]!;
  const cards = (least: number, most: number) => Array.from({ length: least + bot.int(most - least + 1) }, () => pick(ALL.ours));
  const worn = () => Array.from({ length: 1 + bot.int(3) }, () => ({ id: pick(ARTIFACTS, 'artifact'), durability: 1 + bot.int(3) }));
  const player = (): PlayerSetup => ({
    general: bot.pick(ALL.generals), at: spot(), mana: 4 + bot.int(6), hand: cards(1, 5), deck: cards(0, 5),
    health: bot.pick([3, 8, 20]), maxHealth: 25, ...(bot.next() < 0.5 ? { artifacts: worn() } : {}),
  });
  const units = (owner: 1 | 2): PlacedCard[] => Array.from({ length: 1 + bot.int(4) }, () => (
    { id: pick(UNITS, 'unit'), player: owner, at: spot(), ...(bot.next() < 0.1 ? { exhausted: true } : {}) }));
  return { players: [player(), player()], board: [...units(1), ...units(2)] };
}

/** The same with what a game does to minions before then: wounds, buffs, keywords and wishes they were given. Also tiles, and progress towards MECHAZ0R. */
export function markedPosition(bot: InstanceType<typeof SeededRng>, only: number[]): PositionSetup {
  const { players, board = [] } = randomPosition(bot, only);
  const often = (part: number) => bot.next() < part;
  const mark = (unit: PlacedCard): PlacedCard => ({
    ...unit,
    ...(often(0.3) ? { health: 1 + bot.int(Math.max(1, health.get(unit.id)!)) } : {}),
    ...(often(0.3) ? { buffs: { atk: bot.int(4), health: 1 + bot.int(3) } } : {}),
    ...(often(0.12) ? { provoke: true } : {}),
    ...(often(0.08) ? { rooted: true } : {}),
    ...(often(0.12) ? { frenzy: true } : {}),
    ...(often(0.12) ? { dyingWish: bot.pick(UNITS) } : {}),
  });
  const left = Math.min(...players.map(({ at }) => at.x), ...board.map(({ at }) => at.x));
  const spots: Position[] = Array.from({ length: Math.min(WIDTH, 9 - left) * HEIGHT }, (_, i) => ({ x: left + Math.floor(i / HEIGHT), y: i % HEIGHT }));
  const tiles = Array.from({ length: bot.int(5) }, (): PlacedCard => {
    const at = spots.splice(bot.int(spots.length), 1)[0]!;
    const isUnder = [...players, ...board].some((unit) => unit.at.x === at.x && unit.at.y === at.y); // who stands there has taken the mana
    if (often(0.3)) return { id: MANA_TILE, at, ...(isUnder || often(0.3) ? { spent: true } : {}) };
    return { id: bot.pick(TILES), player: often(0.5) ? 1 : 2, at };
  });
  const further = (player: PlayerSetup): PlayerSetup => ({
    ...player, ...(often(0.15) ? { mechaz0rParts: 1 + bot.int(4) } : {}), ...(often(0.1) ? { spellCost: 1 + bot.int(2) } : {}),
  });
  return { players: [further(players[0]), further(players[1])], board: [...tiles, ...board.map(mark)] };
}
