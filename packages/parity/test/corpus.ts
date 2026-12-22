// Replays the shrunk games in packages/parity/corpus. Each once showed a difference that random games
// found and a fix removed. Unlike a script, it may stop reaching its situation if card pools or
// rules elsewhere change, so each must still play every one of its commands.
//
// The games are shared out among the files named corpus-*.test.ts, because Node runs each file on one
// core. To split them further, copy one of those files under another number.

import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { runScript, type Script } from '../src/compare.ts';

const CORPUS = join(import.meta.dirname, '../corpus');

/** A shrunk game, and what it found. */
export interface Saved extends Script { found: string }

/** Tests one file's share of the games. */
export function replayShareOf(testFile: string): void {
  const parts = readdirSync(import.meta.dirname).filter((name) => /^corpus-.*\.test\.ts$/.test(name)).sort();
  const part = parts.indexOf(basename(testFile));
  assert.notEqual(part, -1, 'Only a corpus-*.test.ts file has a share');
  const games = readdirSync(CORPUS).filter((name) => name.endsWith('.json')).sort();
  for (const file of games.filter((_, i) => i % parts.length === part)) replay(file);
}

function replay(file: string): void {
  const saved = JSON.parse(readFileSync(join(CORPUS, file), 'utf8')) as Saved;
  test(`${file}: ${saved.found}`, () => {
    const { mismatch, script } = runScript(saved);
    assert.equal(mismatch, null, mismatch ? `${mismatch.what}: ${mismatch.differences.slice(0, 3).join('; ')}` : '');
    assert.equal(script.commands.length, saved.commands.length, 'some commands are no longer allowed');
  });
}
