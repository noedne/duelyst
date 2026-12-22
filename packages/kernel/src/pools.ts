// Abilities that pick from wide pools of the original's cards, such as any minion of a faction, and the
// two minions that leave how much they do to chance.

import type { Card, Modifier, ModifierType, PoolFilter } from './types.ts';
import type { Resolver } from './resolver.ts';
import { targetOf, type ModifierBehaviour } from './behaviour.ts';
import { allTiles, cardAt, costOf, factionOf, has, isAdjacent, samePlace, wornArtifacts } from './queries.ts';
import { applyModifier, gained } from './lifecycle.ts';
import { freeTilesAround, minionsCosting, pickFromPool, pickSome } from './spawning.ts';
import { unitsOnBoard, unitStillAt } from './board.ts';
import { attacking, castingSpell, dyingWish, endOfEveryTurn, isCasting, openingGambit } from './when.ts';
import { enemyGeneral, myGeneral, summonNext, type TurnRun } from './what.ts';

/** These filters, with the faction of the card's general where none is named. */
const fromMyFaction = (r: Resolver, card: Card, { summonFrom }: Modifier): PoolFilter[] => {
  const faction = factionOf(r.ctx, myGeneral(r, card));
  return summonFrom!.map((filter) => ({ faction, ...filter }));
};
function hold(r: Resolver, card: Card, m: Modifier, summon: number): void {
  r.submit({ type: 'PutCardInHandAction', player: card.owner!, summon, ...(m.gives ? { summonWith: m.gives.map(gained) } : {}) });
}
/** Random cards for your hand. */
const findCards: TurnRun = (r, card, m) => { for (let i = 0; i < (m.count ?? 1); i += 1) hold(r, card, m, pickFromPool(r, m.summonFrom!)); };
const findFactionCards: TurnRun = (r, card, m) => {
  for (let i = 0; i < (m.count ?? 1); i += 1) hold(r, card, m, pickFromPool(r, fromMyFaction(r, card, m)));
};
/** The minion is picked before looking for a tile, so that is a roll even when there is no room. */
const summonAnyBeside: TurnRun = (r, card, m) => {
  const summon = pickFromPool(r, m.summonFrom!);
  for (const to of pickSome(r, freeTilesAround(r, card), 1)) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon });
};
const cheapen: TurnRun = (r, card, m) => { for (const spec of m.gives ?? []) applyModifier(r, card, spec, m); };

export const POOLS = {
  // ---- Cards for your hand ----
  ModifierOpeningGambitDrawFactionCards: openingGambit(findFactionCards), // Sworn Sister L'Kian
  ModifierOpeningGambitGrincher: openingGambit(findCards),
  ModifierDyingWishXho: dyingWish(findCards),
  ModifierDyingWishDrawMechazorCard: dyingWish(findCards), // Z0r
  ModifierMyAttackWatchGetSonghaiSpells: attacking(findCards), // Calligrapher
  ModifierSpellWatchDrawRandomArcanyst: castingSpell(findCards), // Blue Conjurer
  // Matter Shaper: nothing for you unless the enemy general loses something.
  ModifierOpeningGambitRemoveArtifactToDrawArtifactFromFaction: openingGambit((r, card, m) => {
    const target = enemyGeneral(r, card);
    if (wornArtifacts(r.state, target).length === 0) return;
    r.submit({ type: 'RemoveRandomArtifactAction', target });
    findFactionCards(r, card, m);
  }),
  ModifierOpeningGambitTransformHandIntoLegendaries: openingGambit((r, card, m) => { // Orbo
    for (const i of r.state.players[card.owner!].hand) {
      const held = i === null ? null : cardAt(r.state, i);
      if (!held || has(held, 'ModifierCannotBeRemovedFromHand')) continue;
      r.submit({ type: 'RemoveCardFromHandAction', player: card.owner!, target: held });
      findFactionCards(r, card, m);
    }
  }),

  // ---- Minions in play ----
  // The original also picks a card just to see whether there is one.
  ModifierDyingWishSpawnRandomEntity: dyingWish((r, card, m) => { // Allomancer
    r.randomInt(m.summonOneOf!.length);
    summonNext(r, card, m);
  }),
  ModifierOpeningGambitSpawnTribal: openingGambit(summonAnyBeside), // Grimes
  ModifierDyingWishSpawnTribal: dyingWish(summonAnyBeside),
  // Kensho Vortex, on your general: a minion that costs up to this much more than the spell.
  PlayerModifierSpellWatchHollowVortex: { removable: false, ...castingSpell((r, card, m, a) => {
    const options = minionsCosting(r, fromMyFaction(r, card, m), costOf(r.ctx, targetOf(r, a)!) + m.amount!);
    if (options.length === 0) return;
    const summon = options[r.randomInt(options.length)]!;
    for (const to of pickSome(r, freeTilesAround(r, card), 1)) r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon });
  }) },

  // Kensho Vortex, while it is held: once for each spell its owner has cast, before it was made or since.
  ModifierSpellWatchAnywhereApplyModifiers: {
    activeIn: ['hand', 'deck', 'spell'],
    activated(r, card, m) {
      const spells = r.state.putOnBoard.filter(({ card: i, player, type }) => (
        player === card.owner && (type === 'PlayCardFromHandAction' || type === 'PlaySignatureCardAction') && cardAt(r.state, i).kind === 'spell'));
      for (const _ of spells) cheapen(r, card, m);
    },
    after(r, card, m, a) { if (m.active && isCasting(r, a) && a.player === card.owner) r.trigger(card, m, () => cheapen(r, card, m)); },
  },

  // ---- Left to chance ----
  // Bloodsworn Gambler: half the time it attacks again, at random. It reacts to those attacks too, so it can go on.
  ModifierMyAttackWatchGamble: {
    reactsToItself: (action) => action.type === 'ForcedAttackAction',
    ...attacking((r, card) => {
      if (r.random() <= 0.5) return;
      const enemies = allTiles(r.ctx).flatMap((at) => unitStillAt(r, at) ?? []).filter((unit) => unit.owner !== card.owner);
      if (enemies.length > 0) r.submit({ type: 'ForcedAttackAction', player: card.owner!, source: card, target: enemies[r.randomInt(enemies.length)]! });
    }),
  },
  // Lodestar: at least one unit that isn't next to it, generals too. The last flip counts for nothing if there are no more.
  ModifierEndTurnWatchAnyPlayerPullRandomUnits: endOfEveryTurn((r, card) => {
    const far = unitsOnBoard(r).filter((unit) => !isAdjacent(unit, card) && !samePlace(unit, card));
    if (far.length === 0) return;
    let count = 1;
    while (r.random() > 0.5 && count < far.length) count += 1;
    for (const unit of pickSome(r, far, count)) {
      r.submit({ type: 'RandomTeleportAction', player: card.owner!, source: unit, around: { x: card.x, y: card.y } });
    }
  }),
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
