// Units that act by themselves at the start of their owner's turn. Each move or attack is a
// step of its own, so everything it causes is over before the next one is decided.

import type { Action, Card, Modifier, PetAction, PlayerIndex, Position } from './types.ts';
import type { Resolver } from './resolver.ts';
import {
  allTiles, cardAt, canMove, generalOf, has, hasBlast, hasKind, isActive, isAdjacent, isHidden, isUncontrollable, reachableTiles, samePlace, statsOf, unitAt,
} from './queries.ts';
import { whyCantAttack, whyCantMove } from './legality.ts';
import { unitsOnBoard } from './board.ts';

const stepsBetween = (a: Position, b: Position) => Math.abs(a.x - b.x) + Math.abs(a.y - b.y);

/** All that score lowest. One that was listed twice is twice as likely to be picked. */
function closest<T>(options: T[], distance: (option: T) => number): T[] {
  const best = Math.min(...options.map(distance));
  return options.filter((option) => distance(option) === best);
}

/** A unit with no health left can be still on the board, such as once the game is over. */
const isTarget = (r: Resolver, pet: Card, unit: Card) => unit.owner !== pet.owner && statsOf(r.ctx, unit).hp > 0
  && !hasKind(unit, 'ModifierImmuneToAttacks') && !(unit.general && has(pet, 'ModifierCannotAttackGeneral'));

const unitsAround = (r: Resolver, at: Position): Card[] => allTiles(r.ctx).filter((tile) => isAdjacent(tile, at))
  .flatMap((tile) => unitAt(r.state, tile) ?? []).filter((unit) => !isHidden(unit));

/** The nearest units it could attack from a tile. Units that provoke come first. */
function targetsFrom(r: Resolver, pet: Card, at: Position, meleeOnly: boolean): Card[] {
  const ranged = hasKind(pet, 'ModifierRanged');
  const units = unitsOnBoard(r);
  const inSight = [...new Set([
    ...(ranged ? units : unitsAround(r, at)),
    ...(hasBlast(pet) ? [...units.filter(({ y }) => y === at.y), ...units.filter(({ x }) => x === at.x)] : []),
  ])].filter((unit) => isTarget(r, pet, unit));
  const near = (unit: Card) => isAdjacent(unit, at) || samePlace(unit, at);
  let options: Card[] = [];
  const found = { provoke: false, rangedProvoke: false };
  for (const unit of inSight) { // the first of each kind makes it forget everything so far
    const kind = ranged && has(unit, 'ModifierRangedProvoke') ? 'rangedProvoke'
      : near(unit) && hasKind(unit, 'ModifierProvoke') ? 'provoke' : null;
    if (kind) {
      options = found[kind] ? [...options, unit] : [unit];
      found[kind] = true;
    } else if (!found.provoke && !found.rangedProvoke && (!meleeOnly || near(unit))) options.push(unit);
  }
  return options.length > 0 ? closest(options, (unit) => stepsBetween(unit, at)) : [];
}

const NOWHERE: Position = { x: -1, y: -1 };

/** The nearest tile beside an enemy, or failing that, the tile nearest to one. */
function whereToGo(r: Resolver, pet: Card): Position | undefined {
  // It takes the tile of a unit that can't be targeted for a free one, if it could walk on past it. Then its move fails.
  const tiles = reachableTiles(r.ctx, r.state, pet, isHidden);
  const beside = tiles.flatMap((at) => unitsAround(r, at).filter((unit) => isTarget(r, pet, unit)).map(() => at));
  if (beside.length > 0) {
    const options = closest(beside, (at) => stepsBetween(pet, at));
    return options[r.randomInt(options.length)]!;
  }
  const enemies = unitsOnBoard(r).filter((unit) => unit.owner !== pet.owner);
  const pairs = tiles.flatMap((at) => enemies.map((enemy) => ({ at, steps: stepsBetween(enemy, at) })));
  if (pairs.length === 0) {
    // Only once the game is over is no enemy left. The original still rolls, plans a move to
    // nowhere, and lets no other pet act after that move fails.
    if (tiles.length === 0) return undefined;
    r.randomInt(0);
    return NOWHERE;
  }
  const options = closest(pairs, ({ steps }) => steps);
  return options[r.randomInt(options.length)]!.at;
}

/** Attack what is next to it. If there is nothing, move first. */
function decide(r: Resolver, pet: Card): PetAction[] {
  if (pet.modifiers.some((m) => m.type === 'ModifierStunned' || m.type === 'ModifierStunnedVanar')) return [];
  const { atk, reach, speed } = statsOf(r.ctx, pet);
  const canAttack = atk > 0 && reach > 0;
  const attack = (targets: Card[]): PetAction[] => {
    if (targets.length === 0) return [];
    const { index, x, y } = targets[r.randomInt(targets.length)]!;
    return [{ type: 'AttackAction', source: pet.index, target: index, to: { x, y } }];
  };
  const adjacent = canAttack ? targetsFrom(r, pet, pet, true) : [];
  if (adjacent.length > 0) return attack(adjacent);
  if (has(pet, 'ModifierProvoked')) return [];
  const to = canMove(r.ctx, pet) && speed > 0 ? whereToGo(r, pet) : undefined;
  return [
    ...(to ? [{ type: 'MoveAction' as const, source: pet.index, target: pet.index, to }] : []),
    ...(canAttack ? attack(targetsFrom(r, pet, to ?? pet, false)) : []),
  ];
}

/** Does the next thing planned. Should one turn out to be impossible, it goes on to the one after. */
function act(r: Resolver, pets: NonNullable<Modifier['pets']>): void {
  while (pets.toAct.length > 0 && pets.plan.length === 0) {
    const pet = cardAt(r.state, pets.toAct.shift()!);
    if (isActive(pet) && isUncontrollable(pet)) pets.plan = decide(r, pet);
  }
  for (let next = pets.plan.shift(); next; next = pets.plan.shift()) {
    const [pet, target] = [cardAt(r.state, next.source), cardAt(r.state, next.target)];
    const { type, to } = next;
    const impossible = !isActive(pet)
      || (type === 'MoveAction' ? whyCantMove(r.ctx, r.state, pet, to) : whyCantAttack(r.ctx, r.state, pet, target, to));
    if (impossible) continue;
    r.addStep({ type, source: pet, target, to });
    return;
  }
}

/** Units that act at once, outside the start of a turn. A tame one is readied instead. */
export function callPet(r: Resolver, pet: Card, player: PlayerIndex): void {
  if (!isUncontrollable(pet)) {
    r.submit({ type: 'RefreshExhaustionAction', player, target: pet });
    return;
  }
  const manager = generalOf(r.state, pet.owner!).modifiers.find((m) => m.type === 'PlayerModifierBattlePetManager');
  if (manager) (manager.petsCalled ??= []).push(pet.index);
}

/**
 * After each step. A pet whose last plan came to nothing keeps any turn it has left, and
 * takes it after the next step nobody chose, which can be in the opponent's turn. Pets that
 * were called act after the next step that leaves nothing held back, and their owner's
 * turn starting brings only them.
 */
export function letPetsAct(r: Resolver, general: Card, manager: Modifier, step: Pick<Action, 'type' | 'player'>, chosen: boolean): void {
  const called = manager.petsCalled ?? [];
  if ((step.type === 'StartTurnAction' && step.player === general.owner) || (!r.state.buffering && called.length > 0)) {
    // Celerity counts for a called pet even when it isn't working, but not for the others.
    const toAct = called.length > 0
      ? called.flatMap((i) => (cardAt(r.state, i).modifiers.some((m) => m.type === 'ModifierTranscendance') ? [i, i] : [i]))
      : unitsOnBoard(r).filter((unit) => unit.owner === general.owner && isUncontrollable(unit))
        .flatMap((unit) => (has(unit, 'ModifierTranscendance') ? [unit.index, unit.index] : [unit.index]));
    delete manager.petsCalled;
    if (toAct.length === 0) delete manager.pets;
    else act(r, manager.pets = { toAct, plan: [] });
  } else if (!chosen && manager.pets) act(r, manager.pets);
}
