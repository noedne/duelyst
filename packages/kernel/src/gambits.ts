// Opening Gambits: what a minion does when it is played, not summoned. As in watchers.ts.

import type { Card, ModifierSpec, ModifierType, Position } from './types.ts';
import type { Resolver } from './resolver.ts';
import type { ModifierBehaviour } from './behaviour.ts';
import {
  allTiles, cardAt, costOf, EGG, has, inFrontOf, isActive, isAdjacent, onBoard, belongsTo, samePlace, spellOf, statsOf, wornArtifacts,
} from './queries.ts';
import { corners, freeTilesAround, pickFromDeck, pickFromPool, pickSome, summonAmong } from './spawning.ts';
import { progressBuildings } from './building.ts';
import { applyModifier, identityOf } from './lifecycle.ts';
import { anyUnitStillAt, cloneUnit, isBlocked, tileAt, unitStillAt, unitsOnBoard } from './board.ts';
import { openingGambit } from './when.ts';
import {
  myGeneral, enemyGeneral, damage, heal, draw, give, putInHand, unitsAround, enemiesAround, myMinionsNear, enemyUnits, SHADOW_CREEP, ofItsTribe,
  friendsOf, buffSelf, buffMyMinionsNear, damageMyGeneral, damageEnemyGeneral, healMyGeneral, drawForMe, summonNext, affected,
} from './what.ts';

const isMyCreep = (tile: Card | undefined, card: Card) => tile?.id === SHADOW_CREEP && tile.owner === card.owner;

const cloneOnto = (r: Resolver, card: Card, tiles: Position[]) => {
  for (const to of tiles) r.submit({ type: 'CloneEntityAction', player: card.owner!, source: card, to, target: cloneUnit(r, card, card.owner!) });
};

export const GAMBITS = {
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
  ModifierOpeningGambitApplyModifiersToHand: openingGambit((r, card, m) => { // your own hand, so far
    for (const i of r.state.players[card.owner!].hand) {
      const held = i === null ? undefined : cardAt(r.state, i);
      if (held && (!m.kind || held.kind === m.kind) && (!m.race || belongsTo(r.ctx, held, m.race))) give(r, held, m.gives);
    }
  }),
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
    for (const unit of unitsAround(r, card)) damage(r, card, unit, m.amount!);
  }),
  ModifierOpeningGambitDamageNearbyForAttack: openingGambit((r, card) => { // each hits itself
    for (const unit of unitsAround(r, card)) if (!unit.general) damage(r, card, unit, statsOf(r.ctx, unit).atk, unit);
  }),
  ModifierOpeningGambitDamageNearbyMinions: openingGambit((r, card, m) => {
    for (const unit of enemiesAround(r, card)) if (!unit.general) damage(r, card, unit, m.amount!);
  }),
  ModifierOpeningGambitDispel: openingGambit((r, card) => { // friends, generals and tiles included
    for (const at of allTiles(r.ctx).filter((tile) => isAdjacent(card, tile))) {
      for (const found of [anyUnitStillAt(r, at), tileAt(r, at)]) if (found) give(r, found, [{ type: 'ModifierSilence' }]);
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
    const victims = unitsAround(r, card).filter((unit) => unit.owner === card.owner && !unit.general);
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
    for (const unit of unitsAround(r, card)) r.submit({ type: 'RandomTeleportAction', player: card.owner!, source: unit });
  }),
  // Dagona takes the place of a minion, and gives back a fresh one like it when it dies.
  ModifierCustomSpawnOnOtherUnit: { activeIn: 'everywhere' }, // read by canSummonAt
  ModifierOpeningGambitDagona: openingGambit((r, card) => {
    const eaten = unitStillAt(r, card);
    if (!eaten || eaten === card) return;
    const wish = card.modifiers.find((m) => m.type === 'ModifierDyingWishDagona');
    if (wish) Object.assign(wish, { summon: eaten.id, summonWith: identityOf(r, eaten), summonFor: eaten.owner });
    r.submit({ type: 'RemoveAction', player: card.owner!, target: eaten });
  }),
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
  ModifierOpeningGambitEquipArtifact: openingGambit((r, card, m) => {
    r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: card.x, y: card.y }, summon: m.summon! });
  }),
  // One for each minion of the tribe its owner has played from a hand, on free tiles anywhere.
  ModifierOpeningGambitSirocco: openingGambit((r, card, m) => {
    const played = ofItsTribe(r, card, m, r.state.minionsPlayed);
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
  // Your dead minions of the tribe, latest turn first, as many as there are free tiles around it.
  ModifierOpeningGambitDeathKnell: openingGambit((r, card, m) => {
    const dead = r.fallenMinions(card.owner!).filter((c) => belongsTo(r.ctx, c, m.race!));
    dead.forEach((_, i) => r.randomInt(i + 1)); // shuffled and forgotten, as by Zurael
    pickSome(r, freeTilesAround(r, card), dead.length).forEach((to, i) => {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: dead[i]!.id });
    });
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
  ModifierOpeningGambitDrawCopyFromDeck: openingGambit((r, card) => { // Replicant: the first there is, at once
    const target = r.state.players[card.owner!].deck.map((i) => cardAt(r.state, i)).find((c) => c.id === card.id);
    if (target) r.submit({ type: 'DrawCardAction', player: card.owner!, target, immediate: true });
  }),
  ModifierOpeningGambitProgressBuild: openingGambit((r, card) => progressBuildings(r, card)),
  ModifierOpeningGambitSniperZen: openingGambit((r, card) => { // Grapnel Paradigm: enemies in its row with 2 Attack or less
    for (const target of enemyUnits(r, card).filter((u) => u.y === card.y && !u.general && statsOf(r.ctx, u).atk <= 2)) {
      r.submit({ type: 'SwapUnitAllegianceAction', target });
    }
  }),
  // Progenitor: an Egg of each of your other minions behind it, if there is room.
  ModifierOpeningGambitProgenitor: openingGambit((r, card) => {
    for (const unit of friendsOf(r, card).filter((u) => u.id !== EGG && !u.general && !samePlace(u, card))) {
      const to = { x: unit.x + (card.owner === 0 ? -1 : 1), y: unit.y };
      if (!onBoard(r.ctx, to) || isBlocked(r, to)) continue;
      const summonWith: ModifierSpec[] = [{ type: 'ModifierEgg', summon: unit.id, summonWith: identityOf(r, unit) }];
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: EGG, summonWith });
    }
  }),
  // Qorrhlmaa: minions that cost this little now, from its owner's deck, then the opponent's.
  ModifierOpeningGambitRemoveCardsFromDecksByCost: openingGambit((r, card, m) => {
    for (const player of [card.owner!, card.owner === 0 ? 1 : 0] as const) {
      for (const target of r.state.players[player].deck.map((i) => cardAt(r.state, i))) {
        if (target.kind === 'unit' && costOf(r.ctx, target) <= m.amount!) r.submit({ type: 'RemoveCardFromDeckAction', target });
      }
    }
  }),
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
