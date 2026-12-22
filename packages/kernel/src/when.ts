// The *when* of abilities: each of these takes what to do, and does it when something happens. watchers.ts
// says how the two are paired.

import type { Action, Card, Modifier } from './types.ts';
import type { Resolver } from './resolver.ts';
import { dealtBy, isAttack, isChosenAttack, isDamage, isForcedAttack, isPlay, sourceOf, targetOf, type ModifierBehaviour } from './behaviour.ts';
import { boardCards, has, isAdjacent, isBehind, belongsTo, raceOf, samePlace } from './queries.ts';
import { startBuffering } from './events.ts';
import { type Run, type TurnRun, myGeneral, buffSelf } from './what.ts';

export type Test = (r: Resolver, card: Card, modifier: Modifier, action: Action) => boolean;

export const after = (phase: 'before' | 'action' | 'afterCleanup', test: Test) => (run: Run): ModifierBehaviour => ({
  [phase]: (r: Resolver, card: Card, modifier: Modifier, action: Action) => {
    if (test(r, card, modifier, action)) run(r, card, modifier, action);
  },
});

/** Only if the card is played, not summoned silently, and only once. Holds back other reactions. */
export const whenPlayed = (run: TurnRun): ModifierBehaviour => ({
  activated(r, card, modifier) {
    if (modifier.triggered || !card.played) return;
    modifier.triggered = true;
    if (r.cardBeingPlayed() !== card) return;
    startBuffering(r);
    run(r, card, modifier);
  },
});
export const openingGambit = (run: TurnRun): ModifierBehaviour => ({ keyword: 'openingGambit', ...whenPlayed(run) });
export const dying = after('action', (_r, card, _m, a) => a.type === 'DieAction' && a.target === card.index && card.removed);
export const dyingWish = (run: Run): ModifierBehaviour => ({ keyword: 'dyingWish', ...dying(run) });
/** An ability that starts working once the turn has ended, whoever's turn it was, acts at once. */
export const endOfTurn = (run: TurnRun): ModifierBehaviour => ({
  endTurn(r, card, modifier) { if (r.state.current === card.owner) run(r, card, modifier); },
  activated(r, card, modifier) { if (r.isEndingTurn(card)) run(r, card, modifier); },
});
/** As `endOfTurn`, on the opponent's turns too. */
export const endOfEveryTurn = (run: TurnRun): ModifierBehaviour => ({ ...endOfTurn(run), endTurn: run });
export const startOfTurn = (run: TurnRun): ModifierBehaviour => ({
  startTurn(r, card, modifier) { if (r.state.current === card.owner) run(r, card, modifier); },
});
/** At the start of its owner's turns, and of the opponent's too once it has learnt to. */
export const growing = (run: TurnRun): ModifierBehaviour => ({
  startTurn(r, card, modifier) {
    if (r.state.current === card.owner || card.modifiers.some((m) => m.type === 'ModifierGrowOnBothTurns')) run(r, card, modifier);
  },
  grow: run,
});

export const dealingDamage = after('action', (_r, card, _m, a) => dealtBy(a, card));
/** A unit other than itself died of something this card did. Generals don't count. */
export const killing = after('action', (r, card, m, a) => {
  const dead = targetOf(r, a);
  return a.type === 'DieAction' && a.source === card.index && a.target !== card.index && dead?.kind === 'unit'
    && (m.alsoGenerals === true || !dead.general) && (m.alsoAllies === true || dead.owner !== card.owner);
});
export const damaged = after('action', (_r, card, _m, a) => isDamage(a) && a.target === card.index && !!a.damage);
// Damage that hits nobody counts: the original asks only that the target's owner isn't this card's.
export const enemyDamaged = after('action', (r, card, _m, a) => (
  isDamage(a) && !!a.damage && (a.target === null || targetOf(r, a)!.owner !== card.owner)));
/** Unlike `damaged`, once everything else has happened and only if it is still there. */
export const survivingDamage = after('afterCleanup', (_r, card, _m, a) => isDamage(a) && a.target === card.index && !!a.damage);
/** The original asks whether the target was ever a general, so a general that has just been replaced counts. */
export const myGeneralDamaged = after('afterCleanup', (r, card, _m, a) => {
  const target = targetOf(r, a);
  return isDamage(a) && !!a.damage && (target?.general === true || target?.wasGeneral === true) && target.owner === card.owner;
});

export const attacking = after('action', (_r, card, _m, a) => isChosenAttack(a, card) || isForcedAttack(a, card));
export const attackingOrStrikingBack = after('action', (_r, card, _m, a) => isChosenAttack(a, card) || isForcedAttack(a, card)
  || (a.type === 'AttackAction' && a.source === card.index && a.trigger === 'ModifierStrikeback'));
export const myMinionAttacking = after('action', (r, card, _m, a) => {
  const source = sourceOf(r, a);
  return a.type === 'AttackAction' && !a.parent && source?.owner === card.owner && !source?.general;
});
export const myGeneralAttacking = after('action', (r, card, _m, a) => {
  const source = sourceOf(r, a);
  return a.type === 'AttackAction' && !a.parent && source?.owner === card.owner && source.general;
});
export const enemyAttacking = after('action', (r, card, _m, a) => a.type === 'AttackAction' && !a.parent && sourceOf(r, a)?.owner !== card.owner);
export const attackingOrAttacked = after('action', (_r, card, _m, a) => (
  isAttack(a) && (!a.parent || a.type === 'ForcedAttackAction') && (a.source === card.index || a.target === card.index)));
export const moving = after('action', (_r, card, _m, a) => a.type === 'MoveAction' && a.source === card.index);
const TELEPORTS: ReadonlySet<Action['type']> = new Set(['TeleportAction', 'RandomTeleportAction', 'TeleportInFrontOfUnitAction', 'TeleportBehindUnitAction']);
/** Your minions that moved, were teleported somewhere else, or swapped places. */
export function myMinionsMoved(r: Resolver, card: Card, a: Action): Card[] {
  const mine = (unit: Card | null) => (unit && unit.owner === card.owner && !unit.general ? [unit] : []);
  if (a.type === 'MoveAction') return mine(sourceOf(r, a));
  if (TELEPORTS.has(a.type)) return a.to && a.from && !samePlace(a.to, a.from) ? mine(sourceOf(r, a)) : [];
  if (a.type === 'SwapUnitsAction') return [...mine(sourceOf(r, a)), ...mine(targetOf(r, a))];
  return [];
}
export const anyoneDrawing = after('action', (_r, _card, _m, a) => a.type === 'DrawCardAction');
export const myUnitDying = after('afterCleanup', (r, card, _m, a) => {
  const dead = targetOf(r, a);
  return a.type === 'DieAction' && dead?.kind === 'unit' && dead !== card && dead.owner === card.owner;
});

/** Blood Surge: after its owner casts their Bloodbound Spell. */
export const bloodSurge = after('afterCleanup', (r, card, _m, a) => (
  a.type === 'PlaySignatureCardAction' && a.player === card.owner && targetOf(r, a)?.kind === 'spell'));

export const unitDying = after('afterCleanup', (r, card, _m, a) => (
  a.type === 'DieAction' && targetOf(r, a)?.kind === 'unit' && a.target !== card.index));
export const healing = after('afterCleanup', (_r, _c, _m, a) => a.type === 'HealAction' && (a.healed ?? 0) > 0);
export const replacing = after('action', (_r, card, _m, a) => a.type === 'ReplaceCardFromHandAction' && a.player === card.owner);
export const opponentDrawing = after('action', (_r, card, _m, a) => a.type === 'DrawCardAction' && a.player !== card.owner);
export const isCasting = (r: Resolver, a: Action) => (
  (a.type === 'PlayCardFromHandAction' || a.type === 'PlaySignatureCardAction') && targetOf(r, a)?.kind === 'spell');
export const castingSpell = after('before', (r, card, _m, a) => isCasting(r, a) && a.player === card.owner);
export const enemyCastingSpell = after('before', (r, card, _m, a) => isCasting(r, a) && a.player !== card.owner);

const isSummon: Test = (r, card, _m, a) => isPlay(a) && targetOf(r, a)?.kind === 'unit' && a.target !== card.index;
export const opponentSummoning = after('afterCleanup', (r, card, m, a) => isSummon(r, card, m, a) && a.player !== card.owner);
export const summoning = (test?: Test) => after('afterCleanup', (r, card, m, a) => (
  isSummon(r, card, m, a) && a.player === card.owner && (!test || test(r, card, m, a))));
export const ofRace: Test = (r, _c, m, a) => belongsTo(r.ctx, targetOf(r, a)!, m.race!);
export const ofCard: Test = (r, _c, m, a) => targetOf(r, a)!.id === m.card;
export const fromHand: Test = (_r, _c, _m, a) => a.type === 'PlayCardFromHandAction';
export const nearby: Test = (r, card, _m, a) => isAdjacent(card, targetOf(r, a)!) || samePlace(card, targetOf(r, a)!);
/**
 * An attack from behind by a unit with Backstab, whether or not that is working. Anything at all it does to
 * a unit that Massacre Artist has marked counts too, Backstab or not.
 */
export const backstabbing = after('action', (r, card, _m, a) => {
  const target = targetOf(r, a);
  if (!target || a.source !== card.index) return false;
  return has(target, 'ModifierAlwaysBackstabbed')
    || (isAttack(a) && isBehind(card, target) && card.modifiers.some((m) => m.type === 'ModifierBackstab'));
});

/** Grants abilities to its own card that work only while `met` holds. */
export const whileThere = (met: NonNullable<ModifierBehaviour['met']>): ModifierBehaviour => ({ attaching: buffSelf, met });
export const besideMyGeneral = (r: Resolver, card: Card) => {
  const general = myGeneral(r, card);
  return isAdjacent(card, general) || samePlace(card, general);
};

/**
 * Bond acts each time the ability starts working, if another of your cards on the board shares
 * the unit's own tribe. A unit of no tribe would bond with your general.
 */
export const bond = (run: TurnRun): ModifierBehaviour => ({
  activated(r, card, m) {
    const race = raceOf(r.ctx, card) ?? 0;
    if (boardCards(r.state).some((c) => c !== card && c.owner === card.owner && belongsTo(r.ctx, c, race))) run(r, card, m);
  },
});
