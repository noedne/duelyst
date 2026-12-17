// Typed access to the original engine, through the wrapper in packages/oracle. Its types come
// from the wrapper's JSDoc and declarations, so a change there that breaks this side fails `tsc`.

import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);

export type {
  ActionEntry, CardView, HeldView, PlayerView, StateView as View, TraceEntry,
} from '../../oracle/src/views.d.ts';

export const { Oracle } = require('../../oracle/src/oracle.js') as typeof import('../../oracle/src/oracle.js');
export const { SeededRng } = require('../../oracle/src/rng.js') as typeof import('../../oracle/src/rng.js');
export type OracleGame = InstanceType<typeof Oracle>;
