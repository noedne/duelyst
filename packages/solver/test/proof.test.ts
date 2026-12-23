// Checks the solver against a search with no cleverness, which can only manage the smallest positions.

import test from 'node:test';
import assert from 'node:assert/strict';
import { CARD } from '../../cards/src/index.ts';
import type { GameState, PlacedCard, PositionSetup } from '../../kernel/src/index.ts';
import { SeededRng } from '../../parity/src/oracle.ts';
import { engine } from '../src/puzzles.ts';
import { solve, STYLES } from '../src/solve.ts';
import { follow } from './follow.ts';

/** A general and little else on each side, close together, so that there is not much to try. */
function smallPosition(bot: InstanceType<typeof SeededRng>): PositionSetup {
  const taken = new Set(['3,2', '6,2']);
  const spot = () => {
    for (;;) {
      const at = { x: 3 + bot.int(4), y: 1 + bot.int(3) };
      const key = `${at.x},${at.y}`;
      if (!taken.has(key)) { taken.add(key); return at; }
    }
  };
  const minions = [CARD.SilverguardSquire, CARD.Sunbreaker, CARD.SaberspineTiger, CARD.IroncliffeGuardian, CARD.BloodtearAlchemist, CARD.Mogwai];
  const spells = [CARD.PhoenixFire, CARD.TrueStrike, CARD.Roar, CARD.InnerFocus];
  const board: PlacedCard[] = [{ id: bot.pick(minions), player: 1, at: spot() }, { id: bot.pick(minions), player: 2, at: spot(), health: 1 }];
  return {
    players: [
      { general: CARD.ArgeonHighmayne, at: { x: 3, y: 2 }, mana: 2, hand: [bot.pick(spells)] },
      { general: CARD.KaleosXaan, at: { x: 6, y: 2 }, mana: 2, health: 3 + bot.int(8) },
    ],
    board,
  };
}

/** Whether there is a win, by trying everything in every order. It looks at each position by itself, luck included. */
function bruteForce(state: GameState, budget: { steps: number }): boolean {
  if (state.status === 'over') return state.players[0].winner;
  for (const command of engine.legalCommands(state)) {
    if (command.type === 'endTurn' || command.type === 'cancelFollowup') continue;
    budget.steps -= 1;
    if (budget.steps < 0) throw new Error('Too much to try');
    let drew = false;
    const after = engine.step(state, command, { onDraw: ({ max }) => { drew ||= max > 1; } });
    assert.ok(after.ok);
    assert.ok(!drew, 'choose cards without luck');
    if (bruteForce(after.state, budget)) return true;
  }
  return false;
}

test('finds a win exactly when trying everything does, in every style', () => {
  const bot = new SeededRng(7);
  const count = { win: 0, none: 0, skipped: 0 };
  while (count.win < 8 || count.none < 8) {
    const position = smallPosition(bot);
    const start = engine.createPosition(position);
    let expected: 'win' | 'none';
    try {
      expected = bruteForce(start, { steps: 2500 }) ? 'win' : 'none';
    } catch (error) {
      if (!(error instanceof Error) || error.message !== 'Too much to try') throw error;
      count.skipped += 1;
      continue;
    }
    if (count[expected] >= 8) continue;
    count[expected] += 1;
    for (const style of STYLES) {
      const { result, plan } = solve(engine, start, { style });
      assert.equal(result, expected, JSON.stringify(position));
      if (result === 'win') assert.ok(follow(position, plan).players[0].winner);
    }
  }
});
