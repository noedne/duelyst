// npm run export-cards                  writes out/cards.json
// npm run export-cards -- <file>        somewhere else
//
// All the data that createEngine() takes, as one JSON file, for engines and tools that aren't TypeScript.

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { ALL_CARDS, POOL } from '../packages/cards/src/index.ts';
import { FINAL_RULES } from '../packages/kernel/src/index.ts';

const file = process.argv[2] ?? 'out/cards.json';
mkdirSync(dirname(file), { recursive: true });
writeFileSync(file, `${JSON.stringify({ rules: FINAL_RULES, cards: ALL_CARDS, pool: POOL }, null, 1)}\n`);
console.log(`${ALL_CARDS.length} cards and a pool of ${POOL.length}, in ${file}`);
