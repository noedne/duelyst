// Abilities of the form "when this happens, do that". Each entry names when and what, so
// most are one line. Anything with rules of its own is in modifiers.ts.
// when.ts and what.ts have the parts they are made of.

import type { Card, Modifier, ModifierSpec, ModifierType } from './types.ts';
import type { Resolver } from './resolver.ts';
import { coveredBy, targetOf, type ModifierBehaviour } from './behaviour.ts';
import { allTiles, baseAtkOf, boardCards, cardAt, EGG, definitionOf, has, isActive, belongsTo, samePlace, spellOf, statsOf } from './queries.ts';
import { freeTilesAround, freeTilesAroundWithout, pickSome } from './spawning.ts';
import { PLAYS } from './plays.ts';
import { shareKeywords } from './sharing.ts';
import { applyModifier, listOf, removeModifier, savedListOf } from './lifecycle.ts';
import { allUnits, cloneCard, cloneUnit, createCard, isBlocked, isDoomed, queuedUnitAt, unitStillAt, unitsOnBoard } from './board.ts';
import {
  type Test, after, openingGambit, endOfTurn, endOfEveryTurn, startOfTurn, growing, myGeneralDamaged, anyoneDrawing, myUnitDying, bloodSurge,
  unitDying, healing, replacing, opponentDrawing, castingSpell, enemyCastingSpell, opponentSummoning, summoning, ofRace, ofCard, fromHand, nearby,
  whileThere, besideMyGeneral, bond,
} from './when.ts';
import {
  type TurnRun, myGeneral, enemyGeneral, damage, heal, draw, give, damageRandomEnemy, putInHand, returnToHand, healSelf, unitsAround, enemiesAround,
  myMinionsNear, enemyUnits, ofItsTribe, eggFrom, takePlaceOf, friendsOf, buffSelf, buffMyMinionsNear, damageMyGeneral, damageEnemyGeneral,
  healMyGeneral, drawForMe, summonNext, playNext, affected, gainAbility, keywordOf, MECH,
} from './what.ts';
import { GAMBITS } from './gambits.ts';
import { WISHES } from './wishes.ts';
import { COMBAT } from './combat.ts';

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

/** What a minion had from its general's emblem, and loses as it becomes the general. */
const FROM_EMBLEMS: ReadonlySet<ModifierType> = new Set(['ModifierQuestBuffAbyssian', 'ModifierQuestBuffNeutral', 'ModifierQuestBuffVanar']);
const flies = (card: Card) => card.modifiers.some((m) => m.type === 'ModifierFlying' || m.type === 'ModifierBandedFlying');
const doom = (run: TurnRun): ModifierBehaviour => ({ removable: false, limit: 1, ...endOfTurn(run) });
const becomes = (r: Resolver, card: Card, modifier: Modifier, type: ModifierType) => {
  applyModifier(r, card, { type });
  removeModifier(r, card, modifier);
};
/** As `myMinionsNear`, tile by tile, but a free tile counts the first unit queued to arrive there. */
const myMinionsNearOrComing = (r: Resolver, card: Card, { radius = 1, withSelf }: Modifier): Card[] => allTiles(r.ctx)
  .filter((at) => Math.abs(at.x - card.x) <= radius && Math.abs(at.y - card.y) <= radius && (withSelf || !samePlace(at, card)))
  .map((at) => unitStillAt(r, at) ?? queuedUnitAt(r, at))
  .filter((unit): unit is Card => unit !== undefined && unit.owner === card.owner && !unit.general);
/** Silently summons around a point. The original puts up to eight free tiles in a random order, then picks among those. */
const summonAround = (r: Resolver, card: Card, centre: Card, { summon, count = 1 }: Modifier) => {
  for (const to of pickSome(r, pickSome(r, freeTilesAround(r, centre), 8), count)) {
    r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: summon! });
  }
};
const healAndHurtGenerals = (r: Resolver, card: Card, amount: number) => {
  heal(r, card, myGeneral(r, card), amount);
  damage(r, card, enemyGeneral(r, card), amount);
};
const ARCANYST = 2;
const playedFromHandBeside: Test = (r, card, m, a) => fromHand(r, card, m, a) && !samePlace(card, targetOf(r, a)!);
/** A second choice counts as well, unless the minion has been dispelled or the card says otherwise. */
const hasOpeningGambit = (r: Resolver, card: Card): boolean => {
  const definition = definitionOf(r.ctx, card.id);
  return card.modifiers.some((m) => keywordOf(m) === 'openingGambit')
    || ('followUp' in definition && definition.followUp !== undefined && !('notOpeningGambit' in definition)
      && !card.modifiers.some((m) => m.type === 'ModifierSilence'));
};
const buffMyGeneral: TurnRun = (r, card, m) => {
  for (const spec of m.gives ?? []) applyModifier(r, myGeneral(r, card), spec, m);
};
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
  ModifierMechazorWatchPutMechazorInHand: after('action', (r, card, m, a) => {
    const played = a.player === card.owner && a.type.startsWith('PlayCard') ? targetOf(r, a)?.id : undefined;
    return played === m.card || (played === m.summon && a.type === 'PlayCardFromHandAction');
  })((r, card, m) => putInHand(r, card, m.summon!)),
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
  // Doom: at the end of each of its owner's turns, a step closer.
  ModifierDoomed3: doom((r, card, m) => becomes(r, card, m, 'ModifierDoomed2')),
  ModifierDoomed2: doom((r, card, m) => { if (m.endTurnsElapsed > 1) becomes(r, card, m, 'ModifierDoomed'); }),
  ModifierDoomed: doom((r, card, m) => {
    if (m.endTurnsElapsed <= 1) return; // it came at the end of this same turn
    r.submit({ type: 'KillAction', player: card.owner!, source: enemyGeneral(r, card), target: card });
    removeModifier(r, card, m);
  }),
  // Psychic Conduit's: gives the unit back as the turn ends.
  ModifierEndTurnWatchSwapAllegiance: endOfTurn((r, card) => r.submit({ type: 'SwapUnitAllegianceAction', target: card })),
  ModifierEndTurnWatchRefreshArtifacts: endOfTurn((r, card) => {
    r.submit({ type: 'RefreshArtifactChargesAction', player: card.owner!, source: card, target: myGeneral(r, card) });
  }),
  ModifierEndEveryTurnWatchDamageOwner: endOfEveryTurn((r, card, m) => {
    r.submit({ type: 'DamageAction', player: card.owner!, source: card, target: myGeneral(r, card), amount: m.amount! });
  }),
  ModifierCannotCastSpellsByCost: {}, // likewise, for Magesworn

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
    for (const unit of allUnits(r).filter((u) => !u.general)) damage(r, card, unit, m.amount!);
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
  // Rizen: an egg of itself, on a free tile next to it.
  ModifierOpponentSummonWatchSummonEgg: opponentSummoning((r, card, m) => {
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: EGG, summonWith: [eggFrom(r, m)] });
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
    for (const unit of unitsAround(r, card)) if (unit.owner === card.owner && !unit.general) heal(r, card, unit, m.amount!);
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
  // Hallowed Ground: heals your unit on it as your turn ends. The heal is whoever's turn it is.
  ModifierHallowedGround: endOfTurn((r, card, m) => {
    const unit = unitStillAt(r, card);
    if (unit?.owner === card.owner) healSelf(r, unit, m.amount!, card);
  }),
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
  ModifierStartTurnWatchSwapStats: startOfTurn((r, card) => {
    card.damage = 0;
    const { atk, hp } = statsOf(r.ctx, card, false);
    applyModifier(r, card, { type: 'Modifier', buffs: { atk: hp, maxHP: atk }, absolute: ['atk', 'maxHP'] });
  }),

  // ---- Wartech: Blood Surge ----
  ModifierSynergizeBuffSelf: bloodSurge(buffSelf),
  ModifierSynergizePutCardInHand: bloodSurge((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierSynergizeSummonMinionNearby: bloodSurge((r, card, m) => summonAround(r, card, card, m)),
  ModifierSynergizeSummonMinionNearGeneral: bloodSurge((r, card, m) => summonAround(r, card, myGeneral(r, card), m)),
  ModifierSynergizeDamageClosestEnemy: bloodSurge((r, card, m) => {
    const distance = (unit: Card) => Math.abs(card.x - unit.x) + Math.abs(card.y - unit.y);
    const enemies = enemyUnits(r, card).filter(isActive);
    const nearest = Math.min(...enemies.map(distance));
    for (const unit of pickSome(r, enemies.filter((u) => distance(u) === nearest), 1)) damage(r, card, unit, m.amount!);
  }),
  ModifierSynergizeRazorArchitect: bloodSurge((r, card) => { // Hydrogarm
    for (const unit of enemyUnits(r, card).filter((u) => u.y === card.y && !u.general)) {
      damage(r, card, unit, 1);
      give(r, unit, [{ type: 'ModifierStunnedVanar' }]);
    }
  }),
  ModifierSynergizeDrawBloodboundSpell: bloodSurge((r, card) => {
    const spell = spellOf(r.ctx, myGeneral(r, card));
    if (spell !== undefined) putInHand(r, card, spell);
  }),

  // ---- Wartech: Mechs ----
  ModifierSituationalBuffSelfIfHaveMech: whileThere((r, card) => friendsOf(r, card).some((unit) => belongsTo(r.ctx, unit, MECH))),
  // Project Omega: for every one summoned, before it was made or since.
  ModifierSummonWatchAnywhereByRaceBuffSelf: {
    activeIn: ['hand', 'deck', 'board'],
    activated(r, card, m) {
      for (const _summoned of ofItsTribe(r, card, m, r.state.unitsSummoned)) buffSelf(r, card, m);
    },
    ...summoning(ofRace)(buffSelf),
  },
  // Echo Deliverant: beside the one summoned. A copy isn't copied again.
  ModifierSummonWatchByRaceSummonCopy: summoning((r, card, m, a) => ofRace(r, card, m, a) && a.trigger !== 'ModifierSummonWatchByRaceSummonCopy')((r, card, _m, a) => {
    const unit = targetOf(r, a)!;
    for (const to of pickSome(r, freeTilesAround(r, unit), 1)) {
      r.submit({ type: 'CloneEntityAction', player: card.owner!, source: unit, to, target: cloneUnit(r, unit, card.owner!) });
    }
  }),
  ModifierSummonWatchFromActionBarByRaceBothPlayersDraw: summoning((r, card, m, a) => fromHand(r, card, m, a) && ofRace(r, card, m, a))((r, card) => {
    draw(r, card.owner);
    draw(r, card.owner === 0 ? 1 : 0);
  }),
  ModifierSummonWatchMechsShareKeywords: {
    activated(r, card) { shareKeywords(r, card, MECH); },
    ...summoning((r, _c, _m, a) => belongsTo(r.ctx, targetOf(r, a)!, MECH))((r, card) => shareKeywords(r, card, MECH)),
  },

  // ---- Wartech: Build ----
  ModifierSummonWatchNearbyTransform: summoning(nearby)((r, card, m, a) => takePlaceOf(r, card, m, targetOf(r, a)!)), // Ironcliffe Monument

  // ---- Wartech: the rest ----
  ModifierSummonWatchNearbyApplyModifiersToBoth: summoning(nearby)((r, card, m, a) => {
    give(r, card, m.gives);
    give(r, targetOf(r, a)!, m.gives);
  }),
  ModifierSituationalBuffSelfIfFullHealth: whileThere((r, card) => {
    const { hp, maxHp } = statsOf(r.ctx, card);
    return hp === maxHp;
  }),
  ModifierDeathWatchBuffMinionsInHand: unitDying((r, card, m) => { // Stygian Observer
    for (const i of r.state.players[card.owner!].hand) if (i !== null && cardAt(r.state, i).kind === 'unit') give(r, cardAt(r.state, i), m.gives);
  }),
  ModifierDeathWatchFriendlyMinionSwapAllegiance: unitDying((r, card, _m, a) => { // Capricious Marauder
    if (targetOf(r, a)!.owner === card.owner) r.submit({ type: 'SwapUnitAllegianceAction', target: card });
  }),

  // ---- Reliquarian's relics ----
  ModifierForgedArtifactDescription: { removable: false, limit: 1 }, // only says what the relic does
  ModifierDeathWatchSpawnRandomDemon: unitDying(summonNext), // Gate to the Undervault
  // Denadoro, read by ModifierInfiltrate.
  ModifierProvidesAlwaysInfiltrated: {},
  ModifierAlwaysInfiltrated: {},
  ModifierAuraAboveAndBelow: {}, // Sunbond Pavise: an aura
  ModifierSpellWatchDrawCard: castingSpell(drawForMe),
  ModifierStartTurnWatchApplyTempArtifactModifier: { // Iris Barrier
    activated(r, card, m) { if (r.state.current === card.owner) buffMyGeneral(r, card, m); },
    ...startOfTurn((r, card, m) => buffMyGeneral(r, card, m)),
  },
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
