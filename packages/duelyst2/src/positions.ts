// Small, crowded positions of any cards that a deck can have. Rare pairs of cards meet in these far more often than in whole games.

import type { PlacedCard, PlayerSetup, Position, PositionSetup } from '../../kernel/src/index.ts';
import type { SeededRng } from '../../parity/src/oracle.ts';
import { CARDS } from './cards.ts';
import { ALL } from './decks.ts';

const kinds = new Map(CARDS.map((card) => [card.id, 'kind' in card ? card.kind : 'unit']));
const ofKind = (kind: string) => ALL.ours.filter((id) => kinds.get(id) === kind);
const UNITS = [...ofKind('unit'), ...CARDS.filter((card) => 'token' in card && kinds.get(card.id) === 'unit').map((card) => card.id)];
const ARTIFACTS = ofKind('artifact');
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
