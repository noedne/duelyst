// Tries one puzzle in one way, on a core of its own. See cli.ts.

import { parentPort, workerData } from 'node:worker_threads';
import type { PositionSetup } from '../../kernel/src/index.ts';
import { practise } from './practise.ts';
import { engine } from './puzzles.ts';
import { solve, STYLES } from './solve.ts';

/** solve() in one of its styles, or practise() from one seed. */
export type Way = { style: number } | { seed: number };
export interface Task { position: PositionSetup; way: Way; milliseconds: number }

const { position, way, milliseconds } = workerData as Task;
const start = engine.createPosition(position);
parentPort!.postMessage('seed' in way
  ? practise(engine, start, { milliseconds, seed: way.seed })
  : solve(engine, start, { milliseconds, style: STYLES[way.style]! }));
