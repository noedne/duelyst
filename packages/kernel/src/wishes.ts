// Dying Wishes: what a minion does when it dies. As in watchers.ts.

import type { Card, ModifierType } from './types.ts';
import type { ModifierBehaviour } from './behaviour.ts';
import { cardAt, factionOf, isActive, wornArtifacts, deckOf, opponentOf } from './queries.ts';
import {
  aroundGeneral, corners, everywhereElse, pickFromDeck, pickFromPool, pickSome, summonAmong, summonBeside, summonTilesAmong,
} from './spawning.ts';
import { identityOf } from './lifecycle.ts';
import { createCard, isBlocked, isDoomed, unitsOnBoard } from './board.ts';
import { dying, dyingWish } from './when.ts';
import {
  myGeneral, enemyGeneral, damage, give, putInHand, unitsAround, friendsAround, enemiesAround, enemyUnits, buffMyMinionsNear, damageEnemyGeneral,
  healMyGeneral, drawForMe, summonNext, keywordOf,
} from './what.ts';

export const WISHES = {
  ModifierDyingWishSpawnEntity: dyingWish(summonNext),
  ModifierDyingWishDagona: dyingWish((r, card, m) => { if (m.summon !== undefined) summonBeside(r, card, m); }),
  ModifierDyingWishDrawWishCard: dyingWish((r, card, m) => putInHand(r, card, m.summonOneOf![r.randomInt(m.summonOneOf!.length)]!)), // Duskweaver
  // Nekomata: minions in your deck with a Dying Wish of their own.
  ModifierDyingWishDrawMinionsWithDyingWish: dyingWish((r, card, m) => {
    const wishful = deckOf(r.state, card.owner!)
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
  ModifierDyingWishEquipArtifactFromDeck: dyingWish((r, card, m) => {
    const room = r.ctx.rules.maxArtifacts - wornArtifacts(r.state, myGeneral(r, card)).length;
    for (const artifact of pickFromDeck(r, card.owner!, 'artifact', Math.min(m.count!, room))) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: card.x, y: card.y }, target: artifact });
    }
  }),
  ModifierDyingWishSpawnUnitFromOpponentsDeck: dyingWish((r, card) => {
    const [stolen] = pickFromDeck(r, opponentOf(card.owner), 'unit', 1);
    if (!stolen) return;
    for (const to of pickSome(r, isBlocked(r, card) ? [] : [{ x: card.x, y: card.y }], 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, target: stolen });
    }
  }),
  // The original doesn't count this one as having Dying Wish.
  ModifierDyingWishPutCardInHandClean: dying((r, card, m) => putInHand(r, card, m.summon!)),
  ModifierUnseven: dyingWish((r, card) => {
    const held = r.state.players[card.owner!].hand.filter((i) => i !== null).map((i) => cardAt(r.state, i));
    // Once for each kind of Dying Wish it has, so one with two is twice as likely.
    const wishes = held.flatMap((c) => [...new Set(c.modifiers.filter((m) => keywordOf(m) === 'dyingWish').map((m) => m.type))].map(() => c));
    for (const next of pickSome(r, wishes, 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: card.x, y: card.y }, target: next });
    }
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
  ModifierDyingWishDamageNearbyAllies: dyingWish((r, card, m) => {
    for (const unit of unitsAround(r, card)) if (unit.owner === card.owner) damage(r, card, unit, m.amount!);
  }),
  ModifierDyingWishBonusManaCrystal: dyingWish((r, card, m) => r.submit({
    type: 'BonusManaCoreAction', player: m.affects?.[0] === 'opponent' ? opponentOf(card.owner) : card.owner!, source: card,
  })),
  ModifierDyingWishDamageNearbyEnemies: dyingWish((r, card, m) => {
    for (const unit of enemiesAround(r, card)) damage(r, card, unit, m.amount!);
  }),
  ModifierDyingWishAddCardToDeck: dyingWish((r, card, m) => r.submit({ type: 'PutCardInDeckAction', target: createCard(r, m.summon!, card.owner!) })),
  ModifierDyingWishDrawEnemyLegendaryArtifact: dyingWish((r, card, m) => { // Skyppy
    const faction = factionOf(r.ctx, enemyGeneral(r, card));
    putInHand(r, card, pickFromPool(r, m.summonFrom!.map((filter) => ({ ...filter, faction }))));
  }),
  ModifierDyingWishDestroyRandomEnemyNearby: dyingWish((r, card) => {
    for (const target of pickSome(r, enemiesAround(r, card).filter((u) => !u.general), 1)) r.submit({ type: 'KillAction', player: card.owner!, target });
  }),
  // Infest: spreads to the minions next to it.
  ModifierOnDyingInfest: dying((r, card, m) => {
    damage(r, card, myGeneral(r, card), 2);
    for (const unit of friendsAround(r, card)) if (!unit.general) give(r, unit, [{ type: m.type }]);
  }),
  ModifierDyingWishRespawnEntity: dyingWish((r, card) => r.submit({ // Auroraboros: whatever stands there by then
    type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: { x: card.x, y: card.y }, summon: card.id, summonWith: identityOf(r, card),
  })),
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
