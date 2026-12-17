// Replays the shrunk games in packages/parity/corpus. Each once showed a difference that random games
// found and a fix removed. Unlike a script, it may stop reaching its situation if card pools or
// rules elsewhere change, so each must still play every one of its commands.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { runScript, type Script } from '../src/compare.ts';

const CORPUS = join(import.meta.dirname, '../corpus');

/** A shrunk game, and what it found. */
export interface Saved extends Script { found: string }

for (const file of readdirSync(CORPUS).filter((name) => name.endsWith('.json'))) {
  const saved = JSON.parse(readFileSync(join(CORPUS, file), 'utf8')) as Saved;
  test(`${file}: ${saved.found}`, () => {
    const { mismatch, script } = runScript(saved);
    assert.equal(mismatch, null, mismatch ? `${mismatch.what}: ${mismatch.differences.slice(0, 3).join('; ')}` : '');
    assert.equal(script.commands.length, saved.commands.length, 'some commands are no longer allowed');
  });
}
