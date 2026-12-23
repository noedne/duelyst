// DUELYST2=<checkout of Duelyst II> node --test packages/duelyst2/test/trial.test.ts
// Skipped without it, as it has to be compared with that game and not with the original.

import test from 'node:test';
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';

const { DUELYST2 } = process.env;
const CLI = new URL('../src/cli.ts', import.meta.url).pathname;
const run = promisify(execFile);

/** First seed, games and the cards that decks are mostly made of. */
const GAMES: [string, ...number[]][] = [
  ['any of the cards', 1, 4],
  ['a Deathblighter still prevents healing if it dies in the same exchange', 20702, 1],
  ['healing', 7000, 4, 11244, 370],
  ['eggs and what lands on them', 7000, 4, 471, 379, 11294],
  ['damage redirected to one that copies itself', 7000, 4, 11190, 11294, 184],
  ['temporary transforms', 7000, 4, 11286, 20484, 471],
  ['mana', 7000, 4, 11252, 11281, 20476],
  ['what cannot be attacked, and redirected damage', 7000, 4, 11164, 11190, 20410],
];

test('the trial plays as Duelyst II does', { skip: DUELYST2 ? false : 'DUELYST2 is not set', concurrency: 8 }, async (t) => {
  await Promise.all(GAMES.map(([name, ...args]) => t.test(name, async () => {
    const env = { ...process.env, DUELYST_REFERENCE: DUELYST2, DUELYST_GAME_TYPE: 'Ranked' };
    const { stdout } = await run(process.execPath, ['--stack-size=8000', CLI, ...args.map(String)], { env });
    assert.match(stdout, new RegExp(`SAME ${args[1]} of ${args[1]}`), stdout.split('\n').filter((l) => l.startsWith('DIFF')).join('\n'));
  })));
});
