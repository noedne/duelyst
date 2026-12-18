// Cancelling a choice: the game goes back to how it was before the card was played. The original
// does this by rebuilding itself from JSON, so lists that were shared stop being shared and some
// counts start over. This copies that. Part of the resolver.

import type { GameState } from './types.ts';
import type { Resolver } from './resolver.ts';
import { cardAt } from './queries.ts';
import { coveredBy } from './behaviour.ts';
import { BEHAVIOURS } from './modifiers.ts';
import { receiverList } from './board.ts';
import { checkCondition, savedListOf, shouldBeActive, usesLists, withNewLists } from './lifecycle.ts';

/** Restores the game from before the card was played. Randomness is not rewound. */
export function restoreSnapshot(r: Resolver): void {
  const { followUp, rng } = r.state;
  if (!followUp) return;
  const state = Object.assign(r.state, followUp.snapshot, {
    rng, followUp: null, buffering: false, buffer: [], unresolved: [],
    healedThisTurn: false, // the original forgets the amounts healed when it rebuilds itself
  });

  // The original rebuilds its lists from the board, so event order can change here.
  state.neutralReceivers = [];
  for (const player of state.players) player.receivers = [];
  for (const index of state.board) receiverList(r, cardAt(state, index)).push(index);
  const cards = Object.values(state.cards);
  const lists: GameState['lists'] = {};
  for (const card of cards) {
    for (const modifier of card.modifiers) {
      modifier.active = false;
      delete modifier.counted;
      delete modifier.cost;
      delete modifier.pets;
      if (modifier.listFrom !== undefined) modifier.list = structuredClone(state.lists[modifier.listFrom]!); // no longer shared
      delete modifier.listFrom;
      for (const key of ['summonWith', 'savedWith'] as const) {
        if (usesLists(modifier[key])) modifier[key] = withNewLists(r, modifier[key], lists);
      }
      if (modifier.index in state.lists) {
        modifier.list ??= savedListOf(modifier); // its own was never touched by its copies
        modifier.savedList = state.lists[modifier.index]!;
      }
    }
  }
  state.lists = lists;
  for (const card of cards) {
    for (const modifier of [...card.modifiers]) {
      modifier.active = shouldBeActive(r, card, modifier);
      modifier.wasActive = modifier.active;
      checkCondition(r, card, modifier);
      BEHAVIOURS[modifier.type].recount?.(r, card, modifier);
      if (modifier.active) BEHAVIOURS[modifier.type].counting?.(r, card, modifier);
      if (modifier.aura) {
        modifier.coverage = { cards: modifier.active ? coveredBy(r, card, modifier.aura) : [], leaving: [], stale: true };
      }
    }
  }
}
