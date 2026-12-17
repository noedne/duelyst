import test from 'node:test';
import assert from 'node:assert/strict';
import { FINAL_RULES, type Command } from '../../kernel/src/index.ts';
import { Pair, randomGame, shrink, themedGame } from '../src/compare.ts';
import { THEMES } from '../src/themes.ts';

const deck = (general: number, minion = 14): number[] => [general, ...Array<number>(39).fill(minion)];
const OPENING: Command[] = [
  { type: 'mulligan', player: 1, indices: [] },
  { type: 'mulligan', player: 2, indices: [] },
];

function play(pair: Pair, commands: Command[]): void {
  for (const command of commands) {
    pair.apply(command);
    assert.equal(pair.mismatch, null);
  }
}

test('random games match the original in every action, state, draw and legal move', () => {
  for (const seed of [1, 2, 3, 4, 5, 6]) assert.equal(randomGame(seed).mismatch, null, `seed ${seed}`);
});

test('themed games match too', () => {
  Object.keys(THEMES).forEach((theme, i) => {
    assert.equal(themedGame(i + 1, theme).mismatch, null, theme);
  });
});

test('both generals dying to the same exchange is a draw', () => {
  const pair = new Pair({ decks: [deck(1), deck(101)], seed: 1 });
  const end: Command = { type: 'endTurn' };
  play(pair, [
    ...OPENING,
    { type: 'move', from: { x: 0, y: 2 }, to: { x: 2, y: 2 } }, end,
    { type: 'move', from: { x: 8, y: 2 }, to: { x: 6, y: 2 } }, end,
    { type: 'move', from: { x: 2, y: 2 }, to: { x: 3, y: 1 } }, end,
    { type: 'move', from: { x: 6, y: 2 }, to: { x: 4, y: 2 } }, end,
  ]);
  const p1 = { x: 3, y: 1 };
  const p2 = { x: 4, y: 2 };
  const over = () => pair.state.status === 'over';
  for (let turn = 0; !over() && turn < 30; turn += 1) {
    const mine = pair.state.current === 0;
    play(pair, [{ type: 'attack', from: mine ? p1 : p2, to: mine ? p2 : p1 }]);
    if (!over()) play(pair, [end]);
  }
  assert.ok(over());
  assert.deepEqual(pair.state.players.map((p) => p.winner), [false, false]);
});

test('a mana tile gives nothing to a player already at full mana', () => {
  const pair = new Pair({ decks: [deck(1, 11147), deck(101, 11147)], seed: 1 });
  const end: Command = { type: 'endTurn' };
  play(pair, [
    ...OPENING,
    { type: 'move', from: { x: 0, y: 2 }, to: { x: 2, y: 2 } }, end, end,
    { type: 'move', from: { x: 2, y: 2 }, to: { x: 3, y: 1 } }, end, end,
  ]);
  while (pair.state.players[0].mana < 9) play(pair, [end, end]);
  play(pair, [{ type: 'move', from: { x: 3, y: 1 }, to: { x: 4, y: 0 } }]);
  const general = Object.values(pair.state.cards).find((c) => c.general && c.owner === 0);
  assert.equal(general?.modifiers.at(-1)?.bonusMana, 0);
});

test('both engines accept attacks on your own units', () => {
  const pair = new Pair({ decks: [deck(1), deck(101)], seed: 1 });
  play(pair, [...OPENING, { type: 'play', hand: 0, at: { x: 0, y: 1 } }]);
  const attack: Command = { type: 'attack', from: { x: 0, y: 2 }, to: { x: 0, y: 1 } };
  assert.ok(pair.legal().some((c) => c.type === 'attack'));
  play(pair, [attack]);
});

test('a wrong rule is caught and shrunk to a short example', () => {
  const wrong = { ...FINAL_RULES, drawPerTurn: 2 };
  const game = randomGame(5, wrong);
  assert.ok(game.mismatch);
  const small = shrink(game.script, wrong);
  assert.ok(small.mismatch);
  assert.ok(small.script.commands.length <= 4, 'two opening hands and a turn or two');
});
