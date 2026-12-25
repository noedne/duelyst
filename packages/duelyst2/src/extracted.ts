// What scripts/extract.cjs read out of the game.

import type { ModifierSpec } from '../../kernel/src/index.ts';
import cards from './extracted.json' with { type: 'json' };

export interface Extracted {
  id: number;
  name: string;
  kind: 'unit' | 'spell' | 'artifact' | 'tile';
  cost?: number; atk?: number; hp?: number; speed?: number; reach?: number;
  general?: boolean; race?: number; token?: boolean; hidden?: boolean; direct?: boolean;
  /** For spells: the class that says what it does. */
  does?: string;
  /** How many second choices it has, written by hand. */
  followUps?: number;
  /** A class of its own, for what isn't a spell. */
  class?: string;
  abilities?: ModifierSpec[];
  /** For artifacts. */
  gives?: ModifierSpec[];
  /** For spells: what it gives to units. */
  applies?: ModifierSpec[];
  /** For spells: what the units it summons get. */
  summonsWith?: ModifierSpec[];
  /** Abilities that the kernel doesn't have. */
  lacks?: string[];
}

export const EXTRACTED = cards as Extracted[];
const BY_ID = new Map(EXTRACTED.map((card) => [card.id, card]));
export function extracted(id: number): Extracted {
  const card = BY_ID.get(id);
  if (!card) throw new Error(`No card ${id} in extracted.json`);
  return card;
}
