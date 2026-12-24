// The old engine behind a small, controlled interface.
//
//   const game = new Oracle({ decks: [deck1, deck2], rng });
//   game.legal();        every legal command
//   game.apply(command); runs it, recording every resulting action
//   game.state();        ID-free state

const { SDK, GAME_TYPE } = require('./sdk');
const { snapshot, observe, ownerOf } = require('./snapshot');
const { toAction, legalCommands } = require('./commands');
const { SeededRng } = require('./rng');
const { setUpPosition } = require('./position');

/**
 * @typedef {import('./original').Session} Session
 * @typedef {import('./original').Action} Action
 * @typedef {import('./original').BufferableEvent} BufferableEvent
 * @typedef {import('./views').Command} Command
 * @typedef {import('./views').TraceEntry} TraceEntry
 * @typedef {import('./views').ActionEntry} ActionEntry
 * @typedef {import('./views').SettledEntry} SettledEntry
 * @typedef {import('./views').Draw} Draw
 * @typedef {import('./views').StateView} StateView
 */

/**
 * @param {import('./original').Card | null} card
 * @returns {import('./views').CardRef | null}
 */
const refOf = (card) => (card && 'getBaseCardId' in card
  ? { id: card.getBaseCardId(), ...(card.position ? { x: card.position.x, y: card.position.y } : {}) }
  : null);

class Oracle {
  /**
   * @param {object} options
   * @param {number[][]} [options.decks] two lists of card IDs, general first
   * @param {import('./views').PositionSetup} [options.position] to start in the middle, in place of decks and mana
   * @param {{next(): number}} options.rng source for every gameplay-relevant draw
   * @param {boolean} [options.record=true] snapshot state after each action
   * @param {boolean} [options.decksInOrder] draw as in a challenge, though the game isn't one
   * @param {number} [options.startingMana] player 1's starting mana; player 2 gets one more
   */
  constructor({ decks = [], position, rng, record = true, startingMana = 2, decksInOrder = false }) {
    this.rng = rng;
    this.record = record;
    /** @type {TraceEntry[]} */
    this.trace = [];
    /** @type {Draw[]} */
    this.draws = [];
    this.commandCount = 0;
    this.started = 0;

    this.cosmetic = new SeededRng(0); // battle map art and weather, not gameplay
    this.session = this.withRandom(() => this.cosmetic.next(), () => {
      SDK.GameSession.reset();
      return SDK.GameSession.getInstance();
    });
    this.instrument();
    if (decksInOrder) this.session.getAreDecksRandomized = () => false;
    /** @param {0 | 1} i */
    const player = (i) => ({
      userId: `p${i + 1}`, name: `p${i + 1}`, deck: /** @type {number[]} */ (decks[i]).map((id) => ({ id })), startingMana: startingMana + i,
    });
    this.session.setIsRunningAsAuthoritative(true);
    this.session.setGameType(GAME_TYPE);
    if (position) this.play(() => setUpPosition(this.session, position));
    else this.play(() => SDK.GameSetup.setupNewSession(this.session, player(0), player(1)));
  }

  instrument() {
    const { session } = this;
    // Object IDs normally advance by a random gap (an anti-cheat measure). Plain
    // counting keeps them away from the gameplay random stream.
    session.generateIndex = () => { session.index += 1; return session.index; };

    session.getRandomIntegerForExecution = (max = 1, min = 0) => {
      const result = min + Math.floor(this.draw({ min, max }) * (max - min));
      /** @type {Draw} */ (this.draws.at(-1)).result = result;
      const action = session.getExecutingAction();
      const step = session.getExecutingStep();
      if (action) action.setIncludedRandomness(true);
      if (step) step.setIncludedRandomness(true);
      return result;
    };

    // Cancelling a follow-up restores a snapshot, which re-rolls the weather.
    const deserialize = session.deserializeSessionFromFirebase;
    session.deserializeSessionFromFirebase = (/** @type {unknown} */ data) => this.withRandom(
      () => this.cosmetic.next(),
      () => deserialize.call(session, data),
    );

    const original = session.pushBufferableEvent;
    /** @type {Map<Action, number>} */
    const order = new Map();
    let depth = 0;
    /** @type {Session['pushBufferableEvent']} */
    session.pushBufferableEvent = (event, options) => {
      const { type, action } = event;
      if (type === 'overwatch') { // first bufferable event of every action
        order.set(action, this.started);
        this.started += 1;
        if (action.getIsDepthFirst()) depth += 1;
      }
      const result = original.call(session, event, options);
      if (type === 'after_action') {
        this.recordAction(action, /** @type {number} */ (order.get(action)), depth);
        order.delete(action);
        if (action.getIsDepthFirst()) depth -= 1;
      }
      return result;
    };
  }

  /**
   * @param {{ min: number, max: number } | { raw: true }} extra
   * @returns {number}
   */
  draw(extra) {
    const value = this.rng.next();
    const action = this.session && this.session.getExecutingAction();
    this.draws.push({ command: this.commandCount, during: action ? action.type : 'setup', value, ...extra });
    return value;
  }

  /**
   * @param {Action} action
   * @param {number} started
   * @param {number} depth
   */
  recordAction(action, started, depth) {
    const parent = action.getParentAction();
    /** @type {ActionEntry} */
    const entry = {
      command: this.commandCount,
      started,
      depth,
      type: action.type,
      parent: parent ? parent.type : null,
      player: ownerOf(this.session, action.getOwnerId()),
      source: refOf(action.getSource()),
      target: refOf(action.getTarget()),
      to: action.getTargetPosition() || null,
    };
    if (action.getTotalDamageAmount) entry.damage = action.getTotalDamageAmount();
    const modifier = action.getModifier && action.getModifier(); // cached, so asking once is the same as twice
    if (modifier) entry.modifier = modifier.type;
    if (this.record) entry.state = this.state();
    this.trace.push(entry);
  }

  /**
   * IDs of each player's dead minions, in the order the engine would pick from.
   * @returns {number[][]}
   */
  fallen() {
    return observe(this.session, () => this.session.players.map((p) => (
      this.session.getDeadUnits(p.getPlayerId()).map((card) => card.getBaseCardId()))));
  }

  /**
   * @template T
   * @param {() => number} source
   * @param {() => T} fn
   * @returns {T}
   */
  withRandom(source, fn) {
    const previous = Math.random; // scopes nest: snapshots happen mid-command
    Math.random = source;
    try { return fn(); } finally { Math.random = previous; }
  }

  /**
   * @template T
   * @param {() => T} fn
   */
  play(fn) { return this.withRandom(() => this.draw({ raw: true }), fn); }

  /**
   * @template T
   * @param {string} what
   * @param {() => T} fn
   */
  forbidRandom(what, fn) {
    return this.withRandom(() => { throw new Error(`${what} used gameplay randomness`); }, fn);
  }

  get over() { return this.session.isOver(); }

  /** @returns {Command[]} */
  legal() {
    return this.forbidRandom(
      'Listing commands',
      () => observe(this.session, () => legalCommands(this.session)),
    );
  }

  /** @returns {StateView} */
  state() { return this.forbidRandom('Reading state', () => snapshot(this.session)); }

  /**
   * Runs one command. Throws if the engine rejects it.
   * @param {Command} command
   */
  apply(command) {
    const { session } = this;
    const action = toAction(session, command);
    if (!action) throw new Error(`Nothing to act on: ${JSON.stringify(command)}`);
    this.commandCount += 1;
    this.play(() => session.executeAction(action));
    if (!action.getIsValid()) {
      throw new Error(`Illegal command ${JSON.stringify(command)}: ${action.getValidationMessage()}`);
    }
    // Deaths' cleanup, auras and game over settle after the last action, so record
    // where the command actually ended up.
    /** @type {SettledEntry} */
    const settled = { command: this.commandCount, type: 'CommandSettled' };
    if (this.record) settled.state = this.state();
    this.trace.push(settled);
  }
}

module.exports = { Oracle };
