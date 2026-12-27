// node packages/parity/scripts/extract-puzzles.cjs
//
// Writes packages/parity/puzzles.json: the original's own "win this turn" puzzles, from its CC0 source, each with the
// solution its tests play. Runs those tests, notes the position at the first action, and writes down every
// action as a command. The puzzles that no test solves go to unsolved-puzzles.json, without a solution.
// Ending the turn starts most of them over. Where it doesn't, `endsTurn` says that it counts.
// A position is kept only if the original, given its description, sets up the same one.
//
// DUELYST_REFERENCE=<checkout> DUELYST_GAME_TYPE=Ranked node --stack-size=8000 packages/parity/scripts/extract-puzzles.cjs
//
// Does the same with those that Duelyst II offers, in packages/duelyst2. Its code still has 17 others, nearly all of them the
// original's with changed cards. Its later changes to cards broke some of its solutions, so a
// puzzle whose test fails or is skipped counts as one that no test solves. Lines found since then are in found-solutions.json
// there, by the name of the puzzle. They are played in the game's own challenge here, and have to win.

const { existsSync, globSync, readFileSync, writeFileSync, writeSync } = require('node:fs');
const path = require('node:path');
const { isDeepStrictEqual } = require('node:util');
const { SDK, ROOT } = require('../../oracle/src/sdk');
const { Oracle } = require('../../oracle/src/oracle');
const { snapshot } = require('../../oracle/src/snapshot');
const { SeededRng } = require('../../oracle/src/rng');
const { toAction } = require('../../oracle/src/commands');

const { ALL_CARDS, CARD } = require('../../cards/src/index.ts');
const { DUELYST2 } = require('../../duelyst2/src/game.ts');

// Duelyst II swallows errors that nobody catches, and then all looks well.
process.on('uncaughtExceptionMonitor', (error) => { writeSync(2, `${error.stack}\n`); process.exit(1); });

const isSecond = Boolean(process.env.DUELYST_REFERENCE);
const CARDS = isSecond ? DUELYST2.cards : ALL_CARDS;
const FOLDER = path.join(__dirname, '../..', isSecond ? 'duelyst2' : 'parity');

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
function buffsOf({ modifiers = [], counted = 0 }) {
  const plain = modifiers.filter((m) => m.type === 'Modifier' && !m.fromAura && m.buffs && !m.attributeBuffsAbsolute && !m.attributeBuffsRebased);
  const sum = (stat) => plain.reduce((total, m) => total + (m.buffs[stat] ?? 0), 0);
  const [atk, health] = [sum('atk') - counted, sum('maxHP')];
  return atk || health ? { buffs: { ...(atk ? { atk } : {}), ...(health ? { health } : {}) } } : {};
}

const definitions = new Map(CARDS.map((card) => [card.id, card]));

/** Whether a minion was given Provoke, on top of any of its own. */
function provokeOf({ id, modifiers = [] }) {
  const count = (abilities) => abilities.filter(({ type, fromAura }) => type === 'ModifierProvoke' && !fromAura).length;
  return count(modifiers) > count(definitions.get(id).abilities ?? []) ? { provoke: true } : {};
}

/** Whether something holds a minion in its place, as Sand Trap does. A wall does that to itself. */
const rootedOf = ({ modifiers = [] }) => (
  !modifiers.some((m) => m.type === 'ModifierWall') && modifiers.some((m) => m.buffs?.speed === 0 && m.attributeBuffsAbsolute?.includes('speed') && !m.fromAura) ? { rooted: true } : {}
);

/** Whether a minion was given Frenzy, and what it was given to summon as it dies. */
function givenTo({ id, modifiers = [], wish }) {
  const isGiven = (type) => modifiers.some((m) => m.type === type) && !definitions.get(id).abilities?.some((m) => m.type === type);
  return { ...(isGiven('ModifierFrenzy') ? { frenzy: true } : {}), ...(isGiven('ModifierDyingWishSpawnEntity') ? { dyingWish: wish } : {}) };
}

/** The original can't tell apart artifacts that no action put on, so they come as one group. */
function wornFrom(modifiers) {
  const cards = new Map(modifiers.map((m) => [m.getSourceCardIndex(), m]));
  return [...cards.values()].map((m) => {
    const triggered = m.type === 'ModifierDeathWatchBuffSelf' ? m.getSubModifiers().length / m.modifiersContextObjects.length : 0;
    return { id: m.getSourceCard().getBaseCardId(), durability: m.durability, ...(triggered ? { triggered } : {}) };
  });
}

const idsIn = (hand) => hand.filter(Boolean).map((c) => c.id);

function describe_({ view, worn }) {
  // Most opponents hold only a spell from the tutorials that taunts whoever fails. The engine doesn't have it.
  const theirs = idsIn(view.players[1].hand).filter((id) => definitions.has(id));
  const player = (p, i) => {
    const general = view.board.find((c) => c.general && c.owner === i + 1);
    const aura = (general.modifiers ?? []).reduce((total, m) => total + (m.buffs?.maxHP ?? 0), 0);
    return {
      general: general.id, at: xy(general), health: general.hp, maxHealth: general.maxHp - aura, mana: Math.max(0, p.mana),
      ...(i === 0 ? { hand: idsIn(p.hand), deck: p.deck } : theirs.length > 0 ? { hand: theirs } : {}),
      ...(worn[i].length ? { artifacts: worn[i] } : {}), ...(p.spellActive ? { spellReady: true } : {}),
      ...(general.spellCost ? { spellCost: general.spellCost } : {}), ...(general.parts ? { mechaz0rParts: general.parts } : {}),
    };
  };
  return {
    players: view.players.map(player),
    board: view.board.filter((c) => !c.general).map((c) => ({
      id: c.id, ...(c.owner === null ? {} : { player: c.owner }), at: xy(c),
      ...(c.kind === 'unit' ? { ...(c.damage ? { health: c.hp } : {}), ...buffsOf(c), ...provokeOf(c), ...rootedOf(c), ...givenTo(c), ...(c.exhausted ? { exhausted: true } : {}) } : {}),
      ...(c.id === MANA_TILE && !c.modifiers?.length ? { spent: true } : {}),
    })),
  };
}

/** The enemy general of a tutorial is an ordinary one that has no Bloodbound Spell, which the enemy never gets to cast. */
const TUTORIAL_GENERAL = 100027;
const ARGEON = isSecond ? 60 : CARD.ArgeonHighmayne;
function withOrdinaryGeneral(view) {
  for (const card of view.board) if (card.id === TUTORIAL_GENERAL) card.id = ARGEON;
  return view;
}

/** The board and players, with numbers that the usual view leaves out: what a Dying Wish summons, how much more spells cost until the turn
 * ends, and how much attack Rogue Warden has for the friends around it. */
function viewOf(session) {
  const view = withOrdinaryGeneral(snapshot(session));
  for (const card of view.board) {
    if (card.kind !== 'unit') continue;
    const has = (type, test = () => true) => session.getBoard().getUnitAtPosition(card).getModifiers().find((m) => m?.type === type && test(m));
    card.wish = has('ModifierDyingWishSpawnEntity')?.cardDataOrIndexToSpawn.id;
    if (card.general) card.parts = (card.modifiers ?? []).filter(({ type }) => type === 'PlayerModifierMechazorBuildProgress').length;
    if (card.general) card.spellCost = has('PlayerModifierManaModifier', (m) => m.durationEndTurn > 0)?.costChange;
    card.counted = has('ModifierApplyModifiersToSelfByDynamicBoardCount')?.getCurrentCount();
  }
  return view;
}

const seenIn = (session, challenge = session.getChallenge()) => ({
  endsTurn: challenge.usesResetTurn ? undefined : true,
  view: viewOf(session),
  worn: session.players.map((p) => session.getGeneralForPlayerId(p.getPlayerId()).getArtifactModifiersGroupedByArtifactCard().flatMap(wornFrom)),
});

const found = [];
let current = null;
globalThis.describe = (_, run) => run();
globalThis.afterEach = () => {};
globalThis.before = () => {};
const queue = [];
globalThis.it = (title, run) => queue.push({ title, run });
globalThis.it.skip = () => {};

const sessions = Object.getPrototypeOf(SDK.GameSession.getInstance());
const execute = sessions.executeAction;
sessions.executeAction = function (action) {
  const byPlayer = current && this.getChallenge()?.getOpponentAgent() && !this.getExecutingAction(); // the agent comes last in the set-up
  if (byPlayer) {
    if (!current.view) {
      Object.assign(current, seenIn(this));
    }
    const wasOver = this.isOver();
    const done = execute.call(this, action);
    // Some tests go on after the win, or attack an empty tile, which does nothing.
    if (action.getTargetPosition() && !(isSecond && (wasOver || !action.getIsValid()))) current.solution.push(commandOf(action));
    return done;
  }
  return execute.call(this, action);
};
for (const file of globSync(path.join(ROOT, 'test/unit/sdk/challenges/gate*.js')).sort()) require(file);
for (const { title, run } of queue) {
  current = null; // what ends the last game isn't played
  SDK.GameSession.reset();
  current = { title, solution: [], view: null };
  let error = null;
  try { run(); } catch (e) { error = e; }
  const name = SDK.GameSession.getInstance().getChallenge()?.type;
  found.push({ ...current, name, error });
}
current = null;

/** What is only there to be read. */
const LABELS = ['Modifier', 'ModifierEphemeral', 'ModifierCounterShadowCreep'];
/**
 * What a general has that does nothing before the turn ends. What Lady Locke gives the enemy's next minions ends with it, and nothing
 * summons one for them before that. Spelljammer's is about drawing, and the player's own general is never attacked.
 */
const LATER = [
  [], ['PlayerModifierCardDrawModifier', 'ModifierStrikeback', 'PlayerModifierBattlePetManager'],
  ['PlayerModifierCardDrawModifier', 'PlayerModifierSummonWatchApplyModifiers', 'PlayerModifierBuffSummonedAndPlayedMinions'],
];
/** All that has to be the same on the board. Which order things are listed in doesn't, nor whether a tile is tired. */
const essence = (view, endsTurn) => view.board.map((c) => JSON.stringify([
  c.x, c.y, c.kind, c.id, c.owner, c.atk, c.hp, c.maxHp, c.kind === 'unit' && c.exhausted, c.speed, c.attacks,
  // One puzzle has a unit that lasts one turn, without saying so on it. Provoke given twice works once.
  (c.modifiers ?? []).filter((m) => !LABELS.includes(m.type) && !(m.type === 'ModifierProvoke' && !m.active)
    && !(!endsTurn && c.general && LATER[c.owner].includes(m.type))).map((m) => `${m.type} ${m.active}`).sort(),
])).sort();

/** The position, or why there is none. */
function positionOf(seen) {
  const missing = [...seen.view.board, ...seen.view.players[0].hand.filter(Boolean)].filter((card) => !definitions.has(card.id));
  if (missing.length > 0) return { why: `the engine doesn't have card ${missing.map((card) => card.id).join(', ')}` };
  const position = describe_(seen);
  const twin = essence(snapshot(new Oracle({ position, rng: new SeededRng(1) }).session), seen.endsTurn);
  const own = essence(seen.view, seen.endsTurn);
  if (isDeepStrictEqual(twin, own)) return { position };
  return { why: `it can't be described: ${own.filter((c) => !twin.includes(c)).join(' ')} became ${twin.filter((c) => !own.includes(c)).join(' ')}` };
}
function write(name, puzzles) {
  writeFileSync(path.join(FOLDER, name), `[\n${puzzles.map((p) => `  ${JSON.stringify(p)}`).join(',\n')}\n]\n`);
  console.log(`${puzzles.length} in ${name}`);
}

const isOffered = (() => {
  if (!isSecond) return () => true;
  const offered = new Set(require('app/sdk/challenges/challengeFactory').getAllChallenges().map(({ type }) => type));
  return (name) => offered.has(name);
})();

const puzzles = found.filter(({ name }) => isOffered(name)).flatMap(({ name, solution, error, ...seen }) => {
  if (error && !isSecond) throw error;
  if (error) console.log(`${name} isn't won by its test: ${error.message.split('\n')[0]}`);
  if (error) return [];
  const { position, why } = positionOf(seen);
  if (why) console.log(`${name} is left out: ${why}`);
  return why ? [] : [{ name, position, endsTurn: seen.endsTurn, solution }];
});

/** The game's own challenge, new. */
function setUp(file) {
  SDK.GameSession.reset();
  const session = SDK.GameSession.getInstance();
  session.setUserId('challenge_player_id');
  new (require(file))().setupSession(session);
  return session;
}

/** Plays a line in the challenge that is set up. */
function play(session, name, solution) {
  for (const [i, command] of solution.entries()) {
    const action = toAction(session, command);
    if (!action || session.isOver()) throw new Error(`${name}: step ${i + 1} can't be played`);
    session.executeAction(action);
    if (!action.getIsValid()) throw new Error(`${name}: step ${i + 1} is refused, ${action.getValidationMessage()}`);
  }
  if (!session.isOver() || !session.players[0].getIsWinner()) throw new Error(`${name}: the solution that was found doesn't win`);
}
const foundFile = path.join(FOLDER, 'found-solutions.json');
const foundSince = existsSync(foundFile) ? JSON.parse(readFileSync(foundFile, 'utf8')) : {};

// Those that no test solves.
const solved = new Set(found.filter(({ error }) => !error).map(({ name }) => name));
const unsolved = globSync(path.join(ROOT, 'app/sdk/challenges/*/*Challenge*.{coffee,js}')).sort().flatMap((file) => {
  const name = path.parse(file).name;
  if (solved.has(name) || !isOffered(name)) return [];
  const seen = seenIn(setUp(file));
  const { position, why } = positionOf(seen);
  if (why) console.log(`${name} is left out: ${why}`);
  if (why) return [];
  const puzzle = { name, position, endsTurn: seen.endsTurn };
  const solution = foundSince[name];
  if (!solution) return [puzzle];
  play(setUp(file), name, solution); // afresh, as comparing the position took the place of the first
  puzzles.push({ ...puzzle, solution });
  return [];
});
write('puzzles.json', puzzles);
write('unsolved-puzzles.json', unsolved);
