import assert from 'node:assert/strict';
import type { GameState, PositionSetup } from '../../kernel/src/index.ts';
import { Pair } from '../../parity/src/compare.ts';
import { positionKey } from '../src/key.ts';
import type { Plan } from '../src/solve.ts';

/** Follows a plan on both engines, so a win is one in the original too. */
export function follow(position: PositionSetup, plan: Plan, seed = 1): GameState {
  const pair = new Pair({ seed, decks: [[], []], position });
  for (let next = plan; next; ) {
    pair.apply(next.command);
    assert.equal(pair.mismatch, null);
    if ('results' in next) {
      const key = positionKey(pair.state);
      const result = next.results.find((one) => one.key === key);
      assert.ok(result, 'something was drawn that the plan has no answer to');
      next = result.next;
    } else next = next.next;
  }
  return pair.state;
}
