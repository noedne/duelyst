// Cards and where they are: making them, moving them between deck, hand and board, and finding
// what is on a tile. Part of the resolver. A unit that is queued to leave counts as gone.

import type { ActionType, Card, ModifierSpec, PlayerIndex, Position } from './types.ts';
import type { Resolver } from './resolver.ts';
import { cardAt, definitionOf, generalOf, isActive, samePlace, spellOf, isHidden } from './queries.ts';
import { copyData } from './copy.ts';
import { PLAYS } from './plays.ts';
import { applyModifier, copiesOf, removeModifier, sync } from './lifecycle.ts';

/** A unit with one of these queued against it is treated as already gone. */
const LEAVING: ReadonlySet<ActionType> = new Set(['DieAction', 'KillAction', 'RemoveAction']);

export function createCard(r: Resolver, id: number, owner: PlayerIndex, extra: ModifierSpec[] = []): Card {
  const definition = definitionOf(r.ctx, id);
  if (definition.kind === 'spell') return newCard(r, id, owner, 'spell', [...definition.abilities ?? [], ...extra]);
  if (definition.kind === 'artifact') return newCard(r, id, owner, 'artifact', extra);
  if (definition.kind === 'tile') return newCard(r, id, owner, 'tile', [...definition.abilities, ...extra]);
  return newCard(r, id, owner, 'unit', [{ type: 'ModifierStrikeback' }, ...definition.abilities ?? [], ...extra]);
}

/** A copy of a unit as it is now: just as hurt, with its buffs and without whatever it has lost. */
export function cloneUnit(r: Resolver, unit: Card, owner: PlayerIndex): Card {
  const copy = newCard(r, unit.id, owner, 'unit', [{ type: 'ModifierStrikeback' }, ...copiesOf(r, unit)]);
  copy.damage = unit.damage;
  return copy;
}

/** A copy of a card in a hand or deck, with what it has gained. */
export function cloneCard(r: Resolver, card: Card, owner: PlayerIndex): Card { return newCard(r, card.id, owner, card.kind, copiesOf(r, card)); }

export function createTile(r: Resolver, id: number, ability: ModifierSpec): Card { return newCard(r, id, null, 'tile', [ability]); }

function newCard(r: Resolver, id: number, owner: PlayerIndex | null, kind: Card['kind'], abilities: ModifierSpec[]): Card {
  const card: Card = {
    index: r.nextIndex(), id, owner, kind, location: 'void', x: -1, y: -1, general: false,
    played: false, removed: false, awaitingCleanup: null, damage: 0, exhausted: true,
    movesMade: 0, attacksMade: 0, modifiers: [], unattached: copyData(abilities),
    arrived: null,
  };
  r.state.cards[card.index] = card;
  return card;
}

/** Takes a card out of wherever it currently is. */
export function detach(r: Resolver, card: Card): void {
  const { state } = r;
  for (const player of state.players) {
    const { hand, deck } = player;
    if (player.spell === card.index) player.spell = null;
    const slot = hand.indexOf(card.index);
    if (slot !== -1) hand[slot] = null;
    const position = deck.indexOf(card.index);
    if (position !== -1) {
      deck.splice(position, 1);
      delete player.deckBefore;
    }
  }
  const at = state.board.indexOf(card.index);
  if (at !== -1) state.board.splice(at, 1);
}

/** Notices that a player's deck has changed, as the original also does whenever that player gets a card that is new. */
export function noticeDeck(r: Resolver, card: Card): void {
  if (card.owner === null) return;
  const player = r.state.players[card.owner];
  if (player.deckBefore && card.index >= player.deckBefore.since) delete player.deckBefore;
}

/** Puts a fresh Bloodbound Spell in its place, replacing any that is still there. */
export function readySpell(r: Resolver, owner: PlayerIndex, spell?: number): void {
  const id = spell ?? spellOf(r.ctx, generalOf(r.state, owner));
  if (id === undefined) return;
  const card = createCard(r, id, owner);
  r.state.players[owner].spell = card.index;
  arriveIn(r, card, 'spell');
}

const BASICS = new Set<string>(['PlayerModifierBattlePetManager', 'ModifierStrikeback']);

/** Brings a card's modifiers up to date with a new location, attaching them if needed. */
export function arrive(r: Resolver, card: Card): void {
  noticeDeck(r, card);
  r.whileArriving(card, () => {
    const specs = card.unattached;
    card.unattached = [];
    // The original gives a unit its Strikeback before it wakes what the unit already carries,
    // such as a buff given while it was only queued to arrive, and the rest of its abilities after.
    const basics = specs.findIndex((spec) => !BASICS.has(spec.type));
    const early = basics === -1 ? specs.length : basics;
    for (const spec of specs.slice(0, early)) applyModifier(r, card, spec, null, true);
    for (const modifier of [...card.modifiers]) sync(r, card, modifier);
    for (const spec of specs.slice(early)) applyModifier(r, card, spec, null, true);
  });
}

/** Brings a card to life in a hand, a deck or as a Bloodbound Spell. */
export function arriveIn(r: Resolver, card: Card, location: 'hand' | 'deck' | 'spell'): void {
  const isNew = card.location === 'void';
  card.location = location;
  card.removed = false;
  if (isNew) r.whileNew(card, () => arrive(r, card));
  else arrive(r, card);
}

export function placeOnBoard(r: Resolver, card: Card, { x, y }: Position, onArrival?: () => void): void {
  detach(r, card);
  r.state.board.push(card.index);
  delete card.misfiled;
  Object.assign(card, { location: 'board', x, y, played: true, removed: false, awaitingCleanup: null });
  card.arrived = r.running ? turnNow(r) : null;
  r.whileArriving(card, () => {
    arrive(r, card);
    receiverList(r, card).push(card.index);
    if (!card.general) card.exhausted = true;
    onArrival?.();
  });
}

export function receiverList(r: Resolver, card: Card): number[] {
  return card.owner === null ? r.state.neutralReceivers : r.state.players[card.owner].receivers;
}

/** Dead cards stop reacting and lose their modifiers, newest first. */
export function cleanUp(r: Resolver, card: Card, actionIndex: number): void {
  if (card.awaitingCleanup === null || actionIndex < card.awaitingCleanup) return;
  card.awaitingCleanup = null;
  card.location = 'void';
  for (const list of [r.state.neutralReceivers, ...r.state.players.map((p) => p.receivers)]) {
    const at = list.indexOf(card.index);
    if (at !== -1) list.splice(at, 1);
  }
  for (const modifier of [...card.modifiers].reverse()) removeModifier(r, card, modifier);
}

/** The turn being played. The count goes up as a turn ends, before the next one starts. */
export function turnNow(r: Resolver): number { return r.state.turn - (r.state.turnEnded ? 1 : 0); }

/** This turn, and those before it back to the player's own last one, latest first. */
export function turnsSinceOwn(r: Resolver, player: PlayerIndex): number[] {
  const { turn, turnsOf } = r.state;
  return [turnNow(r), ...Array.from({ length: turn - 1 - turnsOf.lastIndexOf(player) }, (_, i) => turn - 1 - i)];
}

/** On the board since this turn, and not about to leave it. */
export function arrivedThisTurn(r: Resolver, card: Card): boolean {
  return card.arrived === turnNow(r) && isActive(card) && !isDoomed(r, card);
}

/** Every unit, with those that can't be targeted. See `isHidden`. */
export function allUnits(r: Resolver): Card[] {
  return r.state.board.map((i) => cardAt(r.state, i)).filter((c) => c.kind === 'unit');
}

export function unitsOnBoard(r: Resolver): Card[] { return allUnits(r).filter((c) => !isHidden(c)); }

/** Already queued to leave the board. The original treats such units as gone. */
export function isDoomed(r: Resolver, card: Card): boolean {
  return r.queue.some((a) => a !== r.executing && LEAVING.has(a.type) && a.target === card.index);
}

/** A unit on this tile that is not queued to leave. `unitAt` in queries.ts counts those too. */
export function unitStillAt(r: Resolver, at: Position): Card | undefined {
  return unitsOnBoard(r).find((c) => samePlace(c, at) && !isDoomed(r, c));
}

/** As `unitStillAt`, but one that can't be targeted counts too. */
export function anyUnitStillAt(r: Resolver, at: Position): Card | undefined {
  return allUnits(r).find((c) => samePlace(c, at) && !isDoomed(r, c));
}

export function tileAt(r: Resolver, at: Position): Card | undefined {
  return r.state.board.map((i) => cardAt(r.state, i))
    .find((c) => c.kind === 'tile' && samePlace(c, at) && !isDoomed(r, c));
}

/** Whether this player has a tile, such as shadow creep, queued for this spot. */
export function isTileComing(r: Resolver, at: Position, owner: Card['owner']): boolean {
  return r.queue.some((a) => a !== r.executing && PLAYS.has(a.type) && a.to !== null && samePlace(a.to, at)
    && a.target !== null && cardAt(r.state, a.target).kind === 'tile' && cardAt(r.state, a.target).owner === owner);
}

/** The first unit queued to arrive on this tile. */
export function queuedUnitAt(r: Resolver, at: Position): Card | undefined {
  const play = r.queue.find((a) => a !== r.executing && PLAYS.has(a.type) && a.to !== null && samePlace(a.to, at)
    && a.target !== null && cardAt(r.state, a.target).kind === 'unit');
  return play && cardAt(r.state, play.target!);
}

/** The side of the board a unit's owner plays against. It is settled at once, even if the unit then changes sides. */
export const otherHalf = (unit: Card) => (unit.owner === 0 ? 'right' : 'left');

/** Occupied, or about to be by something queued. */
export function isBlocked(r: Resolver, at: Position): boolean {
  return anyUnitStillAt(r, at) !== undefined || r.queue.some((a) => a !== r.executing
    && PLAYS.has(a.type) && a.to !== null && samePlace(a.to, at)
    && a.target !== null && cardAt(r.state, a.target).kind === 'unit');
}
