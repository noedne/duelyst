// Abilities about attacking, moving, damage and kills. As in watchers.ts.

import type { Action, Card, ModifierSpec, ModifierType, PlayerIndex, Position } from './types.ts';
import type { Resolver } from './resolver.ts';
import { damageOf, dealtBy, isAttack, isChosenAttack, isDamage, isSpellDamage, sourceOf, targetOf, type ModifierBehaviour } from './behaviour.ts';
import { allTiles, cardAt, EGG, definitionOf, factionOf, isActive, belongsTo, raceOf, samePlace, statsOf, hasKind } from './queries.ts';
import { freeTilesAround, isOurTile, pickFromPool, pickSome } from './spawning.ts';
import { hatch } from './modifiers.ts';
import { applyModifier, createFromList, identityOf, listed } from './lifecycle.ts';
import { allUnits, createCard, isBlocked, otherHalf, unitStillAt, unitsOnBoard } from './board.ts';
import {
  after, dealingDamage, killing, damaged, enemyDamaged, survivingDamage, myGeneralDamaged, attacking, attackingOrStrikingBack, myMinionAttacking,
  myGeneralAttacking, enemyAttacking, attackingOrAttacked, moving, myMinionsMoved, backstabbing,
} from './when.ts';
import {
  type Run, myGeneral, enemyGeneral, damage, heal, draw, give, damageRandomEnemy, putInHand, returnToHand, healSelf, unitsAround, enemiesAround,
  enemyUnits, SHADOW_CREEP, eggFrom, asTiredAs, friendsOf, buffSelf, buffMyMinionsNear, damageEnemyGeneral, healMyGeneral, drawForMe, summonNext,
  playNext, MECH,
} from './what.ts';

/** Silently summons on the tile where the dead unit stood, if it is free. A tile goes there unless one of ours is there. */
const summonWhereItDied = (owner: (r: Resolver, card: Card, dead: Card) => PlayerIndex): Run => (r, card, m, a) => {
  const dead = targetOf(r, a)!;
  const free = definitionOf(r.ctx, m.summon!).kind === 'tile' ? (at: Position) => !isOurTile(r, at, card) : (at: Position) => !isBlocked(r, at);
  for (const to of pickSome(r, [{ x: dead.x, y: dead.y }].filter(free), 1)) {
    r.submit({ type: 'PlayCardSilentlyAction', player: owner(r, card, dead), source: card, to, summon: m.summon! });
  }
};
/** Stunned in any way, whether or not the stun is working. */
const shatters = (r: Resolver, card: Card, a: Action) => {
  const target = targetOf(r, a);
  return isAttack(a) && a.source === card.index && !!target && !target.general
    && target.modifiers.some((m) => m.type === 'ModifierStunned' || m.type === 'ModifierStunnedVanar');
};
const NEUTRAL = 100;

/** The unit responsible for something: itself, or the one whose Opening Gambit a spell carries out. */
function unitBehind(r: Resolver, source: Card | null): Card | null {
  if (source?.kind === 'unit') return source;
  return source?.followUpOf === undefined ? null : unitBehind(r, cardAt(r.state, source.followUpOf));
}

export const COMBAT = {
  // ---- Attacking ----
  ModifierMyAttackWatchBuffSelf: attacking(buffSelf),
  ModifierWildTahr: enemyAttacking((r, card, m) => give(r, card, m.gives)),
  // Scroll Bandit: any attack from behind, whether or not its Backstab is working. The spell changes hands: it isn't a copy.
  ModifierBackstabWatchStealSpellFromDeck: backstabbing((r, card) => {
    const theirs = r.state.players[card.owner === 0 ? 1 : 0].deck.map((i) => cardAt(r.state, i)).filter((c) => c.kind === 'spell');
    for (const spell of pickSome(r, theirs, 1)) {
      r.submit({ type: 'RemoveCardFromDeckAction', target: spell, option: 'changingHands' });
      r.submit({ type: 'PutCardInHandAction', player: card.owner!, target: spell });
    }
  }),
  ModifierMyMinionAttackWatchHealGeneral: myMinionAttacking(healMyGeneral),
  ModifierMyAttackOrAttackedWatchDrawCard: attackingOrAttacked(drawForMe),
  ModifierMyAttackOrAttackedWatchSpawnMinionNearby: attackingOrAttacked(summonNext),
  ModifierMyAttackWatchSpawnMinionNearby: attacking(summonNext),
  ModifierMyAttackWatchBonusManaCrystal: attacking((r, card) => r.submit({ type: 'BonusManaCoreAction', player: card.owner!, source: card })), // Shivers
  // Letigress: unlike most, it doesn't plan together with others of its kind.
  ModifierMyGeneralAttackWatchSpawnEntity: myGeneralAttacking((r, card, m) => {
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summon! });
    }
  }),
  // Iceshatter Gauntlet's: attacking a stunned minion kills it, and it can't strike back.
  ModifierShatteringHeart: {
    limit: 1,
    modify(r, card, _m, a) { if (shatters(r, card, a)) a.noStrikeback = true; },
    action(r, card, _m, a) { if (shatters(r, card, a)) r.submit({ type: 'KillAction', player: card.owner!, source: card, target: targetOf(r, a)! }); },
  },
  ModifierImmuneToAttacks: { limit: 1 }, // enforced by legality.ts
  ModifierImmuneToAttacksByMinions: { limit: 1 }, // likewise
  // Superior Mirage: gone before the blow lands. Other attacks, such as a Blast's, only go unanswered.
  ModifierMirage: {
    removable: false,
    before(r, card, _m, a) {
      if (!isAttack(a) || a.target !== card.index) return;
      a.noStrikeback = true;
      if (!a.parent && isActive(card)) r.submit({ type: 'RemoveAction', player: card.owner!, target: card, immediate: true });
    },
  },
  ModifierCannotStrikeback: {
    modify(_r, card, _m, action) { if (isAttack(action) && action.target === card.index) action.noStrikeback = true; },
  },
  ModifierCannotAttackGeneral: {}, // enforced by legality.ts
  ModifierBackstabWatchAddCardToHand: backstabbing((r, card, m) => putInHand(r, card, m.summon!)),
  // Penumbraxx: back to being built, this time for a turn.
  ModifierBackstabWatchTransformToBuilding: { sharesList: true, ...backstabbing((r, card, m) => {
    const player = card.owner!;
    const to = { x: card.x, y: card.y };
    const target = createFromList(r, m, listed(r, m, m.build!.ability), (abilities) => createCard(r, m.build!.token, player, abilities));
    const standing = unitStillAt(r, to);
    if (standing) r.submit({ type: 'RemoveAction', player, target: standing });
    r.submit({ type: 'PlayCardAsTransformAction', player, to, target });
  }) },
  ModifierMyAttackOrCounterattackWatchTransformIntoEgg: attackingOrStrikingBack((r, card) => { // Erratic Raptyr
    const player = card.owner!;
    const summonWith: ModifierSpec[] = [{ type: 'ModifierEgg', summon: card.id, summonWith: identityOf(r, card) }, asTiredAs(card)];
    const target = createCard(r, EGG, player, summonWith);
    r.submit({ type: 'RemoveAction', player, target: card });
    r.submit({ type: 'PlayCardAsTransformAction', player, to: { x: card.x, y: card.y }, target });
  }),
  // Animus Plate: every minion of the tribe, however far. The wearer's own general isn't one.
  ModifierMyAttackOrCounterattackWatchApplyModifiersToFriendlyMinions: attackingOrStrikingBack((r, card, m) => {
    const general = myGeneral(r, card);
    for (const unit of allUnits(r)) {
      if (unit !== general && unit.owner === card.owner && belongsTo(r.ctx, unit, m.race!)) give(r, unit, m.gives);
    }
  }),
  ModifierMyAttackOrCounterattackWatchDamageRandomEnemy: attackingOrStrikingBack((r, card, m) => damageRandomEnemy(r, card, m.amount!, 'generals')),
  // Each is picked before its tile, and used up even if there is no tile left for it.
  ModifierMyAttackWatchSummonDeadMinions: attacking((r, card, m) => {
    const dead = r.fallenMinions(card.owner!);
    for (let left = Math.min(m.count!, dead.length); left > 0; left -= 1) {
      const minion = dead.splice(r.randomInt(dead.length), 1)[0]!;
      const free = allTiles(r.ctx).filter((at) => !isBlocked(r, at));
      if (free.length === 0) continue;
      const to = free[r.randomInt(free.length)]!;
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: minion.id, summonWith: identityOf(r, minion) });
    }
  }),
  ModifierMyAttackMinionWatchStealGeneralHealth: after('action', (r, card, _m, a) => isChosenAttack(a, card) && !targetOf(r, a)?.general)((r, card, m) => {
    heal(r, card, myGeneral(r, card), m.amount!);
    r.submit({ type: 'DamageAction', player: card.owner!, target: enemyGeneral(r, card), amount: m.amount! });
  }),
  ModifierMyAttackWatchApplyModifiersToAllies: attacking((r, card, m) => { // Gigaloth
    for (const unit of friendsOf(r, card)) if (!unit.general) give(r, unit, m.gives);
  }),
  ModifierEnemyAttackWatchGainAttack: enemyAttacking((r, card, m, a) => { if (a.target === card.index) give(r, card, m.gives); }), // Impervious Giago
  ModifierWhenAttackedDestroyThis: { // Deathmark
    after(r, card, _m, a) {
      if (a.type === 'AttackAction' && !a.parent && a.target === card.index && isActive(card)) {
        r.submit({ type: 'KillAction', player: card.owner!, source: card, target: card });
      }
    },
  },

  // ---- Moving ----
  ModifierMyMoveWatchApplyModifiers: moving(buffMyMinionsNear),
  ModifierMyMoveWatchDrawCard: moving(drawForMe),
  ModifierMyMoveWatchSpawnEntity: moving(playNext),
  // Flamewreath: enemy units next to it, the general too despite the name, column by column.
  ModifierMyMoveWatchAnyReasonDamageNearbyEnemyMinions: {
    action(r, card, m, a) {
      if (!myMinionsMoved(r, card, a).includes(card)) return;
      const near = allTiles(r.ctx).filter((at) => Math.abs(at.x - card.x) <= 1 && Math.abs(at.y - card.y) <= 1)
        .map((at) => unitStillAt(r, at)).filter((unit) => unit !== undefined && unit.owner !== card.owner);
      for (const unit of near) damage(r, card, unit!, m.amount!);
    },
  },
  ModifierMyTeamMoveWatchAnyReasonBuffTarget: {
    action(r, card, m, a) { for (const unit of myMinionsMoved(r, card, a)) give(r, unit, m.gives); },
  },

  // ---- Dealing damage ----
  ModifierDamageGeneralOnAttack: dealingDamage((r, card, m, action) => {
    const target = targetOf(r, action)!;
    if (target.owner === card.owner || target.general) return;
    r.submit({ type: 'DamageAction', source: card, target: enemyGeneral(r, card), amount: m.amount! });
  }),
  ModifierDealDamageWatchDrawCard: dealingDamage(drawForMe),
  ModifierDealDamageWatchIfMinionHealMyGeneral: dealingDamage((r, card, m, a) => { // Binky
    if (!targetOf(r, a)!.general) healMyGeneral(r, card, m);
  }),
  // Thunderhorn: as much to every enemy joined to the one it hit by others standing next to each other.
  ModifierDealDamageWatchDamageJoinedEnemies: dealingDamage((r, card, _m, a) => {
    const target = targetOf(r, a)!;
    if (target.owner === card.owner) return;
    const struck: Position[] = [{ x: target.x, y: target.y }];
    const spread = (from: Card) => {
      for (const unit of unitsAround(r, from).filter((u) => u.owner === from.owner)) {
        if (struck.some((at) => samePlace(at, unit))) continue;
        damage(r, card, unit, a.damage!);
        struck.push({ x: unit.x, y: unit.y });
        spread(unit);
      }
    };
    spread(target);
  }),
  ModifierDealDamageWatchHealMyGeneral: dealingDamage(healMyGeneral),
  ModifierDealDamageWatchHealorDamageGeneral: dealingDamage((r, card, m) => {
    (r.randomInt(2) === 0 ? healMyGeneral : damageEnemyGeneral)(r, card, m);
  }),
  ModifierDealDamageWatchKillTarget: {
    limit: 1,
    ...dealingDamage((r, card, _m, action) => {
      const target = targetOf(r, action);
      if (!target?.general) r.submit({ type: 'KillAction', player: card.owner!, source: card, target });
    }),
  },
  ModifierDealDamageWatchKillNeutralTarget: {
    limit: 1,
    ...dealingDamage((r, card, _m, action) => {
      const target = targetOf(r, action);
      if (target && !target.general && factionOf(r.ctx, target) === NEUTRAL) r.submit({ type: 'KillAction', player: card.owner!, source: card, target });
    }),
  },
  ModifierSnowRippler: dealingDamage((r, card, m, action) => {
    if (targetOf(r, action)?.general) putInHand(r, card, pickFromPool(r, m.summonFrom!));
  }),
  ModifierDealDamageWatchTeleportToMe: {
    limit: 1,
    ...dealingDamage((r, card, _m, action) => {
      const target = targetOf(r, action)!;
      if (!target.general) r.submit({ type: 'TeleportInFrontOfUnitAction', source: target, inFrontOf: card });
    }),
  },
  ModifierEnvyBaer: {
    limit: 1,
    ...dealingDamage((r, card, _m, action) => {
      const target = targetOf(r, action)!;
      if (target.owner !== card.owner) r.submit({ type: 'RandomTeleportAction', player: card.owner!, source: target, option: 'corners' });
    }),
  },
  ModifierDoubleDamageToGenerals: {
    modify(r, card, _m, action) {
      if (isDamage(action) && action.source === card.index && targetOf(r, action)?.general) action.multiplier = (action.multiplier ?? 1) * 2;
    },
  },
  // Decided before the blow: no more than it is hurt already. A counterattack can land first,
  // depending on which of the two units came into play first.
  ModifierHealSelfWhenDealingDamage: {
    before(r, card, _m, action) {
      if (!isDamage(action) || action.source !== card.index || card.damage === 0) return;
      healSelf(r, card, Math.min(card.damage, damageOf(r, action)));
    },
  },
  ModifierDealDamageWatchHatchEggs: dealingDamage((r, card) => {
    for (const unit of unitsOnBoard(r).filter((u) => u.owner === card.owner)) {
      const egg = unit.modifiers.find((m) => m.type === 'ModifierEgg' && !m.removed);
      if (egg) r.trigger(unit, egg, () => hatch(r, unit, egg));
    }
  }),
  // Mindlathe: any minion, even one of yours, which then goes to the opponent until the turn ends.
  ModifierDealDamageWatchControlEnemyMinionUntilEOT: dealingDamage((r, card, _m, a) => {
    const target = targetOf(r, a);
    if (!target || target.general) return;
    r.submit({ type: 'SwapUnitAllegianceAction', target });
    r.submit({ type: 'RefreshExhaustionAction', target });
    const durationEndTurn = r.state.current === card.owner ? 1 : 2;
    applyModifier(r, target, { type: 'ModifierEndTurnWatchSwapAllegiance', durationEndTurn, removable: false });
  }),
  ModifierDealDamageWatchTeleportEnemyToYourSide: dealingDamage((r, card, _m, a) => {
    const target = targetOf(r, a);
    if (target && target.owner !== card.owner) r.submit({ type: 'RandomTeleportAction', player: card.owner!, source: target, option: otherHalf(target) });
  }),
  PlayerModifierSpellDamageModifier: {
    activeIn: 'everywhere',
    removable: false,
    modify(r, card, m, action) {
      if (isSpellDamage(r, action) && action.player === card.owner) action.bonus = (action.bonus ?? 0) + m.amount!;
    },
  },
  ModifierDealDamageWatchApplyModifiersToAllies: after('afterCleanup', (_r, card, _m, a) => dealtBy(a, card))((r, card, m) => {
    for (const unit of [card, ...friendsOf(r, card)]) if (!unit.general) give(r, unit, m.gives);
  }),
  ModifierDoubleDamageToStunnedEnemies: { // Cryoblade
    modify(r, card, _m, action) {
      const target = targetOf(r, action);
      if (!isDamage(action) || action.source !== card.index || !target || target.owner === card.owner || !hasKind(target, 'ModifierStunned')) return;
      action.multiplier = (action.multiplier ?? 1) * 2;
    },
  },
  ModifierCannotDamageGenerals: {
    modify(r, card, _m, action) {
      if (isDamage(action) && action.source === card.index && targetOf(r, action)?.general) action.multiplier = 0;
    },
  },

  // ---- Killing ----
  ModifierKillWatchSpawnEntity: killing(summonWhereItDied((_r, card) => card.owner!)),
  ModifierKillWatchSpawnEnemyEntity: killing(summonWhereItDied((_r, _card, dead) => dead.owner!)),
  // Quahog: a fresh copy of what it killed, to its owner's hand.
  ModifierKillWatchBounceEnemyToActionBar: killing((r, _card, _m, a) => {
    const dead = targetOf(r, a)!;
    r.submit({ type: 'PutCardInHandAction', player: dead.owner!, summon: dead.id, summonWith: identityOf(r, dead) });
  }),
  // Thunderclap's: a fresh copy of what it killed, beside it.
  ModifierKillWatchSpawnCopyNearby: killing((r, card, _m, a) => {
    const dead = targetOf(r, a)!;
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: dead.id, summonWith: identityOf(r, dead) });
    }
  }),
  ModifierKillWatchRefreshExhaustion: killing((r, card) => r.submit({ type: 'RefreshExhaustionAction', source: card, target: card })),
  // Deceptib0t: a Mech from its owner's deck, but never another of itself. Picks the Mech, then the tile.
  ModifierKillWatchDeceptibot: killing((r, card) => {
    const mechs = r.state.players[card.owner!].deck.map((i) => cardAt(r.state, i))
      .filter((c) => c.kind === 'unit' && raceOf(r.ctx, c) === MECH && c.id !== card.id);
    for (const target of pickSome(r, mechs, 1)) {
      for (const to of pickSome(r, freeTilesAround(r, card), 1)) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, target });
    }
  }),
  ModifierKillWatchSpawnEgg: killing((r, card, m, a) => { // Rage Reactor
    const { x, y } = targetOf(r, a)!;
    for (const to of pickSome(r, isBlocked(r, { x, y }) ? [] : [{ x, y }], 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: EGG, summonWith: [eggFrom(r, m)] });
    }
  }),

  // ---- Taking damage ----
  ModifierEnemyTakeDamageWatchHealMyGeneral: enemyDamaged(healMyGeneral),
  ModifierTakeDamageWatchDamageEnemy: damaged((r, card, m) => damageRandomEnemy(r, card, m.amount!)),
  ModifierTakeDamageWatchDamageEnemyGeneralForSame: damaged((r, card, _m, action) => {
    damage(r, card, enemyGeneral(r, card), action.damage!);
  }),
  ModifierTakeDamageWatchDamageNearbyEnemiesForSame: damaged((r, card, _m, action) => {
    for (const unit of enemiesAround(r, card)) damage(r, card, unit, action.damage!);
  }),
  ModifierTakeDamageWatchDispel: damaged((r, _card, _m, action) => {
    const unit = unitBehind(r, sourceOf(r, action));
    if (unit && !unit.general) give(r, unit, [{ type: 'ModifierSilence' }]);
  }),
  ModifierTakeDamageWatchPutCardInHand: damaged((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierTakeDamageWatchSpawnRandomToken: damaged(summonNext),
  ModifierTakeDamageWatchSpawnRandomBattlePet: damaged(summonNext),
  // Juggernaut's: picks all the tiles, then what hatches from each Egg.
  ModifierTakeDamageWatchJuggernaut: damaged((r, card, m, a) => {
    for (const to of pickSome(r, freeTilesAround(r, card), a.damage!)) {
      const summonWith = [{ type: 'ModifierEgg', summon: pickFromPool(r, m.summonFrom!) } as const];
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summon!, summonWith });
    }
  }),
  ModifierTakeDamageWatchSpawnEntity: damaged(summonNext),
  ModifierTakeDamageWatchDamageAllEnemies: damaged((r, card, m) => {
    for (const unit of enemyUnits(r, card)) damage(r, card, unit, m.amount!);
  }),
  ModifierTakeDamageWatchDestroy: damaged((r, card, _m, action) => {
    const unit = unitBehind(r, sourceOf(r, action));
    if (unit && !unit.general) r.submit({ type: 'KillAction', player: card.owner!, source: card, target: unit });
  }),
  ModifierTakeDamageWatchSpawnShadowCreep: damaged((r, card) => {
    for (const unit of pickSome(r, enemyUnits(r, card), 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: unit.x, y: unit.y }, summon: SHADOW_CREEP });
    }
  }),
  // Turns into another Battle Pet, once.
  ModifierSurviveDamageWatchBur: survivingDamage((r, card, m) => {
    if (m.used) return;
    m.used = true;
    r.submit({ type: 'RemoveAction', player: card.owner!, target: card });
    const pet = createCard(r, pickFromPool(r, m.summonFrom!, card.id), card.owner!);
    r.submit({ type: 'PlayCardAsTransformAction', player: card.owner!, to: { x: card.x, y: card.y }, target: pet });
  }),
  ModifierSurviveDamageWatchReturnToHand: survivingDamage((r, card, m) => {
    if (m.used) return;
    m.used = true;
    returnToHand(r, card);
  }),
  ModifierMyGeneralDamagedWatchBuffSelf: myGeneralDamaged(buffSelf),
  ModifierMyGeneralDamagedWatchBuffSelfAndDrawACard: myGeneralDamaged((r, card, m) => {
    buffSelf(r, card, m);
    draw(r, card.owner);
  }),
  ModifierMyGeneralDamagedWatchDamageNearby: myGeneralDamaged((r, card, m) => {
    for (const unit of pickSome(r, enemiesAround(r, card).filter((u) => !u.general), 1)) damage(r, card, unit, m.amount!);
  }),
  ModifierMyGeneralDamagedWatchHealSelf: myGeneralDamaged((r, card) => {
    if (card.damage > 0) healSelf(r, card, card.damage);
  }),
  ModifierMyGeneralDamagedWatchBuffSelfAttackForSame: myGeneralDamaged((r, card, m, a) => {
    applyModifier(r, card, { type: 'Modifier', buffs: { atk: a.damage! } }, m);
  }),
  ModifierImmuneToDamageByGeneral: {
    limit: 1,
    modify(r, card, _m, action) {
      if (isAttack(action) && action.target === card.index && sourceOf(r, action)?.general) action.multiplier = 0;
    },
  },
  ModifierImmuneToDamageFromMinionsAndGenerals: { // including what their Opening Gambits target
    limit: 1,
    modify(r, card, _m, action) {
      if (isDamage(action) && action.target === card.index && unitBehind(r, sourceOf(r, action))) action.multiplier = 0;
    },
  },
  // Eternal Heart: nothing kills it, but it is left with 1 health once the blow is over.
  ModifierEternalHeart: {
    limit: 1,
    refuses(r, card, m, { type, target }) {
      if (type !== 'DieAction' || target !== card) return false;
      m.savedFrom = r.executing?.index;
      return true;
    },
    afterCleanup(r, card, m, a) {
      if (a.index === m.savedFrom) r.submit({ type: 'SetDamageAction', player: card.owner!, target: card, amount: statsOf(r.ctx, card).maxHp - 1 });
    },
  },
  ModifierTakesDoubleDamage: {
    modify(_r, card, _m, action) {
      if (isDamage(action) && action.target === card.index) action.multiplier = (action.multiplier ?? 1) * 2;
    },
  },
  PlayerModifierPreventSpellDamage: { activeIn: 'everywhere', removable: false, limit: 1 }, // an aura
  ModifierImmuneToSpellDamage: {
    limit: 1,
    modify(r, card, _m, action) {
      if (isSpellDamage(r, action) && action.target === card.index && sourceOf(r, action)?.kind === 'spell') action.multiplier = 0;
    },
  },
  ModifierTakeDamageWatchHealMyGeneral: damaged((r, card, m) => r.submit({
    type: 'HealAction', player: card.owner!, source: card, target: myGeneral(r, card), amount: m.amount!,
  })),
  ModifierInvulnerable: {
    activeIn: 'everywhere',
    removable: false,
    limit: 1,
    refuses(_r, card, _m, { type, target, source }) {
      if (target === card && (type === 'DieAction' || type === 'HealAction' || (isDamage({ type }) && type !== 'HurtingDamageAction'))) return true;
      return source === card && (type === 'MoveAction' || isAttack({ type }));
    },
  },
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
