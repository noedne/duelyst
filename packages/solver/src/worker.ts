// Tries one puzzle in one style, on a core of its own. See cli.ts.

import { parentPort, workerData } from 'node:worker_threads';
import type { PositionSetup } from '../../kernel/src/index.ts';
import { engine } from './puzzles.ts';
import { solve, STYLES } from './solve.ts';

const { position, style, milliseconds } = workerData as { position: PositionSetup; style: number; milliseconds: number };
parentPort!.postMessage(solve(engine, engine.createPosition(position), { milliseconds, style: STYLES[style]! }));
