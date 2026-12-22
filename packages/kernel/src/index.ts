// The engine's public face: pure functions over plain data.
//
//   const engine = createEngine({ cards });
//   let game = engine.createGame({ decks, seed: 1 });
//   const result = engine.step(game, { type: 'endTurn' });
//   if (result.ok) game = result.state; else console.log(result.reason);

import type {
  Card, CardDefinition, Command, GameEvent, GameState, ModifierSpec, Observer, PlayerIndex, PoolEntry,
  PlayerState, Ruleset,
} from './types.ts';
import { bloodboundSpell, cardAt, costOf, definitionOf, pendingChoice, unitAt, unitDefinition, type Context } from './queries.ts';
import { legalCommands, whyIllegal } from './legality.ts';
import { Resolver, type ActionRequest } from './resolver.ts';
import { FINAL_RULES, MANA_TILE_ID } from './rules.ts';
import { copyData } from './copy.ts';
import { arrive, createCard, createTile, placeOnBoard, readySpell } from './board.ts';

export type * from './types.ts';
export { FINAL_RULES } from './rules.ts';
export * as keywords from './keywords.ts';
export { costOf, creepDamage, definitionOf, fallenMinions, poolOf, statsOf, type Context, type Stats } from './queries.ts';

export type StepResult =
  | { ok: true; state: GameState; events: GameEvent[] }
  | { ok: false; reason: string };

export interface Engine {
  context: Context;
  /** Each deck is a list of card IDs, general first. */
  createGame(setup: { decks: [number[], number[]]; seed: number }, observer?: Observer): GameState;
  /** Applies a command. The state passed in is never changed. */
  step(state: GameState, command: Command, observer?: Observer): StepResult;
  legalCommands(state: GameState): Command[];
}

export function createEngine({ cards, rules = FINAL_RULES, pool = [] }: {
  cards: Iterable<CardDefinition>;
  rules?: Ruleset;
  /** Needed only by cards that pick one of the original's cards at random. */
  pool?: readonly PoolEntry[];
}): Engine {
  const ctx: Context = { rules, cards: new Map([...cards].map((c) => [c.id, c])), pool };
  return {
    context: ctx,
    createGame: (setup, observer) => createGame(ctx, setup, observer),
    legalCommands: (state) => legalCommands(ctx, state),
    step(state, command, observer) {
      const reason = whyIllegal(ctx, state, command);
      if (reason) return { ok: false, reason };
      const next = copyData(state);
      const resolver = new Resolver(ctx, next, observer);
      const request = toAction(resolver, command);
      openFollowUp(ctx, state, next, request);
      resolver.run(request, command.type === 'mulligan' ? index0(command.player) : next.current);
      return { ok: true, state: next, events: resolver.events };
    },
  };
}

const index0 = (player: 1 | 2): PlayerIndex => (player === 1 ? 0 : 1);

/** Turns a command, already known to be legal, into the action that carries it out. */
function toAction(resolver: Resolver, command: Command): ActionRequest {
  const { ctx, state } = resolver;
  switch (command.type) {
    case 'mulligan': return { type: 'DrawStartingHandAction', slots: command.indices };
    case 'move': {
      const unit = unitAt(state, command.from)!;
      return { type: 'MoveAction', source: unit, target: unit, to: command.to };
    }
    case 'attack':
      return { type: 'AttackAction', source: unitAt(state, command.from)!, target: unitAt(state, command.to)! };
    case 'play': {
      const card = cardAt(state, state.players[state.current].hand[command.hand]!);
      card.owner = state.current;
      return { type: 'PlayCardFromHandAction', target: card, to: command.at, cost: costOf(ctx, card) };
    }
    case 'spell': {
      const { card } = bloodboundSpell(ctx, state)!;
      return { type: 'PlaySignatureCardAction', target: card, to: command.at, cost: costOf(ctx, card) };
    }
    case 'followup': {
      const { card, followUp } = pendingChoice(state)!;
      return { type: 'PlayCardAction', source: card, to: command.at, target: createCard(resolver, followUp.spell, state.current), cast: followUp };
    }
    case 'cancelFollowup': return { type: 'RollbackToSnapshotAction' };
    case 'replace': return { type: 'ReplaceCardFromHandAction', slots: [command.hand] };
    case 'endTurn': return { type: 'EndTurnAction' };
  }
}

/**
 * Playing a card that needs a second choice saves the game first, so the player can cancel,
 * and holds back reactions until the choice is made.
 */
function openFollowUp(ctx: Context, before: GameState, state: GameState, { type, target }: ActionRequest): void {
  const pending = state.followUp;
  if (type === 'PlayCardAction' && pending && target) { // choice made. There may be another
    const { times = 1, then } = pending.choice;
    if (times > 1) pending.choice = { ...pending.choice, times: times - 1 };
    else if (then) Object.assign(pending, { card: target.index, choice: then });
    else pending.card = null;
    return;
  }
  if ((type !== 'PlayCardFromHandAction' && type !== 'PlaySignatureCardAction') || !target) return;
  const definition = definitionOf(ctx, target.id);
  if (!('followUp' in definition) || !definition.followUp) return;
  state.followUp = { card: target.index, choice: definition.followUp, snapshot: copyData(before) };
  state.buffering = true;
}

const startsInHand = (ctx: Context, id: number): boolean => {
  const definition = definitionOf(ctx, id);
  return 'abilities' in definition && definition.abilities?.some(({ type }) => type === 'ModifierStartsInHand') === true;
};

function createGame(
  ctx: Context,
  { decks, seed }: { decks: [number[], number[]]; seed: number },
  observer?: Observer,
): GameState {
  const { rules } = ctx;
  const player = (mana: number): PlayerState => ({
    mana, maxMana: mana, hasStartingHand: false, winner: false, spellActive: false, spell: null,
    replacesMade: 0, noTwoAlike: false, hand: Array(rules.handSize).fill(null), deck: [], receivers: [],
  });
  const state: GameState = {
    status: 'new', turn: 0, turnEnded: false, current: 0,
    players: [player(rules.startingMana), player(rules.startingMana + 1)],
    cards: {}, board: [], neutralReceivers: [], unresolved: [], followUp: null, buffering: false, buffer: [],
    unitsSummoned: [], fallen: [], spellsCast: [], damageThisTurn: [], spellsThisTurn: 0, attackers: [], minionsPlayed: [], putOnBoard: [],
    healedThisTurn: false, fallenByCause: [], heals: [0, 0], doneBySpells: [], handedTo: [], forgotten: [], lists: {},
    nextIndex: 1, rng: seed >>> 0,
  };
  const resolver = new Resolver(ctx, state, observer);

  const create = (id: number, owner: PlayerIndex, extra: Partial<Card>, first: ModifierSpec[] = []): Card => {
    const card = Object.assign(createCard(resolver, id, owner), extra);
    card.unattached.unshift(...first);
    return card;
  };

  const middle = Math.floor(rules.board.rows / 2);
  ([0, 1] as const).forEach((owner) => {
    const [id] = decks[owner];
    if (id === undefined || !unitDefinition(ctx, id).general) throw new Error('A deck must start with a general');
    const general = create(id, owner, { general: true, exhausted: false }, [{ type: 'PlayerModifierBattlePetManager' }]);
    placeOnBoard(resolver, general, { x: owner === 0 ? 0 : rules.board.columns - 1, y: middle });
  });

  ([0, 1] as const).forEach((owner) => {
    const { hand, deck } = state.players[owner];
    const ids = decks[owner].slice(1);
    if (ids.length < rules.openingHand) throw new Error('Deck is too small');
    ids.forEach((id) => definitionOf(ctx, id)); // reject unknown cards now, not mid-game
    const add = (id: number, location: 'hand' | 'deck') => {
      const card = create(id, owner, { location });
      arrive(resolver, card);
      return card.index;
    };
    state.players[owner].noTwoAlike = new Set(decks[owner]).size === decks[owner].length;
    const first = ids.findIndex((id) => startsInHand(ctx, id)); // only one does, after the others and whatever it is
    if (first !== -1) hand[rules.openingHand] = add(ids.splice(first, 1)[0]!, 'hand');
    for (let slot = 0; slot < rules.openingHand; slot += 1) {
      hand[slot] = add(ids.splice(resolver.randomInt(ids.length), 1)[0]!, 'hand');
    }
    deck.push(...ids.map((id) => add(id, 'deck')));
    readySpell(resolver, owner);
  });

  for (const at of rules.manaTiles) {
    placeOnBoard(resolver, createTile(resolver, MANA_TILE_ID, { type: 'ModifierCollectableBonusMana' }), at);
  }
  return state;
}
