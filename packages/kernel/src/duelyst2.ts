// Abilities that only Duelyst II has. As in watchers.ts.

import type { Card, ModifierType } from './types.ts';
import { damageOf, isDamage, sourceOf, targetOf, type ModifierBehaviour } from './behaviour.ts';
import { boardCards, statsOf } from './queries.ts';
import { anyUnitStillAt, cloneUnit, createTile, isBlocked, unitStillAt } from './board.ts';
import type { Resolver } from './resolver.ts';
import { MANA_TILE_ID } from './rules.ts';
import { pickFromDeck, planBeside } from './spawning.ts';
import { availableMana } from './queries.ts';
import { applyModifier } from './lifecycle.ts';
import { buffSelf, damageEnemyGeneral, enemyGeneral, healMyGeneral } from './what.ts';
import { damaged, dying, dyingWish, openingGambit, startOfTurn } from './when.ts';

/** The unit a Shield Oracle takes damage for: a friend on the tile it faces. */
const inFrontOf = (r: Resolver, card: Card): Card | undefined => {
  const unit = unitStillAt(r, { x: card.x + (card.owner === 0 ? 1 : -1), y: card.y });
  return unit?.owner === card.owner ? unit : undefined;
};

export const DUELYST2 = {
  ModifierTakeDamageWatchDrawSpell: damaged((r, card) => {
    for (const target of pickFromDeck(r, card.owner!, 'spell', 1)) r.submit({ type: 'DrawCardAction', player: card.owner!, target, immediate: true });
  }),
  ModifierDyingWishHealOrDealDamage: dyingWish((r, card, m) => (r.state.current === card.owner ? healMyGeneral : damageEnemyGeneral)(r, card, m)),
  ModifierDyingWishTeleportGeneral: dyingWish((r, card) => (
    r.submit({ type: 'TeleportAction', player: card.owner!, source: enemyGeneral(r, card), to: { x: card.x, y: card.y } }))),
  ModifierD2Rebirth: dying((r, card, m) => {
    if (isBlocked(r, card)) return;
    r.submit({
      type: 'PlayCardSilentlyAction', player: card.owner!, to: { x: card.x, y: card.y }, summon: m.summon!, summonWith: [{ type: 'ModifierD2Egg', summon: card.id }],
    });
  }),
  ModifierImmuneToAttackIfNotDamaged: { limit: 1 }, // enforced by legality.ts
  ModifierImmuneToSpells: { limit: 1 }, // likewise
  ModifierPreventAllHealing: {}, // enforced by the resolver
  // Shield Oracle: the damage is worked out before anything can react to it, and dealt to the Oracle instead.
  modifierRedirectDamageInfront: {
    modify(r, card, _m, a) {
      if (!isDamage(a) || a.type === 'HurtingDamageAction' || a.target === null || inFrontOf(r, card)?.index !== a.target) return;
      const amount = damageOf(r, a);
      if (amount === 0) return;
      a.redirected = amount;
      a.multiplier = 0;
    },
    before(r, card, _m, a) {
      if (!a.redirected || inFrontOf(r, card) !== targetOf(r, a)) return;
      r.submit({ type: 'DamageAction', player: a.player, source: sourceOf(r, a), target: card, amount: a.redirected });
    },
  },
  ModifierOpeningGambitBuffBySpendingMana: openingGambit((r, card, m) => {
    const mana = availableMana(r.state, card.owner!);
    for (let i = 0; i < mana; i += 1) buffSelf(r, card, m);
    r.submit({ type: 'Action', cost: mana });
  }),
  ModifierOpeningGambitReplenishManaTiles: openingGambit((r, card) => {
    for (const { x, y } of boardCards(r.state).filter((c) => c.id === MANA_TILE_ID)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x, y }, target: createTile(r, MANA_TILE_ID, { type: 'ModifierCollectableBonusMana' }) });
    }
  }),
  // Worldcore Golem: dearer for each of your minions, and cheaper for each of theirs.
  ModifierAdjustManaCostByMinionsOnBoard: {
    activeIn: ['hand', 'board'],
    limit: 1,
    counting(r, card, m) {
      const minions = boardCards(r.state).filter((c) => c.kind === 'unit' && !c.general);
      const mine = minions.filter((c) => c.owner === card.owner).length;
      m.buffs = { manaCost: mine - (minions.length - mine) };
    },
  },
  ModifierTakeDamageWatchCloneSelf: damaged((r, card, m) => {
    if (statsOf(r.ctx, card).hp <= 0) return;
    for (const to of planBeside(r, card, m)) {
      if (anyUnitStillAt(r, to)) continue;
      r.submit({ type: 'CloneEntityAction', player: card.owner!, source: card, to, target: cloneUnit(r, card, card.owner!) });
    }
  }),
  PlayerModifierStartTurnGainBonusMana: {
    activeIn: 'everywhere',
    removable: false,
    ...startOfTurn((r, card, m) => { applyModifier(r, card, { type: 'PlayerModifierManaModifier', bonusMana: m.amount!, durationEndTurn: 1 }); }),
  },
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
