// The *what* of abilities: things they do to units and players, and ways to find those. watchers.ts
// says how they are paired with a *when*.

import type { Action, Card, Modifier, ModifierSpec, PlayerIndex } from './types.ts';
import type { Resolver } from './resolver.ts';
import { coveredBy, type ModifierBehaviour } from './behaviour.ts';
import { allTiles, cardAt, generalOf, isAdjacent, belongsTo, samePlace, isHidden, opponentOf } from './queries.ts';
import { summonBeside } from './spawning.ts';
import { BEHAVIOURS } from './modifiers.ts';
import { applyModifier, listOf, savedListOf } from './lifecycle.ts';
import { createCard, unitStillAt, unitsOnBoard } from './board.ts';

export type Run = (r: Resolver, card: Card, modifier: Modifier, action: Action) => void;
export type TurnRun = (r: Resolver, card: Card, modifier: Modifier) => void;

export const myGeneral = (r: Resolver, card: Card) => generalOf(r.state, card.owner!);
export const enemyGeneral = (r: Resolver, card: Card) => generalOf(r.state, opponentOf(card.owner));

export const damage = (r: Resolver, card: Card, target: Card, amount: number, source = card) => {
  r.submit({ type: 'DamageAction', player: card.owner!, source, target, amount });
};
export const heal = (r: Resolver, card: Card, target: Card, amount: number) => {
  r.submit({ type: 'HealAction', player: card.owner!, target, amount });
};
export const draw = (r: Resolver, player: Card['owner']) => r.submit({ type: 'DrawCardAction', player: player! });
export const give = (r: Resolver, unit: Card, specs: ModifierSpec[] = []) => {
  for (const spec of specs) applyModifier(r, unit, spec);
};
export const damageRandomEnemy = (r: Resolver, card: Card, amount: number, option?: 'generals') => {
  r.submit({ type: 'RandomDamageAction', player: card.owner!, source: card, amount, ...(option ? { option } : {}) });
};
export const putInHand = (r: Resolver, card: Card, id: number) => {
  r.submit({ type: 'PutCardInHandAction', player: card.owner!, summon: id });
};
export const returnToHand = (r: Resolver, card: Card) => {
  r.submit({ type: 'RemoveAction', player: card.owner!, target: card });
  putInHand(r, card, card.id);
};
/** The original heals its own card as whoever's turn it is, which can be the opponent. */
export const healSelf = (r: Resolver, card: Card, amount: number, source?: Card) => (
  r.submit({ type: 'HealAction', target: card, amount, ...(source ? { source } : {}) }));

/** Units on the eight tiles around a card. */
export const unitsAround = (r: Resolver, card: Card): Card[] => allTiles(r.ctx).filter((at) => isAdjacent(card, at))
  .map((at) => unitStillAt(r, at)).filter((unit) => unit !== undefined);
export const friendsAround = (r: Resolver, card: Card) => unitsAround(r, card).filter((unit) => unit.owner === card.owner);
export const enemiesAround = (r: Resolver, card: Card) => unitsAround(r, card).filter((unit) => unit.owner !== card.owner);
/** Your minions within reach, itself only if asked for and not about to leave. Unlike an aura, this misses what can't be targeted. */
// The original leaves out the card's own tile, so once it has died the unit that took its place is left out too.
export const myMinionsNear = (r: Resolver, card: Card, { radius = 1, withSelf }: Modifier): Card[] => (
  coveredBy(r, card, { to: 'allies', radius, generals: false, self: withSelf === true }).map((i) => cardAt(r.state, i))
    .filter((unit) => !isHidden(unit) && (unit === card ? unitStillAt(r, card) === card : withSelf || !samePlace(unit, card))));
export const enemyUnits = (r: Resolver, card: Card): Card[] => unitsOnBoard(r).filter((unit) => unit.owner !== card.owner);
export const SHADOW_CREEP = 40004;
/** Those in a list of units played or summoned that its owner did, other than itself. The tribe is as it is now. */
export const ofItsTribe = (r: Resolver, card: Card, m: Modifier, list: { card: number; player: PlayerIndex }[]) => list.filter(({ card: i, player }) => (
  player === card.owner && i !== card.index && belongsTo(r.ctx, cardAt(r.state, i), m.race!)));
/**
 * An egg from an ability that lays them. All its eggs share one list of labels for what hatches, as copies of
 * one egg do, because the original gives them all the card data the ability holds.
 */
export const eggFrom = (r: Resolver, m: Modifier): ModifierSpec => {
  // A cancelled choice rebuilds the game, and the labels stay with the ability: see restoreSnapshot().
  if (m.listFrom === undefined) r.state.lists[m.index] ??= savedListOf(m);
  return { type: 'ModifierEgg', summon: m.summon!, copyOf: { ends: 0, starts: 0, sourceCard: null, list: m.listFrom ?? m.index } };
};
/** How tired a unit is, for one that takes its place. */
export const asTiredAs = ({ exhausted, movesMade, attacksMade }: Card): ModifierSpec => ({
  type: 'ModifierTransformed', exhaustion: { exhausted, movesMade, attacksMade },
});
/**
 * The card an ability names takes a unit's place. Like Eternity Painter, the ability adds how tired each unit was
 * to that one card, so later ones get the whole list, and are as tired as the first was.
 */
export function takePlaceOf(r: Resolver, card: Card, m: Modifier, unit: Card): void {
  const player = card.owner!;
  r.submit({ type: 'RemoveAction', player, target: unit });
  const labels = r.state.lists[m.index] ??= savedListOf(m);
  const label = asTiredAs(unit);
  labels.push(label);
  const earlier = r.hatching.get(m.index) ?? [];
  for (const other of earlier) if (!other.played) other.unattached.push(label);
  const target = createCard(r, m.summon!, player, labels as ModifierSpec[]);
  r.hatching.set(m.index, [...earlier, target]);
  r.submit({ type: 'PlayCardAsTransformAction', player, to: { x: unit.x, y: unit.y }, target });
}
/** Its owner's other units, generals too, in the order they arrived. */
export const friendsOf = (r: Resolver, card: Card) => unitsOnBoard(r).filter((unit) => unit !== card && unit.owner === card.owner);

/** Gives its own card something for as long as this ability lasts. */
export const buffSelf: TurnRun = (r, card, modifier) => {
  for (const spec of modifier.gives ?? []) applyModifier(r, card, spec, modifier);
};
export const buffMyMinionsNear: TurnRun = (r, card, modifier) => {
  for (const unit of myMinionsNear(r, card, modifier)) give(r, unit, modifier.gives);
};
export const damageMyGeneral: TurnRun = (r, card, { amount }) => damage(r, card, myGeneral(r, card), amount!);
export const damageEnemyGeneral: TurnRun = (r, card, { amount }) => damage(r, card, enemyGeneral(r, card), amount!);
export const healMyGeneral: TurnRun = (r, card, { amount }) => heal(r, card, myGeneral(r, card), amount!);
export const drawForMe: TurnRun = (r, card, { count = 1 }) => {
  for (let i = 0; i < count; i += 1) draw(r, card.owner);
};
export const summonNext: TurnRun = (r, card, modifier) => summonBeside(r, card, modifier);
export const playNext: TurnRun = (r, card, modifier) => summonBeside(r, card, modifier, false);

export const affected = (r: Resolver, card: Card, { affects = [] }: Modifier): Card[] => (
  affects.map((who) => (who === 'me' ? myGeneral : enemyGeneral)(r, card)));

/** One it hasn't had yet, out of those it can gain. */
export const gainAbility: TurnRun = (r, card, modifier) => {
  const left = listOf(r, modifier) as ModifierSpec[];
  if (left.length > 0) applyModifier(r, card, left.splice(r.randomInt(left.length), 1)[0]!);
};
export const keywordOf = ({ type }: Modifier): ModifierBehaviour['keyword'] => BEHAVIOURS[type].keyword;

export const MECH = 4;
