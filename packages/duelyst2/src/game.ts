// Duelyst II, as far as it has been written.

import { DUELYST, type Game } from '../../cards/src/game.ts';
import { TRIAL_CARDS } from './cards.ts';

/** With the rules of its Standard games. */
export const DUELYST2: Game = {
  ...DUELYST, // its generals, minions with no abilities, and dispels: those the trial uses are the same in both
  cards: [...DUELYST.cards, ...TRIAL_CARDS],
  rules: {
    ...DUELYST.rules, openingHand: 3, mulligans: 3, drawPerTurn: 2,
    mulliganCopies: false, overdrawBurns: false, trueFatigue: false, latestDeathFirst: true,
  },
};
