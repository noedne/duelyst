// Intensify: cards that do more each time their owner has put one of them on the board.

import type { ActionType, Card, Modifier, ModifierSpec, ModifierType } from './types.ts';
import type { Resolver } from './resolver.ts';
import type { ModifierBehaviour } from './behaviour.ts';
import { cardAt, generalOf, opponentOf } from './queries.ts';
import { PLAYS } from './plays.ts';
import { applyModifier, removeModifier } from './lifecycle.ts';
import { createCard } from './board.ts';
import { freeTilesAround, pickSome } from './spawning.ts';
import { friendsAround, unitsAround } from './what.ts';

/** A spell counts only when it is cast. A minion counts however it arrives, even as something else's new shape. */
const CAST: ReadonlySet<ActionType> = new Set(['PlayCardFromHandAction', 'PlaySignatureCardAction', 'PlayCardAction']);

/** How often this card's owner has put one like it on the board, the one arriving now included. */
export const timesPlayed = (r: Resolver, { id, owner }: Card, ways: ReadonlySet<ActionType> = PLAYS): number => (
  r.state.putOnBoard.filter((put) => put.player === owner && ways.has(put.type) && cardAt(r.state, put.card).id === id).length);
export const timesCast = (r: Resolver, spell: Card): number => timesPlayed(r, spell, CAST);

/** Acts every time it starts working, not only when its card is played from a hand. */
const intensify = (run: (r: Resolver, card: Card, m: Modifier, times: number) => void): ModifierBehaviour => ({
  activated(r, card, m) { run(r, card, m, timesPlayed(r, card)); },
});
/** A buff this many times over. The original leaves out a stat that is 0. */
const timesOver = (spec: ModifierSpec, times: number): ModifierSpec => ({
  ...spec, buffs: Object.fromEntries(Object.entries(spec.buffs ?? {}).map(([stat, by]) => [stat, by * times])),
});

function showLevel(r: Resolver, card: Card, m: Modifier): void {
  for (const shown of card.modifiers.filter((label) => label.parent === m.index).reverse()) removeModifier(r, card, shown);
  applyModifier(r, card, { type: 'ModifierCounterIntensifyDescription', amount: m.counted! }, m);
}

export const INTENSIFY = {
  // Shows what the card would do if played now. It looks up the past once, then adds to it. A cancelled choice
  // rebuilds the game, and it goes on from 0.
  ModifierCounterIntensify: {
    activeIn: ['hand', 'spell'],
    removable: false,
    limit: 1,
    activated(r, card, m) {
      m.counted = 1 + timesPlayed(r, card);
      showLevel(r, card, m);
    },
    deactivated(r, card, m) {
      m.counted = 0;
      for (const shown of card.modifiers.filter((label) => label.parent === m.index).reverse()) removeModifier(r, card, shown);
    },
    after(r, card, m, a) {
      if (!m.active || !PLAYS.has(a.type) || a.player !== card.owner || cardAt(r.state, a.target!).id !== card.id) return;
      m.counted = (m.counted ?? 0) + 1;
      r.trigger(card, m, () => showLevel(r, card, m));
    },
  },
  ModifierCounterIntensifyDescription: { activeIn: 'everywhere', limit: 1 },

  ModifierIntensifyBuffSelf: intensify((r, card, m, times) => {
    for (const spec of m.gives ?? []) applyModifier(r, card, timesOver(spec, times));
  }),
  ModifierIntensifyDamageEnemyGeneral: intensify((r, card, m, times) => {
    const target = generalOf(r.state, opponentOf(card.owner));
    r.submit({ type: 'DamageAction', player: card.owner!, source: card, target, amount: m.amount! * times });
  }),
  ModifierIntensifyDamageNearby: intensify((r, card, m, times) => { // friends and generals too
    for (const target of unitsAround(r, card)) r.submit({ type: 'DamageAction', player: card.owner!, source: card, target, amount: m.amount! * times });
  }),
  ModifierIntensifyTempBuffNearbyMinion: intensify((r, card, m, times) => {
    for (const unit of pickSome(r, friendsAround(r, card).filter((u) => !u.general), 1)) {
      for (const spec of m.gives ?? []) applyModifier(r, unit, timesOver(spec, times));
    }
  }),
  ModifierIntensifySpawnEntitiesNearby: intensify((r, card, m, times) => {
    for (const to of pickSome(r, freeTilesAround(r, card), times)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summon! });
    }
  }),
  // Legion: this many Crestfallen for your hand, and another Legion for your deck.
  ModifierIntensifyOneManArmy: intensify((r, card, m, times) => {
    for (let i = 0; i < times; i += 1) r.submit({ type: 'PutCardInHandAction', player: card.owner!, summon: m.summon! });
    r.submit({ type: 'PutCardInDeckAction', target: createCard(r, card.id, card.owner!) }); // done by whoever's turn it is
  }),
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
