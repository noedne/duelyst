// Rules that the final version of Duelyst doesn't use, but another version of the game does.

import test from 'node:test';
import assert from 'node:assert/strict';
import {
  createEngine, fallenMinions, FINAL_RULES, type CardDefinition, type Command, type GameEvent, type GameState, type RandomDraw, type Ruleset, type UnitDefinition,
} from '../src/index.ts';

const unit = (id: number, extra: Partial<UnitDefinition> = {}): UnitDefinition => ({
  id, name: `Unit ${id}`, cost: 1, atk: 2, hp: 2, speed: 2, reach: 1, ...extra,
});
const CARDS: CardDefinition[] = [
  unit(1, { general: true, hp: 25, cost: 0 }), unit(2), unit(3), unit(4), unit(5), unit(6),
  { kind: 'spell', id: 7, name: 'Draw two minions', cost: 0, targets: 'anywhere', area: 'nowhere', effects: [{ type: 'drawKind', kind: 'unit', count: 2 }] },
  { kind: 'spell', id: 8, name: 'Take an extra turn', cost: 0, targets: 'anywhere', effects: [{ type: 'extraTurn' }] },
  { kind: 'spell', id: 9, name: 'Burn around tiles', cost: 0, targets: 'anywhere', area: { nextToTiles: 10 }, effects: [{ type: 'damage', amount: 1, when: { minion: true } }] },
  { kind: 'tile', id: 10, name: 'Tile', abilities: [] },
  { kind: 'spell', id: 11, name: 'Hurt and disarm', cost: 0, targets: 'anywhere', area: { units: { side: 'enemy', generals: true } }, effects: [{ type: 'damage', amount: 1 }, { type: 'removeRandomArtifact' }] },
  { kind: 'artifact', id: 12, name: 'Blade', cost: 0, gives: [{ type: 'Modifier', buffs: { atk: 1 } }] },
  { kind: 'artifact', id: 13, name: 'Sword', cost: 0, gives: [{ type: 'Modifier', buffs: { atk: 2 } }] },
];
const withRules = (rules: Partial<Ruleset>) => createEngine({ cards: CARDS, rules: { ...FINAL_RULES, ...rules } });
type Engine = ReturnType<typeof withRules>;

/** What a command does, and what it causes and draws. */
function play(engine: Engine, state: GameState, command: Command) {
  const events: GameEvent[] = [];
  const draws: RandomDraw[] = [];
  const result = engine.step(state, command, { onAction: (event) => events.push(event), onDraw: (draw) => draws.push(draw) });
  assert.ok(result.ok, result.ok ? '' : result.reason);
  return { state: result.state, events, draws };
}
const held = (state: GameState) => state.players[0].hand.flatMap((i) => (i === null ? [] : [state.cards[i]!.id]));
const position = (engine: Engine, hand: number[], deck: number[]) => engine.createPosition({
  seed: 1,
  players: [
    { general: 1, at: { x: 0, y: 2 }, mana: 9, hand, deck },
    { general: 1, at: { x: 8, y: 2 }, mana: 9, deck: [2] },
  ],
});
const END: Command = { type: 'endTurn' };

test('a mulligan can be kept from drawing a copy of what it returns', () => {
  const engine = withRules({ mulliganCopies: false, openingHand: 3, mulligans: 3 });
  for (let seed = 1; seed <= 20; seed += 1) {
    const state = engine.createGame({ decks: [[1, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3], [1, 2, 2, 2, 2]], seed });
    const slot = held(state).indexOf(2);
    assert.notEqual(slot, -1);
    assert.equal(held(play(engine, state, { type: 'mulligan', player: 1, indices: [slot] }).state)[slot], 3);
  }
});

test('without enough other cards such a mulligan changes nothing, but still draws at random', () => {
  const engine = withRules({ mulliganCopies: false, openingHand: 3, mulligans: 3 });
  const state = engine.createGame({ decks: [[1, 2, 2, 2, 2, 2], [1, 2, 2, 2, 2]], seed: 1 });
  const after = play(engine, state, { type: 'mulligan', player: 1, indices: [0, 1] });
  assert.deepEqual(after.state.players[0].hand, state.players[0].hand);
  assert.deepEqual(after.draws.map((d) => d.max), [2, 1]); // the two returned cards are all there is to draw from
});

test('a card drawn with a full hand is burned, or stays in the deck', () => {
  for (const overdrawBurns of [true, false]) {
    const engine = withRules({ overdrawBurns });
    const { state, draws } = play(engine, position(engine, [2, 2, 2, 2, 2, 2], [3, 3]), END);
    assert.equal(state.players[0].deck.length, overdrawBurns ? 1 : 2);
    assert.deepEqual(held(state), [2, 2, 2, 2, 2, 2]);
    assert.equal(draws.length, overdrawBurns ? 1 : 0);
  }
});

test('a chosen card that a full hand has no room for stays in the deck, and the draw has no card', () => {
  const engine = withRules({ overdrawBurns: false });
  const { state, events } = play(engine, position(engine, [7, 2, 2, 2, 2, 2], [3, 3]), { type: 'play', hand: 0, at: { x: 4, y: 2 } });
  assert.equal(state.players[0].deck.length, 1);
  assert.deepEqual(events.filter((e) => e.type === 'DrawCardAction').map((e) => e.target?.id), [3, undefined]);
});

test('an empty deck does no harm to a full hand if that keeps cards from being burned', () => {
  for (const overdrawBurns of [true, false]) {
    const engine = withRules({ overdrawBurns });
    const { events } = play(engine, position(engine, [2, 2, 2, 2, 2, 2], []), END);
    assert.equal(events.some((e) => e.type === 'HurtingDamageAction'), overdrawBurns);
  }
});

test('fatigue can be ordinary damage', () => {
  for (const trueFatigue of [true, false]) {
    const engine = withRules({ trueFatigue });
    const { events } = play(engine, position(engine, [], []), END);
    assert.deepEqual(events.filter((e) => e.type.endsWith('DamageAction')).map((e) => [e.type, e.damage]), [[trueFatigue ? 'HurtingDamageAction' : 'DamageAction', 2]]);
  }
});

test('the dead of a turn can be listed latest first', () => {
  for (const latestDeathFirst of [true, false]) {
    const engine = withRules({ latestDeathFirst });
    let state = engine.createPosition({
      seed: 1,
      players: [{ general: 1, at: { x: 0, y: 2 }, mana: 9 }, { general: 1, at: { x: 8, y: 2 }, mana: 9 }],
      board: [0, 1, 3, 4].flatMap((y, i) => [{ id: 2 + i, player: 1 as const, at: { x: 3, y } }, { id: 6, player: 2 as const, at: { x: 4, y } }]),
    });
    for (const y of [0, 1]) state = play(engine, state, { type: 'attack', from: { x: 3, y }, to: { x: 4, y } }).state;
    state = play(engine, state, END).state;
    for (const y of [3, 4]) state = play(engine, state, { type: 'attack', from: { x: 4, y }, to: { x: 3, y } }).state;
    assert.deepEqual(fallenMinions(engine.context, state, 0).map((c) => c.id), latestDeathFirst ? [5, 4, 3, 2] : [4, 5, 2, 3]);
  }
});

test('an artifact that just broke can be kept from being the one to destroy', () => {
  for (const brokenArtifactsCount of [true, false]) {
    const engine = withRules({ brokenArtifactsCount });
    const left = Array.from({ length: 20 }, (_, seed) => {
      const start = engine.createPosition({
        seed,
        players: [
          { general: 1, at: { x: 0, y: 2 }, mana: 9, hand: [11] },
          { general: 1, at: { x: 8, y: 2 }, mana: 9, artifacts: [{ id: 12, durability: 1 }, { id: 13, durability: 3 }] },
        ],
      });
      const { state } = play(engine, start, { type: 'play', hand: 0, at: { x: 8, y: 2 } });
      return Object.values(state.cards).find((card) => card.general && card.owner === 1)!.modifiers.filter((m) => m.durability !== undefined).length;
    });
    assert.deepEqual([...new Set(left)].sort(), brokenArtifactsCount ? [0, 1] : [0]);
  }
});

test('two extra turns in one turn are no more than one', () => {
  const engine = withRules({});
  let state = position(engine, [8, 8], []);
  for (const hand of [0, 1]) ({ state } = play(engine, state, { type: 'play', hand, at: { x: 4, y: 2 } }));
  const seen = [state.current];
  for (let i = 0; i < 3; i += 1) {
    ({ state } = play(engine, state, END));
    seen.push(state.current);
  }
  assert.deepEqual(seen, [0, 0, 1, 0]);
});

test('a spell can reach what is next to tiles of a kind, but not what is on them', () => {
  const engine = withRules({});
  const start = engine.createPosition({
    seed: 1,
    players: [{ general: 1, at: { x: 3, y: 1 }, mana: 9, hand: [9] }, { general: 1, at: { x: 8, y: 2 }, mana: 9 }],
    board: [
      { id: 10, player: 1, at: { x: 4, y: 2 } },
      ...[[4, 2], [4, 3], [5, 1], [6, 2]].map(([x, y]) => ({ id: 2, player: 2 as const, at: { x: x!, y: y! } })),
    ],
  });
  const { state } = play(engine, start, { type: 'play', hand: 0, at: { x: 0, y: 0 } });
  const hurt = state.board.map((i) => state.cards[i]!).filter((card) => card.damage > 0).map(({ x, y }) => [x, y]);
  assert.deepEqual(hurt, [[4, 3], [5, 1]]);
});
