// Choosing random tiles to summon on.

import type { Card, Modifier, ModifierType, PlayerIndex, PoolFilter, Position } from './types.ts';
import type { Resolver } from './resolver.ts';
import { allTiles, boardCards, definitionOf, generalOf, onBoard, poolOf, belongsTo, samePlace, type Context, deckOf } from './queries.ts';
import { isBlocked, isTileComing, tileAt, unitStillAt } from './board.ts';

/** The order the original lists the tiles around a unit in. */
const AROUND = [[-1, 0], [1, 0], [0, -1], [0, 1], [-1, -1], [1, 1], [1, -1], [-1, 1]] as const;

export function corners({ rules: { board } }: Context): Position[] {
  const [right, top] = [board.columns - 1, board.rows - 1];
  return [{ x: 0, y: 0 }, { x: 0, y: top }, { x: right, y: 0 }, { x: right, y: top }];
}

const tilesAround = (r: Resolver, { x, y }: Position): Position[] => AROUND
  .map(([dx, dy]) => ({ x: x + dx, y: y + dy })).filter((tile) => onBoard(r.ctx, tile));

export const freeTilesAround = (r: Resolver, centre: Position): Position[] => tilesAround(r, centre)
  .filter((tile) => !isBlocked(r, tile));

/** As freeTilesAround, but these units are no longer there. */
export const freeTilesAroundWithout = (r: Resolver, centre: Position, gone: number[]): Position[] => tilesAround(r, centre)
  .filter((tile) => !isBlocked(r, tile) || gone.includes(unitStillAt(r, tile)?.index ?? -1));

/** Picks up to this many at random, never the same one twice. */
export function pickSome<T>(r: Resolver, from: T[], count: number): T[] {
  const left = [...from];
  const chosen: T[] = [];
  while (chosen.length < count && left.length > 0) chosen.push(left.splice(r.randomInt(left.length), 1)[0]!);
  return chosen;
}

/** Random cards of one kind from a player's deck. They stay there for now. */
export const pickFromDeck = (r: Resolver, player: PlayerIndex, kind: Card['kind'], count: number, race?: number): Card[] => (
  pickSome(r, deckOf(r.state, player)
    .filter((c) => c.kind === kind && (race === undefined || belongsTo(r.ctx, c, race))), count));

// ---- Summoning beside a unit ----

/** Abilities that plan together with others, not only with their own kind. */
const PLANS_WITH: Partial<Record<ModifierType, string>> = {
  ModifierEndTurnWatchSpawnEgg: 'endTurn',
  ModifierEndTurnWatchSpawnRandomEntity: 'endTurn',
  ModifierEndTurnWatchSpawnTile: 'endTurn',
  ModifierTakeDamageWatchSpawnRandomToken: 'damaged',
  ModifierTakeDamageWatchSpawnRandomBattlePet: 'damaged',
  ModifierTakeDamageWatchSpawnEntity: 'damaged',
  ModifierDyingWishDagona: 'ModifierDyingWishSpawnEntity',
  ModifierDyingWishSpawnRandomEntity: 'ModifierDyingWishSpawnEntity',
};
const kindOf = ({ type }: Modifier) => PLANS_WITH[type] ?? type;

/** One of the original's cards with these details, at random. */
export function pickFromPool(r: Resolver, filters: PoolFilter[], except?: number): number {
  const ids = filters.flatMap((filter) => poolOf(r.ctx, filter)).filter((id) => id !== except);
  if (ids.length === 0) throw new Error(`No card in the pool matches ${JSON.stringify(filters)}`);
  return ids[r.randomInt(ids.length)]!;
}

/** Cards that cost this much, or if there are none, the nearest cost below. The original leaves the Mythrons out only then. */
export function minionsCosting(r: Resolver, filters: PoolFilter[], most: number, except?: number): number[] {
  for (let cost = most; cost >= 0; cost -= 1) {
    const found = filters.flatMap((filter) => poolOf(r.ctx, { ...filter, cost })).filter((id) => id !== except);
    if (found.length === 0) continue;
    const mythrons = poolOf(r.ctx, { mythron: true });
    return found.filter((id) => !mythrons.includes(id));
  }
  return [];
}

/** The card an ability summons. If that is random, every look is a new roll. */
function cardFor(r: Resolver, { summon, summonOneOf, summonFrom }: Modifier): number {
  if (summonFrom) return pickFromPool(r, summonFrom);
  return summonOneOf ? summonOneOf[r.randomInt(summonOneOf.length)]! : summon!;
}

/** Tiles an ability could summon on. A Dying Wish summons where its unit died, unless it summons nearby. */
function candidates(r: Resolver, card: Card, modifier: Modifier, summon: number): Position[] {
  if (kindOf(modifier) === 'ModifierDyingWishSpawnEntity' && !modifier.nearby) return isBlocked(r, card) ? [] : [{ x: card.x, y: card.y }];
  if (definitionOf(r.ctx, summon).kind !== 'tile') return freeTilesAround(r, card);
  return tilesAround(r, card).filter((at) => !isOurTile(r, at, card)); // tiles and units don't get in each other's way
}

/** One that is on its way counts only if there is none yet. The original never replaces its own tiles at random. */
export function isOurTile(r: Resolver, at: Position, card: Card): boolean {
  const tile = tileAt(r, at);
  return tile ? tile.owner === card.owner : isTileComing(r, at, card.owner);
}

/** What plans a summon: an ability, or a unit. The earlier arrival goes first. */
interface Ranked { appliedBy: number; index: number }
interface Plan { source: Ranked; count: number; tiles: Position[]; contested: { tile: Position; rivals: Plan[] }[]; free: number }

const comesFirst = (a: Ranked, b: Ranked) => (
  a.appliedBy < b.appliedBy || (a.appliedBy === -1 && b.appliedBy === -1 && a.index < b.index));
const includes = (tiles: Position[], tile: Position) => tiles.some((t) => samePlace(t, tile));
const drop = (plan: Plan, tile: Position) => { plan.tiles = plan.tiles.filter((t) => !samePlace(t, tile)); };

/**
 * Summons something next to a card for one of its abilities.
 *
 * If other copies of the ability are about to do the same, the original plans for all of
 * them together so that they don't fight over tiles, then keeps only the first one's. The
 * rest plan again in their turn. Each plan uses up random values for everyone in it.
 * It never plans for fewer than one, even for a relic forged from a minion with no Attack.
 */
export function planBeside(r: Resolver, card: Card, modifier: Modifier): Position[] {
  const later = boardCards(r.state).filter((c) => c.owner === card.owner)
    .sort((a, b) => Number(a.kind === 'tile') - Number(b.kind === 'tile'))
    .flatMap((c) => c.modifiers.map((m) => ({ card: c, m })))
    .filter(({ m }) => kindOf(m) === kindOf(modifier) && m.active && m !== modifier && comesFirst(modifier, m));
  const all = [{ card, m: modifier }, ...later].map((one) => ({ ...one, summon: cardFor(r, one.m) }));
  const plans: Plan[] = all.map(({ card: c, m, summon }) => ({
    source: m, count: Math.max(1, m.count ?? 1), tiles: candidates(r, c, m, summon), contested: [], free: 0,
  }));
  plans.sort((a, b) => (comesFirst(a.source, b.source) ? -1 : 1));
  if (plans.length > 1) settle(plans);

  // Every plan picks its tiles, though only the first is used.
  const [mine = []] = plans.map(({ count, tiles }) => pickSome(r, tiles, count));
  return mine;
}

/** Does so. */
export function summonBeside(r: Resolver, card: Card, modifier: Modifier, silent = true): void {
  for (const to of planBeside(r, card, modifier)) {
    r.submit({
      type: silent ? 'PlayCardSilentlyAction' : 'PlayCardAction',
      player: modifier.summonFor ?? card.owner!,
      source: card,
      to,
      summon: cardFor(r, modifier),
      ...(modifier.summonWith ? { summonWith: modifier.summonWith } : {}),
      ...(modifier.type === 'ModifierEndTurnWatchSpawnEgg' ? { summonWith: [{ type: 'ModifierEgg', summon: card.id }] } : {}),
    });
  }
}

/** Silently summons one of a card beside each of these units, sharing out the tiles they all want. */
export function summonBesideEach(r: Resolver, source: Card, summon: number, units: Card[]): void {
  const plans: Plan[] = units.map((unit) => ({
    source: { appliedBy: unit.playedBy ?? -1, index: unit.index }, count: 1, tiles: freeTilesAround(r, unit), contested: [], free: 0,
  }));
  plans.sort((a, b) => (comesFirst(a.source, b.source) ? -1 : 1));
  if (plans.length > 1) settle(plans);
  for (const tiles of plans.map((plan) => pickSome(r, plan.tiles, 1))) {
    for (const to of tiles) r.submit({ type: 'PlayCardSilentlyAction', player: source.owner!, source, to, summon });
  }
}

/** Shares out tiles that several plans want. Only a plan with no tile to itself argues. */
function settle(plans: Plan[]): void {
  let disputes = 0;
  for (const plan of plans) {
    for (const tile of plan.tiles) {
      const rivals = plans.filter((other) => other !== plan && includes(other.tiles, tile));
      if (rivals.length === 0) plan.free += 1;
      else insertByRivals(plan.contested, { tile, rivals });
    }
    if (plan.free === 0) disputes += plan.contested.length;
  }
  for (let i = 0; disputes > 0;) {
    const plan = plans[i]!;
    i = (i + 1) % plans.length;
    const dispute = plan.free === 0 ? plan.contested.pop() : undefined;
    if (!dispute) continue;
    const { tile, rivals } = dispute;
    disputes -= 1;
    if (!includes(plan.tiles, tile)) {
      i = i === 0 ? plans.length - 1 : i - 1; // already lost to someone else, so try again
      continue;
    }
    let won = false;
    for (const rival of rivals) {
      won = rival.tiles.length > 1 || (rival.tiles.length > 0 && comesFirst(plan.source, rival.source));
      if (!won) break;
      drop(rival, tile);
    }
    if (!won) drop(plan, tile);
  }
}

/** Roughly by number of rivals, most first. The original's sort is imperfect, so this is too. */
function insertByRivals(list: Plan['contested'], item: Plan['contested'][number]): void {
  const count = item.rivals.length;
  if (list.length === 0 || count >= list[0]!.rivals.length) {
    list.unshift(item);
    return;
  }
  for (let i = list.length - 1; i >= 1; i -= 1) {
    if (count >= list[i]!.rivals.length) {
      list.splice(i + 1, 0, item);
      return;
    }
  }
  list.push(item);
}

// ---- Summoning anywhere ----

/** Silently summons copies of a card on random tiles out of these. */
export function summonAmong(r: Resolver, card: Card, summon: number, count: number, tiles: Position[]): void {
  for (const to of pickSome(r, tiles.filter((at) => !isBlocked(r, at)), count)) {
    r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon });
  }
}

/** Silently summons copies of a tile card on random tiles out of these, but not over its own kind. */
export function summonTilesAmong(r: Resolver, card: Card, summon: number, count: number, tiles: Position[]): void {
  for (const to of pickSome(r, tiles.filter((at) => !isOurTile(r, at, card)), count)) {
    r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon });
  }
}

export const everywhereElse = (r: Resolver, card: Card): Position[] => allTiles(r.ctx).filter((at) => !samePlace(at, card));
export const aroundGeneral = (r: Resolver, card: Card): Position[] => tilesAround(r, generalOf(r.state, card.owner!));
