// What each modifier does. Data lives in GameState; behaviour lives here.
//
// Which phase an ability uses is part of the rules, not a detail. A Dying Wish fires on
// the death itself, a dispel-on-attack before the attack, and a hidden card before the
// enemy minion has even arrived.

import type { Action, Card, Modifier, ModifierSpec, ModifierType } from './types.ts';
import type { Resolver } from './resolver.ts';
import {
  dealtBy, isAttack, isChosenAttack, isDamage, isForcedAttack, isPlay, sourceOf, targetOf, type ModifierBehaviour,
} from './behaviour.ts';
import { summonBeside } from './spawning.ts';
import { WATCHERS } from './watchers.ts';
import { BUILDING } from './building.ts';
import { INTENSIFY } from './intensify.ts';
import { CORESHATTER } from './coreshatter.ts';
import { TRIALS } from './trials.ts';
import { POOLS } from './pools.ts';
import { DUELYST2 } from './duelyst2.ts';
import { counter } from './counter.ts';
import {
  allTiles, boardCards, cardAt, creepDamage, generalOf, has, isActive, isAdjacent, isHidden, isBehind, mechaz0rProgress, samePlace, spellOf, statsOf,
  unitDefinition, opponentOf,
} from './queries.ts';
import { copyData } from './copy.ts';
import { applyModifier, cloneOf, copiesOf, identityOf, isIdentity, createFromList, removeModifier } from './lifecycle.ts';
import { PLAYS } from './plays.ts';
import { arrivedThisTurn, createCard, isBlocked, isDoomed, unitStillAt, unitsOnBoard } from './board.ts';

/** Whether a player has just played a card that this made cheaper or dearer. */
const changedCostOf = ({ state }: Resolver, { index }: Modifier, { type, target, playedAs }: Action): boolean => {
  const counts = type === 'PlayCardFromHandAction' || type === 'PlaySignatureCardAction';
  if (!counts || target === null) return false;
  return cardAt(state, playedAs ?? target).modifiers.some((m) => m.type === 'ModifierManaCostChange' && m.parent === index);
};

function stopStructure(resolver: Resolver, card: Card, portal: Modifier): void {
  for (const stat of ['speed', 'atk'] as const) {
    applyModifier(resolver, card, { type: 'Modifier', buffs: { [stat]: 0 }, absolute: [stat], fixed: [stat], worksIn: ['board'], cloneable: false }, portal);
  }
}

/** Stuns last until the end of the owner's next turn. */
const STUN: ModifierBehaviour = {
  limit: 1,
  attaching(resolver, card, modifier) {
    modifier.durationEndTurn = resolver.state.current === card.owner ? 3 : 2;
  },
};

/** Blast: a chosen attack along a row or column hits every enemy in that direction. */
const BLAST: ModifierBehaviour = {
  limit: 1,
  before(resolver, card, _modifier, action) {
    const target = targetOf(resolver, action);
    if (!target || !isChosenAttack(action, card)) return;
    const dx = Math.sign(target.x - card.x);
    const dy = Math.sign(target.y - card.y);
    if (dx !== 0 && dy !== 0) return;
    for (const unit of unitsOnBoard(resolver)) {
      const inLine = Math.sign(unit.x - card.x) === dx && Math.sign(unit.y - card.y) === dy;
      if (!inLine || unit === target || unit.owner === card.owner) continue;
      resolver.submit({ type: 'AttackAction', source: card, target: unit });
    }
  },
};

const setHatching: NonNullable<ModifierBehaviour['ownerChanged']> = (resolver, card, modifier) => {
  modifier.durationEndTurn = modifier.endTurnsElapsed + (resolver.state.current === card.owner ? 2 : 1);
};

const setHatchingLater: NonNullable<ModifierBehaviour['ownerChanged']> = (resolver, card, modifier) => {
  modifier.durationEndTurn = modifier.endTurnsElapsed + (resolver.state.current === card.owner ? 3 : 2);
};

/** Replaces an egg with what is in it. */
export function hatch(resolver: Resolver, card: Card, modifier: Modifier): void {
  const player = card.owner!;
  resolver.submit({ type: 'RemoveAction', player, target: card });
  // Copies of one egg share a list of labels for what hatches, and each adds one to it. Only
  // the first label on a unit works, so the rest just show that the list was shared.
  const hatchling = createFromList(resolver, modifier, { type: 'ModifierSpawnedFromEgg' }, (labels) => (
    createCard(resolver, modifier.summon!, player, [...modifier.summonWith ?? [], ...labels])));
  resolver.submit({ type: 'PlayCardAsTransformAction', player, to: { x: card.x, y: card.y }, target: hatchling });
}

/**
 * The player's Bloodbound Spell is made again, as it is now. The original asks whoever is the
 * player's general at the time, so while a new general takes over it asks the new one.
 */
function newSpell(r: Resolver, card: Card): void {
  const spell = spellOf(r.ctx, generalOf(r.state, card.owner!));
  if (spell !== undefined && r.running) r.submit({ type: 'GenerateSignatureCardAction', player: card.owner!, spell }); // else see createPosition()
}

export const BEHAVIOURS: Record<ModifierType, ModifierBehaviour> = {
  ...WATCHERS,
  ...BUILDING,
  ...INTENSIFY,
  ...CORESHATTER,
  ...TRIALS,
  ...POOLS,
  ...DUELYST2,

  Modifier: { activeIn: 'everywhere' }, // plain buffs and auras
  PlayerModifierBattlePetManager: { activeIn: 'everywhere', removable: false }, // see pets.ts
  PlayerModifierManaModifier: { activeIn: 'everywhere', removable: false }, // extra mana, or an aura on cards' costs
  // A new Bloodbound Spell, read by spellOf(). Starting or stopping makes a fresh one.
  PlayerModifierChangeSignatureCard: { removable: false, cloneable: false, activated: newSpell, deactivated: newSpell },

  // Counterattacks look simultaneous because they are queued just before the attack runs,
  // so they come ahead of the defender's death. Their damage is read when they execute.
  ModifierStrikeback: {
    removable: false,
    cloneable: false,
    before(resolver, card, _modifier, action) {
      if (!isAttack(action) || action.target !== card.index || action.noStrikeback) return;
      if (action.parent && action.type !== 'ForcedAttackAction'
        && action.trigger !== 'ModifierBlastAttack' && action.trigger !== 'ModifierBlastAttackStrong') return;
      const attacker = sourceOf(resolver, action);
      if (!attacker || attacker === card || !isActive(attacker)) return;
      const { atk, reach } = statsOf(resolver.ctx, card);
      const near = isAdjacent(card, attacker) && unitStillAt(resolver, attacker) === attacker;
      if (atk > 0 && (reach > 1 || (reach === 1 && near))) {
        resolver.submit({ type: 'AttackAction', source: card, target: attacker });
      }
    },
  },

  ModifierCollectableBonusMana: {
    refreshed(resolver, card, modifier) {
      if (!modifier.active || modifier.depleted) return;
      const unit = unitStillAt(resolver, card);
      if (!unit) return;
      modifier.depleted = true;
      resolver.submit({ type: 'BonusManaAction', source: card, target: unit });
      removeModifier(resolver, card, modifier); // the spent tile itself stays on the board
    },
  },

  ModifierTakeDamageWatchRandomTeleport: {
    action(resolver, card, _modifier, action) {
      if (action.target !== card.index || !action.damage) return;
      resolver.submit({ type: 'RandomTeleportAction', player: card.owner!, source: card });
    },
  },

  ModifierDoubleDamageToMinions: {
    modify(resolver, card, _modifier, action) {
      if (!isAttack(action) || action.source !== card.index) return;
      if (targetOf(resolver, action)?.general) return;
      action.multiplier = (action.multiplier ?? 1) * 2;
    },
  },

  ModifierDispelOnAttack: {
    limit: 1,
    before(resolver, card, _modifier, action) {
      if (!isAttack(action) || action.source !== card.index || action.target === null) return;
      applyModifier(resolver, cardAt(resolver.state, action.target), { type: 'ModifierSilence' });
    },
  },

  ModifierSilence: {
    activeIn: 'everywhere',
    attaching(resolver, card, silence) {
      if (isHidden(card)) return removeModifier(resolver, card, silence); // it shrugs it off
      if (card.kind === 'tile') { // dispelling a tile destroys it
        resolver.submit({ type: 'DieAction', target: card });
        return;
      }
      for (const modifier of [...card.modifiers].reverse()) {
        const removable = modifier.removable ?? BEHAVIOURS[modifier.type].removable ?? true;
        // The silence itself is already on the card. What an aura grants goes with the aura.
        if (removable && modifier.parent === null && modifier.index !== card.modifiers.at(-1)!.index) {
          removeModifier(resolver, card, modifier);
        }
      }
    },
  },

  // ---- Keywords ----

  ModifierProvoke: { limit: 1 }, // an aura; legality.ts enforces what it grants
  ModifierProvoked: {},
  ModifierFlying: { activeIn: 'everywhere', limit: 1 },
  ModifierRanged: { activeIn: 'everywhere', limit: 1 },
  ModifierBandedRanged: { activeIn: 'everywhere', limit: 1 }, // built on Ranged in the original
  ModifierAirdrop: { activeIn: 'everywhere', limit: 1 },
  ModifierTranscendance: { limit: 1 },

  // Rush: ready on the turn it arrives. Losing Rush that turn takes it back.
  ModifierFirstBlood: {
    limit: 1,
    activated(resolver, card) {
      if (!arrivedThisTurn(resolver, card) || card.movesMade > 0 || card.attacksMade > 0) return;
      resolver.submit({ type: 'RefreshExhaustionAction', source: card, target: card });
    },
    deactivated(resolver, card) {
      if (arrivedThisTurn(resolver, card)) resolver.submit({ type: 'ApplyExhaustionAction', source: card, target: card });
    },
  },

  // The shield is a separate modifier, replaced at the start of every turn if it is gone.
  ModifierForcefield: {
    limit: 1,
    activated(resolver, card, modifier) {
      applyModifier(resolver, card, { type: 'ModifierForcefieldAbsorb' }, modifier);
    },
    startTurn(resolver, card, modifier) {
      if (card.modifiers.some((m) => m.parent === modifier.index)) return;
      applyModifier(resolver, card, { type: 'ModifierForcefieldAbsorb' }, modifier);
    },
  },
  ModifierForcefieldAbsorb: {
    cloneable: false,
    limit: 1,
    modify(_resolver, card, modifier, action) {
      if (!isDamage(action) || action.target !== card.index || modifier.absorbed !== undefined) return;
      action.multiplier = 0;
      modifier.absorbed = action.index;
    },
    afterCleanup(resolver, card, modifier, action) {
      if (modifier.absorbed === action.index) removeModifier(resolver, card, modifier);
    },
  },

  // Frenzy: a chosen attack on a neighbour also hits every other neighbouring enemy.
  ModifierFrenzy: {
    limit: 1,
    before(resolver, card, _modifier, action) {
      const target = targetOf(resolver, action);
      if (!target || !(isChosenAttack(action, card) || isForcedAttack(action, card))) return;
      if (!isAdjacent(card, target) && !samePlace(card, target)) return; // a unit forced to attack itself strikes around it
      for (const at of allTiles(resolver.ctx).filter((tile) => isAdjacent(card, tile))) {
        const unit = unitStillAt(resolver, at);
        if (!unit || unit === target || unit.owner === card.owner) continue;
        resolver.submit({ type: 'AttackAction', source: card, target: unit });
      }
    },
  },

  ModifierBlastAttack: BLAST,
  ModifierBlastAttackStrong: BLAST, // the same, but a unit can have one of each

  // Backstab: bonus damage, and no counterattack, when attacking from directly behind.
  ModifierBackstab: {
    modify(resolver, card, modifier, action) {
      const target = targetOf(resolver, action);
      if (!isAttack(action) || action.source !== card.index || !target) return;
      if (!isBehind(card, target) && !has(target, 'ModifierAlwaysBackstabbed')) return;
      action.bonus = (action.bonus ?? 0) + (modifier.backstabBonus ?? 0);
      action.noStrikeback = true;
    },
  },

  // ---- Spells and what they summon ----

  ModifierStunned: STUN,
  ModifierStunnedVanar: STUN,
  ModifierCantMove: {}, // its card data fixes speed at 0
  ModifierWraithlingFury: { activeIn: 'everywhere' },
  ModifierCannotBeReplaced: { activeIn: ['hand', 'board'] },
  PlayerModifierCardDrawModifier: { activeIn: 'everywhere', removable: false },

  ModifierImmuneToDamage: {
    limit: 1,
    modify(_resolver, card, _modifier, action) {
      if (isDamage(action) && action.target === card.index) action.multiplier = 0;
    },
  },

  PlayerModifierSummonWatchApplyModifiers: {
    activeIn: 'everywhere',
    removable: false,
    action(resolver, card, modifier, action) {
      const unit = targetOf(resolver, action);
      if (!isPlay(action) || action.player !== card.owner || unit?.kind !== 'unit' || unit === card || unit.index === modifier.sourceCard) return;
      for (const spec of modifier.gives ?? []) applyModifier(resolver, unit, spec);
    },
  },

  // Eggs hatch at the end of the opponent's next turn.
  ModifierEgg: {
    limit: 1,
    identity: true,
    sharesList: true,
    attaching: setHatching,
    activated: setHatching,
    ownerChanged: setHatching,
    expired: hatch,
  },
  ModifierD2Egg: { // Duelyst II's take a turn longer
    limit: 1,
    identity: true,
    sharesList: true,
    attaching: setHatchingLater,
    activated: setHatchingLater,
    ownerChanged: setHatchingLater,
    expired: hatch,
  },
  // For units that turn into something else for a while.
  ModifierRemoveAndReplaceEntity: {
    removable: false,
    // A temporary transform's is part of the card. Thumping Wave's is applied like a buff.
    identity: (modifier) => modifier.originalCard !== undefined,
    limit: 1,
    expired(resolver, card, modifier) {
      const player = card.owner!;
      resolver.submit({ type: 'RemoveAction', player, target: card });
      resolver.submit({
        type: 'PlayCardAsTransformAction', player, to: { x: card.x, y: card.y }, summon: modifier.summon!, summonWith: modifier.summonWith ?? [],
      });
    },
  },
  ModifierTransformed: {
    removable: false,
    cloneable: false,
    limit: 1,
    activated(resolver, card, modifier) {
      resolver.submit({ type: 'SetExhaustionAction', source: card, target: card, exhaustion: modifier.exhaustion! });
    },
  },
  ModifierSpawnedFromEgg: { // hatched units can act at once
    removable: false,
    cloneable: false,
    limit: 1,
    activated(resolver, card) { resolver.submit({ type: 'SetExhaustionAction', source: card, target: card }); },
  },
  ModifierRebirth: {
    action(resolver, card, modifier, action) {
      if (action.type !== 'DieAction' || action.target !== card.index || !card.removed || isBlocked(resolver, card)) return;
      resolver.submit({
        type: 'PlayCardSilentlyAction', player: card.owner!, to: { x: card.x, y: card.y },
        summon: modifier.summon!, summonWith: [{ type: 'ModifierEgg', summon: card.id }],
      });
    },
  },

  // Zeal: Provoke. The Provoke is always attached, but works only next to your general.
  ModifierBandingProvoke: {
    attaching(resolver, card, modifier) {
      applyModifier(resolver, card, {
        type: 'ModifierBandedProvoke',
        aura: { to: 'enemies', radius: 1, generals: true, grants: [{ type: 'ModifierProvoked' }] },
      }, modifier);
    },
    met(resolver, card) {
      const general = generalOf(resolver.state, card.owner!);
      return isAdjacent(card, general) || samePlace(card, general);
    },
  },
  ModifierBandedProvoke: { limit: 1 },

  // Abyssal Scar: leaves the caster's shadow creep behind if it dies in time.
  ModifierShadowScar: {
    action(resolver, card, modifier, action) {
      if (action.type !== 'DieAction' || action.target !== card.index || !card.removed) return;
      resolver.submit({
        type: 'PlayCardSilentlyAction', player: modifier.summonFor!, source: card,
        to: { x: card.x, y: card.y }, summon: modifier.summon!,
      });
    },
  },

  // Shadow creep: hurts an enemy standing on it at the end of its owner's turn.
  ModifierStackingShadows: {
    attaching(resolver, card) {
      const general = generalOf(resolver.state, card.owner!);
      if (general.modifiers.some((m) => m.active && m.type === 'ModifierCounterShadowCreep')) return;
      applyModifier(resolver, general, { type: 'ModifierCounterShadowCreep' });
    },
    endTurn(resolver, card) {
      const unit = unitStillAt(resolver, card);
      if (resolver.state.current !== card.owner || !unit || unit.owner === card.owner) return;
      resolver.submit({ type: 'DamageAction', source: card, target: unit, amount: creepDamage(resolver.state, card) });
    },
  },
  ModifierStackingShadowsDebuff: {}, // marks units standing on it

  // Only for display, but they are part of the state.
  ModifierCounterShadowCreep: counter('ModifierCounterShadowCreepDescriptionProgressDescription', (resolver, card) => (
    boardCards(resolver.state).filter((c) => c.owner === card.owner)
      .reduce((sum, c) => sum + c.modifiers.filter((m) => m.type === 'ModifierStackingShadows').length, 0))),
  ModifierCounterShadowCreepDescriptionProgressDescription: { activeIn: 'everywhere', limit: 1 },

  // ---- Artifacts ----

  // Absorbs some of the first damage each turn. Used up even if there was none to absorb.
  ModifierAbsorbDamage: {
    modify(_resolver, card, modifier, action) {
      if (modifier.used || !isDamage(action) || action.target !== card.index) return;
      action.absorbed = (action.absorbed ?? 0) + (modifier.amount ?? 0);
      modifier.used = true;
    },
    startTurn(_resolver, _card, modifier) { modifier.used = false; },
  },

  ModifierDealDamageWatchModifyTarget: {
    action(resolver, card, modifier, action) {
      const unit = targetOf(resolver, action);
      if (!dealtBy(action, card) || !unit || unit.owner === card.owner || unit.general) return;
      for (const spec of modifier.gives ?? []) applyModifier(resolver, unit, spec);
    },
  },

  ModifierDealDamageWatchSpawnEntity: {
    action(resolver, card, modifier, action) {
      if (!dealtBy(action, card)) return;
      summonBeside(resolver, card, modifier);
    },
  },

  ModifierDeathWatchBuffSelf: {
    afterCleanup(resolver, card, modifier, action) {
      const dead = targetOf(resolver, action);
      if (action.type !== 'DieAction' || dead?.kind !== 'unit' || dead === card) return;
      for (const spec of modifier.gives ?? []) applyModifier(resolver, card, spec, modifier);
    },
  },

  ModifierMyMinionOrGeneralDamagedWatchBuffSelf: {
    afterCleanup(resolver, card, modifier, action) {
      if (!isDamage(action) || !action.damage || targetOf(resolver, action)?.owner !== card.owner) return;
      for (const spec of modifier.gives ?? []) applyModifier(resolver, card, spec, modifier);
    },
  },

  ModifierSpellWatchDamageGeneral: {
    before(resolver, card, modifier, action) {
      const fromPlayer = action.type === 'PlayCardFromHandAction' || action.type === 'PlaySignatureCardAction';
      if (!fromPlayer || action.player !== card.owner || targetOf(resolver, action)?.kind !== 'spell') return;
      resolver.submit({
        type: 'DamageAction', player: card.owner, source: card,
        target: generalOf(resolver.state, opponentOf(card.owner)), amount: modifier.amount!,
      });
    },
  },

  ModifierKillWatchHealSelf: {
    action(resolver, card, modifier, action) {
      const dead = targetOf(resolver, action);
      if (action.type !== 'DieAction' || action.source !== card.index || dead?.kind !== 'unit' || dead.owner === card.owner) return;
      resolver.submit({ type: 'HealAction', target: card, amount: modifier.amount! });
    },
  },

  // ---- MECHAZ0R ----

  // Each part played leaves one of these on your general. Building one uses up five.
  PlayerModifierMechazorBuildProgress: {
    activeIn: 'everywhere',
    removable: false,
    attaching(resolver, card) {
      if (card.modifiers.some((m) => m.active && m.type === 'ModifierCounterMechazorBuildProgress')) return;
      applyModifier(resolver, card, { type: 'ModifierCounterMechazorBuildProgress' });
    },
  },
  PlayerModifierMechazorSummoned: { activeIn: 'everywhere', removable: false },
  ModifierCounterMechazorBuildProgress: counter('ModifierCounterMechazorBuildProgressDescription', (_r, card) => (
    mechaz0rProgress(card, (m) => m.active))),
  ModifierCounterMechazorBuildProgressDescription: { activeIn: 'everywhere', limit: 1 },

  // ---- Obelysks and Dervishes ----

  // Structures can't move or attack, whatever else happens to them.
  ModifierPortal: {
    activeIn: 'everywhere',
    removable: false,
    limit: 1,
    activated: stopStructure,
  },
  // Lets a structure move and attack while it lasts, by taking away what its ModifierPortal gave it.
  ModifierToggleStructure: {
    activated(resolver, card) {
      const portal = card.modifiers.find((m) => m.type === 'ModifierPortal');
      const parts = portal ? card.modifiers.filter((m) => m.parent === portal.index) : [];
      for (const stat of ['speed', 'atk'] as const) {
        for (const part of parts.filter((m) => m.buffs?.[stat] !== undefined)) removeModifier(resolver, card, part);
      }
    },
    deactivated(resolver, card) {
      const portal = card.modifiers.find((m) => m.type === 'ModifierPortal');
      if (portal) stopStructure(resolver, card, portal);
    },
  },
  // Spirit of Valknu: the health its general has left replaces its own, and it gets copies of the
  // general's abilities and artifacts. Copied artifacts can't break, and can be dispelled.
  ModifierOnSpawnCopyMyGeneral: {
    attaching(resolver, card) {
      const general = generalOf(resolver.state, card.owner!);
      card.baseHp = (general.baseHp ?? unitDefinition(resolver.ctx, general.id).hp) - general.damage;
      for (const spec of copiesOf(resolver, general)) {
        if (isIdentity(spec) || spec.type === 'ModifierSilence') continue;
        const { durability, ...rest } = spec;
        applyModifier(resolver, card, durability === undefined ? rest : { ...rest, removable: true });
      }
    },
  },
  ModifierDoubleAttackStat: { // adds the attack the unit has when it arrives, as Life Coil does health
    attaching(resolver, card, modifier) { modifier.buffs = { atk: statsOf(resolver.ctx, card).atk }; },
  },
  ModifierDoubleHealthStat: { // adds the health the unit has when it arrives, worked out afresh on every copy
    attaching(resolver, card, modifier) { modifier.buffs = { maxHP: statsOf(resolver.ctx, card).hp }; },
  },
  ModifierEphemeral: { // gone when either player's turn ends
    removable: false,
    limit: 1,
    endTurn(resolver, card) { resolver.submit({ type: 'RemoveAction', source: card, target: card }); },
  },

  // ---- Walls ----

  // Can't move. Dispelling one removes it.
  ModifierWall: {
    activeIn: 'everywhere',
    limit: 1,
    activated(resolver, card, modifier) {
      applyModifier(resolver, card, {
        type: 'Modifier', buffs: { speed: 0 }, absolute: ['speed'], fixed: ['speed'], worksIn: ['board'], cloneable: false,
      }, modifier);
    },
    removing(resolver, card) {
      resolver.submit({ type: 'RemoveAction', player: card.owner!, source: card, target: card });
    },
  },
  ModifierStunWhenAttacked: {
    limit: 1,
    action(resolver, card, _modifier, action) {
      const attacker = sourceOf(resolver, action);
      if (action.type !== 'AttackAction' || action.parent || action.target !== card.index || !attacker || attacker.general) return;
      if (isAdjacent(card, attacker) && unitStillAt(resolver, attacker) === attacker) applyModifier(resolver, attacker, { type: 'ModifierStunnedVanar' });
    },
  },

  // ---- What cards cost ----

  // A card keeps this until it has been played.
  ModifierManaCostChange: {
    activeIn: 'everywhere',
    after(resolver, card, modifier, action) {
      if (card.played && (card.playedBy === undefined || action.index === card.playedBy)) removeModifier(resolver, card, modifier);
    },
  },

  // Once a turn. It stops as soon as it has made a card cheaper, until either turn ends.
  PlayerModifierManaModifierOncePerTurn: {
    activeIn: 'everywhere',
    removable: false,
    action(resolver, _card, modifier, action) {
      if (changedCostOf(resolver, modifier, action)) modifier.triggered = true;
    },
    turnEnded(_resolver, _card, modifier) { modifier.triggered = false; },
  },
  PlayerModifierManaModifierSingleUse: {
    activeIn: 'everywhere',
    removable: false,
    action(resolver, card, modifier, action) {
      if (changedCostOf(resolver, modifier, action)) removeModifier(resolver, card, modifier);
    },
  },

  // Flash Reincarnation ends with the next card from hand, minion or not. A minion is hurt, by the spell that was
  // cast or, if a new general inherited this outside of a card's play, by that general.
  PlayerModifierFlashReincarnation: {
    activeIn: 'everywhere',
    removable: false,
    attaching(resolver, card, modifier) { modifier.broughtBy = resolver.rootCard()?.index ?? card.index; },
    action(resolver, card, modifier, action) {
      if (action.type !== 'PlayCardFromHandAction' || action.player !== card.owner || action.index <= modifier.appliedBy) return;
      const unit = targetOf(resolver, action);
      if (unit?.kind === 'unit') {
        resolver.submit({
          type: 'DamageAction', player: card.owner, source: cardAt(resolver.state, modifier.broughtBy!), target: unit, amount: modifier.amount!,
        });
      }
      removeModifier(resolver, card, modifier);
    },
  },

  // Blood Taura. The cost is only looked up when abilities are refreshed, so it can lag behind.
  ModifierCostEqualGeneralHealth: {
    activeIn: ['hand', 'board'],
    limit: 1,
    recount(resolver, card, modifier) {
      modifier.cost = statsOf(resolver.ctx, generalOf(resolver.state, card.owner!)).hp;
    },
  },

  // ---- Hidden cards ----

  // A hidden card is swapped for an anonymous token as it leaves the hand. What it gained in hand,
  // other than changes to its cost, goes to what the token turns into.
  ModifierSentinelSetup: {
    activeIn: ['hand'],
    removable: false,
    modify(resolver, card, modifier, action) {
      if (action.type !== 'PlayCardFromHandAction' || action.target !== card.index) return;
      const { token, ability } = modifier.sentinel!;
      const gained = gainedInHand(resolver, card);
      const replacement = createCard(resolver, token, card.owner!);
      const revealed = copyData(ability);
      if (gained.length) revealed.reveal = { ...revealed.reveal!, with: [...revealed.reveal!.with ?? [], ...gained] };
      replacement.unattached.push(revealed);
      action.playedAs = card.index;
      action.target = replacement.index;
    },
  },

  ModifierSentinelOpponentSummonDamageIt: sentinel(opponentSummons, (resolver, card, modifier, action) => {
    const arriving = targetOf(resolver, action);
    if (arriving) resolver.submit({ type: 'DamageAction', player: card.owner!, source: card, target: arriving, amount: modifier.reveal!.damage! });
  }),
  // Bound Tormentor: a copy of the minion goes to your hand, costing 2 less.
  ModifierSentinelOpponentSummonCopyIt: sentinel(opponentSummons, (resolver, card, _m, action) => {
    const arriving = targetOf(resolver, action);
    if (!arriving) return;
    resolver.submit({
      type: 'PutCardInHandAction', player: card.owner!, summon: arriving.id,
      summonWith: [...identityOf(resolver, arriving), { type: 'ModifierManaCostChange', buffs: { manaCost: -2 } }],
    });
  }),
  // Freeblade swaps places with the minion, once that has arrived.
  ModifierSentinelOpponentSummonSwapPlaces: sentinel(opponentSummons, (resolver, card, _m, action, revealed) => {
    const arriving = targetOf(resolver, action);
    if (!arriving || !revealed || !isActive(revealed) || isDoomed(resolver, revealed)) return;
    resolver.submit({ type: 'SwapUnitsAction', player: card.owner!, source: revealed, target: arriving });
  }),
  // The attack goes on, against what the token became if it was the target.
  ModifierSentinelOpponentGeneralAttack: sentinel(opponentGeneralAttacks, (_r, card, _m, action, revealed) => {
    if (revealed && action.target === card.index) action.target = revealed.index;
  }),
  ModifierSentinelOpponentSpellCast: sentinel(opponentCastsSpell),
};

/** What a card has gained since it was made, other than changes to its cost, for what is played in its place. */
export const gainedInHand = (resolver: Resolver, card: Card): ModifierSpec[] => card.modifiers
  .filter((m) => !m.inherent && m.type !== 'ModifierManaCostChange').map((m) => cloneOf(resolver, m));

type Wakes = (resolver: Resolver, card: Card, action: Action) => boolean;
type Reveals = (resolver: Resolver, card: Card, modifier: Modifier, action: Action, revealed: Card | undefined) => void;

/** Any minion the opponent summons, unless the token is on its way out. Transforms don't count. */
function opponentSummons(resolver: Resolver, card: Card, action: Action): boolean {
  const arriving = action.target === null ? null : cardAt(resolver.state, action.target);
  return isPlay(action) && action.player !== card.owner && arriving?.kind === 'unit' && arriving !== card
    && isActive(card) && !isDoomed(resolver, card);
}
/** Any attack the opponent's general makes, a counterattack included. */
function opponentGeneralAttacks(resolver: Resolver, card: Card, action: Action): boolean {
  return isAttack(action) && action.source === generalOf(resolver.state, opponentOf(card.owner)).index;
}
/** A spell, its own second choice included, but not the second choice of a minion. */
function opponentCastsSpell(resolver: Resolver, card: Card, action: Action): boolean {
  if (!PLAYS.has(action.type) || action.player === card.owner || action.target === null) return false;
  let root = cardAt(resolver.state, action.target);
  while (root.followUpOf !== undefined) root = cardAt(resolver.state, root.followUpOf);
  return root.kind === 'spell';
}

/**
 * A hidden ability: on the opponent's turn, when it wakes, the token is revealed, turns into the
 * real card, and the ability does what it does and goes.
 */
function sentinel(wakes: Wakes, then?: Reveals): ModifierBehaviour {
  return {
    removable: false,
    hidden: true,
    overwatch(resolver, card, modifier, action) {
      const { state } = resolver;
      if (state.current === card.owner || !wakes(resolver, card, action)) return;
      const player = card.owner!;
      const here = { x: card.x, y: card.y };
      const { card: id, with: gained } = modifier.reveal!;

      const shown = cardAt(state, modifier.sourceCard ?? card.index);
      resolver.submit({ type: 'RevealHiddenCardAction', player, target: shown });
      resolver.submit({ type: 'RemoveAction', player, target: card, immediate: true });
      resolver.submit({ type: 'PlayCardAsTransformAction', player, to: here, summon: id, ...(gained ? { summonWith: gained } : {}), immediate: true });
      // The token is still on the board until the step is cleaned up.
      then?.(resolver, card, modifier, action, unitsOnBoard(resolver).find((unit) => unit !== card && samePlace(unit, here)));
      removeModifier(resolver, card, modifier);
      resolver.submit({ type: 'StopBufferingEventsAction' });
    },
  };
}

export const worksWhere = ({ type, aura, worksIn }: ModifierSpec, location: Card['location']): boolean => {
  const { activeIn } = BEHAVIOURS[type];
  if (worksIn) return worksIn.includes(location);
  if (aura) return location === 'board';
  if (activeIn === 'everywhere') return location !== 'void';
  return (activeIn ?? ['board']).includes(location);
};

