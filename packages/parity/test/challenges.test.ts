// The original's challenges don't shuffle decks: the last card is drawn first, and drawing from an empty deck does no
// harm. Both engines play like that here.

import test from 'node:test';
import assert from 'node:assert/strict';
import type { Command, GameState, PositionSetup } from '../../kernel/src/index.ts';
import { DUELYST } from '../../cards/src/game.ts';
import { CARD } from '../../cards/src/index.ts';
import { Pair, randomGame, themedGame } from '../src/compare.ts';

const CHALLENGE = { ...DUELYST, rules: { ...DUELYST.rules, decksInOrder: true } };
const { SilverguardSquire: SQUIRE, PhoenixFire: FIRE, SaberspineTiger: TIGER, BloodtearAlchemist: ALCHEMIST } = CARD;
const END: Command = { type: 'endTurn' };

function play(hand: number[], deck: number[], ...commands: Command[]): Pair {
  const position: PositionSetup = {
    players: [
      { general: CARD.ArgeonHighmayne, at: { x: 2, y: 2 }, mana: 9, hand, deck },
      { general: CARD.KaleosXaan, at: { x: 6, y: 2 }, mana: 9 },
    ],
  };
  const pair = new Pair({ seed: 1, decks: [[], []], position }, CHALLENGE);
  for (const command of commands) {
    pair.legal();
    pair.apply(command);
  }
  pair.legal();
  assert.equal(pair.mismatch, null);
  assert.equal(pair.coverage.draws, 0);
  return pair;
}
const ids = (state: GameState, cards: (number | null)[]) => cards.flatMap((i) => (i === null ? [] : [state.cards[i]!.id]));

test('the last card of the deck is drawn first', () => {
  const { state } = play([], [SQUIRE, FIRE, TIGER], END, END, END);
  assert.deepEqual(ids(state, state.players[0].hand), [TIGER, FIRE]);
  assert.deepEqual(ids(state, state.players[0].deck), [SQUIRE]);
});

test('drawing from an empty deck does no harm', () => {
  const { state } = play([], [], END, END, END, END);
  assert.ok(state.board.every((i) => state.cards[i]!.damage === 0));
});

test('with a full hand, the last card is burned', () => {
  const { state } = play(Array(6).fill(SQUIRE), [FIRE, TIGER], END);
  assert.deepEqual(ids(state, state.players[0].deck), [FIRE]);
});

test('replacing takes the last card with another name, and puts the old one on top', () => {
  const { state } = play([SQUIRE], [ALCHEMIST, FIRE, SQUIRE], { type: 'replace', hand: 0 });
  assert.deepEqual(ids(state, state.players[0].hand), [FIRE]);
  assert.deepEqual(ids(state, state.players[0].deck), [ALCHEMIST, SQUIRE, SQUIRE]);
});

test('whole games, with opening hands and mulligans', () => {
  for (let seed = 1; seed <= 4; seed += 1) {
    assert.equal(themedGame(seed, undefined, CHALLENGE).mismatch, null, `themed game ${seed}`);
    assert.equal(randomGame(seed, CHALLENGE).mismatch, null, `random game ${seed}`);
  }
});
