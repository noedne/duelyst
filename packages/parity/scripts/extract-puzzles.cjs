// node packages/parity/scripts/extract-puzzles.cjs
//
// Writes packages/parity/puzzles.json: the original's own "win this turn" puzzles, from its CC0 source, each with the
// solution its tests play. Runs those tests, notes the position at the first action, and writes down every
// action as a command. The puzzles that no test solves go to unsolved-puzzles.json, without a solution.
// Ending the turn starts most of them over. Where it doesn't, `endsTurn` says that it counts.
// A position is kept only if the original, given its description, sets up the same one.

const { globSync, writeFileSync } = require('node:fs');
const path = require('node:path');
const { isDeepStrictEqual } = require('node:util');
const { SDK, ROOT } = require('../../oracle/src/sdk');
const { Oracle } = require('../../oracle/src/oracle');
const { snapshot } = require('../../oracle/src/snapshot');
const { SeededRng } = require('../../oracle/src/rng');

const { ALL_CARDS, CARD } = require('../../cards/src/index.ts');

const MANA_TILE = 40001;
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

const definitions = new Map(ALL_CARDS.map((card) => [card.id, card]));

/** Whether a minion was given Provoke, on top of any of its own. */
function provokeOf({ id, modifiers = [] }) {
  const count = (abilities) => abilities.filter(({ type, fromAura }) => type === 'ModifierProvoke' && !fromAura).length;
  return count(modifiers) > count(definitions.get(id).abilities ?? []) ? { provoke: true } : {};
}

/** Whether something holds a minion in its place, as Sand Trap does. A wall does that to itself. */
const rootedOf = ({ modifiers = [] }) => (
  !modifiers.some((m) => m.type === 'ModifierWall') && modifiers.some((m) => m.buffs?.speed === 0 && m.attributeBuffsAbsolute?.includes('speed') && !m.fromAura) ? { rooted: true } : {}
);

/** The original can't tell apart artifacts that no action put on, so they come as one group. */
function wornFrom(modifiers) {
  const cards = new Map(modifiers.map((m) => [m.getSourceCardIndex(), m]));
  return [...cards.values()].map((m) => {
    const triggered = m.type === 'ModifierDeathWatchBuffSelf' ? m.getSubModifiers().length / m.modifiersContextObjects.length : 0;
    return { id: m.getSourceCard().getBaseCardId(), durability: m.durability, ...(triggered ? { triggered } : {}) };
  });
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
      ...(c.kind === 'unit' ? { ...(c.damage ? { health: c.hp } : {}), ...buffsOf(c), ...provokeOf(c), ...rootedOf(c), ...(c.exhausted ? { exhausted: true } : {}) } : {}),
      ...(c.id === MANA_TILE && !c.modifiers?.length ? { spent: true } : {}),
    })),
  };
}

/** The enemy general of a tutorial is an ordinary one that has no Bloodbound Spell, which the enemy never gets to cast. */
const TUTORIAL_GENERAL = 100027;
function withOrdinaryGeneral(view) {
  for (const card of view.board) if (card.id === TUTORIAL_GENERAL) card.id = CARD.ArgeonHighmayne;
  return view;
}

const seenIn = (session, challenge = session.getChallenge()) => ({
  endsTurn: challenge.usesResetTurn ? undefined : true,
  view: withOrdinaryGeneral(snapshot(session)),
  worn: session.players.map((p) => session.getGeneralForPlayerId(p.getPlayerId()).getArtifactModifiersGroupedByArtifactCard().flatMap(wornFrom)),
});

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
      Object.assign(current, seenIn(this));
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
  // One puzzle has a unit that lasts one turn, without saying so on it. The count of shadow creep is only there to be read.
  // What Lady Locke gives the enemy's next minions ends with this turn, and nothing summons one for them before that.
  (c.modifiers ?? []).filter((m) => !['Modifier', 'ModifierEphemeral', 'ModifierCounterShadowCreep'].includes(m.type)
    && !(m.type === 'PlayerModifierSummonWatchApplyModifiers' && c.owner === 2)).map((m) => `${m.type} ${m.active}`).sort(),
])).sort();

/** The position, or why there is none. */
function positionOf(seen) {
  const missing = [...seen.view.board, ...seen.view.players[0].hand.filter(Boolean)].filter((card) => !definitions.has(card.id));
  if (missing.length > 0) return { why: `the engine doesn't have card ${missing.map((card) => card.id).join(', ')}` };
  const position = describe_(seen);
  const twin = essence(snapshot(new Oracle({ position, rng: new SeededRng(1) }).session));
  const own = essence(seen.view);
  if (isDeepStrictEqual(twin, own)) return { position };
  return { why: `it can't be described: ${own.filter((c) => !twin.includes(c)).join(' ')} became ${twin.filter((c) => !own.includes(c)).join(' ')}` };
}
function write(name, puzzles) {
  writeFileSync(path.join(__dirname, '..', name), `[\n${puzzles.map((p) => `  ${JSON.stringify(p)}`).join(',\n')}\n]\n`);
  console.log(`${puzzles.length} in ${name}`);
}

const puzzles = found.flatMap(({ name, solution, error, ...seen }) => {
  if (error) throw error;
  const { position, why } = positionOf(seen);
  if (why) console.log(`${name} is left out: ${why}`);
  return why ? [] : [{ name, position, endsTurn: seen.endsTurn, solution }];
});
write('puzzles.json', puzzles);

// Those that no test solves.
const solved = new Set(found.map(({ name }) => name));
const unsolved = globSync(path.join(ROOT, 'app/sdk/challenges/*/*Challenge*.coffee')).sort().flatMap((file) => {
  const name = path.basename(file, '.coffee');
  if (solved.has(name)) return [];
  SDK.GameSession.reset();
  const session = SDK.GameSession.getInstance();
  session.setUserId('challenge_player_id');
  const challenge = new (require(file))();
  challenge.setupSession(session);
  const seen = seenIn(session, challenge);
  const { position, why } = positionOf(seen);
  if (why) console.log(`${name} is left out: ${why}`);
  return why ? [] : [{ name, position, endsTurn: seen.endsTurn }];
});
write('unsolved-puzzles.json', unsolved);
