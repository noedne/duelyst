// npm run export-cards                  writes out/cards.json
// npm run export-cards -- <file>        somewhere else
//
// With --duelyst2 it is Duelyst II, in out/duelyst2.json.
//
// All the data that createEngine() takes, and the size of a deck, as one JSON file, for engines and tools that aren't TypeScript.

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { DUELYST } from '../packages/cards/src/game.ts';
import { DUELYST2 } from '../packages/duelyst2/src/game.ts';

const args = process.argv.slice(2);
const isSecond = args.includes('--duelyst2');
const game = isSecond ? DUELYST2 : DUELYST;
const file = args.find((arg) => !arg.startsWith('--')) ?? (isSecond ? 'out/duelyst2.json' : 'out/cards.json');
mkdirSync(dirname(file), { recursive: true });
writeFileSync(file, `${JSON.stringify(game, null, 1)}\n`);
console.log(`${game.cards.length} cards and a pool of ${game.pool.length}, in ${file}`);
