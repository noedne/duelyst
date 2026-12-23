import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { bugsIn, bugsInText, FILES, withBug, type Bug } from './invent.ts';
import { ROOT } from './plant.ts';

const KERNEL = 'packages/kernel/src/example.ts';
const CARDS = 'packages/cards/src/example.ts';
const planted = (file: string, text: string) => bugsInText(file, text).map((bug) => withBug(text, bug));

test('comparisons are flipped and conditions dropped, one at a time', () => {
  assert.deepEqual(planted(KERNEL, 'a === 1'), ['a !== 1']);
  assert.deepEqual(planted(KERNEL, 'a < b'), ['a <= b']);
  assert.deepEqual(planted(KERNEL, 'f(a && (b || c))'), ['f(a)', 'f((b || c))', 'f(a && (b))', 'f(a && (c))']);
});

test('on a card, amounts and settings are changed, but never an ID', () => {
  assert.deepEqual(planted(CARDS, 'minion(10, buff(1))'), ['minion(10, buff(2))']);
  assert.deepEqual(planted(CARDS, 'const EGGS = [41]; const HUSK = 34; x({ summon: 411 })'), []);
  assert.deepEqual(planted(CARDS, 'x({ silent: true, generals: false })'), ['x({ ...{}, generals: false })', 'x({ silent: true, generals: true })']);
  assert.deepEqual(planted(KERNEL, 'x(1, true)'), []);
});

test('types and checks that only throw are left alone', () => {
  assert.deepEqual(planted(KERNEL, "type A = 1; if (a === b) throw new Error('no');"), []);
});

test('every kind of bug leaves code that parses, in every file', () => {
  for (const file of FILES) {
    let text = readFileSync(join(ROOT, file), 'utf8');
    // As many at once as don't overlap, last first so that places stay right.
    let next: Bug | undefined;
    for (const bug of bugsIn(file).sort((a, b) => b.start - a.start)) {
      if (next && bug.end > next.start) continue;
      text = withBug(text, bug);
      next = bug;
    }
    assert.doesNotThrow(() => stripTypeScriptTypes(text), file);
  }
});
