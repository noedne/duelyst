// The resolution loop: a port of the original's GameSession action queue. The order of
// every phase here is deliberate and checked against the original, so change with care.
//
//   each action:      prepare > modify > overwatch > before > pay > execute > action > after
//   queue empty:      game over check > cleanup > after cleanup > refresh active > auras
//   then, if waiting: end the follow-up, or stop buffering
//   then, if ending:  draw cards > expire timed modifiers > start the next turn
//
// Buffering: while a player is choosing a target, or a hidden card is being revealed,
// actions still execute but the events that abilities react to are stored. They are
// delivered, in order, once buffering stops. Only `prepare` and `modify` ignore this.

import type {
  Action, ActionType, Card, CardRef, Casting, Exhaustion, GameEvent, GameState, Modifier, ModifierSpec,
  Observer, Phase, PhaseEvent, PlayerIndex, Position, SharedList,
} from './types.ts';
import {
  canTarget, cardAt, definitionOf, fallenMinions, generalOf, isActive, MECHAZ0R_PARTS, mechaz0rProgress, pendingChoice, samePlace, spellOf, allTiles, unitDefinition, type Context,
} from './queries.ts';
import { coveredBy } from './behaviour.ts';
import { BEHAVIOURS } from './modifiers.ts';
import { DEPTH_FIRST, EXECUTE, PLAYS, prepare } from './actions.ts';
import * as lifecycle from './lifecycle.ts';
import { age, checkCondition, copiesOf, growAura, refreshActive, savedListOf, shouldBeActive, shrinkAura, sync, usesLists, withNewLists } from './lifecycle.ts';
import { letPetsAct } from './pets.ts';
import { nextRandom } from './rng.ts';
import { turnsUntilSpell } from './rules.ts';

export interface ActionRequest {
  type: ActionType;
  player?: PlayerIndex;
  source?: Card | null;
  target?: Card | null;
  to?: Position | null;
  slots?: number[];
  cost?: number;
  cast?: Casting;
  amount?: number;
  inFrontOf?: Card;
  option?: Action['option'];
  exhaustion?: Exhaustion;
  modifier?: Modifier;
  /** ID of a card to create and play. */
  summon?: number;
  /** Abilities to add to it. */
  summonWith?: ModifierSpec[];
  immediate?: boolean;
}

const placeOf = (card: Card): Position => ({ x: card.x, y: card.y });

interface TurnPhases { drawn: boolean; aged: boolean; spellChecked: boolean }

/** A unit with one of these queued against it is treated as already gone. */
const LEAVING: ReadonlySet<ActionType> = new Set(['DieAction', 'KillAction', 'RemoveAction']);

/** Ways of playing a card that set off its Opening Gambit. */
const PLAYED: ReadonlySet<ActionType> = new Set(['PlayCardFromHandAction', 'PlaySignatureCardAction', 'PlayCardAction']);

export class Resolver {
  readonly state: GameState;
  readonly ctx: Context;
  readonly events: GameEvent[] = [];
  private readonly observer: Observer;
  private queue: Action[] = [];
  /** Every action of this step, in the order they were asked for. */
  private submitted: Action[] = [];
  /** What is hatching in this step from copied eggs, by the egg they were copied from. */
  readonly hatching = new Map<number, Card[]>();
  /** Steps that nobody chose, still to come. */
  private steps: { request: ActionRequest; player: PlayerIndex }[] = [];
  private executing: Action | null = null;
  /** Abilities currently triggering, innermost last. */
  private triggering: { card: Card; modifier: Modifier }[] = [];

  // Where the resolver has got to. The modules it is split into read and change these, and
  // nothing else should: lifecycle.ts.
  running = false;
  /** Cards currently arriving on the board, innermost last. */
  readonly arriving: Card[] = [];
  private rollbackRequested = false;
  /** The action whose consequences are being worked out. */
  private resolving: Action | null = null;
  /** The action the current one interrupted. */
  private interrupted: Action | null = null;
  private depth = 0;
  private started = 0;

  constructor(ctx: Context, state: GameState, observer: Observer = {}) {
    this.ctx = ctx;
    this.state = state;
    this.observer = observer;
  }

  // ---- Steps ----

  /** Runs a player's action and everything that follows from it. */
  run(request: ActionRequest, player: PlayerIndex = this.state.current): void {
    if (request.type === 'EndTurnAction' && this.state.followUp) this.rollBack();
    this.steps = [];
    this.runStep(request, player);
    if (this.rollbackRequested) this.rollBack();
    if (request.type === 'EndTurnAction' && this.state.status !== 'over') {
      this.state.turnEnded = false;
      this.steps.push({ request: { type: 'StartTurnAction' }, player: player === 0 ? 1 : 0 });
    }
    for (let next = this.steps.shift(); next; next = this.steps.shift()) {
      const step = { type: next.request.type, player: next.player };
      this.runStep(next.request, next.player);
      this.deliver((card, modifier) => {
        if (modifier.type === 'PlayerModifierBattlePetManager') letPetsAct(this, card, modifier, step);
      });
    }
  }

  /** Adds something nobody chose, for once this step is over. */
  addStep(request: ActionRequest): void {
    if (this.state.status !== 'over') this.steps.push({ request, player: this.state.current });
  }

  private runStep(request: ActionRequest, player: PlayerIndex): void {
    this.running = true;
    const { turn } = this.state;
    this.queue = [this.newAction(request, player, null)];
    this.submitted = [this.queue[0]!];
    this.hatching.clear();
    const done: TurnPhases = { drawn: false, aged: false, spellChecked: false };
    while (this.queue.length > 0) {
      this.execute(this.queue[0]!); // stays at the front of the queue while it runs
      if (this.onlyOneLeft()) {
        this.resolve();
        if (this.onlyOneLeft()) this.whenQueueEmpty(request.type, done);
      }
      this.queue.shift();
    }
    this.recordDeaths(turn);
    this.running = false;
    this.executing = null;
  }

  /**
   * Remembers which minions died in this step. The order matters, since one can be picked at
   * random later. The original goes through its tree of causes level by level, so this does too.
   */
  private recordDeaths(turn: number): void {
    const { state, submitted } = this;
    for (const list of [state.fallen, state.fallenByCause]) while (list.length <= turn) list.push([]);
    const causedBy = ({ index }: Action) => submitted.filter((a) => a.parent?.index === index);
    let level = causedBy(submitted[0]!);
    while (level.length > 0) {
      const next: Action[] = [];
      for (const action of level) { // gets longer as it goes
        if (action.type === 'DieAction' && action.target !== null) this.recordDeath(cardAt(state, action.target), state.fallen[turn]!);
        (action.immediate ? level : next).push(...causedBy(action));
      }
      level = next;
    }
    const follow = (action: Action): void => {
      if (action.type === 'DieAction' && action.target !== null) this.recordDeath(cardAt(state, action.target), state.fallenByCause[turn]!);
      causedBy(action).forEach(follow);
    };
    follow(submitted[0]!);
  }

  private recordDeath(card: Card, list: number[]): void {
    if (card.kind !== 'unit' || card.general || card.wasGeneral || unitDefinition(this.ctx, card.id).token) return;
    list.push(card.index);
  }

  private onlyOneLeft(): boolean { return this.queue.length === 1; }

  private whenQueueEmpty(root: ActionType, done: TurnPhases): void {
    const { state } = this;
    if (state.status === 'over') return;
    if (state.buffering) {
      if (root === 'RollbackToSnapshotAction') return;
      if (!state.followUp) this.submit({ type: 'StopBufferingEventsAction' });
      else if (!this.hasValidChoice()) this.submit({ type: 'EndFollowupAction' });
    } else if (root === 'EndTurnAction') {
      if (!done.drawn) {
        done.drawn = true;
        const extra = generalOf(state, state.current).modifiers
          .reduce((sum, m) => sum + (m.active ? m.extraDraws ?? 0 : 0), 0);
        for (let i = 0; i < this.ctx.rules.drawPerTurn + extra; i += 1) this.submit({ type: 'DrawCardAction' });
      }
      if (!done.aged && this.onlyOneLeft()) {
        done.aged = true;
        this.emit('endTurnAging', this.executing!);
      }
    } else if (root === 'StartTurnAction') {
      const { current, turn, players } = state;
      if (!done.spellChecked) {
        done.spellChecked = true;
        if (!players[current].spellActive && turnsUntilSpell(current, turn, true) <= 0) {
          this.submit({ type: 'ActivateSignatureCardAction' });
        }
      }
      if (!done.aged && this.onlyOneLeft()) {
        done.aged = true;
        this.emit('startTurnAging', this.executing!);
      }
    }
  }

  private hasValidChoice(): boolean {
    const choice = pendingChoice(this.state);
    if (!choice) return false;
    const { needs } = choice.followUp;
    if (needs === 'mechaz0r' && mechaz0rProgress(generalOf(this.state, this.state.current)) < MECHAZ0R_PARTS) return false;
    if (needs === 'fallenMinion' && fallenMinions(this.state, this.state.current).length === 0) return false;
    return allTiles(this.ctx).some((at) => (
      canTarget(this.ctx, this.state, this.state.current, choice.followUp.targets, at, choice.card)
    ));
  }

  // ---- Actions ----

  /** Queues an action caused by the current one, or runs it at once if it is depth-first. */
  submit(request: ActionRequest): void {
    if (this.state.status === 'over') return;
    if (!this.running) throw new Error('Actions can only be submitted while resolving');
    if (this.isPointless(request)) return;
    const { executing } = this;
    const action = this.newAction(request, this.state.current, executing && { index: executing.index, type: executing.type });
    const trigger = this.triggering.at(-1);
    action.trigger = trigger?.modifier.type ?? null;
    action.causes = [...(trigger ? [trigger.modifier.index] : []), ...(this.resolving?.causes ?? [])];
    const cause = trigger?.card ?? this.arriving.at(-1);
    if (action.type === 'DamageAction' && action.causes.length === 0 && executing) executing.damaging = true;
    if (action.source === null && cause) {
      action.source = cause.index;
      action.from = placeOf(cause);
    }
    if (action.type === 'EndFollowupAction' || action.type === 'StopBufferingEventsAction') {
      if (this.state.followUp) this.state.followUp.card = null;
    }
    this.submitted.push(action);
    if (action.immediate) this.execute(action);
    else this.queue.push(action);
  }

  private newAction(request: ActionRequest, player: PlayerIndex, parent: Action['parent']): Action {
    const owner = request.player ?? player;
    const target = request.summon === undefined
      ? request.target ?? null : this.createCard(request.summon, owner, request.summonWith);
    const action: Action = {
      index: -1, // numbered when it runs, not when it is queued
      type: request.type,
      player: owner,
      parent,
      root: parent && this.submitted[0]!.index,
      source: request.source?.index ?? null,
      target: target?.index ?? null,
      to: request.to ?? (target && placeOf(target)),
      trigger: null,
      causes: [],
      immediate: request.immediate ?? DEPTH_FIRST.has(request.type),
      from: request.source ? placeOf(request.source) : null,
    };
    if (request.slots) action.slots = request.slots;
    if (request.cost) action.cost = request.cost;
    if (request.cast) {
      action.cast = request.cast;
      if (request.source && target) target.followUpOf = request.source.index;
    }
    if (request.inFrontOf) action.inFrontOf = request.inFrontOf.index;
    if (request.option) action.option = request.option;
    if (request.exhaustion) action.exhaustion = request.exhaustion;
    if (request.amount !== undefined) action.amount = request.amount;
    if (request.modifier) action.modifier = request.modifier;
    return action;
  }

  /** Effects can't target a unit that is gone or doomed, or summon onto an occupied tile. */
  private isPointless(request: ActionRequest): boolean {
    const { type, target, to, summon } = request;
    if (PLAYS.has(type) && target?.kind === 'unit') return to != null && this.unitAt(to) !== undefined;
    if (summon !== undefined) return to != null && this.makesUnit(summon) && this.unitAt(to) !== undefined;
    if (type === 'RefreshExhaustionAction' && this.isRushPrevented(target!)) return true;
    if (type === 'RemoveModifierAction' || type === 'RevealHiddenCardAction' || !target?.played) return false;
    return target.removed || (!(request.immediate ?? DEPTH_FIRST.has(type)) && this.isDoomed(target));
  }

  /** Night Watcher holds back Rush, but not other things that ready a unit. */
  private isRushPrevented(unit: Card): boolean {
    if (unit.general || this.triggering.at(-1)?.modifier.type !== 'ModifierFirstBlood') return false;
    let prevented = false;
    this.deliver((_card, m) => { if (m.active && m.type === 'ModifierInvalidateRush') prevented = true; });
    return prevented;
  }

  private makesUnit(id: number): boolean {
    const { kind } = definitionOf(this.ctx, id);
    return kind === undefined || kind === 'unit';
  }

  private execute(action: Action): void {
    const depthFirst = action.immediate;
    const { executing: outer, interrupted, resolving } = this;
    this.executing = action;
    this.interrupted = depthFirst ? outer : null;
    this.resolving = action;
    action.index = this.nextIndex(); // clean-up order depends on this
    if (depthFirst) this.depth += 1;
    const { started, state } = this;
    this.started += 1;
    state.unresolved.push(action);

    prepare(this, action);
    this.deliver((card, modifier) => {
      if (modifier.active) this.trigger(card, modifier, () => BEHAVIOURS[modifier.type].modify?.(this, card, modifier, action));
    });
    if (action.type === 'RevealHiddenCardAction') state.buffering = true;
    this.emit('overwatch', action);
    this.emit('before', action);
    state.players[action.player].mana -= action.cost ?? 0;
    EXECUTE[action.type](this, action);
    this.emit('action', action);
    this.emit('after', action);
    this.record(action, started);

    if (depthFirst) {
      this.depth -= 1;
      this.executing = outer;
      this.interrupted = interrupted;
      this.resolving = resolving;
    }
  }

  private record(action: Action, started: number): void {
    const refTo = (index: number | null): CardRef | null => {
      if (index === null) return null;
      const card = cardAt(this.state, index);
      return card.played ? { id: card.id, ...placeOf(card) } : { id: card.id };
    };
    const inHand = action.target !== null && !cardAt(this.state, action.target).played;
    const event: GameEvent = {
      type: action.type,
      started,
      depth: this.depth,
      parent: action.parent?.type ?? null,
      player: action.player === 0 ? 1 : 2,
      source: refTo(action.source),
      target: refTo(action.target),
      to: action.to ?? (inHand ? { x: -1, y: -1 } : null),
    };
    if (action.damage !== undefined) event.damage = action.damage;
    if (action.modifier) event.modifier = action.modifier.type;
    this.events.push(event);
    this.observer.onAction?.(event, this.state);
  }

  // ---- Resolution, once the queue has emptied ----

  private resolve(): void {
    const { state } = this;
    const actions = state.unresolved;
    if (actions.length === 0) return;
    state.unresolved = [];
    this.checkGameOver();

    if (actions[0]?.type === 'EndTurnAction' || actions[0]?.type === 'StartTurnAction') actions.shift();
    if (actions.length > 0) {
      const last = this.executing!;
      for (const action of actions) this.emit('cleanup', action);
      for (const action of actions) this.emit('afterCleanup', action);
      this.emit('active', last);
      this.emit('removeAura', last);
      this.emit('addAura', last);
    }

    if (state.status === 'new' && this.onlyOneLeft() && state.players.every((p) => p.hasStartingHand)) {
      state.status = 'active';
      for (const card of Object.values(state.cards)) {
        for (const modifier of [...card.modifiers]) sync(this, card, modifier);
      }
    }
  }

  private checkGameOver(): void {
    const { state } = this;
    if (state.buffering || state.status === 'over') return;
    const survivors = () => ([0, 1] as const).filter((p) => !generalOf(state, p).removed);
    if (survivors().length === 2) return;
    this.deliver((card, modifier) => { if (modifier.active) BEHAVIOURS[modifier.type].generalLost?.(this, card, modifier); });
    const alive = survivors();
    if (alive.length === 2) return;
    if (alive.length === 1) state.players[alive[0]!].winner = true; // both dead is a draw
    state.status = 'over';
  }

  // ---- Events ----

  /** Tells every ability about a phase, or stores the event if the game is buffering. */
  private emit(phase: Phase, action: Action): void {
    if (this.state.buffering) this.state.buffer.push({ phase, action });
    else this.emitNow({ phase, action });
  }

  private emitNow(event: PhaseEvent): void {
    const { resolving } = this;
    this.resolving = event.action;
    this.deliver((card, modifier) => this.react(event, card, modifier), (card) => {
      if (event.phase === 'cleanup') this.cleanUp(card, event.action.index);
    });
    this.resolving = resolving;
    // Something started buffering in response, so everyone hears this again afterwards.
    if (this.state.buffering) this.state.buffer.push(event);
  }

  private react({ phase, action }: PhaseEvent, card: Card, modifier: Modifier): void {
    const behaviour = BEHAVIOURS[modifier.type];
    if (phase === 'action' && action.target === card.index && action.damage && modifier.durability) {
      modifier.durability -= 1; // however much damage it was
    }
    switch (phase) {
      case 'overwatch':
        if (modifier.active) this.trigger(card, modifier, () => behaviour.overwatch?.(this, card, modifier, action));
        break;
      case 'before':
      case 'action':
      case 'afterCleanup':
        if (modifier.active && !action.causes.includes(modifier.index)) this.trigger(card, modifier, () => behaviour[phase]?.(this, card, modifier, action));
        break;
      case 'active': refreshActive(this, card, modifier); break;
      case 'removeAura': shrinkAura(this, card, modifier); break;
      case 'addAura': growAura(this, card, modifier); break;
      case 'endTurnAging': age(this, card, modifier, 'end'); break;
      case 'startTurnAging': age(this, card, modifier, 'start'); break;
      case 'after': behaviour.after?.(this, card, modifier, action); break;
      default: break;
    }
  }

  /** Visits cards in event order: current player, opponent, then neutral. */
  private deliver(
    visit: (card: Card, modifier: Modifier) => void, first?: (card: Card) => void,
  ): void {
    const { state } = this;
    const visitCards = (indices: number[], isNeutral: boolean) => {
      for (const index of indices) {
        const card = cardAt(state, index);
        if (card.location !== 'void') {
          first?.(card);
          for (const modifier of [...card.modifiers]) {
            if (!modifier.removed) visit(card, modifier);
          }
        }
        if (isNeutral && state.buffering) break;
      }
    };
    const { current } = state;
    for (const p of [current, current === 0 ? 1 : 0] as const) {
      const { receivers, hand, deck, spell } = state.players[p];
      visitCards([...receivers, ...[...hand, ...deck, spell].filter((i) => i !== null)], false);
    }
    visitCards([...state.neutralReceivers], true);
  }

  /** Whatever happens inside is this modifier's doing: its card is the source. */
  trigger(card: Card, modifier: Modifier, run: () => void): void {
    this.triggering.push({ card, modifier });
    try { run(); } finally { this.triggering.pop(); }
  }

  /** Unlike other events, these are never held back. */
  announce(moment: 'startTurn' | 'endTurn'): void {
    this.deliver((card, modifier) => {
      if (modifier.active) this.trigger(card, modifier, () => BEHAVIOURS[modifier.type][moment]?.(this, card, modifier));
      if (moment === 'endTurn') BEHAVIOURS[modifier.type].turnEnded?.(this, card, modifier);
    });
  }

  /** Delivers everything that was stored. A reaction can start buffering again partway. */
  stopBuffering(): void {
    const { state } = this;
    const stored = state.buffer;
    Object.assign(state, { followUp: null, buffering: false, buffer: [] });
    if (state.status === 'over') return;
    this.checkGameOver();
    for (let i = 0; i < stored.length; i += 1) {
      this.emitNow(stored[i]!);
      if (state.buffering && i + 1 < stored.length) {
        state.buffer.push(...stored.slice(i + 1));
        break;
      }
    }
  }

  // ---- Cancelling a follow-up ----

  requestRollback(): void { this.rollbackRequested = true; }

  /** Restores the game from before the card was played. Randomness is not rewound. */
  private rollBack(): void {
    this.rollbackRequested = false;
    const { followUp, rng } = this.state;
    if (!followUp) return;
    const state = Object.assign(this.state, followUp.snapshot, {
      rng, followUp: null, buffering: false, buffer: [], unresolved: [],
    });

    // The original rebuilds its lists from the board, so event order can change here.
    state.neutralReceivers = [];
    for (const player of state.players) player.receivers = [];
    for (const index of state.board) this.receiverList(cardAt(state, index)).push(index);
    const cards = Object.values(state.cards);
    const lists: GameState['lists'] = {};
    for (const card of cards) {
      for (const modifier of card.modifiers) {
        modifier.active = false;
        delete modifier.counted;
        delete modifier.cost;
        delete modifier.pets;
        if (modifier.listFrom !== undefined) modifier.list = structuredClone(state.lists[modifier.listFrom]!); // no longer shared
        delete modifier.listFrom;
        for (const key of ['summonWith', 'savedWith'] as const) {
          if (usesLists(modifier[key])) modifier[key] = withNewLists(this, modifier[key], lists);
        }
        if (modifier.index in state.lists) {
          modifier.list ??= savedListOf(modifier); // its own was never touched by its copies
          modifier.savedList = state.lists[modifier.index]!;
        }
      }
    }
    state.lists = lists;
    for (const card of cards) {
      for (const modifier of [...card.modifiers]) {
        modifier.active = shouldBeActive(this, card, modifier);
        modifier.wasActive = modifier.active;
        checkCondition(this, card, modifier);
        BEHAVIOURS[modifier.type].recount?.(this, card, modifier);
        if (modifier.active) BEHAVIOURS[modifier.type].counting?.(this, card, modifier);
        if (modifier.aura) {
          modifier.coverage = { cards: modifier.active ? coveredBy(this, card, modifier.aura) : [], leaving: [], stale: true };
        }
      }
    }
  }

  // ---- Modifiers: see lifecycle.ts ----

  applyModifier(card: Card, spec: ModifierSpec, parent: Modifier | null = null): void { lifecycle.applyModifier(this, card, spec, parent); }
  removeModifier(card: Card, modifier: Modifier): void { lifecycle.removeModifier(this, card, modifier); }
  attach(card: Card, modifier: Modifier): void { lifecycle.attach(this, card, modifier); }
  unattach(card: Card, modifier: Modifier): void { lifecycle.unattach(this, card, modifier); }
  moveModifier(modifier: Modifier, from: Card, to: Card): void { lifecycle.moveModifier(this, modifier, from, to); }
  swapGenerals(modifier: Modifier): void { lifecycle.swapGenerals(this, modifier); }
  parentOf(modifier: Modifier): Modifier | null { return lifecycle.parentOf(this, modifier); }
  specOf(modifier: Modifier): ModifierSpec { return lifecycle.specOf(modifier); }
  listOf(modifier: Modifier): SharedList { return lifecycle.listOf(this, modifier); }
  identityOf(card: Card): ModifierSpec[] { return lifecycle.identityOf(this, card); }

  // ---- Cards and the board ----

  createCard(id: number, owner: PlayerIndex, extra: ModifierSpec[] = []): Card {
    const definition = definitionOf(this.ctx, id);
    if (definition.kind === 'spell') return this.newCard(id, owner, 'spell', [...definition.abilities ?? [], ...extra]);
    if (definition.kind === 'artifact') return this.newCard(id, owner, 'artifact', extra);
    if (definition.kind === 'tile') return this.newCard(id, owner, 'tile', [...definition.abilities, ...extra]);
    return this.newCard(id, owner, 'unit', [{ type: 'ModifierStrikeback' }, ...definition.abilities ?? [], ...extra]);
  }

  /** A copy of a unit as it is now: just as hurt, with its buffs and without whatever it has lost. */
  cloneUnit(unit: Card, owner: PlayerIndex): Card {
    const copy = this.newCard(unit.id, owner, 'unit', [{ type: 'ModifierStrikeback' }, ...copiesOf(this, unit)]);
    copy.damage = unit.damage;
    return copy;
  }

  createTile(id: number, ability: ModifierSpec): Card { return this.newCard(id, null, 'tile', [ability]); }

  private newCard(id: number, owner: PlayerIndex | null, kind: Card['kind'], abilities: ModifierSpec[]): Card {
    const card: Card = {
      index: this.nextIndex(), id, owner, kind, location: 'void', x: -1, y: -1, general: false,
      played: false, removed: false, awaitingCleanup: null, damage: 0, exhausted: true,
      movesMade: 0, attacksMade: 0, modifiers: [], unattached: structuredClone(abilities),
      arrived: null, summoned: false,
    };
    this.state.cards[card.index] = card;
    return card;
  }

  /** Takes a card out of wherever it currently is. */
  detach(card: Card): void {
    const { state } = this;
    for (const player of state.players) {
      const { hand, deck } = player;
      if (player.spell === card.index) player.spell = null;
      const slot = hand.indexOf(card.index);
      if (slot !== -1) hand[slot] = null;
      const position = deck.indexOf(card.index);
      if (position !== -1) deck.splice(position, 1);
    }
    const at = state.board.indexOf(card.index);
    if (at !== -1) state.board.splice(at, 1);
  }

  /** Puts a fresh Bloodbound Spell in its place, replacing any that is still there. */
  readySpell(owner: PlayerIndex): void {
    const id = spellOf(this.ctx, generalOf(this.state, owner));
    if (id === undefined) return;
    const card = this.createCard(id, owner);
    card.location = 'spell';
    this.state.players[owner].spell = card.index;
    this.arrive(card);
  }

  /** Brings a card's modifiers up to date with a new location, attaching them if needed. */
  arrive(card: Card): void {
    this.arriving.push(card);
    for (const modifier of [...card.modifiers]) sync(this, card, modifier);
    const specs = card.unattached;
    card.unattached = [];
    for (const spec of specs) this.applyModifier(card, spec);
    this.arriving.pop();
  }

  placeOnBoard(card: Card, { x, y }: Position, onArrival?: () => void): void {
    this.detach(card);
    this.state.board.push(card.index);
    Object.assign(card, { location: 'board', x, y, played: true, removed: false, awaitingCleanup: null });
    card.arrived = this.running ? this.turnNow() : null;
    this.arriving.push(card);
    this.arrive(card);
    this.receiverList(card).push(card.index);
    if (!card.general) card.exhausted = true;
    onArrival?.();
    this.arriving.pop();
  }

  private receiverList(card: Card): number[] {
    return card.owner === null ? this.state.neutralReceivers : this.state.players[card.owner].receivers;
  }

  /** Dead cards stop reacting and lose their modifiers, newest first. */
  private cleanUp(card: Card, actionIndex: number): void {
    if (card.awaitingCleanup === null || actionIndex < card.awaitingCleanup) return;
    card.awaitingCleanup = null;
    card.location = 'void';
    for (const list of [this.state.neutralReceivers, ...this.state.players.map((p) => p.receivers)]) {
      const at = list.indexOf(card.index);
      if (at !== -1) list.splice(at, 1);
    }
    for (const modifier of [...card.modifiers].reverse()) this.removeModifier(card, modifier);
  }

  /** The turn being played. The count goes up as a turn ends, before the next one starts. */
  private turnNow(): number { return this.state.turn - (this.state.turnEnded ? 1 : 0); }

  /** On the board since this turn, and not about to leave it. */
  arrivedThisTurn(card: Card): boolean {
    return card.arrived === this.turnNow() && isActive(card) && !this.isDoomed(card);
  }

  /** The turn has ended, and not because of the action running now. Units played since don't count. */
  isEndingTurn(card: Card): boolean {
    const [step] = this.submitted;
    return this.running && this.state.turnEnded && step?.type === 'EndTurnAction' && this.executing !== null && this.executing !== step
      && (card.playedBy === undefined || card.playedBy < step.index);
  }

  /** The card whose play this step began with, or the one that asked for this second choice. */
  rootCard(): Card | null {
    const [step] = this.submitted;
    if (!step || !PLAYS.has(step.type) || step.target === null) return null;
    let card = cardAt(this.state, step.target);
    while (card.followUpOf !== undefined) card = cardAt(this.state, card.followUpOf);
    return card;
  }

  units(): Card[] {
    return this.state.board.map((i) => cardAt(this.state, i)).filter((c) => c.kind === 'unit');
  }

  /** Already queued to leave the board. The original treats such units as gone. */
  isDoomed(card: Card): boolean {
    return this.queue.some((a) => a !== this.executing && LEAVING.has(a.type) && a.target === card.index);
  }

  unitAt(at: Position): Card | undefined {
    return this.units().find((c) => samePlace(c, at) && !this.isDoomed(c));
  }

  tileAt(at: Position): Card | undefined {
    return this.state.board.map((i) => cardAt(this.state, i))
      .find((c) => c.kind === 'tile' && samePlace(c, at) && !this.isDoomed(c));
  }

  /** Whether this player has a tile, such as shadow creep, queued for this spot. */
  isTileComing(at: Position, owner: Card['owner']): boolean {
    return this.queue.some((a) => a !== this.executing && PLAYS.has(a.type) && a.to !== null && samePlace(a.to, at)
      && a.target !== null && cardAt(this.state, a.target).kind === 'tile' && cardAt(this.state, a.target).owner === owner);
  }

  /** The card being played right now, unless it is being summoned silently. */
  cardBeingPlayed(): Card | null {
    const { executing, interrupted } = this;
    const action = executing?.type === 'ApplyModifierAction' && interrupted && PLAYED.has(interrupted.type) ? interrupted : executing;
    return action && PLAYED.has(action.type) && action.target !== null ? cardAt(this.state, action.target) : null;
  }

  startBuffering(): void { this.state.buffering = true; }

  /** Occupied, or about to be by something queued. */
  isBlocked(at: Position): boolean {
    return this.unitAt(at) !== undefined || this.queue.some((a) => a !== this.executing
      && PLAYS.has(a.type) && a.to !== null && samePlace(a.to, at)
      && a.target !== null && cardAt(this.state, a.target).kind === 'unit');
  }

  // ---- The rest ----

  /** Numbers cards, modifiers and actions, in one sequence as the original does. */
  nextIndex(): number {
    const index = this.state.nextIndex;
    this.state.nextIndex += 1;
    return index;
  }

  randomInt(max: number): number {
    const { state, value } = nextRandom(this.state.rng);
    this.state.rng = state;
    const result = Math.floor(value * max);
    this.observer.onDraw?.({ value, max, result });
    return result;
  }
}
