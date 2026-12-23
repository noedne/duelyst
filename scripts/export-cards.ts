// npm run export-cards                  writes out/cards.json
// npm run export-cards -- <file>        somewhere else
//
// All the data that createEngine() takes, and the size of a deck, as one JSON file, for engines and tools that aren't TypeScript.

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { DUELYST } from '../packages/cards/src/game.ts';

const file = process.argv[2] ?? 'out/cards.json';
mkdirSync(dirname(file), { recursive: true });
writeFileSync(file, `${JSON.stringify(DUELYST, null, 1)}\n`);
console.log(`${DUELYST.cards.length} cards and a pool of ${DUELYST.pool.length}, in ${file}`);
