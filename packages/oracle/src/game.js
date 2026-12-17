// Random decks, a random bot, and whole-game helpers.

const { SDK } = require('./sdk');
const { Oracle } = require('./oracle');
const { SeededRng, ScriptedRng } = require('./rng');

/**
 * @typedef {import('./views').Command} Command
 * @typedef {import('./views').Draw} Draw
 * @typedef {InstanceType<typeof SeededRng>} Rng
 * @typedef {{ decks: number[][], commands: Command[], draws: (Draw | number)[] }} Recording
 */

const FACTIONS = [1, 2, 3, 4, 5, 6];
const NEUTRAL = SDK.Factions.Neutral;
const DECK_SIZE = 39; // plus the general
const MAX_COMMANDS_PER_TURN = 25;

/** @param {number} faction */
const collectible = (faction) => SDK.GameSession.getCardCaches().getFaction(faction)
  .getIsCollectible(true).getIsPrismatic(false).getIsSkinned(false);

/** @param {Rng} rng */
function randomDeck(rng) {
  const faction = rng.pick(FACTIONS);
  const general = rng.pick(SDK.FactionFactory.generalIdsForFaction(faction));
  const pool = [faction, NEUTRAL].map((f) => collectible(f).getIsGeneral(false).getCardIds());
  const copies = new Map();
  const deck = [general];
  while (deck.length <= DECK_SIZE) {
    const id = rng.pick(/** @type {number[]} */ (pool[rng.next() < 0.6 ? 0 : 1]));
    if ((copies.get(id) || 0) < 3) {
      copies.set(id, (copies.get(id) || 0) + 1);
      deck.push(id);
    }
  }
  return deck;
}

/** @type {Record<Command['type'], number>} Mulligans are never listed among legal commands. */
const WEIGHTS = { mulligan: 0, attack: 8, play: 8, spell: 5, followup: 12, move: 3, replace: 1, endTurn: 1, cancelFollowup: 1 };

/**
 * @param {Command[]} commands
 * @param {Rng} rng
 */
function chooseCommand(commands, rng) {
  const types = [...new Set(commands.map((c) => c.type))];
  let roll = rng.next() * types.reduce((sum, t) => sum + WEIGHTS[t], 0);
  const type = types.find((t) => { roll -= WEIGHTS[t]; return roll < 0; }) || types[types.length - 1];
  return rng.pick(commands.filter((c) => c.type === type));
}

/**
 * A random bot plays both sides. The bot and the game use separate random streams.
 * @param {number} seed
 * @param {{ maxTurns?: number, record?: boolean, onState?: (game: Oracle, command: Command) => void }} [options]
 */
function playGame(seed, { maxTurns = 100, record = true, onState } = {}) {
  const bot = new SeededRng(seed ^ 0x5bd1e995);
  const decks = [randomDeck(bot), randomDeck(bot)];
  const game = new Oracle({ decks, rng: new SeededRng(seed), record });
  /** @type {Command[]} */
  const commands = [];
  /** @param {Command} c */
  const run = (c) => { commands.push(c); game.apply(c); if (onState) onState(game, c); };

  for (const player of /** @type {const} */ ([1, 2])) {
    run({ type: 'mulligan', player, indices: [0, 1, 2, 3, 4].filter(() => bot.next() < 0.4).slice(0, 2) });
  }
  let thisTurn = 0;
  while (!game.over && game.session.turns.length < maxTurns) {
    /** @type {Command} */
    const command = thisTurn >= MAX_COMMANDS_PER_TURN
      ? { type: 'endTurn' } : chooseCommand(game.legal(), bot);
    run(command);
    thisTurn = command.type === 'endTurn' ? 0 : thisTurn + 1;
  }
  return { seed, decks, commands, game };
}

/**
 * Replays commands using only the recorded random values: no seed, no bot.
 * @param {Recording} recording
 * @param {{ record?: boolean }} [options]
 */
function replay({ decks, commands, draws }, { record = true } = {}) {
  const rng = new ScriptedRng(draws.map((d) => (typeof d === 'number' ? d : d.value)));
  const game = new Oracle({ decks, rng, record });
  commands.forEach((c) => game.apply(c));
  if (rng.used !== rng.values.length) {
    throw new Error(`Replay used ${rng.used} of ${rng.values.length} random values`);
  }
  return game;
}

module.exports = { playGame, replay, randomDeck };
