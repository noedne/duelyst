// The original's own puzzles, and the engine they are solved with.

import { readFileSync } from 'node:fs';
import { createEngine, FINAL_RULES, type Command, type PositionSetup } from '../../kernel/src/index.ts';
import { ALL_CARDS, POOL } from '../../cards/src/index.ts';

export interface Puzzle { name: string; position: PositionSetup; solution: Command[] }

/** All that are won in one turn, with the solution the original's tests play. Made by scripts/extract-puzzles.cjs. */
export const PUZZLES = JSON.parse(readFileSync(new URL('../puzzles.json', import.meta.url), 'utf8')) as Puzzle[];

/** The game itself never offers an attack on your own units, though its server would accept one. */
export const engine = createEngine({ cards: ALL_CARDS, pool: POOL, rules: { ...FINAL_RULES, friendlyFire: false } });
