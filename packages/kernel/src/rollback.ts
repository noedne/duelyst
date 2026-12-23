// Cancelling a choice: the game goes back to how it was before the card was played. The original
// does this by rebuilding itself from JSON, so lists that were shared stop being shared and some
// counts start over. This copies that. Part of the resolver.

import type { GameState, ModifierSpec } from './types.ts';
import type { Resolver } from './resolver.ts';
import { cardAt, opponentOf } from './queries.ts';
import { coveredBy } from './behaviour.ts';
import { BEHAVIOURS } from './modifiers.ts';
import { copyData } from './copy.ts';
import { receiverList } from './board.ts';
import { checkCondition, savedListOf, shouldBeActive, usesLists, withNewLists } from './lifecycle.ts';

/** Restores the game from before the card was played. Randomness is not rewound. */
export function restoreSnapshot(r: Resolver): void {
  if (!r.state.followUp) return;
  throwAway(r); // before taking the random stream along
  const { followUp, rng } = r.state;
  const state = Object.assign(r.state, followUp.snapshot, {
    rng, followUp: null, buffering: false, buffer: [], unresolved: [],
    // The original forgets the amounts healed when it rebuilds itself, so no heal so far counts,
    // for this turn or for Excelsious.
    healedThisTurn: false, heals: [0, 0],
  });

  // It also forgets what damage came to, though not that it was dealt.
  for (const record of state.damageThisTurn) record.total = null;

  state.forgotten = [...state.handedTo];

  // The original rebuilds its lists from the board, so event order can change here.
  state.neutralReceivers = [];
  for (const player of state.players) {
    player.receivers = [];
    delete player.deckBefore;
  }
  for (const index of state.board) receiverList(r, cardAt(state, index)).push(index);
  const cards = Object.values(state.cards);
  const lists: GameState['lists'] = {};
  for (const card of cards) {
    card.modifiers = card.modifiers.filter((m) => !m.fleeting);
    delete card.dropped;
    for (const modifier of card.modifiers) {
      modifier.active = false;
      delete modifier.counted;
      delete modifier.cost;
      delete modifier.pets;
      delete modifier.fulfilled;
      delete modifier.tally;
      delete modifier.savedFrom;
      if (modifier.listFrom !== undefined) modifier.list = copyData(state.lists[modifier.listFrom]!); // no longer shared
      delete modifier.listFrom;
      for (const key of ['summonWith', 'savedWith'] as const) {
        if (usesLists(modifier[key])) modifier[key] = withNewLists(r, modifier[key], lists);
      }
      if (modifier.index in state.lists) {
        modifier.list ??= savedListOf(modifier); // its own was never touched by its copies
        modifier.savedList = state.lists[modifier.index]!;
      }
      // A list can hold abilities with lists of their own.
      for (const key of ['list', 'savedList'] as const) {
        const list = modifier[key] as ModifierSpec[] | undefined;
        if (usesLists(list)) modifier[key] = withNewLists(r, list, lists);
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

/**
 * Before rebuilding, and when the game is over, the original throws away the cards on the board: the
 * current player's, then the other's, then those of nobody. Each takes its modifiers off, last first.
 */
export function throwAway(r: Resolver): void {
  const { players, current, neutralReceivers } = r.state;
  const gone: number[] = [];
  for (const index of [...players[current].receivers, ...players[opponentOf(current)].receivers, ...neutralReceivers]) {
    const card = cardAt(r.state, index);
    gone.push(index);
    for (const modifier of [...card.modifiers].reverse()) BEHAVIOURS[modifier.type].thrownAway?.(r, card, modifier, gone);
  }
}
