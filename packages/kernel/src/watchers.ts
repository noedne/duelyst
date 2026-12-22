// Abilities of the form "when this happens, do that". Each entry names when and what, so
// most are one line. Anything with rules of its own is in modifiers.ts.
// when.ts and what.ts have the parts they are made of.

import type { Card, Modifier, ModifierSpec, ModifierType } from './types.ts';
import type { Resolver } from './resolver.ts';
import { coveredBy, targetOf, type ModifierBehaviour } from './behaviour.ts';
import { boardCards, cardAt, has, belongsTo, samePlace, statsOf } from './queries.ts';
import { freeTilesAround, freeTilesAroundWithout, pickSome } from './spawning.ts';
import { applyModifier, removeModifier } from './lifecycle.ts';
import { isDoomed, unitsOnBoard } from './board.ts';
import { type Test, after, openingGambit, endOfTurn, myGeneralDamaged, summoning, fromHand, whileThere, besideMyGeneral, bond } from './when.ts';
import {
  myGeneral, enemyGeneral, damage, heal, give, putInHand, healSelf, friendsOf, buffSelf, healMyGeneral, drawForMe, affected, gainAbility, MECH,
} from './what.ts';
import { GAMBITS } from './gambits.ts';
import { WISHES } from './wishes.ts';
import { COMBAT } from './combat.ts';
import { TURNS } from './turns.ts';
import { REACTIONS } from './reactions.ts';

/** What a minion had from its general's emblem, and loses as it becomes the general. */
const FROM_EMBLEMS: ReadonlySet<ModifierType> = new Set(['ModifierQuestBuffAbyssian', 'ModifierQuestBuffNeutral', 'ModifierQuestBuffVanar']);
const healAndHurtGenerals = (r: Resolver, card: Card, amount: number) => {
  heal(r, card, myGeneral(r, card), amount);
  damage(r, card, enemyGeneral(r, card), amount);
};
const ARCANYST = 2;
const playedFromHandBeside: Test = (r, card, m, a) => fromHand(r, card, m, a) && !samePlace(card, targetOf(r, a)!);
const FREE: ModifierSpec = { type: 'ModifierManaCostChange', buffs: { manaCost: 0 }, absolute: ['manaCost'] };
/** Whether this has just come true. It stays true once it is. */
function wishesGranted(r: Resolver, card: Card, m: Modifier): boolean {
  if (m.used) return false;
  const cast = new Set(r.state.spellsCast.map((i) => cardAt(r.state, i)).filter((spell) => spell.owner === card.owner).map((spell) => spell.id));
  m.used = m.cards!.every((id) => cast.has(id));
  return m.used;
}

export const WATCHERS = {
  ...GAMBITS,
  ...WISHES,
  ...COMBAT,
  ...TURNS,
  ...REACTIONS,

  // ---- Acting on players: what cards cost, how many you draw or replace ----
  // Gives the generals something for as long as it is in play.
  ModifierCardControlledPlayerModifiers: {
    activated(r, card, m) {
      for (const general of affected(r, card, m)) for (const spec of m.gives ?? []) applyModifier(r, general, spec, m);
    },
    deactivated(r, card, m) {
      for (const general of affected(r, card, m)) {
        for (const given of general.modifiers.filter((g) => g.parent === m.index).reverse()) removeModifier(r, general, given);
      }
    },
  },
  PlayerModifierReplaceCardModifier: { activeIn: 'everywhere', removable: false }, // read by replacesAllowed()
  PlayerModifierCannotReplace: { activeIn: 'everywhere', removable: false }, // likewise
  ModifierReduceCostOfMinionsAndDamageThem: {
    activated(r, card, m) { for (const spec of m.gives ?? []) applyModifier(r, myGeneral(r, card), spec, m); },
    ...summoning(playedFromHandBeside)((r, card, m, action) => damage(r, card, targetOf(r, action)!, m.amount!)),
  },
  ModifierCostChangeIfMyGeneralDamagedLastTurn: {
    activeIn: ['hand', 'deck'],
    ...myGeneralDamaged((r, card, m) => {
      if (r.state.current !== card.owner && !card.modifiers.some((given) => given.parent === m.index)) buffSelf(r, card, m);
    }),
  },

  // ---- Taking damage ----
  // The Releaser's: however it comes off, picks a tile beside its unit first, then one of your dead minions.
  ModifierOnRemoveSpawnRandomDeadEntity: {
    removing(r, card) {
      const tiles = freeTilesAround(r, card);
      if (tiles.length === 0) return;
      const to = tiles[r.randomInt(tiles.length)]!;
      const dead = r.fallenMinions(card.owner!);
      if (dead.length === 0) return;
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: dead[r.randomInt(dead.length)]!.id });
    },
    // The original's cards remove their modifiers when it throws them away, and this one draws
    // as if it were breaking. Its summon is blocked.
    thrownAway(r, card, _m, gone) {
      const tiles = freeTilesAroundWithout(r, card, gone);
      if (tiles.length === 0) return;
      r.randomInt(tiles.length);
      const dead = r.fallenMinions(card.owner!);
      if (dead.length > 0) r.randomInt(dead.length);
    },
  },
  ModifierCannotCastSpellsByCost: {}, // likewise, for Magesworn

  // ---- Standing in the right place ----
  ModifierSituationalBuffSelfIfSpriggin: whileThere((r, _card, m) => unitsOnBoard(r).some((u) => u.id === m.card && !isDoomed(r, u))), // Moro
  ModifierBandingAttack: whileThere(besideMyGeneral),
  ModifierBandingApplyModifiers: whileThere(besideMyGeneral),
  ModifierBandingRanged: whileThere(besideMyGeneral),

  // ---- Tiles ----
  ModifierHallowedGroundBuff: {}, // an aura that marks the unit on it
  ModifierPrimalTile: {}, // Primal Flourish: an aura that gives Grow
  ModifierPrimalProtection: {}, // marks the minion on it

  // ---- Opening Gambits and a Dying Wish from Bloodborn and Ancient Bonds ----
  ModifierFeralu: {}, // an aura, for units of some tribe
  ModifierBanded: {},
  ModifierBandingHeal: { limit: 1, ...whileThere(besideMyGeneral) },
  ModifierBandedHeal: { // too late if it starts working once the turn has ended, unlike the next one
    endTurn(r, card) { if (r.state.current === card.owner && card.damage > 0) healSelf(r, card, card.damage); },
  },
  ModifierBandingHealSelfAndGeneral: whileThere(besideMyGeneral),
  ModifierEndTurnWatchHealSelfAndGeneral: endOfTurn((r, card, m) => {
    healSelf(r, card, m.amount!);
    healMyGeneral(r, card, m);
  }),
  // The opponent's half, without the middle column. Denadoro's ability does as well, even one that doesn't work.
  ModifierInfiltrate: whileThere((r, card) => {
    if (card.modifiers.some((m) => m.type === 'ModifierAlwaysInfiltrated')) return true;
    if (friendsOf(r, card).some((unit) => has(unit, 'ModifierProvidesAlwaysInfiltrated'))) return true;
    const { columns } = r.ctx.rules.board;
    return card.owner === 0 ? card.x >= Math.floor(columns / 2 + 1) : card.x >= 0 && card.x <= Math.floor(columns / 2 - 1);
  }),

  // ---- Taking over from your general ----
  ModifierBackupGeneral: {
    generalLost(r, card) {
      const general = myGeneral(r, card);
      if (!general.removed) return; // the other player's, or another one has taken over by now
      const heirs = unitsOnBoard(r).filter((unit) => unit.owner === card.owner && has(unit, 'ModifierBackupGeneral'));
      if (heirs.length === 0) return;
      const heir = heirs[r.randomInt(heirs.length)]!;
      const abilities = heir.modifiers.filter((m) => m.type === 'ModifierBackupGeneral');
      r.trigger(heir, abilities[0]!, () => {
        for (const ability of abilities) removeModifier(r, heir, ability);
        for (const gift of heir.modifiers.filter(({ type }) => FROM_EMBLEMS.has(type))) removeModifier(r, heir, gift);
        r.submit({ type: 'SwapGeneralAction', source: general, target: heir });
      });
    },
  },

  // ---- Given by spells ----
  PlayerModiferCanSummonAnywhere: { activeIn: 'everywhere', removable: false }, // an aura. (The original's spelling)
  ModifierBandingDealDamageWatchDrawCard: whileThere(besideMyGeneral),
  // The original makes what it gives afresh when the unit changes sides.
  ModifierBandingChangeCardDraw: {
    ...whileThere(besideMyGeneral),
    ownerChanged(r, card, m) {
      for (const given of card.modifiers.filter((g) => g.parent === m.index).reverse()) removeModifier(r, card, given);
      buffSelf(r, card, m);
    },
  },
  ModifierTamedBattlePet: {}, // read by isUncontrollable

  // ---- Damage ----
  ModifierStackingShadowsBonusDamage: {}, // read by creepDamage()
  ModifierStackingShadowsBonusDamageEqualNumberTiles: { limit: 1 }, // the same

  // ---- Changing what can be done ----
  ModifierBattlePet: { limit: 1, removable: false }, // see pets.ts
  ModifierImmuneToSpellsByEnemy: { limit: 1 }, // enforced by legality.ts
  ModifierInvalidateRush: {}, // see Resolver.isRushPrevented
  ModifierRangedProvoke: { limit: 1 }, // an aura; legality.ts enforces it
  ModifierRangedProvoked: {},

  // ---- Keeping count ----
  // Counts when active states are refreshed, then catches up as auras are.
  ModifierDynamicCountModifySelfByShadowTilesOnBoard: {
    counting(r, card, m) {
      m.countedBefore = m.counted ?? 0;
      m.counted = boardCards(r.state).filter((c) => c.id === m.card && c.owner === card.owner).length;
    },
    auraShrinks(r, card, m) {
      const extra = (m.countedBefore ?? 0) - (m.counted ?? 0);
      const given = card.modifiers.filter((g) => g.parent === m.index).reverse();
      for (const buff of given.slice(0, Math.max(0, extra))) removeModifier(r, card, buff);
    },
    auraGrows(r, card, m) {
      for (let i = m.countedBefore ?? 0; i < (m.counted ?? 0); i += 1) buffSelf(r, card, m);
    },
    deactivated(r, card, m) {
      m.countedBefore = 0;
      m.counted = 0;
      for (const buff of card.modifiers.filter((g) => g.parent === m.index).reverse()) removeModifier(r, card, buff);
    },
  },

  // ---- Random abilities, never the same one twice ----
  ModifierRook: { sharesList: true, ...endOfTurn(gainAbility) },
  ModifierSpiritScribe: { sharesList: true, ...summoning()(gainAbility) },
  ModifierElkowl: {
    sharesList: true,
    ...openingGambit((r, card, m) => {
      gainAbility(r, card, m);
      gainAbility(r, card, m);
    }),
  },

  // ---- The rest ----
  // Free once its owner has played all three Scion's Wishes, before it was made or since.
  ModifierPantheran: {
    activeIn: ['hand', 'deck', 'board'],
    activated(r, card, m) { if (wishesGranted(r, card, m)) applyModifier(r, card, FREE); },
    ...after('action', (r, card, m, a) => (
      (a.type === 'PlayCardFromHandAction' || a.type === 'PlaySignatureCardAction') && a.player === card.owner
      && targetOf(r, a)?.kind === 'spell' && wishesGranted(r, card, m)))((r, card) => applyModifier(r, card, FREE)),
  },

  // ---- Bond ----
  ModifierBelongsToAllRaces: { activeIn: 'everywhere' }, // read by belongsTo(), working or not
  ModifierBondApplyModifiers: bond((r, card, m) => {
    for (const i of coveredBy(r, card, m.reaching!)) give(r, cardAt(r.state, i), m.gives);
  }),
  ModifierBondDrawCards: bond(drawForMe),
  ModifierBondHealMyGeneral: bond(healMyGeneral),
  ModifierBondNightshroud: bond((r, card) => { // healing and damage happen even when there are none
    const arcanysts = boardCards(r.state).filter((c) => c !== card && c.owner === card.owner && belongsTo(r.ctx, c, ARCANYST));
    healAndHurtGenerals(r, card, arcanysts.length);
  }),
  // The original takes the cards out of the ability's own list, so it gives them only once. A copy
  // of the unit starts again with the full list, which the original kept aside.
  ModifierBondPutCardsInHand: bond((r, card, m) => {
    const left = m.cardsLeft ??= [...m.cards!];
    while (left.length > 0) putInHand(r, card, left.splice(r.randomInt(left.length), 1)[0]!);
  }),
  // Not planned with other summons.
  ModifierBondSpawnEntity: bond((r, card, m) => {
    for (const to of pickSome(r, freeTilesAround(r, card), m.count ?? 1)) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summon! });
  }),

  // ---- Wartech: Mechs ----
  ModifierSituationalBuffSelfIfHaveMech: whileThere((r, card) => friendsOf(r, card).some((unit) => belongsTo(r.ctx, unit, MECH))),

  // ---- Wartech: the rest ----
  ModifierSituationalBuffSelfIfFullHealth: whileThere((r, card) => {
    const { hp, maxHp } = statsOf(r.ctx, card);
    return hp === maxHp;
  }),

  // ---- Reliquarian's relics ----
  ModifierForgedArtifactDescription: { removable: false, limit: 1 }, // only says what the relic does
  // Denadoro, read by ModifierInfiltrate.
  ModifierProvidesAlwaysInfiltrated: {},
  ModifierAlwaysInfiltrated: {},
  ModifierAuraAboveAndBelow: {}, // Sunbond Pavise: an aura
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
