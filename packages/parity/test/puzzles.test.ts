// The original's own puzzles: the solutions its tests play win in both engines. crates/solver looks for its own.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createEngine } from '../../kernel/src/index.ts';
import type { Command, PositionSetup } from '../../kernel/src/index.ts';
import { DUELYST } from '../../cards/src/game.ts';
import { Pair, playOut, WEIGHTS } from '../src/compare.ts';
import { SeededRng } from '../src/oracle.ts';

/** All that are won in one turn. Made by scripts/extract-puzzles.cjs. */
const PUZZLES = JSON.parse(readFileSync(new URL('../puzzles.json', import.meta.url), 'utf8')) as { name: string; position: PositionSetup; solution: Command[] }[];

/** Those that the original's tests don't solve, so nothing says that they can be won. */
const UNSOLVED = JSON.parse(readFileSync(new URL('../unsolved-puzzles.json', import.meta.url), 'utf8')) as { name: string; position: PositionSetup }[];

/** Whose decks aren't shuffled. */
const CHALLENGE = { ...DUELYST, rules: { ...DUELYST.rules, decksInOrder: true } };

test('the solutions of the original win its puzzles in both engines', () => {
  assert.equal(PUZZLES.length, 28);
  for (const { name, position, solution } of PUZZLES) {
    const pair = new Pair({ seed: 1, decks: [[], []], position }, CHALLENGE);
    for (const command of solution) pair.apply(command);
    assert.equal(pair.mismatch, null, name);
    assert.ok(pair.state.players[0].winner, name);
  }
});

test('both engines play the unsolved puzzles alike', () => {
  assert.equal(UNSOLVED.length, 12);
  for (const { name, position } of UNSOLVED) {
    const { mismatch } = playOut({ seed: 1, decks: [[], []], position }, new SeededRng(1), { weights: WEIGHTS, sensible: true, maxTurns: 2, game: CHALLENGE });
    assert.equal(mismatch, null, name);
  }
});

/** With older cards or another number on the board. The original only has its last cards, so nothing can be compared. */
const CHANGED = JSON.parse(readFileSync(new URL('../changed-puzzles.json', import.meta.url), 'utf8')) as
  { name: string; position: PositionSetup; cards: Record<string, Record<string, unknown>>; solution: Command[] }[];

test('the solutions of the changed puzzles win, with their own cards', () => {
  assert.equal(CHANGED.length, 11);
  for (const { name, position, cards, solution } of CHANGED) {
    const change = (card: (typeof DUELYST.cards)[number]) => {
      const fields = Object.entries({ ...card, ...cards[card.id] }).filter(([, value]) => value !== null);
      return Object.fromEntries(fields) as unknown as typeof card;
    };
    const engine = createEngine({ ...CHALLENGE, cards: DUELYST.cards.map((card) => cards[card.id] ? change(card) : card) });
    for (let seed = 1; seed <= 10; seed += 1) {
      let state = engine.createPosition({ ...position, seed });
      for (const command of solution) {
        const result = engine.step(state, command);
        assert.ok(result.ok, `${name}, seed ${seed}`);
        state = result.state;
      }
      assert.ok(state.players[0].winner, `${name}, seed ${seed}`);
    }
  }
});
