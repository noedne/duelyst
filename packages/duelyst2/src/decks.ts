// The decks and moves of random games of these cards.

import { PLAIN_UNITS } from '../../cards/src/index.ts';
import type { Script } from '../../parity/src/compare.ts';
import type { SeededRng } from '../../parity/src/oracle.ts';
import { MINIONS, SPELLS } from './cards.ts';

type Rng = InstanceType<typeof SeededRng>;
const generals = PLAIN_UNITS.filter((u) => u.general).map((u) => u.id);
const plain = PLAIN_UNITS.filter((u) => !u.general && ![100029, 100030].includes(u.id)).map((u) => u.id); // those two have other stats
const ours = [...MINIONS, ...SPELLS].map((c) => c.id);
/** Dispel, and taking control. */
const disruptive = [20064, 20028];

/** Mostly of the cards in `only`, or of five random ones. */
export function randomDecks(seed: number, bot: Rng, only: number[]): Omit<Script, 'commands'> {
  const focus = only.length ? only : Array.from({ length: 5 }, () => bot.pick(ours));
  const deck = () => [bot.pick(generals), ...Array.from({ length: bot.next() < 0.3 ? 14 : 39 }, () => {
    const roll = bot.next();
    return bot.pick(roll < 0.65 ? focus : roll < 0.8 ? ours : roll < 0.9 ? disruptive : plain);
  })];
  return { seed, decks: [deck(), deck()], ...(seed % 3 ? { startingMana: 9 } : {}) };
}
