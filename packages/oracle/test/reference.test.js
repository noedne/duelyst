const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { mkdtempSync, rmSync, symlinkSync } = require('node:fs');
const { tmpdir } = require('node:os');

const load = (env) => spawnSync(process.execPath, ['-e', "const { SDK, ROOT, GAME_TYPE } = require('./src/sdk'); console.log(JSON.stringify([ROOT, GAME_TYPE, !!SDK.GameSession]))"], {
  cwd: path.join(__dirname, '..'), env: { ...process.env, ...env }, encoding: 'utf8',
});

test('another checkout can be the reference, with its own type of game', () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'reference-'));
  const other = path.join(folder, 'other');
  symlinkSync(path.join(__dirname, '../vendor/duelyst'), other);
  try {
    const { stdout, stderr } = load({ DUELYST_REFERENCE: other, DUELYST_GAME_TYPE: 'Ranked' });
    assert.deepEqual(JSON.parse(stdout.trim().split('\n').at(-1) || 'null'), [other, 'ranked', true], stderr);
  } finally {
    rmSync(folder, { recursive: true });
  }
});

test('a type of game that the reference lacks is an error', () => {
  const { status, stderr } = load({ DUELYST_GAME_TYPE: 'Nonsense' });
  assert.notEqual(status, 0);
  assert.match(stderr, /no game type Nonsense/);
});
