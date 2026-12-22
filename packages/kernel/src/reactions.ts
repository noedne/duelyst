// Abilities that answer what players do with their cards, and deaths and healing. As in watchers.ts.

import type { Card, Modifier, ModifierType } from './types.ts';
import type { Resolver } from './resolver.ts';
import { targetOf, type ModifierBehaviour } from './behaviour.ts';
import { allTiles, baseAtkOf, cardAt, EGG, definitionOf, isActive, belongsTo, samePlace, spellOf } from './queries.ts';
import { freeTilesAround, pickSome } from './spawning.ts';
import { PLAYS } from './plays.ts';
import { shareKeywords } from './sharing.ts';
import { listOf } from './lifecycle.ts';
import { allUnits, cloneCard, cloneUnit, isBlocked, queuedUnitAt, unitStillAt, unitsOnBoard } from './board.ts';
import {
  after, anyoneDrawing, myUnitDying, bloodSurge, unitDying, healing, replacing, opponentDrawing, castingSpell, enemyCastingSpell, opponentSummoning,
  summoning, ofRace, ofCard, fromHand, nearby,
} from './when.ts';
import {
  myGeneral, damage, heal, draw, give, damageRandomEnemy, putInHand, enemiesAround, enemyUnits, ofItsTribe, eggFrom, takePlaceOf, buffSelf,
  damageEnemyGeneral, healMyGeneral, drawForMe, summonNext, playNext, affected, gainAbility, keywordOf, MECH,
} from './what.ts';

const flies = (card: Card) => card.modifiers.some((m) => m.type === 'ModifierFlying' || m.type === 'ModifierBandedFlying');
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
/** A second choice counts as well, unless the minion has been dispelled or the card says otherwise. */
const hasOpeningGambit = (r: Resolver, card: Card): boolean => {
  const definition = definitionOf(r.ctx, card.id);
  return card.modifiers.some((m) => keywordOf(m) === 'openingGambit')
    || ('followUp' in definition && definition.followUp !== undefined && !('notOpeningGambit' in definition)
      && !card.modifiers.some((m) => m.type === 'ModifierSilence'));
};

export const REACTIONS = {
  // ---- Summoning ----
  ModifierMechazorWatchPutMechazorInHand: after('action', (r, card, m, a) => {
    const played = a.player === card.owner && a.type.startsWith('PlayCard') ? targetOf(r, a)?.id : undefined;
    return played === m.card || (played === m.summon && a.type === 'PlayCardFromHandAction');
  })((r, card, m) => putInHand(r, card, m.summon!)),
  // Whenever you make a Wraithling or Shadow Creep, makes the other there too. Any way of making one counts.
  ModifierNocturne: after('afterCleanup', (_r, card, _m, a) => PLAYS.has(a.type) && a.player === card.owner)((r, card, m, a) => {
    const made = targetOf(r, a)?.id;
    const other = made === m.cards![0] ? m.cards![1] : made === m.cards![1] ? m.cards![0] : undefined;
    if (other !== undefined) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: a.to!, summon: other });
  }),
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
  ModifierSummonWatchFromActionBarByOpeningGambitBuffSelf: summoning((r, card, m, a) => (
    fromHand(r, card, m, a) && hasOpeningGambit(r, targetOf(r, a)!)))(buffSelf),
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
  // Project Omega: for every one summoned, before it was made or since.
  ModifierSummonWatchAnywhereByRaceBuffSelf: {
    activeIn: ['hand', 'deck', 'board'],
    activated(r, card, m) {
      for (const _summoned of ofItsTribe(r, card, m, r.state.unitsSummoned)) buffSelf(r, card, m);
    },
    ...summoning(ofRace)(buffSelf),
  },
  // Echo Deliverant: beside the one summoned. A copy isn't copied again.
  ModifierSummonWatchByRaceSummonCopy: summoning((r, card, m, a) => (
    ofRace(r, card, m, a) && a.trigger !== 'ModifierSummonWatchByRaceSummonCopy'))((r, card, _m, a) => {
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
  ModifierSummonWatchNearbyTransform: summoning(nearby)((r, card, m, a) => takePlaceOf(r, card, m, targetOf(r, a)!)), // Ironcliffe Monument
  ModifierSummonWatchNearbyApplyModifiersToBoth: summoning(nearby)((r, card, m, a) => {
    give(r, card, m.gives);
    give(r, targetOf(r, a)!, m.gives);
  }),

  // ---- Casting spells ----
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
  ModifierSpellWatchDrawCard: castingSpell(drawForMe),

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

  // ---- Drawing and replacing ----
  ModifierBuffSelfOnReplace: { // by now it is back in the deck
    activeIn: ['hand', 'deck'],
    ...replacing((r, card, m, action) => { if (action.replaced === card.index) buffSelf(r, card, m); }),
  },
  ModifierAnyDrawCardWatchBuffSelf: anyoneDrawing(buffSelf),
  ModifierOpponentDrawCardWatchGainKeyword: { sharesList: true, ...opponentDrawing(gainAbility) }, // Fate Watcher
  ModifierOpponentDrawCardWatchBuffSelf: opponentDrawing(buffSelf),
  ModifierOpponentDrawCardWatchDamageEnemyGeneral: opponentDrawing(damageEnemyGeneral),
  ModifierReplaceWatchBuffSelf: replacing(buffSelf),
  ModifierInquisitorKron: replacing((r, card, m) => {
    const prisoner = m.summonOneOf![r.randomInt(m.summonOneOf!.length)]!;
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: prisoner });
    }
  }),
  ModifierReplaceWatchDamageEnemy: replacing((r, card, m) => damageRandomEnemy(r, card, m.amount!, 'generals')),
  ModifierDrawCardWatchCopySpell: after('action', (r, card, _m, a) => (
    a.type === 'DrawCardAction' && a.player === card.owner && targetOf(r, a)?.kind === 'spell'))((r, card, _m, a) => {
    r.submit({ type: 'PutCardInHandAction', player: card.owner!, target: cloneCard(r, targetOf(r, a)!, card.owner!) });
  }),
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

  // ---- Deaths ----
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
  PlayerModifierMyDeathwatchDrawCard: {
    activeIn: 'everywhere',
    removable: false,
    ...after('afterCleanup', (r, card, _m, a) => {
      const dead = targetOf(r, a);
      return a.type === 'DieAction' && dead?.kind === 'unit' && dead.owner === card.owner && dead !== card;
    })(drawForMe),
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
  ModifierDeathWatchBuffMinionsInHand: unitDying((r, card, m) => { // Stygian Observer
    for (const i of r.state.players[card.owner!].hand) if (i !== null && cardAt(r.state, i).kind === 'unit') give(r, cardAt(r.state, i), m.gives);
  }),
  ModifierDeathWatchFriendlyMinionSwapAllegiance: unitDying((r, card, _m, a) => { // Capricious Marauder
    if (targetOf(r, a)!.owner === card.owner) r.submit({ type: 'SwapUnitAllegianceAction', target: card });
  }),
  ModifierDeathWatchSpawnRandomDemon: unitDying(summonNext), // Gate to the Undervault

  // ---- Healing ----
  ModifierHealWatchBuffGeneral: healing((r, card, m) => give(r, myGeneral(r, card), m.gives)),
  ModifierHealWatchBuffSelf: healing(buffSelf),
  ModifierHealWatchDamageRandomEnemy: healing((r, card, m) => damageRandomEnemy(r, card, m.amount!, 'generals')),
  ModifierHealWatchDamageNearbyEnemies: healing((r, card, m) => {
    for (const unit of enemiesAround(r, card)) damage(r, card, unit, m.amount!);
  }),
  ModifierHealWatchPutCardInHand: healing((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierMyHealWatchAnywhereBuffSelf: {
    activeIn: ['hand', 'deck', 'board'],
    activated(r, card, m) { for (let i = 0; i < r.state.heals[card.owner!]; i += 1) buffSelf(r, card, m); },
    ...after('afterCleanup', (_r, card, _m, a) => a.type === 'HealAction' && a.player === card.owner && (a.healed ?? 0) > 0)(buffSelf),
  },
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
