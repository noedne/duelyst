// Everything that makes a game: what createEngine() takes, and the size of a deck. Tools and tests take one of these
// rather than its parts, so that another version of the game needs only another of them.

import type { CardDefinition, PoolEntry, Ruleset } from '../../kernel/src/index.ts';
import { FINAL_RULES } from '../../kernel/src/index.ts';
import { ALL_CARDS, POOL } from './index.ts';

export interface Game {
  cards: CardDefinition[];
  /** What a random card is picked from. */
  pool: PoolEntry[];
  rules: Ruleset;
  /** Cards in a deck, with the general. */
  deckSize: number;
}

/** Duelyst as it was at the end. */
export const DUELYST: Game = { cards: ALL_CARDS, pool: POOL, rules: FINAL_RULES, deckSize: 40 };
