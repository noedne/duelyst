// Counts the original shows on a card, such as how much shadow creep a player has. States are compared, so ours has them too.

import type { Card, ModifierType } from './types.ts';
import type { Resolver } from './resolver.ts';
import type { ModifierBehaviour } from './behaviour.ts';
import { applyModifier, removeModifier } from './lifecycle.ts';

/** Shows a number on a card, as a label that is replaced whenever it changes. */
export const counter = (label: ModifierType, count: (resolver: Resolver, card: Card) => number): ModifierBehaviour => ({
  activeIn: 'everywhere',
  removable: false,
  limit: 1,
  recount(resolver, card, modifier) {
    if (!modifier.active) return;
    const now = count(resolver, card);
    const changed = now !== (modifier.counted ?? 0);
    modifier.counted = now;
    if (!changed) return;
    for (const shown of card.modifiers.filter((m) => m.parent === modifier.index).reverse()) removeModifier(resolver, card, shown);
    applyModifier(resolver, card, { type: label }, modifier);
  },
});
