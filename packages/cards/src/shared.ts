// What several files of cards are written with.

import type { FollowUp, ModifierSpec, UnitDefinition } from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';

/** A minion with these abilities. */
export const minion = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities });
/** One with a second choice to make after it arrives. */
export const targeted = (id: number, followUp: FollowUp, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities, followUp });

export const buff = (atk: number, maxHP = 0, rest: Partial<ModifierSpec> = {}): ModifierSpec => ({
  type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) }, ...rest,
});
export const THIS_TURN = { durationEndTurn: 1 };
/** A radius that covers the board. */
export const EVERYWHERE = 9;

/** Gives generals something for as long as this is in play. */
export const whileInPlay = (affects: ('me' | 'opponent')[], ...gives: ModifierSpec[]): ModifierSpec => ({
  type: 'ModifierCardControlledPlayerModifiers', affects, gives,
});

/** Acts by itself at the start of its owner's turn: see pets.ts. */
export const PET: ModifierSpec = { type: 'ModifierBattlePet' };
