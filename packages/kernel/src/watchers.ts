// Abilities of the form "when this happens, do that". Each entry names when and what, so
// most are one line. Anything with rules of its own is in modifiers.ts.

import type { Action, Card, Modifier, ModifierSpec, ModifierType, PlayerIndex, Position } from './types.ts';
import type { Resolver } from './resolver.ts';
import {
  coveredBy, damageOf, dealtBy, isChosenAttack, isDamage, isPlay, isSpellDamage, sourceOf, targetOf, type ModifierBehaviour,
} from './behaviour.ts';
import {
  allTiles, baseAtkOf, boardCards, cardAt, EGG, definitionOf, factionOf, generalOf, has, inFrontOf, isActive, isAdjacent, isBehind, onBoard, belongsTo, raceOf, samePlace, spellOf, statsOf, wornArtifacts,
} from './queries.ts';
import {
  aroundGeneral, corners, everywhereElse, freeTilesAround, freeTilesAroundWithout, isOurTile, pickFromDeck, pickFromPool, pickSome, summonAmong, summonBeside, summonTilesAmong,
} from './spawning.ts';
import { startBuffering } from './events.ts';
import { PLAYS } from './actions.ts';
import { hatch } from './modifiers.ts';
import { applyModifier, identityOf, listOf, removeModifier, savedListOf } from './lifecycle.ts';
import { cloneCard, cloneUnit, createCard, isBlocked, isDoomed, otherHalf, queuedUnitAt, tileAt, unitStillAt, unitsOnBoard } from './board.ts';

type Run = (r: Resolver, card: Card, modifier: Modifier, action: Action) => void;
type Test = (r: Resolver, card: Card, modifier: Modifier, action: Action) => boolean;
type TurnRun = (r: Resolver, card: Card, modifier: Modifier) => void;

// ---- When ----

const after = (phase: 'before' | 'action' | 'afterCleanup', test: Test) => (run: Run): ModifierBehaviour => ({
  [phase]: (r: Resolver, card: Card, modifier: Modifier, action: Action) => {
    if (test(r, card, modifier, action)) run(r, card, modifier, action);
  },
});

/** Only if the card is played, not summoned silently, and only once. Holds back other reactions. */
const openingGambit = (run: TurnRun): ModifierBehaviour => ({
  keyword: 'openingGambit',
  activated(r, card, modifier) {
    if (modifier.triggered || !card.played) return;
    modifier.triggered = true;
    if (r.cardBeingPlayed() !== card) return;
    startBuffering(r);
    run(r, card, modifier);
  },
});
const dying = after('action', (_r, card, _m, a) => a.type === 'DieAction' && a.target === card.index && card.removed);
const dyingWish = (run: Run): ModifierBehaviour => ({ keyword: 'dyingWish', ...dying(run) });
/** An ability that starts working once the turn has ended, whoever's turn it was, acts at once. */
const endOfTurn = (run: TurnRun): ModifierBehaviour => ({
  endTurn(r, card, modifier) { if (r.state.current === card.owner) run(r, card, modifier); },
  activated(r, card, modifier) { if (r.isEndingTurn(card)) run(r, card, modifier); },
});
/** As `endOfTurn`, on the opponent's turns too. */
const endOfEveryTurn = (run: TurnRun): ModifierBehaviour => ({ ...endOfTurn(run), endTurn: run });
/**
 * Crystal Arbiter: at the end of your turn, a buff for the opponent's. Arriving on the opponent's turn,
 * a buff for the rest of it. The buffs are its own, not its ability's.
 */
const crystalArbiter = (): ModifierBehaviour => {
  const lasting = (turns: number): TurnRun => (r, card, m) => give(r, card, (m.gives ?? []).map((g) => ({ ...g, durationEndTurn: turns })));
  const watch = endOfTurn(lasting(2));
  return {
    ...watch,
    activated(r, card, m) {
      watch.activated!(r, card, m);
      if (r.state.current !== card.owner) lasting(1)(r, card, m);
    },
  };
};
const startOfTurn = (run: TurnRun): ModifierBehaviour => ({
  startTurn(r, card, modifier) { if (r.state.current === card.owner) run(r, card, modifier); },
});
/** At the start of its owner's turns, and of the opponent's too once it has learnt to. */
const growing = (run: TurnRun): ModifierBehaviour => ({
  startTurn(r, card, modifier) {
    if (r.state.current === card.owner || card.modifiers.some((m) => m.type === 'ModifierGrowOnBothTurns')) run(r, card, modifier);
  },
  grow: run,
});

const dealingDamage = after('action', (_r, card, _m, a) => dealtBy(a, card));
/** A unit other than itself died of something this card did. Generals don't count. */
const killing = after('action', (r, card, m, a) => {
  const dead = targetOf(r, a);
  return a.type === 'DieAction' && a.source === card.index && a.target !== card.index && dead?.kind === 'unit'
    && (m.alsoGenerals === true || !dead.general) && (m.alsoAllies === true || dead.owner !== card.owner);
});
/** Silently summons on the tile where the dead unit stood, if it is free. A tile goes there unless one of ours is there. */
const summonWhereItDied = (owner: (r: Resolver, card: Card, dead: Card) => PlayerIndex): Run => (r, card, m, a) => {
  const dead = targetOf(r, a)!;
  const free = definitionOf(r.ctx, m.summon!).kind === 'tile' ? (at: Position) => !isOurTile(r, at, card) : (at: Position) => !isBlocked(r, at);
  for (const to of pickSome(r, [{ x: dead.x, y: dead.y }].filter(free), 1)) {
    r.submit({ type: 'PlayCardSilentlyAction', player: owner(r, card, dead), source: card, to, summon: m.summon! });
  }
};
const damaged = after('action', (_r, card, _m, a) => isDamage(a) && a.target === card.index && !!a.damage);
// Damage that hits nobody counts: the original asks only that the target's owner isn't this card's.
const enemyDamaged = after('action', (r, card, _m, a) => (
  isDamage(a) && !!a.damage && (a.target === null || targetOf(r, a)!.owner !== card.owner)));
/** Unlike `damaged`, once everything else has happened and only if it is still there. */
const survivingDamage = after('afterCleanup', (_r, card, _m, a) => isDamage(a) && a.target === card.index && !!a.damage);
/** The original asks whether the target was ever a general, so a general that has just been replaced counts. */
const myGeneralDamaged = after('afterCleanup', (r, card, _m, a) => {
  const target = targetOf(r, a);
  return isDamage(a) && !!a.damage && (target?.general === true || target?.wasGeneral === true) && target.owner === card.owner;
});

const attacking = after('action', (_r, card, _m, a) => isChosenAttack(a, card));
const myMinionAttacking = after('action', (r, card, _m, a) => {
  const source = sourceOf(r, a);
  return a.type === 'AttackAction' && !a.parent && source?.owner === card.owner && !source?.general;
});
const myGeneralAttacking = after('action', (r, card, _m, a) => {
  const source = sourceOf(r, a);
  return a.type === 'AttackAction' && !a.parent && source?.owner === card.owner && source.general;
});
const enemyAttacking = after('action', (r, card, _m, a) => a.type === 'AttackAction' && !a.parent && sourceOf(r, a)?.owner !== card.owner);
const attackingOrAttacked = after('action', (_r, card, _m, a) => (
  a.type === 'AttackAction' && !a.parent && (a.source === card.index || a.target === card.index)));
const moving = after('action', (_r, card, _m, a) => a.type === 'MoveAction' && a.source === card.index);
const TELEPORTS: ReadonlySet<Action['type']> = new Set(['TeleportAction', 'RandomTeleportAction', 'TeleportInFrontOfUnitAction', 'TeleportBehindUnitAction']);
/** Your minions that moved, were teleported somewhere else, or swapped places. */
function myMinionsMoved(r: Resolver, card: Card, a: Action): Card[] {
  const mine = (unit: Card | null) => (unit && unit.owner === card.owner && !unit.general ? [unit] : []);
  if (a.type === 'MoveAction') return mine(sourceOf(r, a));
  if (TELEPORTS.has(a.type)) return a.to && a.from && !samePlace(a.to, a.from) ? mine(sourceOf(r, a)) : [];
  if (a.type === 'SwapUnitsAction') return [...mine(sourceOf(r, a)), ...mine(targetOf(r, a))];
  return [];
}
const anyoneDrawing = after('action', (_r, _card, _m, a) => a.type === 'DrawCardAction');
const myUnitDying = after('afterCleanup', (r, card, _m, a) => {
  const dead = targetOf(r, a);
  return a.type === 'DieAction' && dead?.kind === 'unit' && dead !== card && dead.owner === card.owner;
});

/** Blood Surge: after its owner casts their Bloodbound Spell. */
const bloodSurge = after('afterCleanup', (r, card, _m, a) => (
  a.type === 'PlaySignatureCardAction' && a.player === card.owner && targetOf(r, a)?.kind === 'spell'));

const unitDying = after('afterCleanup', (r, card, _m, a) => (
  a.type === 'DieAction' && targetOf(r, a)?.kind === 'unit' && a.target !== card.index));
/** Stunned in any way, whether or not the stun is working. */
const shatters = (r: Resolver, card: Card, a: Action) => {
  const target = targetOf(r, a);
  return a.type === 'AttackAction' && a.source === card.index && !!target && !target.general
    && target.modifiers.some((m) => m.type === 'ModifierStunned' || m.type === 'ModifierStunnedVanar');
};
const healing = after('afterCleanup', (_r, _c, _m, a) => a.type === 'HealAction' && (a.healed ?? 0) > 0);
const replacing = after('action', (_r, card, _m, a) => a.type === 'ReplaceCardFromHandAction' && a.player === card.owner);
const opponentDrawing = after('action', (_r, card, _m, a) => a.type === 'DrawCardAction' && a.player !== card.owner);
const isCasting = (r: Resolver, a: Action) => (
  (a.type === 'PlayCardFromHandAction' || a.type === 'PlaySignatureCardAction') && targetOf(r, a)?.kind === 'spell');
const castingSpell = after('before', (r, card, _m, a) => isCasting(r, a) && a.player === card.owner);
const enemyCastingSpell = after('before', (r, card, _m, a) => isCasting(r, a) && a.player !== card.owner);

const isSummon: Test = (r, card, _m, a) => isPlay(a) && targetOf(r, a)?.kind === 'unit' && a.target !== card.index;
const opponentSummoning = after('afterCleanup', (r, card, m, a) => isSummon(r, card, m, a) && a.player !== card.owner);
const summoning = (test?: Test) => after('afterCleanup', (r, card, m, a) => (
  isSummon(r, card, m, a) && a.player === card.owner && (!test || test(r, card, m, a))));
const ofRace: Test = (r, _c, m, a) => belongsTo(r.ctx, targetOf(r, a)!, m.race!);
const ofCard: Test = (r, _c, m, a) => targetOf(r, a)!.id === m.card;
const fromHand: Test = (_r, _c, _m, a) => a.type === 'PlayCardFromHandAction';
const nearby: Test = (r, card, _m, a) => isAdjacent(card, targetOf(r, a)!) || samePlace(card, targetOf(r, a)!);

// ---- What ----

const flies = (card: Card) => card.modifiers.some((m) => m.type === 'ModifierFlying');
const doom = (run: TurnRun): ModifierBehaviour => ({ removable: false, limit: 1, ...endOfTurn(run) });
const becomes = (r: Resolver, card: Card, modifier: Modifier, type: ModifierType) => {
  applyModifier(r, card, { type });
  removeModifier(r, card, modifier);
};

const myGeneral = (r: Resolver, card: Card) => generalOf(r.state, card.owner!);
const enemyGeneral = (r: Resolver, card: Card) => generalOf(r.state, card.owner === 0 ? 1 : 0);

const damage = (r: Resolver, card: Card, target: Card, amount: number, source = card) => {
  r.submit({ type: 'DamageAction', player: card.owner!, source, target, amount });
};
const heal = (r: Resolver, card: Card, target: Card, amount: number) => {
  r.submit({ type: 'HealAction', player: card.owner!, target, amount });
};
const draw = (r: Resolver, player: Card['owner']) => r.submit({ type: 'DrawCardAction', player: player! });
const give = (r: Resolver, unit: Card, specs: ModifierSpec[] = []) => {
  for (const spec of specs) applyModifier(r, unit, spec);
};
const damageRandomEnemy = (r: Resolver, card: Card, amount: number, option?: 'generals') => {
  r.submit({ type: 'RandomDamageAction', player: card.owner!, source: card, amount, ...(option ? { option } : {}) });
};
const putInHand = (r: Resolver, card: Card, id: number) => {
  r.submit({ type: 'PutCardInHandAction', player: card.owner!, summon: id });
};
const returnToHand = (r: Resolver, card: Card) => {
  r.submit({ type: 'RemoveAction', player: card.owner!, target: card });
  putInHand(r, card, card.id);
};
/** The original heals its own card as whoever's turn it is, which can be the opponent. */
const healSelf = (r: Resolver, card: Card, amount: number, source?: Card) => (
  r.submit({ type: 'HealAction', target: card, amount, ...(source ? { source } : {}) }));

/** Units on the eight tiles around a card. */
const around = (r: Resolver, card: Card): Card[] => allTiles(r.ctx).filter((at) => isAdjacent(card, at))
  .map((at) => unitStillAt(r, at)).filter((unit) => unit !== undefined);
const enemiesAround = (r: Resolver, card: Card) => around(r, card).filter((unit) => unit.owner !== card.owner);
/** Your other minions within reach. */
// The original leaves out the card's own tile, so once it has died the unit that took its place is left out too.
const myMinionsNear = (r: Resolver, card: Card, { radius = 1, withSelf }: Modifier): Card[] => (
  coveredBy(r, card, { to: 'allies', radius, generals: false, self: withSelf === true }).map((i) => cardAt(r.state, i))
    .filter((unit) => withSelf || !samePlace(unit, card)));
/** As `myMinionsNear`, tile by tile, but a free tile counts the first unit queued to arrive there. */
const myMinionsNearOrComing = (r: Resolver, card: Card, { radius = 1, withSelf }: Modifier): Card[] => allTiles(r.ctx)
  .filter((at) => Math.abs(at.x - card.x) <= radius && Math.abs(at.y - card.y) <= radius && (withSelf || !samePlace(at, card)))
  .map((at) => unitStillAt(r, at) ?? queuedUnitAt(r, at))
  .filter((unit): unit is Card => unit !== undefined && unit.owner === card.owner && !unit.general);
const enemyUnits = (r: Resolver, card: Card): Card[] => unitsOnBoard(r).filter((unit) => unit.owner !== card.owner);
const SHADOW_CREEP = 40004;
const isMyCreep = (tile: Card | undefined, card: Card) => tile?.id === SHADOW_CREEP && tile.owner === card.owner;

/** Gives its own card something for as long as this ability lasts. */
const buffSelf: TurnRun = (r, card, modifier) => {
  for (const spec of modifier.gives ?? []) applyModifier(r, card, spec, modifier);
};
const buffMyMinionsNear: TurnRun = (r, card, modifier) => {
  for (const unit of myMinionsNear(r, card, modifier)) give(r, unit, modifier.gives);
};
const damageMyGeneral: TurnRun = (r, card, { amount }) => damage(r, card, myGeneral(r, card), amount!);
const damageEnemyGeneral: TurnRun = (r, card, { amount }) => damage(r, card, enemyGeneral(r, card), amount!);
const healMyGeneral: TurnRun = (r, card, { amount }) => heal(r, card, myGeneral(r, card), amount!);
const drawForMe: TurnRun = (r, card, { count = 1 }) => {
  for (let i = 0; i < count; i += 1) draw(r, card.owner);
};
const summonNext: TurnRun = (r, card, modifier) => summonBeside(r, card, modifier);
const playNext: TurnRun = (r, card, modifier) => summonBeside(r, card, modifier, false);

/** Grants abilities to its own card that work only while `met` holds. */
const whileThere = (met: NonNullable<ModifierBehaviour['met']>): ModifierBehaviour => ({ attaching: buffSelf, met });
const besideMyGeneral = (r: Resolver, card: Card) => {
  const general = myGeneral(r, card);
  return isAdjacent(card, general) || samePlace(card, general);
};

/**
 * Bond acts each time the ability starts working, if another of your cards on the board shares
 * the unit's own tribe. A unit of no tribe would bond with your general.
 */
const bond = (run: TurnRun): ModifierBehaviour => ({
  activated(r, card, m) {
    const race = raceOf(r.ctx, card) ?? 0;
    if (boardCards(r.state).some((c) => c !== card && c.owner === card.owner && belongsTo(r.ctx, c, race))) run(r, card, m);
  },
});
const healAndHurtGenerals = (r: Resolver, card: Card, amount: number) => {
  heal(r, card, myGeneral(r, card), amount);
  damage(r, card, enemyGeneral(r, card), amount);
};
const ARCANYST = 2;

const affected = (r: Resolver, card: Card, { affects = [] }: Modifier): Card[] => (
  affects.map((who) => (who === 'me' ? myGeneral : enemyGeneral)(r, card)));
const playedFromHandBeside: Test = (r, card, m, a) => fromHand(r, card, m, a) && !samePlace(card, targetOf(r, a)!);

/** One it hasn't had yet, out of those it can gain. */
const gainAbility: TurnRun = (r, card, modifier) => {
  const left = listOf(r, modifier) as ModifierSpec[];
  if (left.length > 0) applyModifier(r, card, left.splice(r.randomInt(left.length), 1)[0]!);
};

const cloneOnto = (r: Resolver, card: Card, tiles: Position[]) => {
  for (const to of tiles) r.submit({ type: 'CloneEntityAction', player: card.owner!, source: card, to, target: cloneUnit(r, card, card.owner!) });
};
const keywordOf = ({ type }: Modifier): ModifierBehaviour['keyword'] => (WATCHERS as Partial<Record<ModifierType, ModifierBehaviour>>)[type]?.keyword;
/** A second choice counts as well, unless the minion has been dispelled or the card says otherwise. */
const hasOpeningGambit = (r: Resolver, card: Card): boolean => {
  const definition = definitionOf(r.ctx, card.id);
  return card.modifiers.some((m) => keywordOf(m) === 'openingGambit')
    || ('followUp' in definition && definition.followUp !== undefined && !('notOpeningGambit' in definition)
      && !card.modifiers.some((m) => m.type === 'ModifierSilence'));
};

export const WATCHERS = {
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
  ModifierOpeningGambitApplyPlayerModifiers: openingGambit((r, card, m) => {
    for (const general of affected(r, card, m)) give(r, general, m.gives);
  }),
  // Desolator: the heal first, and the damage has no source.
  ModifierOpeningGambitStealEnemyGeneralHealth: openingGambit((r, card, m) => {
    healMyGeneral(r, card, m);
    r.submit({ type: 'DamageAction', player: card.owner!, target: enemyGeneral(r, card), amount: m.amount! });
  }),
  // Komodo Hunter: the original picks up to eight free tiles around the enemy general at random, then
  // picks among those.
  ModifierOpeningGambitSpawnEnemyMinionNearOpponent: openingGambit((r, card, m) => {
    const enemy = enemyGeneral(r, card);
    for (const to of pickSome(r, pickSome(r, freeTilesAround(r, enemy), 8), m.count ?? 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: enemy.owner!, source: card, to, summon: m.summon! });
    }
  }),
  ModifierOpeningGambitApplyMechazorPlayerModifiers: openingGambit((r, card, m) => give(r, myGeneral(r, card), m.gives)),
  ModifierMechazorWatchPutMechazorInHand: after('action', (r, card, m, a) => {
    const played = a.player === card.owner && a.type.startsWith('PlayCard') ? targetOf(r, a)?.id : undefined;
    return played === m.card || (played === m.summon && a.type === 'PlayCardFromHandAction');
  })((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierOpeningGambitApplyModifiersToHand: openingGambit((r, card, m) => { // your own hand, so far
    for (const i of r.state.players[card.owner!].hand) {
      const held = i === null ? undefined : cardAt(r.state, i);
      if (held && (!m.kind || held.kind === m.kind) && (!m.race || belongsTo(r.ctx, held, m.race))) give(r, held, m.gives);
    }
  }),
  ModifierBuffSelfOnReplace: { // by now it is back in the deck
    activeIn: ['hand', 'deck'],
    ...replacing((r, card, m, action) => { if (action.replaced === card.index) buffSelf(r, card, m); }),
  },
  ModifierCostChangeIfMyGeneralDamagedLastTurn: {
    activeIn: ['hand', 'deck'],
    ...myGeneralDamaged((r, card, m) => {
      if (r.state.current !== card.owner && !card.modifiers.some((given) => given.parent === m.index)) buffSelf(r, card, m);
    }),
  },

  // ---- Opening Gambit ----
  ModifierOpeningGambitApplyModifiers: openingGambit(buffMyMinionsNear),
  ModifierOpeningGambitApplyModifiersRandomly: openingGambit((r, card, m) => {
    for (const unit of pickSome(r, myMinionsNear(r, card, m), m.count!)) give(r, unit, m.gives);
  }),
  ModifierOpeningGambitBuffSelfByOpponentHandCount: openingGambit((r, card, m) => {
    const cards = r.state.players[card.owner === 0 ? 1 : 0].hand.filter((i) => i !== null).length;
    for (let i = 0; i < cards; i += 1) buffSelf(r, card, m);
  }),
  ModifierOpeningGambitDamageBothGenerals: openingGambit((r, card, m) => {
    damageMyGeneral(r, card, m);
    damageEnemyGeneral(r, card, m);
  }),
  ModifierOpeningGambitDamageEverything: openingGambit((r, card, m) => {
    for (const unit of unitsOnBoard(r)) damage(r, card, unit, m.amount!);
  }),
  ModifierOpeningGambitDamageInFront: openingGambit((r, card, m) => { // whoever's side it is on
    const unit = unitStillAt(r, inFrontOf(card, card));
    if (unit && !unit.general) damage(r, card, unit, m.amount!);
  }),
  ModifierOpeningGambitDamageInFrontRow: openingGambit((r, card, m) => {
    for (let at = inFrontOf(card, card); onBoard(r.ctx, at); at = inFrontOf(card, at)) {
      const unit = unitStillAt(r, at);
      if (unit && unit.owner !== card.owner) damage(r, card, unit, m.amount!);
    }
  }),
  ModifierOpeningGambitDamageMyGeneral: openingGambit(damageMyGeneral),
  ModifierOpeningGambitDamageNearby: openingGambit((r, card, m) => {
    for (const unit of around(r, card)) damage(r, card, unit, m.amount!);
  }),
  ModifierOpeningGambitDamageNearbyForAttack: openingGambit((r, card) => { // each hits itself
    for (const unit of around(r, card)) if (!unit.general) damage(r, card, unit, statsOf(r.ctx, unit).atk, unit);
  }),
  ModifierOpeningGambitDamageNearbyMinions: openingGambit((r, card, m) => {
    for (const unit of enemiesAround(r, card)) if (!unit.general) damage(r, card, unit, m.amount!);
  }),
  ModifierOpeningGambitDispel: openingGambit((r, card) => { // friends, generals and tiles included
    for (const at of allTiles(r.ctx).filter((tile) => isAdjacent(card, tile))) {
      for (const found of [unitStillAt(r, at), tileAt(r, at)]) if (found) give(r, found, [{ type: 'ModifierSilence' }]);
    }
  }),
  ModifierOpeningGambitDrawRandomBattlePet: openingGambit((r, card, m) => putInHand(r, card, pickFromPool(r, m.summonFrom!))),
  ModifierOpeningGambitDrawCardBothPlayers: openingGambit((r, card) => {
    draw(r, card.owner);
    draw(r, card.owner === 0 ? 1 : 0);
  }),
  ModifierOpeningGambitHealBothGenerals: openingGambit((r, card, m) => {
    healMyGeneral(r, card, m);
    heal(r, card, enemyGeneral(r, card), m.amount!);
  }),
  ModifierOpeningGambitHealMyGeneral: openingGambit(healMyGeneral),
  ModifierOpeningGambitSacrificeNearbyBuffSelf: openingGambit((r, card, m) => {
    const victims = around(r, card).filter((unit) => unit.owner === card.owner && !unit.general);
    for (const unit of victims) r.submit({ type: 'KillAction', player: card.owner!, source: card, target: unit });
    for (const _ of victims) buffSelf(r, card, m);
  }),
  ModifierOpeningGambitSpawnEntity: openingGambit(summonNext),
  ModifierOpeningGambitDrawCard: openingGambit(drawForMe),
  ModifierOpeningGambitPutCardInHand: openingGambit((r, card, m) => putInHand(r, card, m.summon!)), // Rokadoptera
  // Alabaster Titan: a full set of armor, if there are no spells in your deck.
  ModifierOpeningGambitAlabasterTitan: openingGambit((r, card, m) => {
    if (r.state.players[card.owner!].deck.some((i) => cardAt(r.state, i).kind === 'spell')) return;
    for (const summon of m.cards!) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: card.x, y: card.y }, summon });
  }),
  // Theobule: every card in your hand that can be replaced. These don't count as your replaces for the turn.
  ModifierOpeningGambitReplaceHand: openingGambit((r, card) => {
    const { deck, hand } = r.state.players[card.owner!];
    if (deck.length === 0 || has(myGeneral(r, card), 'PlayerModifierCannotReplace')) return;
    hand.forEach((held, slot) => {
      if (held === null || has(cardAt(r.state, held), 'ModifierCannotBeReplaced')) return;
      r.submit({ type: 'ReplaceCardFromHandAction', player: card.owner!, slots: [slot], option: 'forced' });
    });
  }),
  // Spriggin: three of one kind of animal beside your general, and three of another beside the enemy's.
  // The original puts all the free tiles in a random order first, then picks among those.
  ModifierOpeningGambitSpawnPartyAnimals: openingGambit((r, card, m) => {
    const animals = [...m.summonOneOf!];
    for (const general of [myGeneral(r, card), enemyGeneral(r, card)]) {
      const summon = animals.splice(r.randomInt(animals.length), 1)[0]!;
      for (const to of pickSome(r, pickSome(r, freeTilesAround(r, general), 8), m.count!)) {
        r.submit({ type: 'PlayCardSilentlyAction', player: general.owner!, source: card, to, summon });
      }
    }
  }),
  // ---- Blood Surge ----
  ModifierSynergizeHealMyGeneral: bloodSurge((r, card, m) => heal(r, card, myGeneral(r, card), m.amount!)),
  ModifierSynergizeDamageEnemyGeneral: bloodSurge((r, card, m) => damageEnemyGeneral(r, card, m)),
  ModifierSynergizeDamageEnemy: bloodSurge((r, card, m) => damageRandomEnemy(r, card, m.amount!, 'generals')),
  ModifierSynergizeApplyModifiersToGeneral: bloodSurge((r, card, m) => {
    for (const general of affected(r, card, m)) give(r, general, m.gives);
  }),
  ModifierSynergizeApplyModifiers: bloodSurge((r, card, m) => {
    for (const unit of myMinionsNearOrComing(r, card, m)) give(r, unit, m.gives);
  }),
  ModifierSynergizeApplyModifiersToWraithlings: bloodSurge((r, card, m) => {
    for (const unit of myMinionsNearOrComing(r, card, m).filter((u) => m.cards!.includes(u.id))) give(r, unit, m.gives);
  }),
  ModifierSynergizeTeleportRandomEnemy: bloodSurge((r, card) => {
    const enemies = allTiles(r.ctx).filter((at) => !samePlace(at, card)).map((at) => unitStillAt(r, at))
      .filter((unit) => unit !== undefined && unit.owner !== card.owner);
    if (enemies.length === 0) return;
    r.submit({ type: 'TeleportBehindUnitAction', source: enemies[r.randomInt(enemies.length)]!, behind: myGeneral(r, card) });
  }),
  ModifierSynergizeSpawnVanarToken: bloodSurge((r, card, m) => {
    const summon = m.summonOneOf![r.randomInt(m.summonOneOf!.length)]!; // picked before the tile
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon });
  }),
  ModifierOpeningGambitApplyModifiersToGeneral: openingGambit((r, card, m) => {
    for (const general of affected(r, card, m)) give(r, general, m.gives);
  }),
  ModifierOpeningGambitDamageEnemiesNearShadowCreep: openingGambit((r, card, m) => {
    const near = (unit: Card) => isMyCreep(tileAt(r, unit), card)
      || allTiles(r.ctx).some((at) => isAdjacent(unit, at) && isMyCreep(tileAt(r, at), card));
    for (const unit of enemyUnits(r, card).filter(near)) damage(r, card, unit, m.amount!);
  }),
  ModifierOpeningGambitBuffSelfByBattlePetsHandStats: openingGambit((r, card, m) => {
    const pets = r.state.players[card.owner!].hand.filter((i) => i !== null).map((i) => cardAt(r.state, i))
      .filter((held) => belongsTo(r.ctx, held, m.race!));
    const atk = pets.reduce((sum, pet) => sum + statsOf(r.ctx, pet).atk, 0);
    const maxHP = pets.reduce((sum, pet) => sum + statsOf(r.ctx, pet).maxHp, 0);
    applyModifier(r, card, { type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) } }); // as the original, without the zeros
  }),
  ModifierOpeningGambitSpawnEntityInEachCorner: openingGambit((r, card, m) => summonAmong(r, card, m.summon!, 4, corners(r.ctx))),
  OpeningGambitTeleportAllNearby: openingGambit((r, card) => {
    for (const unit of around(r, card)) r.submit({ type: 'RandomTeleportAction', player: card.owner!, source: unit });
  }),

  // ---- Dying Wish ----
  ModifierDyingWishSpawnEntity: dyingWish(summonNext),
  // Dagona takes the place of a minion, and gives back a fresh one like it when it dies.
  ModifierCustomSpawnOnOtherUnit: { activeIn: 'everywhere' }, // read by canSummonAt
  ModifierOpeningGambitDagona: openingGambit((r, card) => {
    const eaten = unitStillAt(r, card);
    if (!eaten || eaten === card) return;
    const wish = card.modifiers.find((m) => m.type === 'ModifierDyingWishDagona');
    if (wish) Object.assign(wish, { summon: eaten.id, summonWith: identityOf(r, eaten), summonFor: eaten.owner });
    r.submit({ type: 'RemoveAction', player: card.owner!, target: eaten });
  }),
  ModifierDyingWishDagona: dyingWish((r, card, m) => { if (m.summon !== undefined) summonBeside(r, card, m); }),
  ModifierDyingWishDrawWishCard: dyingWish((r, card, m) => putInHand(r, card, m.summonOneOf![r.randomInt(m.summonOneOf!.length)]!)), // Duskweaver
  // Nekomata: minions in your deck with a Dying Wish of their own.
  ModifierDyingWishDrawMinionsWithDyingWish: dyingWish((r, card, m) => {
    const wishful = r.state.players[card.owner!].deck.map((i) => cardAt(r.state, i))
      .filter((c) => c.kind === 'unit' && c.modifiers.some((held) => keywordOf(held) === 'dyingWish'));
    for (const minion of pickSome(r, wishful, m.count!)) r.submit({ type: 'DrawCardAction', player: card.owner!, target: minion });
  }),
  ModifierDyingWishPutCardInHand: dyingWish((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierDyingWishApplyModifiers: dyingWish(buffMyMinionsNear),
  ModifierDyingWishDamageEnemyGeneralHealGeneral: dyingWish((r, card, m) => {
    damageEnemyGeneral(r, card, m);
    healMyGeneral(r, card, m);
  }),
  ModifierDyingWishDispelAllEnemies: dyingWish((r, card) => {
    for (const unit of unitsOnBoard(r)) if (unit.owner !== card.owner && !unit.general) give(r, unit, [{ type: 'ModifierSilence' }]);
  }),
  ModifierDyingWishDrawCard: dyingWish(drawForMe),
  ModifierDyingWishDispelNearestEnemy: dyingWish((r, card) => {
    const distance = (unit: Card) => Math.abs(card.x - unit.x) + Math.abs(card.y - unit.y);
    const candidates = enemyUnits(r, card).filter((unit) => !unit.general && isActive(unit));
    const nearest = Math.min(...candidates.map(distance));
    for (const unit of pickSome(r, candidates.filter((u) => distance(u) === nearest), 1)) give(r, unit, [{ type: 'ModifierSilence' }]);
  }),
  ModifierDyingWishSpawnTileAnywhere: dyingWish((r, card, m) => summonTilesAmong(r, card, m.summon!, m.count ?? 1, everywhereElse(r, card))),
  ModifierDyingWishDrawRandomBattlePet: dyingWish((r, card, m) => putInHand(r, card, pickFromPool(r, m.summonFrom!))),
  // Inkhorn Gaze's: the pet goes to whoever cast it.
  ModifierInkhornGaze: dyingWish((r, _card, m) => r.submit({ type: 'PutCardInHandAction', player: m.summonFor!, summon: pickFromPool(r, m.summonFrom!) })),
  ModifierDyingWishReSpawnEntityAnywhere: dyingWish((r, card, m) => summonAmong(r, card, card.id, m.count ?? 1, everywhereElse(r, card))),
  ModifierDyingWishSpawnEntityAnywhere: dyingWish((r, card, m) => summonAmong(r, card, m.summon!, m.count ?? 1, everywhereElse(r, card))),
  ModifierDyingWishSpawnEntityInCorner: dyingWish((r, card, m) => summonAmong(r, card, m.summon!, 1, corners(r.ctx))),
  ModifierDyingWishSpawnEntityNearbyGeneral: dyingWish((r, card, m) => summonAmong(r, card, m.summon!, 1, aroundGeneral(r, card))),

  // ---- Attacking and moving ----
  ModifierMyAttackWatchBuffSelf: attacking(buffSelf),
  ModifierWildTahr: enemyAttacking((r, card, m) => give(r, card, m.gives)),
  // Scroll Bandit: any attack from behind, whether or not its Backstab is working. The spell changes hands: it isn't a copy.
  ModifierBackstabWatchStealSpellFromDeck: after('action', (r, card, _m, a) => {
    const target = targetOf(r, a);
    return a.type === 'AttackAction' && a.source === card.index && !!target && isBehind(card, target)
      && card.modifiers.some((m) => m.type === 'ModifierBackstab');
  })((r, card) => {
    const theirs = r.state.players[card.owner === 0 ? 1 : 0].deck.map((i) => cardAt(r.state, i)).filter((c) => c.kind === 'spell');
    for (const spell of pickSome(r, theirs, 1)) {
      r.submit({ type: 'RemoveCardFromDeckAction', target: spell, option: 'changingHands' });
      r.submit({ type: 'PutCardInHandAction', player: card.owner!, target: spell });
    }
  }),
  ModifierMyMinionAttackWatchHealGeneral: myMinionAttacking(healMyGeneral),
  ModifierMyAttackOrAttackedWatchDrawCard: attackingOrAttacked(drawForMe),
  ModifierMyMoveWatchApplyModifiers: moving(buffMyMinionsNear),
  ModifierMyMoveWatchDrawCard: moving(drawForMe),
  ModifierMyMoveWatchSpawnEntity: moving(playNext),
  ModifierMyAttackOrAttackedWatchSpawnMinionNearby: attackingOrAttacked(summonNext),
  ModifierMyAttackWatchSpawnMinionNearby: attacking(summonNext),
  ModifierMyAttackWatchBonusManaCrystal: attacking((r, card) => r.submit({ type: 'BonusManaCoreAction', player: card.owner!, source: card })), // Shivers
  // Letigress: unlike most, it doesn't plan together with others of its kind.
  ModifierMyGeneralAttackWatchSpawnEntity: myGeneralAttacking((r, card, m) => {
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summon! });
  }),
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
      for (const unit of around(r, from).filter((u) => u.owner === from.owner)) {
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
  // Iceshatter Gauntlet's: attacking a stunned minion kills it, and it can't strike back.
  ModifierShatteringHeart: {
    limit: 1,
    modify(r, card, _m, a) { if (shatters(r, card, a)) a.noStrikeback = true; },
    action(r, card, _m, a) { if (shatters(r, card, a)) r.submit({ type: 'KillAction', player: card.owner!, source: card, target: targetOf(r, a)! }); },
  },
  ModifierKillWatchRefreshExhaustion: killing((r, card) => r.submit({ type: 'RefreshExhaustionAction', source: card, target: card })),
  // Juggernaut's: picks all the tiles, then what hatches from each Egg.
  ModifierTakeDamageWatchJuggernaut: damaged((r, card, m, a) => {
    for (const to of pickSome(r, freeTilesAround(r, card), a.damage!)) {
      const summonWith = [{ type: 'ModifierEgg', summon: pickFromPool(r, m.summonFrom!) } as const];
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summon!, summonWith });
    }
  }),
  ModifierDealDamageWatchHatchEggs: dealingDamage((r, card) => {
    for (const unit of unitsOnBoard(r).filter((u) => u.owner === card.owner)) {
      const egg = unit.modifiers.find((m) => m.type === 'ModifierEgg' && !m.removed);
      if (egg) r.trigger(unit, egg, () => hatch(r, unit, egg));
    }
  }),
  // Psychic Conduit's: gives the unit back as the turn ends.
  // Doom: at the end of each of its owner's turns, a step closer.
  ModifierDoomed3: doom((r, card, m) => becomes(r, card, m, 'ModifierDoomed2')),
  ModifierDoomed2: doom((r, card, m) => { if (m.endTurnsElapsed > 1) becomes(r, card, m, 'ModifierDoomed'); }),
  ModifierDoomed: doom((r, card, m) => {
    if (m.endTurnsElapsed <= 1) return; // it came at the end of this same turn
    r.submit({ type: 'KillAction', player: card.owner!, source: enemyGeneral(r, card), target: card });
    removeModifier(r, card, m);
  }),
  ModifierEndTurnWatchSwapAllegiance: endOfTurn((r, card) => r.submit({ type: 'SwapUnitAllegianceAction', target: card })),
  ModifierEndTurnWatchRefreshArtifacts: endOfTurn((r, card) => {
    r.submit({ type: 'RefreshArtifactChargesAction', player: card.owner!, source: card, target: myGeneral(r, card) });
  }),
  ModifierEndEveryTurnWatchDamageOwner: endOfEveryTurn((r, card, m) => {
    r.submit({ type: 'DamageAction', player: card.owner!, source: card, target: myGeneral(r, card), amount: m.amount! });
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
  ModifierImmuneToAttacks: { limit: 1 }, // enforced by legality.ts
  ModifierCannotCastSpellsByCost: {}, // likewise, for Magesworn
  ModifierImmuneToAttacksByMinions: { limit: 1 }, // likewise
  ModifierImmuneToDamageByGeneral: {
    limit: 1,
    modify(r, card, _m, action) {
      if (action.type === 'AttackAction' && action.target === card.index && sourceOf(r, action)?.general) action.multiplier = 0;
    },
  },
  ModifierImmuneToDamageFromMinionsAndGenerals: { // including what their Opening Gambits target
    limit: 1,
    modify(r, card, _m, action) {
      if (isDamage(action) && action.target === card.index && unitBehind(r, sourceOf(r, action))) action.multiplier = 0;
    },
  },

  // ---- Deaths, healing, cards and spells ----
  ModifierDeathWatchDamageEnemyGeneral: unitDying((r, card, m) => {
    damageEnemyGeneral(r, card, m);
    healMyGeneral(r, card, m);
  }),
  ModifierDeathWatchSpawnEntity: unitDying(summonNext),
  ModifierSprigginDiesBuffSelf: unitDying((r, card, m, a) => { if (targetOf(r, a)!.id === m.card) buffSelf(r, card, m); }), // Glub
  ModifierFriendlyDeathWatchForBattlePetDrawCard: myUnitDying((r, card, m, action) => {
    const dead = targetOf(r, action)!;
    if (belongsTo(r.ctx, dead, m.race!) || m.cards?.includes(dead.id)) drawForMe(r, card, m);
  }),
  ModifierAnyDrawCardWatchBuffSelf: anyoneDrawing(buffSelf),
  ModifierHealWatchBuffGeneral: healing((r, card, m) => give(r, myGeneral(r, card), m.gives)),
  ModifierHealWatchBuffSelf: healing(buffSelf),
  ModifierHealWatchDamageRandomEnemy: healing((r, card, m) => damageRandomEnemy(r, card, m.amount!, 'generals')),
  ModifierHealWatchDamageNearbyEnemies: healing((r, card, m) => {
    for (const unit of enemiesAround(r, card)) damage(r, card, unit, m.amount!);
  }),
  ModifierHealWatchPutCardInHand: healing((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierOpponentDrawCardWatchGainKeyword: { sharesList: true, ...opponentDrawing(gainAbility) }, // Fate Watcher
  ModifierOpponentDrawCardWatchBuffSelf: opponentDrawing(buffSelf),
  ModifierOpponentDrawCardWatchDamageEnemyGeneral: opponentDrawing(damageEnemyGeneral),
  ModifierReplaceWatchBuffSelf: replacing(buffSelf),
  ModifierInquisitorKron: replacing((r, card, m) => {
    const prisoner = m.summonOneOf![r.randomInt(m.summonOneOf!.length)]!;
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: prisoner });
  }),
  ModifierReplaceWatchDamageEnemy: replacing((r, card, m) => damageRandomEnemy(r, card, m.amount!, 'generals')),
  ModifierSpellWatchApplyModifiers: castingSpell(buffSelf),
  // Catalyst Quillbeast: every minion, itself included, before the spell lands.
  ModifierSpellWatchDamageAllMinions: castingSpell((r, card, m) => {
    for (const unit of unitsOnBoard(r).filter((u) => !u.general)) damage(r, card, unit, m.amount!);
  }),
  ModifierSpellWatchBloodLeech: castingSpell((r, card, m) => {
    damageEnemyGeneral(r, card, m);
    healMyGeneral(r, card, m);
  }),
  ModifierSpellWatchBuffAlliesByRace: castingSpell((r, card, m) => {
    give(r, card, m.gives);
    for (const unit of unitsOnBoard(r)) {
      if (unit !== card && unit.owner === card.owner && belongsTo(r.ctx, unit, m.race!)) give(r, unit, m.gives);
    }
  }),
  ModifierSpellWatchSpawnEntity: castingSpell(summonNext),
  ModifierSpellWatchPutCardInHand: castingSpell((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierEnemySpellWatchBuffSelf: enemyCastingSpell(buffSelf),
  ModifierEnemySpellWatchPutCardInHand: enemyCastingSpell((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierEnemySpellWatchCopySpell: enemyCastingSpell((r, card, _m, a) => putInHand(r, card, targetOf(r, a)!.id)),
  ModifierDrawCardWatchCopySpell: after('action', (r, card, _m, a) => (
    a.type === 'DrawCardAction' && a.player === card.owner && targetOf(r, a)?.kind === 'spell'))((r, card, _m, a) => {
    r.submit({ type: 'PutCardInHandAction', player: card.owner!, target: cloneCard(r, targetOf(r, a)!, card.owner!) });
  }),
  // Whenever you make a Wraithling or Shadow Creep, makes the other there too. Any way of making one counts.
  ModifierNocturne: after('afterCleanup', (_r, card, _m, a) => PLAYS.has(a.type) && a.player === card.owner)((r, card, m, a) => {
    const made = targetOf(r, a)?.id;
    const other = made === m.cards![0] ? m.cards![1] : made === m.cards![1] ? m.cards![0] : undefined;
    if (other !== undefined) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: a.to!, summon: other });
  }),

  // ---- Summoning ----
  ModifierOpponentSummonWatchBuffSelf: opponentSummoning(buffSelf),
  // Rizen: an egg of itself, on a free tile next to it. Its eggs share one list of labels for what hatches,
  // as copies of one egg do, because the original gives them all the card data its ability holds.
  ModifierOpponentSummonWatchSummonEgg: opponentSummoning((r, card, m) => {
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) {
      // A cancelled choice rebuilds the game, and the labels stay with the ability: see restoreSnapshot().
      r.state.lists[m.index] ??= savedListOf(m);
      const egg: ModifierSpec = { type: 'ModifierEgg', summon: m.summon!, copyOf: { ends: 0, starts: 0, sourceCard: null, list: m.index } };
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: EGG, summonWith: [egg] });
    }
  }),
  // Phantasm: one of the minions in your hand, at random.
  ModifierOpponentSummonWatchDamageBuffMinionInHand: opponentSummoning((r, card, m) => {
    const minions = r.state.players[card.owner!].hand.filter((i) => i !== null).map((i) => cardAt(r.state, i)).filter((c) => c.kind === 'unit');
    for (const minion of pickSome(r, minions, 1)) give(r, minion, m.gives);
  }),
  ModifierOpponentSummonWatchDamageEnemyGeneral: opponentSummoning(damageEnemyGeneral),
  ModifierSummonWatchBuffSelf: summoning()(buffSelf),
  ModifierSummonWatchIfLowAttackSummonedBuffSelf: summoning((r, _c, m, a) => baseAtkOf(r.ctx, targetOf(r, a)!) <= m.amount!)(buffSelf), // Auroara
  ModifierSummonWatchByEntityBuffSelf: summoning(ofCard)(buffSelf),
  ModifierSummonWatchByRaceBuffSelf: summoning(ofRace)(buffSelf),
  ModifierSummonWatchByRaceDamageEnemyMinion: summoning(ofRace)((r, card, m) => damageRandomEnemy(r, card, m.amount!)),
  ModifierSummonWatchFromActionBarSpawnEntity: summoning(fromHand)(playNext),
  // Exhuming Sands: an Iron Dervish rises from it, unless the minion played is the one whose play brought the
  // sands. The original compares the cards behind the two steps.
  ModifierSandPortal: {
    attaching(r, _card, m) { m.broughtBy = r.rootCard()?.index ?? -1; },
    ...summoning((r, card, m, a) => fromHand(r, card, m, a) && a.target !== m.broughtBy)((r, card, m) => {
      if (!isBlocked(r, card)) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: card.x, y: card.y }, summon: m.summon! });
    }),
  },
  ModifierSummonWatchNearbyApplyModifiers: summoning(nearby)((r, _card, m, action) => give(r, targetOf(r, action)!, m.gives)),
  // Except for an egg it left behind itself, though by then it has left the board.
  ModifierSummonWatchDreadnaught: summoning((r, card, m, a) => ofCard(r, card, m, a) && a.source !== card.index)((r, _card, m, action) => (
    give(r, targetOf(r, action)!, m.gives))),
  // Cheaper for every minion either player has played from a hand, before it was made or since.
  ModifierAnySummonWatchFromActionBarApplyModifiersToSelf: {
    activated(r, card, m) {
      for (const played of r.state.minionsPlayed) if (played.card !== card.index) give(r, card, m.gives);
    },
    ...after('action', (r, card, _m, a) => a.type === 'PlayCardFromHandAction' && targetOf(r, a)?.kind === 'unit' && a.target !== card.index)((r, card, m) => (
      give(r, card, m.gives))),
  },

  // ---- Artifacts, decks and hands ----
  ModifierOpeningGambitDrawArtifactFromDeck: openingGambit((r, card, m) => {
    for (const artifact of pickFromDeck(r, card.owner!, 'artifact', m.count ?? 1)) r.submit({ type: 'DrawCardAction', player: card.owner!, target: artifact });
  }),
  ModifierOpeningGambitRefreshArtifacts: openingGambit((r, card) => {
    r.submit({ type: 'RefreshArtifactChargesAction', player: card.owner!, source: card, target: myGeneral(r, card) });
  }),
  ModifierOpeningGambitRemoveRandomArtifact: openingGambit((r, card) => {
    const general = enemyGeneral(r, card);
    if (wornArtifacts(r.state, general).length > 0) r.submit({ type: 'RemoveRandomArtifactAction', target: general });
  }),
  ModifierOpeningGambitRetrieveMostRecentSpell: openingGambit((r, card) => { // anyone's, Bloodbound Spells included
    const last = r.state.spellsCast.at(-1);
    if (last !== undefined) putInHand(r, card, cardAt(r.state, last).id);
  }),
  ModifierOpeningGambitRetrieveRandomSpell: openingGambit((r, card) => {
    const mine = r.state.spellsCast.map((i) => cardAt(r.state, i)).filter((spell) => spell.owner === card.owner);
    for (const spell of pickSome(r, mine, 1)) putInHand(r, card, spell.id);
  }),
  ModifierOpeningGambitMindwarp: openingGambit((r, card) => {
    const theirs = r.state.players[card.owner === 0 ? 1 : 0].hand.filter((i) => i !== null).map((i) => cardAt(r.state, i));
    for (const spell of pickSome(r, theirs.filter((c) => c.kind === 'spell'), 1)) putInHand(r, card, spell.id);
  }),
  ModifierOpeningGambitPutCardInOpponentHand: openingGambit((r, card, m) => {
    r.submit({ type: 'PutCardInHandAction', player: card.owner === 0 ? 1 : 0, summon: m.summon! });
  }),
  ModifierOpeningGambitSpawnCopiesOfEntityAnywhere: openingGambit((r, card, m) => (
    cloneOnto(r, card, pickSome(r, allTiles(r.ctx).filter((at) => !isBlocked(r, at)), m.count!)))),
  ModifierOpeningGambitSpawnCopiesOfEntityNearby: openingGambit((r, card, m) => (
    cloneOnto(r, card, pickSome(r, freeTilesAround(r, card), m.count!)))),
  ModifierSummonSelfOnReplace: { // by now it is back in the deck
    activeIn: ['hand', 'deck'],
    ...replacing((r, card, m, action) => {
      if (action.replaced !== card.index) return;
      const general = myGeneral(r, card);
      for (const to of pickSome(r, freeTilesAround(r, general), 1)) {
        r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, to, target: card });
        damage(r, card, general, m.amount!);
      }
    }),
  },
  ModifierDyingWishEquipArtifactFromDeck: dyingWish((r, card, m) => {
    const room = r.ctx.rules.maxArtifacts - wornArtifacts(r.state, myGeneral(r, card)).length;
    for (const artifact of pickFromDeck(r, card.owner!, 'artifact', Math.min(m.count!, room))) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: card.x, y: card.y }, target: artifact });
    }
  }),
  ModifierDyingWishSpawnUnitFromOpponentsDeck: dyingWish((r, card) => {
    const [stolen] = pickFromDeck(r, card.owner === 0 ? 1 : 0, 'unit', 1);
    if (!stolen) return;
    for (const to of pickSome(r, isBlocked(r, card) ? [] : [{ x: card.x, y: card.y }], 1)) {
      stolen.owner = card.owner;
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, target: stolen });
    }
  }),
  // The original doesn't count this one as having Dying Wish.
  ModifierDyingWishPutCardInHandClean: dying((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierUnseven: dyingWish((r, card) => {
    const held = r.state.players[card.owner!].hand.filter((i) => i !== null).map((i) => cardAt(r.state, i));
    for (const next of pickSome(r, held.filter((c) => c.modifiers.some((m) => keywordOf(m) === 'dyingWish')), 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: card.x, y: card.y }, target: next });
    }
  }),
  ModifierSpellDamageWatchPutCardInHand: after('action', (r, card, _m, a) => (
    (a.type === 'PlayCardFromHandAction' || a.type === 'PlaySignatureCardAction') && a.player === card.owner
    && targetOf(r, a)?.kind === 'spell' && a.damaging === true))((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierSpellWatchScientist: after('action', (r, card, _m, a) => {
    if (a.parent || a.player !== card.owner || a.aimedAt === undefined) return false;
    let root = targetOf(r, a)!;
    while (root.followUpOf !== undefined) root = cardAt(r.state, root.followUpOf);
    const unit = cardAt(r.state, a.aimedAt);
    return root.kind === 'spell' && unit.owner === card.owner && !unit.general;
  })(drawForMe),
  ModifierSummonWatchFromActionBarByOpeningGambitBuffSelf: summoning((r, card, m, a) => (
    fromHand(r, card, m, a) && hasOpeningGambit(r, targetOf(r, a)!)))(buffSelf),

  // ---- Every turn ----
  ModifierEndTurnWatchApplyModifiers: endOfTurn(buffMyMinionsNear),
  ModifierEndTurnWatchGainTempBuff: crystalArbiter(),
  ModifierEndTurnWatchDamageAllMinions: endOfTurn((r, card, m) => {
    for (const at of allTiles(r.ctx)) {
      const unit = unitStillAt(r, at);
      if (unit && unit !== card && !unit.general) damage(r, card, unit, m.amount!);
    }
  }),
  ModifierEndTurnWatchDamageNearbyEnemy: endOfTurn((r, card, m) => {
    for (const unit of enemiesAround(r, card)) if (!unit.general) damage(r, card, unit, m.amount!);
  }),
  // Eternity Painter. The original adds how tired each enemy was to the one card its ability names, so all
  // it ever paints get the whole list, and are as tired as the first was.
  ModifierEndTurnWatchTransformNearbyEnemies: endOfTurn((r, card, m) => {
    const labels = r.state.lists[m.index] ??= savedListOf(m);
    const painted: Card[] = [];
    for (const unit of enemiesAround(r, card).filter((u) => !u.general)) {
      const label: ModifierSpec = { type: 'ModifierTransformed', exhaustion: { exhausted: unit.exhausted, movesMade: unit.movesMade, attacksMade: unit.attacksMade } };
      r.submit({ type: 'RemoveAction', player: card.owner!, target: unit });
      labels.push(label);
      for (const earlier of painted) earlier.unattached.push(label);
      const target = createCard(r, m.summon!, unit.owner!, labels as ModifierSpec[]);
      painted.push(target);
      r.submit({ type: 'PlayCardAsTransformAction', player: unit.owner!, to: { x: unit.x, y: unit.y }, target });
    }
  }),
  ModifierEndTurnWatchHealNearby: endOfTurn((r, card, m) => {
    for (const unit of around(r, card)) if (unit.owner === card.owner && !unit.general) heal(r, card, unit, m.amount!);
  }),
  ModifierEndTurnWatchSpawnEgg: endOfTurn(summonNext),
  ModifierEndTurnWatchSpawnRandomEntity: endOfTurn(summonNext),
  ModifierEndTurnWatchSpawnTile: endOfTurn(playNext),
  ModifierGrow: growing(buffSelf),
  ModifierGrowPermanent: growing((r, card, m) => give(r, card, m.gives)), // outlives what caused it
  ModifierGrowOnBothTurns: {}, // read by Grow
  ModifierEndTurnWatchApplyModifiersRandomly: endOfTurn((r, card, m) => {
    for (const unit of pickSome(r, myMinionsNear(r, card, m), m.count ?? 1)) give(r, unit, m.gives);
  }),
  ModifierStartTurnWatchSummonDervish: startOfTurn(playNext),
  // Wasteland Wraith: every enemy minion, then itself.
  ModifierStartTurnWatchDestroySelfAndEnemies: startOfTurn((r, card) => {
    for (const unit of enemyUnits(r, card).filter((u) => !u.general)) r.submit({ type: 'KillAction', player: card.owner!, source: card, target: unit });
    r.submit({ type: 'KillAction', player: card.owner!, source: card, target: card });
  }),
  // Lavastorm Obelysk: rightwards, then leftwards, with no source. The original spells the flag for
  // generals two ways, so they are always spared.
  ModifierStartTurnWatchDamageEnemiesInRow: startOfTurn((r, card, m) => {
    const { columns } = r.ctx.rules.board;
    const right = Array.from({ length: columns - card.x - 1 }, (_, i) => card.x + 1 + i);
    const left = Array.from({ length: card.x }, (_, i) => card.x - 1 - i);
    for (const x of [...right, ...left]) {
      const unit = unitStillAt(r, { x, y: card.y });
      if (unit && unit.owner !== card.owner && !unit.general) r.submit({ type: 'DamageAction', player: card.owner!, target: unit, amount: m.amount! });
    }
  }),
  ModifierStartTurnWatchBounceToActionBar: {
    limit: 1,
    ...startOfTurn((r, card) => { if (isActive(card)) returnToHand(r, card); }),
  },
  ModifierStartTurnWatchDamageEnemyGeneralBuffSelf: startOfTurn((r, card, m) => {
    damageEnemyGeneral(r, card, m);
    buffSelf(r, card, m);
  }),
  ModifierStartTurnWatchDamageMyGeneral: startOfTurn(damageMyGeneral),
  ModifierStartTurnWatchDamageRandom: startOfTurn((r, card, m) => { // anyone, itself included
    for (const unit of pickSome(r, unitsOnBoard(r), 1)) damage(r, card, unit, m.amount!);
  }),

  // ---- Standing in the right place ----
  ModifierSituationalBuffSelfIfSpriggin: whileThere((r, _card, m) => unitsOnBoard(r).some((u) => u.id === m.card && !isDoomed(r, u))), // Moro
  ModifierBandingAttack: whileThere(besideMyGeneral),
  ModifierBandingApplyModifiers: whileThere(besideMyGeneral),
  ModifierBandingRanged: whileThere(besideMyGeneral),

  // ---- Tiles ----
  // Hallowed Ground: heals your unit on it as your turn ends. The heal is whoever's turn it is.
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
  // Eternal Heart: nothing kills it, but it is left with 1 health once the blow is over.
  ModifierEternalHeart: {
    limit: 1,
    refuses(r, _card, m) {
      m.savedFrom = r.executing?.index;
      return true;
    },
    afterCleanup(r, card, m, a) {
      if (a.index === m.savedFrom) r.submit({ type: 'SetDamageAction', player: card.owner!, target: card, amount: statsOf(r.ctx, card).maxHp - 1 });
    },
  },
  // Superior Mirage: gone before the blow lands. Other attacks, such as a Blast's, only go unanswered.
  ModifierMirage: {
    removable: false,
    before(r, card, _m, a) {
      if (a.type !== 'AttackAction' || a.target !== card.index) return;
      a.noStrikeback = true;
      if (!a.parent && isActive(card)) r.submit({ type: 'RemoveAction', player: card.owner!, target: card, immediate: true });
    },
  },
  PlayerModifierSummonWatchIfFlyingDrawFlyingMinion: {
    activeIn: 'everywhere',
    removable: false,
    action(r, card, m, a) {
      const unit = targetOf(r, a);
      if (a.type !== 'PlayCardFromHandAction' || a.player !== card.owner || unit?.kind !== 'unit' || unit.index === m.sourceCard || !flies(unit)) return;
      const flyers = r.state.players[card.owner!].deck.map((i) => cardAt(r.state, i)).filter((c) => c.kind === 'unit' && flies(c));
      for (const target of pickSome(r, flyers, 1)) r.submit({ type: 'DrawCardAction', player: card.owner!, target, immediate: true });
    },
  },
  ModifierHallowedGround: endOfTurn((r, card, m) => {
    const unit = unitStillAt(r, card);
    if (unit?.owner === card.owner) healSelf(r, unit, m.amount!, card);
  }),
  ModifierHallowedGroundBuff: {}, // an aura that marks the unit on it
  ModifierPrimalTile: {}, // Primal Flourish: an aura that gives Grow
  ModifierPrimalProtection: {}, // marks the minion on it

  // ---- Opening Gambits and a Dying Wish from Bloodborn and Ancient Bonds ----
  ModifierOpeningGambitEquipArtifact: openingGambit((r, card, m) => {
    r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: card.x, y: card.y }, summon: m.summon! });
  }),
  // One for each minion of the tribe its owner has played from a hand, on free tiles anywhere.
  ModifierOpeningGambitSirocco: openingGambit((r, card, m) => {
    const played = r.state.minionsPlayed.filter(({ card: i, player }) => (
      player === card.owner && i !== card.index && belongsTo(r.ctx, cardAt(r.state, i), m.race!)));
    for (const to of pickSome(r, allTiles(r.ctx).filter((at) => !isBlocked(r, at)), played.length)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summon! });
    }
  }),
  // Dispels every other unit and takes the artifacts off both generals. The original asks for every
  // targetable card in play, and no tile can be targeted.
  ModifierOpeningGambitGoleminate: openingGambit((r, card) => {
    for (const unit of unitsOnBoard(r).filter((u) => u !== card && isActive(u))) {
      give(r, unit, [{ type: 'ModifierSilence' }]);
      if (unit.general) r.submit({ type: 'RemoveArtifactsAction', target: unit });
    }
  }),
  // Your dead minions of the tribe, latest first, as many as there are free tiles around it.
  ModifierOpeningGambitDeathKnell: openingGambit((r, card, m) => {
    const dead = r.fallenMinions(card.owner!).filter((c) => belongsTo(r.ctx, c, m.race!));
    dead.forEach((_, i) => r.randomInt(i + 1)); // shuffled and forgotten, as by Zurael
    pickSome(r, freeTilesAround(r, card), dead.length).forEach((to, i) => {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: dead[i]!.id });
    });
  }),
  ModifierDyingWishTransformRandomMinion: dyingWish((r, card, m) => {
    const mine = unitsOnBoard(r).filter((u) => u !== card && isActive(u) && !u.general && !isDoomed(r, u) && u.owner === card.owner);
    for (const unit of pickSome(r, mine, 1)) {
      const { exhausted, movesMade, attacksMade } = unit;
      r.submit({ type: 'RemoveAction', player: card.owner!, target: unit });
      r.submit({
        type: 'PlayCardAsTransformAction', player: card.owner!, to: { x: unit.x, y: unit.y }, summon: m.summon!,
        summonWith: [{ type: 'ModifierTransformed', exhaustion: { exhausted, movesMade, attacksMade } }],
      });
    }
  }),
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
  ModifierInfiltrate: whileThere((r, card) => { // the opponent's half, without the middle column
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
        r.submit({ type: 'SwapGeneralAction', source: general, target: heir });
      });
    },
  },

  // ---- Given by spells ----
  PlayerModifierMyDeathwatchDrawCard: {
    activeIn: 'everywhere',
    removable: false,
    ...after('afterCleanup', (r, card, _m, a) => {
      const dead = targetOf(r, a);
      return a.type === 'DieAction' && dead?.kind === 'unit' && dead.owner === card.owner && dead !== card;
    })(drawForMe),
  },
  PlayerModifierEndTurnRespawnEntityWithBuff: {
    activeIn: 'everywhere',
    removable: false,
    endTurn(r, card, m) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: m.at!, summon: m.summon!, summonWith: m.summonWith ?? [] });
    },
  },
  PlayerModifierEndTurnRespawnEntityAnywhere: {
    activeIn: 'everywhere',
    removable: false,
    endTurn(r, card, m) {
      const free = allTiles(r.ctx).filter((at) => !isBlocked(r, at));
      if (free.length === 0) return;
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: free[r.randomInt(free.length)]!, summon: m.summon!, summonWith: m.summonWith ?? [] });
    },
  },
  PlayerModiferCanSummonAnywhere: { activeIn: 'everywhere', removable: false }, // an aura. (The original's spelling)
  ModifierCannotStrikeback: {
    modify(_r, card, _m, action) { if (action.type === 'AttackAction' && action.target === card.index) action.noStrikeback = true; },
  },
  ModifierCannotAttackGeneral: {}, // enforced by legality.ts
  ModifierDyingWishDamageNearbyAllies: dyingWish((r, card, m) => {
    for (const unit of around(r, card)) if (unit.owner === card.owner) damage(r, card, unit, m.amount!);
  }),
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
  ModifierTakesDoubleDamage: {
    modify(_r, card, _m, action) {
      if (isDamage(action) && action.target === card.index) action.multiplier = (action.multiplier ?? 1) * 2;
    },
  },
  PlayerModifierSpellDamageModifier: {
    activeIn: 'everywhere',
    removable: false,
    modify(r, card, m, action) {
      if (isSpellDamage(r, action) && action.player === card.owner) action.bonus = (action.bonus ?? 0) + m.amount!;
    },
  },
  PlayerModifierPreventSpellDamage: { activeIn: 'everywhere', removable: false, limit: 1 }, // an aura
  ModifierImmuneToSpellDamage: {
    limit: 1,
    modify(r, card, _m, action) {
      if (isSpellDamage(r, action) && action.target === card.index && sourceOf(r, action)?.kind === 'spell') action.multiplier = 0;
    },
  },
  ModifierStackingShadowsBonusDamage: {}, // read by creepDamage()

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
  ModifierMyHealWatchAnywhereBuffSelf: {
    activeIn: ['hand', 'deck', 'board'],
    activated(r, card, m) { for (let i = 0; i < r.state.heals[card.owner!]; i += 1) buffSelf(r, card, m); },
    ...after('afterCleanup', (_r, card, _m, a) => a.type === 'HealAction' && a.player === card.owner && (a.healed ?? 0) > 0)(buffSelf),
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
  ModifierDeathWatchDrawToXCards: { // once for everything a single action brings about
    sharesList: true,
    ...unitDying((r, card, m, action) => {
      const done = listOf(r, m);
      const root = action.root ?? action.index;
      if (done.includes(root)) return;
      r.submit({ type: 'DrawToXCardsAction', player: card.owner!, amount: m.amount! });
      done.push(root);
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
  ModifierDyingWishBonusManaCrystal: dyingWish((r, card, m) => r.submit({
    type: 'BonusManaCoreAction', player: m.affects?.[0] === 'opponent' ? (card.owner === 0 ? 1 : 0) : card.owner!, source: card,
  })),
  ModifierDyingWishDamageNearbyEnemies: dyingWish((r, card, m) => {
    for (const unit of enemiesAround(r, card)) damage(r, card, unit, m.amount!);
  }),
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
  ModifierOpeningGambitChangeSignatureCard: openingGambit((r, card, m) => {
    const general = myGeneral(r, card);
    general.spell = m.card!; // what a card in play makes of it still comes first
    r.submit({ type: 'GenerateSignatureCardAction', player: card.owner!, spell: spellOf(r.ctx, general) });
  }),
  ModifierOpeningGambitRefreshSignatureCard: openingGambit((r, card) => {
    if (spellOf(r.ctx, myGeneral(r, card)) !== undefined) r.submit({ type: 'ActivateSignatureCardAction', player: card.owner! });
  }),
  ModifierOpeningGambitGrandmasterVariax: openingGambit((r, card, m) => {
    const general = myGeneral(r, card);
    general.spell = m.spells![general.id] ?? m.spells![0]!;
    r.submit({ type: 'GenerateSignatureCardAction', player: card.owner! });
  }),
  ModifierOpeningGambitLifeGive: openingGambit((r, card) => {
    const theirs = r.state.turn - (r.state.current === card.owner ? 1 : 0);
    const dead = (r.state.fallenByCause[theirs] ?? []).map((i) => cardAt(r.state, i)).filter((c) => c.removed && c.owner === card.owner);
    dead.forEach((_, i) => r.randomInt(i + 1)); // the original shuffles them, then forgets the result
    pickSome(r, allTiles(r.ctx).filter((at) => !isBlocked(r, at)), dead.length).forEach((to, i) => (
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: dead[i]!.id })));
  }),
  ModifierOpeningGambitSpawnVanarTokensAroundGeneral: openingGambit((r, card, m) => {
    for (const to of pickSome(r, freeTilesAround(r, enemyGeneral(r, card)), 8)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: m.summonOneOf![r.randomInt(m.summonOneOf!.length)]! });
    }
  }),
  ModifierStartTurnWatchSwapStats: startOfTurn((r, card) => {
    card.damage = 0;
    const { atk, hp } = statsOf(r.ctx, card, false);
    applyModifier(r, card, { type: 'Modifier', buffs: { atk: hp, maxHP: atk }, absolute: ['atk', 'maxHP'] });
  }),
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;

const NEUTRAL = 100;
const FREE: ModifierSpec = { type: 'ModifierManaCostChange', buffs: { manaCost: 0 }, absolute: ['manaCost'] };
/** Whether this has just come true. It stays true once it is. */
function wishesGranted(r: Resolver, card: Card, m: Modifier): boolean {
  if (m.used) return false;
  const cast = new Set(r.state.spellsCast.map((i) => cardAt(r.state, i)).filter((spell) => spell.owner === card.owner).map((spell) => spell.id));
  m.used = m.cards!.every((id) => cast.has(id));
  return m.used;
}

/** The unit responsible for something: itself, or the one whose Opening Gambit a spell carries out. */
function unitBehind(r: Resolver, source: Card | null): Card | null {
  if (source?.kind === 'unit') return source;
  return source?.followUpOf === undefined ? null : unitBehind(r, cardAt(r.state, source.followUpOf));
}
