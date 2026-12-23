import test from 'node:test';
import assert from 'node:assert/strict';
import { firstDifference, record, recorded, recordingsIn, scripted } from '../src/recording.ts';

const [game] = recordingsIn('minions');
assert.ok(game);

test('recording a game again gives the same hashes', () => {
  const { hashes, ...script } = game;
  assert.equal(record(script).hashes, hashes);
  assert.equal(firstDifference(game), null);
});

test('a game that differs says at which command', () => {
  const change = (at: number) => `${game.hashes.slice(0, at * 4)}????${game.hashes.slice((at + 1) * 4)}`;
  for (const at of [0, 3, game.commands.length, game.commands.length + 1]) assert.equal(firstDifference({ ...game, hashes: change(at) }), at);
});

test('a command that is refused is a difference, and is never recorded', () => {
  const { hashes, ...script } = game;
  const refused = { ...script, commands: script.commands.with(3, { type: 'move', from: { x: 4, y: 4 }, to: { x: 4, y: 3 } }) };
  assert.equal(firstDifference({ ...refused, hashes }), 4);
  assert.throws(() => record(refused), /refused/);
});

test('every file of scripts has been recorded', () => {
  assert.deepEqual(recorded(), ['corpus', 'themes', ...scripted()].sort(), 'npm run record brings them up to date');
});
