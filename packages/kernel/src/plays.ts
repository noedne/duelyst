// On its own so that any file can use it as it loads: this one imports only a type.

import type { ActionType } from './types.ts';

/** These put a card on the board. */
export const PLAYS: ReadonlySet<ActionType> = new Set([
  'PlayCardFromHandAction', 'PlaySignatureCardAction', 'PlayCardAction', 'PlayCardSilentlyAction', 'CloneEntityAction',
  'CloneEntityAsTransformAction', 'PlayCardAsTransformAction',
]);
