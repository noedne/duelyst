// node packages/solver/scripts/extract-puzzles.cjs
//
// Writes packages/solver/puzzles.json: the original's own "win this turn" puzzles, from its CC0 source, each with the
// solution its tests play. Runs those tests, notes the position at the first action, and writes down every
// action as a command. A position is kept only if the original, given its description, sets up the same one.

const { globSync, writeFileSync } = require('node:fs');
const path = require('node:path');
const { isDeepStrictEqual } = require('node:util');
const { SDK, ROOT } = require('../../oracle/src/sdk');
const { Oracle } = require('../../oracle/src/oracle');
const { snapshot } = require('../../oracle/src/snapshot');
const { SeededRng } = require('../../oracle/src/rng');

const { ALL_CARDS } = require('../../cards/src/index.ts');

const xy = ({ x, y }) => ({ x, y });

/** The command that a player's action came from. */
function commandOf(action) {
  switch (action.getType()) {
    case 'MoveAction': return { type: 'move', from: xy(action.getSourcePosition()), to: xy(action.getTargetPosition()) };
    case 'AttackAction': return { type: 'attack', from: xy(action.getSourcePosition()), to: xy(action.getTargetPosition()) };
    case 'PlayCardFromHandAction': return { type: 'play', hand: action.indexOfCardInHand, at: xy(action.getTargetPosition()) };
    case 'PlaySignatureCardAction': return { type: 'spell', at: xy(action.getTargetPosition()) };
    case 'PlayCardAction': return { type: 'followup', at: xy(action.getTargetPosition()) };
    case 'EndTurnAction': return { type: 'endTurn' };
    default: throw new Error(`What command is ${action.getType()}?`);
  }
}

/** What a card has gained from plain buffs, which a position can describe. */
function buffsOf({ modifiers = [] }) {
  const plain = modifiers.filter((m) => m.type === 'Modifier' && !m.fromAura && m.buffs && !m.attributeBuffsAbsolute && !m.attributeBuffsRebased);
  const sum = (stat) => plain.reduce((total, m) => total + (m.buffs[stat] ?? 0), 0);
  const [atk, health] = [sum('atk'), sum('maxHP')];
  return atk || health ? { buffs: { ...(atk ? { atk } : {}), ...(health ? { health } : {}) } } : {};
}

/** The original can't tell apart artifacts that no action put on, so they come as one group. */
function wornFrom(modifiers) {
  const cards = new Map(modifiers.map((m) => [m.getSourceCardIndex(), m]));
  return [...cards.values()].map((m) => ({ id: m.getSourceCard().getBaseCardId(), durability: m.durability }));
}

function describe_({ view, worn }) {
  const player = (p, i) => {
    const general = view.board.find((c) => c.general && c.owner === i + 1);
    const aura = (general.modifiers ?? []).reduce((total, m) => total + (m.buffs?.maxHP ?? 0), 0);
    return {
      general: general.id, at: xy(general), health: general.hp, maxHealth: general.maxHp - aura, mana: p.mana,
      // The opponent holds only a spell from the tutorials that taunts whoever fails. The engine doesn't have it.
      ...(i === 0 ? { hand: p.hand.filter(Boolean).map((c) => c.id), deck: p.deck } : {}),
      ...(worn[i].length ? { artifacts: worn[i] } : {}), ...(p.spellActive ? { spellReady: true } : {}),
    };
  };
  return {
    players: view.players.map(player),
    board: view.board.filter((c) => !c.general).map((c) => ({
      id: c.id, ...(c.owner === null ? {} : { player: c.owner }), at: xy(c),
      ...(c.kind === 'unit' ? { ...(c.damage ? { health: c.hp } : {}), ...buffsOf(c), ...(c.exhausted ? { exhausted: true } : {}) } : {}),
    })),
  };
}

const found = [];
let current = null;
globalThis.describe = (_, run) => run();
globalThis.afterEach = () => {};
globalThis.before = () => {};
const queue = [];
globalThis.it = (title, run) => queue.push({ title, run });

const sessions = Object.getPrototypeOf(SDK.GameSession.getInstance());
const execute = sessions.executeAction;
sessions.executeAction = function (action) {
  const byPlayer = current && this.getChallenge()?.getOpponentAgent() && !this.getExecutingAction(); // the agent comes last in the set-up
  if (byPlayer) {
    if (!current.view) {
      current.view = snapshot(this);
      current.worn = this.players.map((p) => this.getGeneralForPlayerId(p.getPlayerId()).getArtifactModifiersGroupedByArtifactCard()
        .flatMap(wornFrom));
    }
    if (action.getTargetPosition()) current.solution.push(commandOf(action)); // one test attacks an empty tile, which does nothing
  }
  return execute.call(this, action);
};
for (const file of globSync(path.join(ROOT, 'test/unit/sdk/challenges/gate*.js')).sort()) require(file);
for (const { title, run } of queue) {
  SDK.GameSession.reset();
  current = { title, solution: [], view: null };
  let error = null;
  try { run(); } catch (e) { error = e; }
  const name = SDK.GameSession.getInstance().getChallenge()?.type;
  found.push({ ...current, name, error });
}
current = null;

/** All that has to be the same on the board. Which order things are listed in doesn't, nor whether a tile is tired. */
const essence = (view) => view.board.map((c) => JSON.stringify([
  c.x, c.y, c.kind, c.id, c.owner, c.atk, c.hp, c.maxHp, c.kind === 'unit' && c.exhausted, c.speed, c.attacks,
  // One puzzle has a unit that lasts one turn, without saying so on it.
  (c.modifiers ?? []).filter((m) => m.type !== 'Modifier' && m.type !== 'ModifierEphemeral').map((m) => `${m.type} ${m.active}`).sort(),
])).sort();

const known = new Set(ALL_CARDS.map((card) => card.id));
const puzzles = found.flatMap(({ name, solution, error, ...seen }) => {
  if (error) throw error;
  const position = describe_(seen);
  const missing = seen.view.board.filter((card) => !known.has(card.id));
  if (missing.length > 0) {
    console.log(`${name} is left out. The engine doesn't have card ${missing.map((card) => card.id).join(', ')}, from the tutorials`);
    return [];
  }
  const twin = snapshot(new Oracle({ position, rng: new SeededRng(1) }).session);
  if (!isDeepStrictEqual(essence(twin), essence(seen.view))) throw new Error(`${name} can't be described`);
  return { name, position, solution };
});
const file = path.join(__dirname, '../puzzles.json');
writeFileSync(file, `[\n${puzzles.map((p) => `  ${JSON.stringify(p)}`).join(',\n')}\n]\n`);
console.log(`${puzzles.length} puzzles`);
