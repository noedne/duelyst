import test from 'node:test';
import assert from 'node:assert/strict';
import {
  createEngine, FINAL_RULES, type Command, type Engine, type GameState, type UnitDefinition,
} from '../src/index.ts';

const unit = (id: number, extra: Partial<UnitDefinition> = {}): UnitDefinition => ({
  id, name: `Unit ${id}`, cost: 1, atk: 2, hp: 2, speed: 2, reach: 1, ...extra,
});
const CARDS = [unit(1, { general: true, hp: 25, cost: 0 }), unit(2), unit(3, { cost: 9 })];
const engine = createEngine({ cards: CARDS });
const decks = (): [number[], number[]] => [[1, ...Array<number>(39).fill(2)], [1, ...Array<number>(39).fill(2)]];

function run(state: GameState, commands: Command[], on: Engine = engine): GameState {
  return commands.reduce((current, command) => {
    const result = on.step(current, command);
    assert.ok(result.ok, `${JSON.stringify(command)}: ${result.ok ? '' : result.reason}`);
    return result.state;
  }, state);
}
const started = (seed = 1, on: Engine = engine) => run(on.createGame({ decks: decks(), seed }), [
  { type: 'mulligan', player: 1, indices: [] },
  { type: 'mulligan', player: 2, indices: [] },
], on);

function deepFreeze<T>(value: T): T {
  if (value && typeof value === 'object') { Object.values(value).forEach(deepFreeze); Object.freeze(value); }
  return value;
}

test('a step never changes the state it was given', () => {
  let state = deepFreeze(started());
  for (let i = 0; i < 60 && state.status === 'active'; i += 1) {
    const commands = engine.legalCommands(state);
    const result = engine.step(state, commands[(i * 7) % commands.length]!);
    assert.ok(result.ok);
    state = deepFreeze(result.state);
  }
});

test('state survives a JSON round trip and plays on identically', () => {
  const state = started();
  const commands: Command[] = [{ type: 'play', hand: 0, at: { x: 1, y: 2 } }, { type: 'endTurn' }, { type: 'endTurn' }];
  assert.deepEqual(run(JSON.parse(JSON.stringify(state)) as GameState, commands), run(state, commands));
});

test('the seed decides the game', () => {
  const mixed: [number[], number[]] = [[1, ...Array.from({ length: 39 }, (_, i) => 2 + (i % 2))], [1, ...Array.from({ length: 39 }, (_, i) => 2 + (i % 2))]];
  assert.deepEqual(engine.createGame({ decks: mixed, seed: 5 }), engine.createGame({ decks: mixed, seed: 5 }));
  assert.notDeepEqual(engine.createGame({ decks: mixed, seed: 5 }), engine.createGame({ decks: mixed, seed: 6 }));
});

test('illegal commands are refused with a reason', () => {
  const state = started();
  const refuse = (command: Command, reason: RegExp) => {
    const result = engine.step(state, command);
    assert.ok(!result.ok);
    assert.match(result.reason, reason);
  };
  refuse({ type: 'move', from: { x: 8, y: 2 }, to: { x: 7, y: 2 } }, /Not your unit/);
  refuse({ type: 'move', from: { x: 0, y: 2 }, to: { x: 3, y: 2 } }, /out of range/);
  refuse({ type: 'move', from: { x: 4, y: 2 }, to: { x: 4, y: 3 } }, /Not your unit/);
  refuse({ type: 'attack', from: { x: 8, y: 2 }, to: { x: 0, y: 2 } }, /Not your unit/);
  refuse({ type: 'attack', from: { x: 4, y: 2 }, to: { x: 0, y: 2 } }, /Not your unit/);
  refuse({ type: 'attack', from: { x: 0, y: 2 }, to: { x: 1, y: 2 } }, /Nothing to attack/);
  refuse({ type: 'play', hand: 0, at: { x: 5, y: 2 } }, /Cannot summon/);
  refuse({ type: 'play', hand: 5, at: { x: 1, y: 2 } }, /No card/);
  refuse({ type: 'mulligan', player: 1, indices: [] }, /already started/);
});

test('attacks on your own side are allowed, as on the original server, unless the rules say otherwise', () => {
  const peaceful = createEngine({ cards: CARDS, rules: { ...FINAL_RULES, friendlyFire: false } });
  const attackable = (on: Engine) => {
    const state = run(started(1, on), [{ type: 'play', hand: 0, at: { x: 1, y: 2 } }], on);
    return on.legalCommands(state).filter((c) => c.type === 'attack').length;
  };
  assert.deepEqual([engine, peaceful].map(attackable), [1, 0]);
});

test('a simultaneous trade kills both units, and the counterattack comes first', () => {
  let state = run(started(), [
    { type: 'play', hand: 0, at: { x: 1, y: 2 } },
    { type: 'play', hand: 1, at: { x: 1, y: 1 } },
    { type: 'endTurn' }, { type: 'endTurn' },
  ]);
  const result = engine.step(state, { type: 'attack', from: { x: 1, y: 2 }, to: { x: 1, y: 1 } });
  assert.ok(result.ok);
  assert.deepEqual(
    result.events.filter((e) => e.type === 'AttackAction' || e.type === 'DieAction').map((e) => e.type),
    ['AttackAction', 'AttackAction', 'DieAction', 'DieAction'],
  );
  state = result.state;
  assert.equal(state.board.filter((i) => state.cards[i]!.kind === 'unit').length, 2); // only generals left
});

test('rules are configurable: two-card draw, no friendly fire', () => {
  const classic = createEngine({ cards: CARDS, rules: { ...FINAL_RULES, drawPerTurn: 2, friendlyFire: false } });
  let state = run(started(1, classic), [{ type: 'play', hand: 0, at: { x: 0, y: 1 } }], classic);
  const result = classic.step(state, { type: 'attack', from: { x: 0, y: 2 }, to: { x: 0, y: 1 } });
  assert.ok(!result.ok);
  state = run(state, [{ type: 'endTurn' }], classic);
  assert.equal(state.players[0].hand.filter((c) => c !== null).length, 6); // 4 left + 2 drawn
});

test('a game can be saved and reloaded while a player is choosing a target', () => {
  const choosing = createEngine({
    cards: [
      CARDS[0]!,
      unit(2, { followUp: { spell: 9, targets: { side: 'enemy', generals: true }, effects: [{ type: 'damage', amount: 1 }] } }),
      { kind: 'spell', id: 9, name: 'Damage', cost: 0, targets: 'anywhere', effects: [] },
    ],
  });
  const state = run(started(1, choosing), [{ type: 'play', hand: 0, at: { x: 1, y: 2 } }], choosing);
  assert.ok(state.followUp?.card);
  assert.deepEqual(choosing.legalCommands(state).map((c) => c.type).sort(), ['cancelFollowup', 'endTurn', 'followup']);
  const reloaded = JSON.parse(JSON.stringify(state)) as GameState;
  const rest: Command[] = [{ type: 'followup', at: { x: 8, y: 2 } }, { type: 'endTurn' }];
  assert.deepEqual(run(reloaded, rest, choosing), run(state, rest, choosing));
  const cancelled = run(reloaded, [{ type: 'cancelFollowup' }], choosing);
  assert.equal(cancelled.players[0].hand.filter((c) => c !== null).length, 5);
});
