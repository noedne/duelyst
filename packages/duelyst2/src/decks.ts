// The decks and moves of random games of these cards.

import { PLAIN_UNITS } from '../../cards/src/index.ts';
import type { Script } from '../../parity/src/compare.ts';
import type { SeededRng } from '../../parity/src/oracle.ts';
import { CARDS } from './cards.ts';
import { EXTRACTED } from './extracted.ts';
import { MINIONS, SPELLS } from './trial.ts';

type Rng = InstanceType<typeof SeededRng>;

interface Choice { generals: number[]; ours: number[]; plain: number[]; /** Dispel, and taking control. */ disruptive: number[] }

const TRIAL: Choice = {
  generals: PLAIN_UNITS.filter((u) => u.general).map((u) => u.id),
  plain: PLAIN_UNITS.filter((u) => !u.general && ![100029, 100030].includes(u.id)).map((u) => u.id), // those two have other stats
  ours: [...MINIONS, ...SPELLS].map((c) => c.id),
  disruptive: [20064, 20028],
};

const hidden = new Set(EXTRACTED.filter((card) => card.hidden || card.token || card.kind === 'tile').map((card) => card.id));
const collectible = CARDS.filter(({ id }) => !hidden.has(id));
const isGeneral = (card: (typeof CARDS)[number]) => 'general' in card && card.general === true;
export const ALL: Choice = {
  generals: collectible.filter(isGeneral).map((c) => c.id),
  ours: collectible.filter((c) => !isGeneral(c)).map((c) => c.id),
  plain: collectible.filter((c) => !isGeneral(c) && !('abilities' in c) && 'atk' in c && c.atk > 0).map((c) => c.id),
  disruptive: [20411, 20439, 11169],
};

/** Mostly of the cards in `only`, or of five random ones. */
function decksOf({ generals, ours, plain, disruptive }: Choice, seed: number, bot: Rng, only: number[]): Omit<Script, 'commands'> {
  const focus = only.length ? only : Array.from({ length: 5 }, () => bot.pick(ours));
  const deck = () => [bot.pick(generals), ...Array.from({ length: bot.next() < 0.3 ? 14 : 39 }, () => {
    const roll = bot.next();
    return bot.pick(roll < 0.65 ? focus : roll < 0.8 ? ours : roll < 0.9 ? disruptive : plain);
  })];
  return { seed, decks: [deck(), deck()], ...(seed % 3 ? { startingMana: 9 } : {}) };
}

export const randomDecks = (seed: number, bot: Rng, only: number[]) => decksOf(ALL, seed, bot, only);
/** Of the trial's cards and the original's. */
export const trialDecks = (seed: number, bot: Rng, only: number[]) => decksOf(TRIAL, seed, bot, only);
