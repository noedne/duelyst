import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { ALL_CARDS, POOL } from '../packages/cards/src/index.ts';
import { FINAL_RULES } from '../packages/kernel/src/index.ts';

test('the exported file has everything an engine is made from, and nothing is lost in JSON', () => {
  const folder = mkdtempSync(join(tmpdir(), 'cards-'));
  try {
    const file = join(folder, 'new', 'cards.json');
    execFileSync(process.execPath, [join(import.meta.dirname, 'export-cards.ts'), file]);
    // Strict: a function, an undefined or a Map in a definition would come back as something else.
    assert.deepStrictEqual(JSON.parse(readFileSync(file, 'utf8')), { rules: FINAL_RULES, cards: ALL_CARDS, pool: POOL });
  } finally {
    rmSync(folder, { recursive: true });
  }
});

test('no two cards share an ID, or the order of the list would matter', () => {
  assert.equal(new Set(ALL_CARDS.map((card) => card.id)).size, ALL_CARDS.length);
});
