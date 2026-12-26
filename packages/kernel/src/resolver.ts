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
//
// The resolver is split into modules whose functions take it as `r`: lifecycle.ts for modifiers,
// board.ts for cards and the board, events.ts for phases and buffering, rollback.ts for
// cancelling a choice. Other files call those functions directly.
//
// Where the resolver has got to (what is queued, executing, arriving) is private to it. Other
// files can read it, and change it only through whileArriving() and whileResolving().

import type {
  Action, ActionType, Card, CardRef, Casting, DamageRecord, Exhaustion, GameEvent, GameState, Modifier, ModifierType, ModifierSpec,
  Observer, PlayerIndex, Position,
} from './types.ts';
import {
  canTarget, cardAt, definitionOf, fallenMinions, generalOf, MECHAZ0R_PARTS, mechaz0rProgress, pendingChoice, allTiles, spellOf, unitDefinition, type Context,
  deckOf, opponentOf,
} from './queries.ts';
import { damageOf, isDamage } from './behaviour.ts';
import { BEHAVIOURS } from './modifiers.ts';
import { DEPTH_FIRST, EXECUTE, prepare } from './actions.ts';
import { PLAYS } from './plays.ts';
import * as board from './board.ts';
import { emit } from './events.ts';
import { sync } from './lifecycle.ts';
import { restoreSnapshot, throwAway } from './rollback.ts';
import { letPetsAct } from './pets.ts';
import { isStuckInHand, recordForTrials } from './trials.ts';
import { nextRandom } from './rng.ts';

/** The original finds these cards by their place in a hand or deck, and names no target. */
const FOUND_BY_SLOT: ReadonlySet<ActionType> = new Set(['RemoveCardFromHandAction', 'RemoveCardFromDeckAction']);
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
  around?: Position;
  inFrontOf?: Card;
  behind?: Card;
  spell?: number;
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

/** Ways of playing a card that set off its Opening Gambit. */
const PLAYED: ReadonlySet<ActionType> = new Set(['PlayCardFromHandAction', 'PlaySignatureCardAction', 'PlayCardAction']);

/** What plays a card or puts it in a hand makes it that player's. */
const CLAIMS: ReadonlySet<ActionType> = new Set([...PLAYS, 'PutCardInHandAction']);

const ARRIVES: ReadonlySet<ActionType> = new Set([...CLAIMS, 'PutCardInDeckAction']);

export class Resolver {
  readonly state: GameState;
  readonly ctx: Context;
  readonly events: GameEvent[] = [];
  private readonly observer: Observer;
  /** Every action of this step, in the order they were asked for. */
  private submitted: Action[] = [];
  /** What is hatching in this step from copied eggs, by the egg they were copied from. */
  readonly hatching = new Map<number, Card[]>();
  /** Steps that nobody chose, still to come. */
  private steps: { request: ActionRequest; player: PlayerIndex }[] = [];
  /** Abilities currently triggering, innermost last. */
  private triggering: { card: Card; modifier: Modifier }[] = [];

  // Where the resolver has got to. Read through the getters below.
  #running = false;
  /** The turn the running step started in. */
  #stepTurn = 0;
  #queue: Action[] = [];
  #executing: Action | null = null;
  #resolving: Action | null = null;
  readonly #arriving: Card[] = [];
  readonly #unheard: Card[] = [];
  private rollbackRequested = false;
  /** The action the current one interrupted. */
  private interrupted: Action | null = null;
  private depth = 0;
  private started = 0;

  constructor(ctx: Context, state: GameState, observer: Observer = {}) {
    this.ctx = ctx;
    this.state = state;
    this.observer = observer;
  }

  /** Whether a step is being worked out. Outside one, nothing can be submitted. */
  get running(): boolean { return this.#running; }
  /** Actions still to run in this step. The one running now is at the front, unless it jumped the queue. */
  get queue(): readonly Action[] { return this.#queue; }
  get executing(): Action | null { return this.#executing; }
  /** The action whose consequences are being worked out. */
  get resolving(): Action | null { return this.#resolving; }
  /** Cards currently arriving on the board, innermost last. */
  get arriving(): readonly Card[] { return this.#arriving; }

  /** Runs `then` with this card arriving: what its abilities do on the way comes from it. */
  whileArriving(card: Card, then: () => void): void {
    this.#arriving.push(card);
    then();
    this.#arriving.pop();
  }

  /** The same for a card that is new to the game. It hears of nothing until it is there. */
  whileNew(card: Card, then: () => void): void {
    this.#unheard.push(card);
    then();
    this.#unheard.pop();
  }

  /** Runs `then` with this action as the one whose consequences are being worked out. */
  whileResolving(action: Action, then: () => void): void {
    const outer = this.#resolving;
    this.#resolving = action;
    then();
    this.#resolving = outer;
  }

  // ---- Steps ----

  /** Runs a player's action and everything that follows from it. */
  run(request: ActionRequest, player: PlayerIndex = this.state.current): void {
    if (request.type === 'EndTurnAction' && this.state.followUp) this.rollBack();
    this.steps = [];
    this.runStep(request, player);
    if (this.rollbackRequested) this.rollBack();
    this.deliver((card, modifier) => {
      if (modifier.type === 'PlayerModifierBattlePetManager') letPetsAct(this, card, modifier, { type: request.type, player }, true);
    });
    if (request.type === 'EndTurnAction' && this.state.status !== 'over') {
      this.state.turnEnded = false;
      this.steps.push({ request: { type: 'StartTurnAction' }, player: this.state.extraTurn ? player : opponentOf(player) });
    }
    for (let next = this.steps.shift(); next; next = this.steps.shift()) {
      const step = { type: next.request.type, player: next.player };
      this.runStep(next.request, next.player);
      this.deliver((card, modifier) => {
        if (modifier.type === 'PlayerModifierBattlePetManager') letPetsAct(this, card, modifier, step, false);
      });
    }
  }

  /** Adds something nobody chose, for once this step is over. */
  addStep(request: ActionRequest): void {
    if (this.state.status !== 'over') this.steps.push({ request, player: this.state.current });
  }

  private runStep(request: ActionRequest, player: PlayerIndex): void {
    this.#running = true;
    const { turn } = this.state;
    const wasOver = this.state.status === 'over';
    this.#stepTurn = turn;
    this.#queue = [this.newAction(request, player, null)];
    this.submitted = [this.#queue[0]!];
    this.hatching.clear();
    const done: TurnPhases = { drawn: false, aged: false, spellChecked: false };
    while (this.#queue.length > 0) {
      this.execute(this.#queue[0]!); // stays at the front of the queue while it runs
      if (this.onlyOneLeft()) {
        this.resolve();
        if (this.onlyOneLeft()) this.whenQueueEmpty(request.type, done);
      }
      this.#queue.shift();
    }
    this.recordDeaths(turn);
    this.recordStep(turn);
    this.#running = false;
    this.#executing = null;
    if (!wasOver && this.state.status === 'over') throwAway(this); // the original ends the game by throwing it away
  }

  /**
   * Remembers which minions died in this step. The order matters, since one can be picked at
   * random later. The original goes through its tree of causes level by level, so this does too.
   */
  private recordDeaths(turn: number): void {
    const { state, submitted } = this;
    for (const list of [state.fallen, state.fallenByCause]) while (list.length <= turn) list.push([]);
    state.fallen[turn]!.push(...this.deathsThisStep());
    const causedBy = ({ index }: Action) => submitted.filter((a) => a.parent?.index === index);
    const follow = (action: Action): void => {
      if (action.type === 'DieAction' && action.target !== null) this.recordDeath(cardAt(state, action.target), state.fallenByCause[turn]!);
      causedBy(action).forEach(follow);
    };
    follow(submitted[0]!);
  }

  /** What later cards ask about this turn or the last. The step that ends a turn is the last one in it. */
  private recordStep(turn: number): void {
    const { state, submitted } = this;
    const [root] = submitted;
    while (state.attackers.length <= turn) state.attackers.push([]);
    state.attackers[turn]!.push(...submitted.flatMap(({ type, source }) => (type === 'AttackAction' && source !== null ? [source] : [])));
    if (root?.type === 'EndTurnAction') {
      state.damageThisTurn = [];
      state.spellsThisTurn = 0;
      state.summonedThisTurn = [];
      return;
    }
    state.summonedThisTurn.push(...this.levelByLevel().flatMap(({ type, target }) => (
      PLAYS.has(type) && !type.endsWith('AsTransformAction') && target !== null && cardAt(state, target).kind === 'unit' ? [target] : [])));
    if (this.isSpellPlayed()) state.spellsThisTurn += 1;
    state.damageThisTurn.push(...submitted.filter(isDamage).map(({ type, source, amount = 0, damage }): DamageRecord => ({
      type, source, amount, total: damage ?? null,
    })));
  }

  private isSpellPlayed(): boolean {
    const [root] = this.submitted;
    if (!root || !PLAYS.has(root.type) || root.target === null) return false;
    const card = cardAt(this.state, root.target);
    return card.kind === 'spell' && card.followUpOf === undefined;
  }

  /** Spells a player has cast this turn, oldest first, without second choices or what cards cast. */
  spellsCastThisTurn(player: PlayerIndex): Card[] {
    return this.state.putOnBoard.filter((put) => put.player === player && (put.type === 'PlayCardFromHandAction' || put.type === 'PlaySignatureCardAction'))
      .map(({ card }) => cardAt(this.state, card)).filter((card) => card.kind === 'spell' && card.arrived === board.turnNow(this));
  }

  /** Spells played this turn, with the one being played. */
  spellsPlayed(): number { return this.state.spellsThisTurn + Number(this.isSpellPlayed()); }

  /**
   * How often damage was dealt this turn, counting what is still queued. After a cancelled choice the original
   * works out old damage again: what changed it is forgotten, and an attack is worth its attacker's Attack now.
   */
  timesDamaged(): number {
    const { damageThisTurn } = this.state;
    for (const record of damageThisTurn) record.total ??= damageOf(this, record);
    const now = this.submitted.filter(isDamage).map((action) => action.damage ?? damageOf(this, action));
    return [...damageThisTurn.map((record) => record.total!), ...now].filter((total) => total > 0).length;
  }

  /** Minions that have died so far in this step, in the order the original lists them. */
  private deathsThisStep(): number[] {
    const deaths: number[] = [];
    for (const { type, target } of this.levelByLevel()) {
      if (type === 'DieAction' && target !== null) this.recordDeath(cardAt(this.state, target), deaths);
    }
    return deaths;
  }

  /** This step's actions, level by level through the tree of what caused what, as the original lists them. */
  private levelByLevel(): Action[] {
    const { submitted } = this;
    const causedBy = ({ index }: Action) => submitted.filter((a) => a.parent?.index === index);
    const listed = [submitted[0]!];
    let level = causedBy(submitted[0]!);
    while (level.length > 0) {
      const next: Action[] = [];
      for (const action of level) { // gets longer as it goes
        listed.push(action);
        (action.immediate ? level : next).push(...causedBy(action));
      }
      level = next;
    }
    return listed;
  }

  /** A player's dead minions, latest turn first. The original counts those that died earlier in this step too. */
  fallenMinions(player: PlayerIndex): Card[] {
    if (!this.#running) return fallenMinions(this.ctx, this.state, player);
    return fallenMinions(this.ctx, this.state, player, { turn: this.#stepTurn, deaths: this.deathsThisStep() });
  }

  private recordDeath(card: Card, list: number[]): void {
    if (card.kind !== 'unit' || card.general || card.wasGeneral || unitDefinition(this.ctx, card.id).token) return;
    list.push(card.index);
  }

  private onlyOneLeft(): boolean { return this.#queue.length === 1; }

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
        emit(this, 'endTurnAging', this.#executing!);
      }
    } else if (root === 'StartTurnAction') {
      const { current, turn, players } = state;
      if (!done.spellChecked) {
        done.spellChecked = true;
        if (spellOf(this.ctx, generalOf(state, current)) !== undefined && !players[current].spellActive && turnsUntilSpell(current, turn, true) <= 0) {
          this.submit({ type: 'ActivateSignatureCardAction' });
        }
      }
      if (!done.aged && this.onlyOneLeft()) {
        done.aged = true;
        emit(this, 'startTurnAging', this.#executing!);
      }
    }
  }

  /** A random copy of a card in a player's deck. */
  findInDeck(player: PlayerIndex, id: number): Card | undefined {
    const copies = deckOf(this.state, player).filter((card) => card.id === id);
    return copies.length > 0 ? copies[this.randomInt(copies.length)] : undefined;
  }

  private hasValidChoice(): boolean {
    const choice = pendingChoice(this.state);
    if (!choice) return false;
    const { needs } = choice.followUp;
    if (needs === 'mechaz0r' && mechaz0rProgress(generalOf(this.state, this.state.current)) < MECHAZ0R_PARTS) return false;
    // The original picks a copy here already, then forgets it and picks again once the choice is made.
    if (needs && typeof needs === 'object' && !this.findInDeck(this.state.current, needs.inDeck)) return false;
    if (needs === 'fallenMinion' && this.fallenMinions(this.state.current).length === 0) return false;
    return allTiles(this.ctx).some((at) => (
      canTarget(this.ctx, this.state, this.state.current, choice.followUp.targets, at, choice.card)
    ));
  }

  // ---- Actions ----

  /** Queues an action caused by the current one, or runs it at once if it is depth-first. */
  submit(request: ActionRequest): void {
    if (this.state.status === 'over') return;
    if (!this.#running) throw new Error('Actions can only be submitted while resolving');
    if (this.isPointless(request) || this.isRefused(request)) return;
    const executing = this.#executing;
    const action = this.newAction(request, this.state.current, executing && { index: executing.index, type: executing.type });
    const trigger = this.triggering.at(-1);
    action.trigger = trigger?.modifier.type ?? null;
    action.causes = [...(trigger ? [trigger.modifier.index] : []), ...(this.#resolving?.causes ?? [])];
    const cause = trigger?.card ?? this.#arriving.at(-1);
    if (action.type === 'DamageAction' && action.causes.length === 0 && executing) executing.damaging = true;
    if (action.source === null && cause) {
      action.source = cause.index;
      action.from = placeOf(cause);
    }
    if (action.type === 'EndFollowupAction' || action.type === 'StopBufferingEventsAction') {
      if (this.state.followUp) this.state.followUp.card = null;
    }
    // A card changes hands as soon as this is queued. So one that Joseki takes already counts as the other player's.
    if (request.target && request.target.owner !== null && CLAIMS.has(action.type)) request.target.owner = action.player;
    // A new card is noticed that soon too.
    if (action.type === 'GenerateSignatureCardAction') delete this.state.players[action.player].deckBefore;
    else if (action.target !== null && ARRIVES.has(action.type)) board.noticeDeck(this, cardAt(this.state, action.target));
    if (request.target && action.type === 'PutCardInHandAction') {
      action.newestThen = Math.max(-1, ...request.target.modifiers.map((m) => m.index));
    }
    this.submitted.push(action);
    if (action.immediate) this.execute(action);
    else this.#queue.push(action);
  }

  private newAction(request: ActionRequest, player: PlayerIndex, parent: Action['parent']): Action {
    const owner = request.player ?? player;
    const target = request.summon === undefined
      ? request.target ?? null : board.createCard(this, request.summon, owner, request.summonWith);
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
    if (request.around) action.around = request.around;
    if (request.inFrontOf) action.inFrontOf = request.inFrontOf.index;
    if (request.behind) action.behind = request.behind.index;
    if (request.spell !== undefined) action.spell = request.spell;
    if (request.option) action.option = request.option;
    if (request.exhaustion) action.exhaustion = request.exhaustion;
    if (request.amount !== undefined) action.amount = request.amount;
    if (request.modifier) action.modifier = request.modifier;
    return action;
  }

  /** Effects can't target a unit that is gone or doomed, or summon onto an occupied tile. */
  private isPointless(request: ActionRequest): boolean {
    const { type, target, to, summon } = request;
    if (PLAYS.has(type) && target?.kind === 'unit') return to != null && board.anyUnitStillAt(this, to) !== undefined;
    if (summon !== undefined) return to != null && this.makesUnit(summon) && board.anyUnitStillAt(this, to) !== undefined;
    if (type === 'RefreshExhaustionAction' && this.isRushPrevented(target!)) return true;
    if (type === 'RemoveModifierAction' || type === 'RevealHiddenCardAction' || !target?.played) return false;
    return target.removed || (!(request.immediate ?? DEPTH_FIRST.has(type)) && board.isDoomed(this, target));
  }

  /** Whether an ability on the target, or on what is acting, keeps it from happening. */
  private isRefused(request: ActionRequest): boolean {
    const { target, source } = request;
    if (request.type === 'HealAction' && this.isAnyoneActive('ModifierPreventAllHealing')) return true;
    if (target && request.type === 'RemoveCardFromHandAction' && isStuckInHand(this, target)) return true;
    return [target, source].some((card, i) => card != null && !(i === 1 && card === target)
      && card.modifiers.some((m) => m.active && BEHAVIOURS[m.type].refuses?.(this, card, m, request) === true));
  }

  /** Night Watcher holds back Rush, but not other things that ready a unit. */
  private isRushPrevented(unit: Card): boolean {
    if (unit.general || this.triggering.at(-1)?.modifier.type !== 'ModifierFirstBlood') return false;
    return this.isAnyoneActive('ModifierInvalidateRush');
  }

  /** Counts those that have died, until the dead are cleared away. */
  private isAnyoneActive(type: ModifierType): boolean {
    let found = false;
    this.deliver((_card, m) => { if (m.active && m.type === type) found = true; });
    return found;
  }

  private makesUnit(id: number): boolean {
    const { kind } = definitionOf(this.ctx, id);
    return kind === undefined || kind === 'unit';
  }

  private execute(action: Action): void {
    const depthFirst = action.immediate;
    const { interrupted } = this;
    const outer = this.#executing;
    const resolving = this.#resolving;
    this.#executing = action;
    this.interrupted = depthFirst ? outer : null;
    this.#resolving = action;
    action.index = this.nextIndex(); // clean-up order depends on this
    if (depthFirst) this.depth += 1;
    const { started, state } = this;
    this.started += 1;
    state.unresolved.push(action);

    prepare(this, action);
    this.deliver((card, modifier) => {
      const behaviour = BEHAVIOURS[modifier.type];
      if (modifier.active && behaviour.modify) this.trigger(card, modifier, () => behaviour.modify?.(this, card, modifier, action));
    });
    if (action.type === 'RevealHiddenCardAction') state.buffering = true;
    emit(this, 'overwatch', action);
    emit(this, 'before', action);
    state.players[action.player].mana -= action.cost ?? 0;
    EXECUTE[action.type](this, action);
    recordForTrials(this, this.submitted[0]!, action);
    emit(this, 'action', action);
    emit(this, 'after', action);
    this.record(action, started);

    if (depthFirst) {
      this.depth -= 1;
      this.#executing = outer;
      this.interrupted = interrupted;
      this.#resolving = resolving;
    }
  }

  private record(action: Action, started: number): void {
    const refTo = (index: number | null): CardRef | null => {
      if (index === null) return null;
      const card = cardAt(this.state, index);
      return card.played ? { id: card.id, ...placeOf(card) } : { id: card.id };
    };
    const bySlot = FOUND_BY_SLOT.has(action.type);
    const inHand = action.target !== null && !cardAt(this.state, action.target).played;
    const event: GameEvent = {
      type: action.type,
      started,
      depth: this.depth,
      parent: action.parent?.type ?? null,
      player: action.player === 0 ? 1 : 2,
      source: refTo(action.source),
      target: bySlot ? null : refTo(action.target),
      to: bySlot ? null : action.to ?? (inHand ? { x: -1, y: -1 } : null),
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
      const last = this.#executing!;
      for (const action of actions) emit(this, 'cleanup', action);
      for (const action of actions) emit(this, 'afterCleanup', action);
      emit(this, 'active', last);
      emit(this, 'removeAura', last);
      emit(this, 'addAura', last);
    }

    if (state.status === 'new' && this.onlyOneLeft() && state.players.every((p) => p.hasStartingHand)) {
      state.status = 'active';
      for (const card of Object.values(state.cards)) {
        for (const modifier of [...card.modifiers]) sync(this, card, modifier);
      }
    }
  }

  checkGameOver(): void {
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

  /** Visits cards in event order: current player, opponent, then neutral. */
  deliver(
    visit: (card: Card, modifier: Modifier) => void, first?: (card: Card) => void,
  ): void {
    const { state } = this;
    const visitCards = (indices: number[], isNeutral: boolean) => {
      for (const index of indices) {
        const card = cardAt(state, index);
        if ((card.location !== 'void' || card.awaitingCleanup !== null) && !this.#unheard.includes(card)) {
          first?.(card);
          for (const modifier of [...card.modifiers]) {
            if (!modifier.removed) visit(card, modifier);
          }
        }
        if (isNeutral && state.buffering) break;
      }
    };
    const { current } = state;
    for (const p of [current, opponentOf(current)] as const) {
      const { receivers, hand, deck, deckBefore, spell } = state.players[p];
      visitCards([...receivers, ...[...hand, ...deckBefore?.cards ?? deck, spell].filter((i) => i !== null)], false);
    }
    visitCards([...state.neutralReceivers], true);
  }

  /** Whatever happens inside is this modifier's doing: its card is the source. */
  trigger(card: Card, modifier: Modifier, run: () => void): void {
    this.triggering.push({ card, modifier });
    try { run(); } finally { this.triggering.pop(); }
  }

  // ---- Cancelling a follow-up: see rollback.ts ----

  requestRollback(): void { this.rollbackRequested = true; }

  /** Restores the game from before the card was played. Randomness is not rewound. */
  private rollBack(): void {
    this.rollbackRequested = false;
    restoreSnapshot(this);
  }

  // ---- The step in progress ----

  /** The turn has ended, and not because of the action running now. Units played since don't count. */
  isEndingTurn(card: Card): boolean {
    const [step] = this.submitted;
    return this.#running && this.state.turnEnded && step?.type === 'EndTurnAction' && this.#executing !== null && this.#executing !== step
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

  /** The card being played right now, unless it is being summoned silently. */
  cardBeingPlayed(): Card | null {
    const executing = this.#executing;
    const { interrupted } = this;
    const action = executing?.type === 'ApplyModifierAction' && interrupted && PLAYED.has(interrupted.type) ? interrupted : executing;
    return action && PLAYED.has(action.type) && action.target !== null ? cardAt(this.state, action.target) : null;
  }

  // ---- The rest ----

  /** Numbers cards, modifiers and actions, in one sequence as the original does. */
  nextIndex(): number {
    const index = this.state.nextIndex;
    this.state.nextIndex += 1;
    return index;
  }

  /** For the few places where the original flips a coin with Math.random. */
  random(): number {
    const { state, value } = nextRandom(this.state.rng);
    this.state.rng = state;
    const chosen = this.observer.choose?.(2); // whatever asks only wants to know if it is over a half
    const result = chosen === undefined ? value : (chosen + 0.5) / 2;
    this.observer.onDraw?.({ value, max: 1, result });
    return result;
  }

  randomInt(max: number): number {
    const { state, value } = nextRandom(this.state.rng);
    this.state.rng = state;
    const result = this.observer.choose?.(max) ?? Math.floor(value * max);
    this.observer.onDraw?.({ value, max, result });
    return result;
  }

  /** The place of the next card to come out of a deck with this many. */
  nextInDeck(size: number): number {
    return this.ctx.rules.decksInOrder ? size - 1 : this.randomInt(size);
  }
}
