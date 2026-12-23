// The engine's public face: pure functions over plain data.
//
//   const engine = createEngine({ cards });
//   let game = engine.createGame({ decks, seed: 1 });
//   const result = engine.step(game, { type: 'endTurn' });
//   if (result.ok) game = result.state; else console.log(result.reason);

import type { CardDefinition, Command, GameEvent, GameState, Observer, PlayerIndex, PoolEntry, Position, PositionSetup, Ruleset } from './types.ts';
import { bloodboundSpell, cardAt, costOf, definitionOf, pendingChoice, unitAt, type Context } from './queries.ts';
import { legalCommands, movesFrom, whyIllegal } from './legality.ts';
import { Resolver, type ActionRequest } from './resolver.ts';
import { FINAL_RULES } from './rules.ts';
import { copyData } from './copy.ts';
import { createCard } from './board.ts';
import { createGame, createPosition } from './setup.ts';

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
  /** A game that starts in the middle, such as a puzzle. Player 1 is to move, on the first turn. Throws if it can't be set up. */
  createPosition(setup: PositionSetup, observer?: Observer): GameState;
  /** Applies a command. The state passed in is never changed. */
  step(state: GameState, command: Command, observer?: Observer): StepResult;
  legalCommands(state: GameState): Command[];
  /** Where the current player can move the unit on a tile. Much faster than looking through every legal command. */
  movesFrom(state: GameState, from: Position): Position[];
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
    createPosition: (setup, observer) => createPosition(ctx, setup, observer),
    legalCommands: (state) => legalCommands(ctx, state),
    movesFrom: (state, from) => movesFrom(ctx, state, from),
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
