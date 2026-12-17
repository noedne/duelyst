// The old engine behind a small, controlled interface.
//
//   const game = new Oracle({ decks: [deck1, deck2], rng });
//   game.legal();        every legal command
//   game.apply(command); runs it, recording every resulting action
//   game.state();        ID-free state

const { SDK } = require('./sdk');
const { snapshot, observe, ownerOf } = require('./snapshot');
const { toAction, legalCommands } = require('./commands');
const { SeededRng } = require('./rng');

const refOf = (card) => (card && card.getId
  ? { id: card.getId(), ...(card.position ? { x: card.position.x, y: card.position.y } : {}) }
  : null);

class Oracle {
  /**
   * @param {object[]} options.decks two lists of card IDs, general first
   * @param {{next(): number}} options.rng source for every gameplay-relevant draw
   * @param {boolean} [options.record=true] snapshot state after each action
   * @param {number} [options.startingMana] player 1's starting mana; player 2 gets one more
   */
  constructor({ decks, rng, record = true, startingMana = 2 }) {
    this.rng = rng;
    this.record = record;
    this.trace = [];
    this.draws = [];
    this.commandCount = 0;
    this.started = 0;

    this.cosmetic = new SeededRng(0); // battle map art and weather, not gameplay
    this.session = this.withRandom(() => this.cosmetic.next(), () => {
      SDK.GameSession.reset();
      return SDK.GameSession.getInstance();
    });
    this.instrument();
    const player = (i) => ({ userId: `p${i + 1}`, name: `p${i + 1}`, deck: decks[i].map((id) => ({ id })), startingMana: startingMana + i });
    this.session.setIsRunningAsAuthoritative(true);
    this.session.setGameType(SDK.GameType.Casual);
    this.play(() => SDK.GameSetup.setupNewSession(this.session, player(0), player(1)));
  }

  instrument() {
    const { session } = this;
    // Object IDs normally advance by a random gap (an anti-cheat measure). Plain
    // counting keeps them away from the gameplay random stream.
    session.generateIndex = () => { session.index += 1; return session.index; };

    session.getRandomIntegerForExecution = (max = 1, min = 0) => {
      const result = min + Math.floor(this.draw({ min, max }) * (max - min));
      this.draws[this.draws.length - 1].result = result;
      const action = session.getExecutingAction();
      const step = session.getExecutingStep();
      if (action) action.setIncludedRandomness(true);
      if (step) step.setIncludedRandomness(true);
      return result;
    };

    // Cancelling a follow-up restores a snapshot, which re-rolls the weather.
    const deserialize = session.deserializeSessionFromFirebase;
    session.deserializeSessionFromFirebase = (data) => this.withRandom(
      () => this.cosmetic.next(),
      () => deserialize.call(session, data),
    );

    const original = session.pushBufferableEvent;
    const order = new Map();
    let depth = 0;
    session.pushBufferableEvent = (event, options) => {
      const { type, action } = event;
      if (type === 'overwatch') { // first bufferable event of every action
        order.set(action, this.started);
        this.started += 1;
        if (action.getIsDepthFirst()) depth += 1;
      }
      const result = original.call(session, event, options);
      if (type === 'after_action') {
        this.recordAction(action, order.get(action), depth);
        order.delete(action);
        if (action.getIsDepthFirst()) depth -= 1;
      }
      return result;
    };
  }

  draw(extra) {
    const value = this.rng.next();
    const action = this.session && this.session.getExecutingAction();
    this.draws.push({ command: this.commandCount, during: action ? action.type : 'setup', value, ...extra });
    return value;
  }

  recordAction(action, started, depth) {
    const parent = action.getParentAction();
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
    if (action.getModifier && action.getModifier()) entry.modifier = action.getModifier().type;
    if (this.record) entry.state = this.state();
    this.trace.push(entry);
  }

  /** IDs of each player's dead minions, in the order the engine would pick from. */
  fallen() {
    return observe(this.session, () => this.session.players.map((p) => (
      this.session.getDeadUnits(p.getPlayerId()).map((card) => card.getId()))));
  }

  withRandom(source, fn) {
    const previous = Math.random; // scopes nest: snapshots happen mid-command
    Math.random = source;
    try { return fn(); } finally { Math.random = previous; }
  }

  play(fn) { return this.withRandom(() => this.draw({ raw: true }), fn); }

  forbidRandom(what, fn) {
    return this.withRandom(() => { throw new Error(`${what} used gameplay randomness`); }, fn);
  }

  get over() { return this.session.isOver(); }

  legal() {
    return this.forbidRandom(
      'Listing commands',
      () => observe(this.session, () => legalCommands(this.session)),
    );
  }

  state() { return this.forbidRandom('Reading state', () => snapshot(this.session)); }

  /** Runs one command. Throws if the engine rejects it. */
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
    const settled = { command: this.commandCount, type: 'CommandSettled' };
    if (this.record) settled.state = this.state();
    this.trace.push(settled);
  }
}

module.exports = { Oracle };
