// Duelyst II, as far as it has been written.

import type { CardDefinition, PoolEntry } from '../../kernel/src/index.ts';
import { DUELYST, type Game } from '../../cards/src/game.ts';
import { HIDDEN } from '../../cards/src/printed.ts';
import { CARDS } from './cards.ts';
import pool from './pool.json' with { type: 'json' };
import { TRIAL_CARDS } from './trial.ts';

/** Those of its Standard games. */
const rules = {
  ...DUELYST.rules, openingHand: 3, mulligans: 3, drawPerTurn: 2,
  mulliganCopies: false, overdrawBurns: false, trueFatigue: false, latestDeathFirst: true, brokenArtifactsCount: false,
};
/** The spells that second choices play. They have the same IDs in both games. */
const SHARED = new Set<number>([...Object.values(HIDDEN)]);

/** One of its puzzles still has the original's Alcuin Loremaster. */
const IN_PUZZLES = [10304];

/** Rust only: its kernel has abilities that the one in TypeScript doesn't. */
export const DUELYST2: Game = { cards: [...CARDS, ...DUELYST.cards.filter(({ id }) => SHARED.has(id) || IN_PUZZLES.includes(id))], pool: pool as PoolEntry[], rules, deckSize: 40 };

/** The trial's cards, with what the original has in common with Duelyst II. Both kernels can play it. */
export const TRIAL: Game = { ...DUELYST, cards: [...DUELYST.cards, ...TRIAL_CARDS] as CardDefinition[], rules };
