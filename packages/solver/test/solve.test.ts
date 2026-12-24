import test from 'node:test';
import assert from 'node:assert/strict';
import { CARD } from '../../cards/src/index.ts';
import type { Command, Engine, GameState, PlacedCard, PositionSetup } from '../../kernel/src/index.ts';
import { Pair } from '../../parity/src/compare.ts';
import { SeededRng } from '../../parity/src/oracle.ts';
import { positionKey } from '../src/key.ts';
import { practise } from '../src/practise.ts';
import { engine, PUZZLES } from '../src/puzzles.ts';
import { solve, STYLES } from '../src/solve.ts';
import { follow } from './follow.ts';

const puzzle = (name: string) => PUZZLES.find((one) => one.name === name)!;

test('the solutions of the original win its puzzles in both engines', () => {
  assert.equal(PUZZLES.length, 28);
  for (const { name, position, solution } of PUZZLES) {
    const pair = new Pair({ seed: 1, decks: [[], []], position });
    for (const command of solution) pair.apply(command);
    assert.equal(pair.mismatch, null, name);
    assert.ok(pair.state.players[0].winner, name);
  }
});

// Ones that take a second or so.
for (const name of ['BeginnerFlyingChallenge1', 'BeginnerAbyssianChallenge1', 'BeginnerSonghaiChallenge5', 'BeginnerMagmarChallenge1', 'BeginnerMagmarChallenge4', 'BeginnerLyonarChallenge4']) {
  test(`solves ${name}`, () => {
    const { position } = puzzle(name);
    const { result, plan } = solve(engine, engine.createPosition(position));
    assert.equal(result, 'win');
    for (const seed of [1, 2, 3]) assert.ok(follow(position, plan, seed).players[0].winner);
  });
}

test('a win must work whatever is drawn', () => {
  // The Ironcliffe Guardian holds your general back. Twin Strike hits two enemy minions at random.
  const guards: PlacedCard[] = [
    { id: CARD.IroncliffeGuardian, player: 2, at: { x: 3, y: 1 }, health: 2 },
    { id: CARD.SilverguardSquire, player: 2, at: { x: 8, y: 0 } },
    { id: CARD.SilverguardSquire, player: 2, at: { x: 8, y: 4 } },
  ];
  const position = (board: PlacedCard[]): PositionSetup => ({
    players: [
      { general: CARD.KaleosXaan, at: { x: 3, y: 2 }, mana: 3, hand: [CARD.TwinStrike] },
      { general: CARD.ArgeonHighmayne, at: { x: 4, y: 2 }, mana: 3, health: 2 },
    ],
    board,
  });
  const attempt = (board: PlacedCard[]) => solve(engine, engine.createPosition(position(board)));
  assert.equal(attempt(guards).result, 'none'); // one of the three is spared
  const { result, plan } = attempt(guards.slice(0, 2));
  assert.equal(result, 'win');
  for (const seed of [1, 2, 3, 4]) assert.ok(follow(position(guards.slice(0, 2)), plan, seed).players[0].winner);
  assert.equal(solve(engine, engine.createPosition(position(guards)), { outcomes: 1 }).result, 'unknown'); // too many to look at isn't none
});

// solve() takes over ten seconds for the first of these.
for (const name of ['BeginnerVetruvianChallenge4', 'BeginnerSonghaiChallenge4', 'BeginnerMagmarChallenge4']) {
  test(`learns to win ${name}`, () => {
    const { position } = puzzle(name);
    const { result, plan } = practise(engine, engine.createPosition(position));
    assert.equal(result, 'win');
    assert.ok(follow(position, plan).players[0].winner);
  });
}

test('practice does not count a lucky win, nor claim there is none', () => {
  // Twin Strike picks two of the three at random. The first pick would do: it frees your general.
  const position = (id: number, health: number): PositionSetup => ({
    players: [
      { general: CARD.KaleosXaan, at: { x: 3, y: 2 }, mana: 3, hand: [id] },
      { general: CARD.ArgeonHighmayne, at: { x: 4, y: 2 }, mana: 3, health: 2 },
    ],
    board: [
      { id: CARD.IroncliffeGuardian, player: 2, at: { x: 3, y: 1 }, health },
      { id: CARD.SilverguardSquire, player: 2, at: { x: 8, y: 0 } },
      { id: CARD.SilverguardSquire, player: 2, at: { x: 8, y: 4 } },
    ],
  });
  const attempt = (id: number) => practise(engine, engine.createPosition(position(id, 2)), { milliseconds: 1000 });
  assert.equal(attempt(CARD.TwinStrike).result, 'unknown');
  assert.equal(attempt(CARD.PhoenixFire).result, 'win');
});

test('a win that needs spells in a certain order is not ruled out by the other order', () => {
  // Your general is walled in, so Mist Walking has to make room for Alcuin Loremaster, who returns the last spell cast.
  // That has to be Greater Fortitude, for your archer. Cast the other way round, everything is in the same place, but there is no win.
  const wall = (x: number, y: number): PlacedCard => ({ id: CARD.Terradon, player: 2, at: { x, y } });
  const around = [[0, 1], [1, 0], [1, 1], [0, 2], [1, 2], [2, 1], [2, 2], [3, 1], [4, 0], [4, 1], [7, 4], [8, 3], [7, 3]] as const;
  const position: PositionSetup = {
    players: [
      { general: CARD.KaleosXaan, at: { x: 0, y: 0 }, mana: 6, hand: [CARD.GreaterFortitude, CARD.MistWalking, CARD.AlcuinLoremaster] },
      { general: CARD.ArgeonHighmayne, at: { x: 8, y: 0 }, mana: 2, health: 6 },
    ],
    board: [{ id: CARD.Widowmaker, player: 1, at: { x: 8, y: 4 } }, ...around.map(([x, y]) => wall(x, y))],
  };
  for (const style of STYLES) {
    const { result, plan } = solve(engine, engine.createPosition(position), { style });
    assert.equal(result, 'win');
    assert.ok(follow(position, plan).players[0].winner);
  }
});

test('a command that only might lead somewhere does not hide one that surely does', () => {
  // No card is known to do this, so the game is made up: a coin toss and a sure way to the same place, from where you win.
  const { position } = puzzle('BeginnerFlyingChallenge1');
  const start = engine.createPosition(position);
  const at = (mana: number, change: Partial<GameState> = {}): GameState => ({ ...start, ...change, players: [{ ...start.players[0], mana, winner: mana === 0 }, start.players[1]] });
  const toss: Command = { type: 'spell', at: { x: 0, y: 0 } };
  const sure: Command = { type: 'spell', at: { x: 1, y: 0 } };
  const game: Engine = {
    ...engine,
    legalCommands: ({ players: [{ mana }] }) => (mana === 9 ? [toss, sure] : mana === 5 ? [sure] : []),
    step: ({ players: [{ mana }] }, command, { choose } = {}) => {
      const state = mana === 5 ? at(0, { status: 'over' }) : command === toss && choose!(2) === 1 ? at(1) : at(5);
      return { ok: true, state, events: [] };
    },
  };
  assert.equal(solve(game, start).result, 'win');
});

test('runs out of time rather than guess', () => {
  const { position } = puzzle('AdvancedLyonarChallenge2');
  const { result, plan } = solve(engine, engine.createPosition(position), { milliseconds: 50 });
  assert.equal(result, 'unknown');
  assert.equal(plan, null);
});

test('positions that differ in anything that matters have different keys', () => {
  const { players: [mine, theirs], board } = puzzle('AdvancedLyonarChallenge2').position;
  const start = engine.createPosition({ players: [{ ...mine, artifacts: [{ id: CARD.SunstoneBracers }] }, theirs], board: board! });
  const minions = (state: GameState) => state.board.map((i) => state.cards[i]!).filter((c) => c.kind === 'unit' && !c.general);
  const changes: Record<string, (state: GameState) => void> = {
    health: (state) => { minions(state)[0]!.damage += 1; },
    exhausted: (state) => { minions(state)[0]!.exhausted = true; },
    moved: (state) => { minions(state)[0]!.movesMade += 1; },
    attacked: (state) => { minions(state)[0]!.attacksMade += 1; },
    place: (state) => { minions(state)[0]!.y += 1; },
    owner: (state) => { minions(state)[0]!.owner = 1; },
    dispelled: (state) => { minions(state)[0]!.modifiers.pop(); },
    'buffed more': (state) => { state.cards[state.board[0]!]!.modifiers.at(-1)!.buffs = { atk: 9 }; },
    durability: (state) => { state.board.flatMap((i) => state.cards[i]!.modifiers).find((m) => m.durability)!.durability! -= 1; },
    'who came first': (state) => { state.board.push(state.board.splice(2, 1)[0]!); },
    mana: (state) => { state.players[0].mana -= 1; },
    'mana cores': (state) => { state.players[0].maxMana -= 1; },
    'the spell': (state) => { state.players[0].spellActive = !state.players[0].spellActive; },
    hand: (state) => { state.players[0].hand[0] = null; },
    deck: (state) => { state.players[0].deck.pop(); },
    replaced: (state) => { state.players[0].replacesMade += 1; },
    'the dead': (state) => { state.fallen.push([state.board[1]!]); },
    healed: (state) => { state.heals[0] += 1; },
    cast: (state) => { state.spellsCast.push(state.players[0].hand[0]!); },
  };
  const key = positionKey(start);
  for (const [what, change] of Object.entries(changes)) {
    const state = structuredClone(start);
    assert.equal(positionKey(state), key);
    change(state);
    assert.notEqual(positionKey(state), key, what);
  }
});

/** Everything about a position but the numbering, by way of what can be done and what comes of it. */
function future(state: GameState, seed: number): string[] {
  const bot = new SeededRng(seed);
  const seen: string[] = [];
  let now: GameState = { ...state, rng: seed };
  for (let i = 0; i < 12 && now.status === 'active'; i += 1) {
    const commands = engine.legalCommands(now).filter((command) => command.type !== 'cancelFollowup');
    const command = commands[bot.int(commands.length)]!;
    const step = engine.step(now, command);
    assert.ok(step.ok);
    seen.push(JSON.stringify([commands, command, step.events.map((event) => event.type), positionKey(step.state)]));
    now = step.state;
  }
  return seen;
}

test('positions with the same key have the same future, whatever order led there', () => {
  const bot = new SeededRng(3);
  let met = 0;
  for (const { position } of PUZZLES) {
    const start = engine.createPosition(position);
    const commands = engine.legalCommands(start).filter((c): c is Command => c.type !== 'endTurn' && c.type !== 'replace');
    for (let tries = 0; tries < 30; tries += 1) {
      const pair = [bot.pick(commands), bot.pick(commands)] as const;
      const ends = [pair, [pair[1], pair[0]] as const].map((order) => {
        let state: GameState = start;
        for (const command of order) {
          const step = engine.step(state, command);
          if (!step.ok) return null;
          ({ state } = step);
        }
        return state;
      });
      const [one, other] = ends;
      if (pair[0] === pair[1] || !one || !other || positionKey(one) !== positionKey(other)) continue;
      met += 1;
      assert.deepEqual(future(one, tries + 1), future(other, tries + 1));
    }
  }
  assert.ok(met > 100, `only ${met} positions were reached in two ways`);
});
