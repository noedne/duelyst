// Abilities are in several tables, joined in modifiers.ts. If two had the same one, the last would win and nothing would say so.

import test from 'node:test';
import assert from 'node:assert/strict';
import '../src/index.ts'; // first: the others only load by way of it
import { BEHAVIOURS } from '../src/modifiers.ts';
import { GAMBITS } from '../src/gambits.ts';
import { WISHES } from '../src/wishes.ts';
import { COMBAT } from '../src/combat.ts';
import { TURNS } from '../src/turns.ts';
import { REACTIONS } from '../src/reactions.ts';
import { ONGOING } from '../src/ongoing.ts';
import { BUILDING } from '../src/building.ts';
import { CORESHATTER } from '../src/coreshatter.ts';
import { INTENSIFY } from '../src/intensify.ts';
import { POOLS } from '../src/pools.ts';
import { TRIALS } from '../src/trials.ts';

test('no ability is in two tables', () => {
  const joined: Record<string, unknown> = BEHAVIOURS;
  for (const [table, abilities] of Object.entries({ GAMBITS, WISHES, COMBAT, TURNS, REACTIONS, ONGOING, BUILDING, CORESHATTER, INTENSIFY, POOLS, TRIALS })) {
    for (const [type, behaviour] of Object.entries(abilities)) assert.equal(joined[type], behaviour, `${type} is in ${table} and somewhere else`);
  }
});
