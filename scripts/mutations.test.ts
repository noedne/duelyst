// Every bug in scripts/mutations can still be planted: its `from` text occurs exactly once, matched as
// mutate.ts matches it. Planting takes hours; this takes a moment.

import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { lists, logicLists, occurrences, plant, ROOT } from './plant.ts';

for (const [list, { mutations }] of Object.entries(lists())) {
  test(`every bug in ${list}.json can be planted`, () => {
    const names = new Set<string>();
    for (const bug of mutations) {
      const where = `${list} / ${bug.name}`;
      assert.ok(!names.has(bug.name), `${where}: two bugs with this name`);
      names.add(bug.name);
      // mutate.ts works on a copy of packages, but links the oracle rather than copying it.
      assert.ok(bug.file.startsWith('packages/') && !bug.file.startsWith('packages/oracle/'), `${where}: ${bug.file} can't be changed`);
      assert.ok(existsSync(join(ROOT, bug.file)), `${where}: no file ${bug.file}`);
      const text = readFileSync(join(ROOT, bug.file), 'utf8');
      assert.equal(occurrences(text, bug.from), 1, `${where}: its text should occur exactly once in ${bug.file}`);
      assert.notEqual(plant(text, bug), text, `${where}: changes nothing`);
    }
  });
}

for (const [list, { tests, mutations }] of Object.entries(logicLists())) {
  test(`every bug in logic/${list}.json can be planted`, () => {
    assert.ok(tests.length > 0, `${list}: no tests`);
    assert.equal(new Set(mutations.map(({ name }) => name)).size, mutations.length, `${list}: two bugs with the same name`);
    for (const bug of mutations) {
      const where = `${list} / ${bug.name}`;
      assert.ok(bug.file.startsWith('crates/logic/src/') && existsSync(join(ROOT, bug.file)), `${where}: no file ${bug.file}`);
      const text = readFileSync(join(ROOT, bug.file), 'utf8');
      assert.equal(occurrences(text, bug.from), 1, `${where}: its text should occur exactly once in ${bug.file}`);
      assert.notEqual(plant(text, bug), text, `${where}: changes nothing`);
    }
  });
}

test('matching ignores indentation, and the replacement is reindented to fit', () => {
  const code = 'if (a) {\n    one();\n    two();\n}\n';
  assert.equal(plant(code, { from: '  one();\n  two();\n', to: '  two();\n  one();\n' }), 'if (a) {\n    two();\n    one();\n}\n');
  assert.equal(plant(code, { from: '        one();\n        two();\n', to: '        three();\n' }), 'if (a) {\n    three();\n}\n');
  assert.equal(plant(code, { from: 'one();\ntwo', to: 'one(1);\n  two' }), 'if (a) {\n    one(1);\n      two();\n}\n');
  assert.equal(plant(code, { from: '();', to: '' }), null, 'twice');
  assert.equal(plant(code, { from: 'three();', to: '' }), null, 'never');
});

test('a bug that starts in the middle of a line still needs the space before it', () => {
  assert.equal(plant('a && b', { from: ' && b', to: '' }), 'a');
  assert.equal(plant('a&& b', { from: ' && b', to: '' }), null);
});
