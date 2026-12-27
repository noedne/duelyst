// How games begin: dealt from two decks, or set up in the middle from a description of the position.

import type { Card, CardDefinition, GameState, ModifierSpec, Observer, PlayerIndex, PlayerSetup, PlayerState, Position, PositionSetup } from './types.ts';
import { definitionOf, generalOf, MECHAZ0R_PARTS, onBoard, spellOf, statsOf, unitDefinition, type Context } from './queries.ts';
import { Resolver } from './resolver.ts';
import { MANA_TILE_ID } from './rules.ts';
import { equip } from './actions.ts';
import { arrive, arriveIn, createCard, createTile, placeOnBoard, readySpell, receiverList } from './board.ts';
import { applyModifier, sync } from './lifecycle.ts';
import { FRENZY, PROVOKE } from './keywords.ts';

const ROOTED: ModifierSpec = { type: 'Modifier', buffs: { speed: 0 }, absolute: ['speed'], fixed: ['speed'], worksIn: ['board'] };
/** As Keshrai Fanblade does. It ends with its owner's first turn, and the second player's comes after the other's. */
const dearerSpells = (owner: PlayerIndex, manaCost: number): ModifierSpec => ({
  type: 'PlayerModifierManaModifier', bonusMana: 0, durationEndTurn: owner + 1,
  aura: { to: 'allies', radius: 0, generals: false, kind: 'spell', reaches: ['hand', 'spell'], grants: [{ type: 'ModifierManaCostChange', buffs: { manaCost } }] },
});

function newState({ rules }: Context, seed: number, mana: [number, number]): GameState {
  const player = (own: number): PlayerState => ({
    mana: own, maxMana: own, hasStartingHand: false, winner: false, spellActive: false, spell: null,
    replacesMade: 0, noTwoAlike: false, hand: Array(rules.handSize).fill(null), deck: [], receivers: [],
  });
  return {
    status: 'new', turn: 0, turnEnded: false, turnsOf: [], current: 0,
    players: [player(mana[0]), player(mana[1])],
    cards: {}, board: [], neutralReceivers: [], unresolved: [], followUp: null, buffering: false, buffer: [],
    unitsSummoned: [], fallen: [], spellsCast: [], damageThisTurn: [], spellsThisTurn: 0, summonedThisTurn: [], attackers: [], minionsPlayed: [], putOnBoard: [],
    healedThisTurn: false, fallenByCause: [], heals: [0, 0], doneBySpells: [], handedTo: [], forgotten: [], lists: {},
    nextIndex: 1, rng: seed >>> 0,
  };
}

const startsInHand = (ctx: Context, id: number): boolean => {
  const definition = definitionOf(ctx, id);
  return 'abilities' in definition && definition.abilities?.some(({ type }) => type === 'ModifierStartsInHand') === true;
};

export function createGame(
  ctx: Context,
  { decks, seed }: { decks: [number[], number[]]; seed: number },
  observer?: Observer,
): GameState {
  const { rules } = ctx;
  const state = newState(ctx, seed, [rules.startingMana, rules.startingMana + 1]);
  const resolver = new Resolver(ctx, state, observer);

  const middle = Math.floor(rules.board.rows / 2);
  ([0, 1] as const).forEach((owner) => {
    const [id] = decks[owner];
    if (id === undefined || !unitDefinition(ctx, id).general) throw new Error('A deck must start with a general');
    placeGeneral(resolver, owner, id, { x: owner === 0 ? 0 : rules.board.columns - 1, y: middle });
  });

  ([0, 1] as const).forEach((owner) => {
    const { hand, deck } = state.players[owner];
    const ids = decks[owner].slice(1);
    if (ids.length < rules.openingHand) throw new Error('Deck is too small');
    ids.forEach((id) => definitionOf(ctx, id)); // reject unknown cards now, not mid-game
    const add = (id: number, location: 'hand' | 'deck') => {
      const card = Object.assign(createCard(resolver, id, owner), { location });
      arrive(resolver, card);
      return card.index;
    };
    state.players[owner].noTwoAlike = new Set(decks[owner]).size === decks[owner].length;
    const first = ids.findIndex((id) => startsInHand(ctx, id)); // only one does, after the others and whatever it is
    if (first !== -1) hand[rules.openingHand] = add(ids.splice(first, 1)[0]!, 'hand');
    for (let slot = 0; slot < rules.openingHand; slot += 1) {
      hand[slot] = add(ids.splice(resolver.nextInDeck(ids.length), 1)[0]!, 'hand');
    }
    deck.push(...ids.map((id) => add(id, 'deck')));
    readySpell(resolver, owner);
  });

  for (const at of rules.manaTiles) {
    placeOnBoard(resolver, createTile(resolver, MANA_TILE_ID, { type: 'ModifierCollectableBonusMana' }), at);
  }
  return state;
}

/** A general in its place. What each player has to begin with hangs on this. */
function placeGeneral(r: Resolver, owner: PlayerIndex, id: number, at: Position): Card {
  const general = Object.assign(createCard(r, id, owner), { general: true, exhausted: false });
  general.unattached.unshift({ type: 'PlayerModifierBattlePetManager' });
  placeOnBoard(r, general, at);
  return general;
}

/**
 * Sets up a position. Everything is in its place before any of it works, so the order of the description matters only
 * where the order cards were played in does: for what is triggered first, and which artifact is oldest. Nothing here
 * counts as played or summoned, so no Opening Gambit goes off. The original can do the same: see position.js in the oracle.
 */
export function createPosition(ctx: Context, { players, board = [], seed = 0 }: PositionSetup, observer?: Observer): GameState {
  checkPosition(ctx, { players, board });
  const state = newState(ctx, seed, [players[0].mana, players[1].mana]);
  const r = new Resolver(ctx, state, observer);
  const health: { card: Card; health: number }[] = [];
  const remember = (card: Card, wanted: number | undefined) => { if (wanted !== undefined) health.push({ card, health: wanted }); };

  ([0, 1] as const).forEach((owner) => {
    const setup = players[owner];
    const general = placeGeneral(r, owner, setup.general, setup.at);
    if (setup.maxHealth !== undefined) general.baseHp = setup.maxHealth;
    remember(general, setup.health);
    readySpell(r, owner);
  });
  ([0, 1] as const).forEach((owner) => {
    const { general, hand = [], deck = [] } = players[owner];
    const player = state.players[owner];
    hand.forEach((id, slot) => {
      const card = createCard(r, id, owner);
      player.hand[slot] = card.index;
      arriveIn(r, card, 'hand');
    });
    for (const id of deck) {
      const card = createCard(r, id, owner);
      player.deck.push(card.index);
      arriveIn(r, card, 'deck');
    }
    const all = [general, ...hand, ...deck];
    Object.assign(player, { hasStartingHand: true, noTwoAlike: new Set(all).size === all.length });
  });
  ([0, 1] as const).forEach((owner) => {
    (players[owner].artifacts ?? []).forEach((worn, n) => { wear(r, owner, worn, n - 10); });
  });
  for (const { id, player, at, health: wanted, buffs, provoke = false, rooted = false, frenzy = false, dyingWish, spent = false, exhausted = false } of board) {
    const card = id === MANA_TILE_ID ? createTile(r, id, { type: 'ModifierCollectableBonusMana' }) : createCard(r, id, player === 2 ? 1 : 0);
    if (spent) card.unattached = [];
    placeOnBoard(r, card, at);
    if (card.kind === 'unit') card.exhausted = exhausted;
    if (buffs) applyModifier(r, card, { type: 'Modifier', buffs: { ...(buffs.atk ? { atk: buffs.atk } : {}), ...(buffs.health ? { maxHP: buffs.health } : {}) } });
    if (provoke) applyModifier(r, card, PROVOKE);
    if (rooted) applyModifier(r, card, ROOTED);
    if (frenzy) applyModifier(r, card, FRENZY);
    if (dyingWish !== undefined) applyModifier(r, card, { type: 'ModifierDyingWishSpawnEntity', summon: dyingWish });
    remember(card, wanted);
  }
  ([0, 1] as const).forEach((owner) => {
    const { spellCost, mechaz0rParts = 0 } = players[owner];
    const general = generalOf(state, owner);
    if (spellCost !== undefined) applyModifier(r, general, dearerSpells(owner, spellCost));
    for (let n = 0; n < mechaz0rParts; n += 1) {
      applyModifier(r, general, { type: 'PlayerModifierMechazorBuildProgress', amount: 1 });
      // The first brings what counts them. The next would bring another if that didn't work yet, and it has to count all at once.
      for (const modifier of general.modifiers) if (/MechazorBuildProgress$/.test(modifier.type)) modifier.active = true;
    }
  });

  for (const { played, modifiers } of Object.values(state.cards)) {
    // Bond and Intensify act as they start working, so they have done that already. Opening Gambits see to this themselves.
    if (played) for (const modifier of modifiers) if (/^Modifier(Bond|Intensify)/.test(modifier.type)) modifier.active = true;
  }
  state.status = 'active';
  wake(r);
  for (const { card, health: wanted } of health) {
    const { maxHp } = statsOf(ctx, card);
    if (wanted > maxHp) throw new Error(`${definitionOf(ctx, card.id).name} can't have ${wanted} health, only ${maxHp}`);
    card.damage = maxHp - wanted;
  }
  ([0, 1] as const).forEach((owner) => {
    const player = state.players[owner];
    const spell = spellOf(ctx, generalOf(state, owner)); // Sunbreaker may have changed it
    const first = player.spell === null ? null : state.cards[player.spell]!;
    if (first && first.id !== spell) {
      first.modifiers = []; // gone at once, so an aura has nothing to take back from it later
      readySpell(r, owner, spell);
    }
    player.spellActive = players[owner].spellReady ?? false;
  });
  wake(r); // for what depends on who is hurt, and what a changed spell costs
  return state;
}

/** Lets every ability see how things are now, oldest first. */
function wake(r: Resolver): void {
  const all = Object.values(r.state.cards).flatMap((card) => card.modifiers.map((modifier) => ({ card, modifier })));
  for (const { card, modifier } of all.sort((a, b) => a.modifier.index - b.modifier.index)) if (!modifier.removed) sync(r, card, modifier);
}

type Worn = NonNullable<PlayerSetup['artifacts']>[number];
/** What an artifact has that buffs its general more and more. */
const GROWING = 'ModifierDeathWatchBuffSelf';

/**
 * Gives a general an artifact it has been wearing. The card itself is gone, as after playing it, and counts as
 * played, by an action before the first: that says which is oldest, and lets Metalmeld remake it.
 */
function wear(r: Resolver, owner: PlayerIndex, { id, durability, triggered = 0 }: Worn, playedBy: number): void {
  const { state } = r;
  const card = createCard(r, id, owner);
  card.playedBy = playedBy;
  const general = generalOf(state, owner);
  placeOnBoard(r, card, general, () => equip(r, card));
  state.board.splice(state.board.indexOf(card.index), 1);
  const receivers = receiverList(r, card);
  receivers.splice(receivers.indexOf(card.index), 1);
  Object.assign(card, { removed: true, location: 'void' });
  const given = general.modifiers.filter((modifier) => modifier.sourceCard === card.index);
  for (const modifier of given.filter(({ type }) => type === GROWING)) {
    for (let n = 0; n < triggered; n += 1) for (const spec of modifier.gives ?? []) applyModifier(r, general, spec, modifier);
  }
  if (durability === undefined) return;
  for (const modifier of given) if (modifier.durability !== undefined) modifier.durability = durability;
}

/** Refuses what no game could contain. */
function checkPosition(ctx: Context, { players, board = [] }: PositionSetup): void {
  const { rules } = ctx;
  const kindOf = (id: number): NonNullable<CardDefinition['kind']> => (id === MANA_TILE_ID ? 'tile' : definitionOf(ctx, id).kind ?? 'unit');
  const fail = (why: string): never => { throw new Error(`Not a position: ${why}`); };
  const taken = new Set<string>();
  const mana: Position[] = [];
  const place = (kind: string, { x, y }: Position) => {
    if (!onBoard(ctx, { x, y })) fail(`${x},${y} is off the board`);
    if (taken.has(`${kind} ${x},${y}`)) fail(`two ${kind}s on ${x},${y}`);
    taken.add(`${kind} ${x},${y}`);
  };
  for (const { general, at, health, maxHealth, mana: own, hand = [], deck = [], artifacts = [], spellCost = 1, mechaz0rParts = 0 } of players) {
    if (!unitDefinition(ctx, general).general) fail(`card ${general} is not a general`);
    place('unit', at);
    if ((health !== undefined && health < 1) || (maxHealth !== undefined && maxHealth < 1)) fail('a general needs at least 1 health');
    if (spellCost < 1) fail(`spells that cost ${spellCost} more`);
    if (mechaz0rParts < 0 || mechaz0rParts >= MECHAZ0R_PARTS) fail(`${mechaz0rParts} parts of MECHAZ0R`);
    if (own < 0 || own > rules.maxMana) fail(`${own} mana`);
    if (hand.length > rules.handSize) fail(`${hand.length} cards in a hand`);
    for (const id of [...hand, ...deck]) if (kindOf(id) === 'tile' || isGeneral(ctx, id)) fail(`card ${id} can't be in a hand or deck`);
    if (artifacts.length > rules.maxArtifacts) fail(`${artifacts.length} artifacts`);
    for (const { id, durability = 1, triggered } of artifacts) {
      if (kindOf(id) !== 'artifact') fail(`card ${id} is not an artifact`);
      const definition = definitionOf(ctx, id);
      const grows = definition.kind === 'artifact' && definition.gives.some(({ type }) => type === GROWING);
      if (triggered !== undefined && !grows) fail(`artifact ${id} has nothing to trigger`);
      if (triggered !== undefined && triggered < 0) fail(`an artifact triggered ${triggered} times`);
      if (durability < 1 || durability > rules.artifactDurability) fail(`an artifact with durability ${durability}`);
    }
  }
  for (const { id, player, at, health, buffs, provoke, rooted, frenzy, dyingWish, spent, exhausted } of board) {
    const kind = kindOf(id);
    if (kind !== 'unit' && kind !== 'tile') fail(`card ${id} can't stay on the board`);
    if (kind === 'unit' && isGeneral(ctx, id)) fail(`a second general, card ${id}`);
    if ((player === undefined) !== (id === MANA_TILE_ID)) fail(`card ${id} ${player === undefined ? 'belongs to nobody' : "can't belong to a player"}`);
    if (kind === 'tile' && (health !== undefined || buffs || exhausted !== undefined)) fail(`tile ${id} has no stats`);
    if (kind === 'tile' && (provoke !== undefined || rooted !== undefined)) fail(`tile ${id} can't provoke or move`);
    if (kind === 'tile' && (frenzy !== undefined || dyingWish !== undefined)) fail(`tile ${id} can't attack or die`);
    if (dyingWish !== undefined && (kindOf(dyingWish) !== 'unit' || isGeneral(ctx, dyingWish))) fail(`card ${dyingWish} can't be summoned by a Dying Wish`);
    if (spent !== undefined && id !== MANA_TILE_ID) fail(`card ${id} holds no mana to use`);
    if (health !== undefined && health < 1) fail(`card ${id} has ${health} health`);
    place(kind, at);
    if (id === MANA_TILE_ID && !spent) mana.push(at);
  }
  for (const { x, y } of mana) if (taken.has(`unit ${x},${y}`)) fail(`a unit on ${x},${y} would have taken the mana there`);
}

function isGeneral(ctx: Context, id: number): boolean {
  const definition = definitionOf(ctx, id);
  return 'general' in definition && definition.general === true;
}
