// Typed access to the original engine (plain JavaScript, in packages/oracle).

import { createRequire } from 'node:module';
import type { Command } from '../../kernel/src/index.ts';

const require = createRequire(import.meta.url);

export interface CardView {
  id: number; kind: string; owner: number | null; x: number; y: number;
  modifiers?: { type: string }[];
  [key: string]: unknown;
}
/** A card in a hand, or a general's signature spell. */
export interface HeldView { id: number; cost?: number; modifiers?: { type: string }[]; [key: string]: unknown }
export interface PlayerView { spell: HeldView | null; hand: (HeldView | null)[]; [key: string]: unknown }
export interface View { status: string; board: CardView[]; players: PlayerView[]; [key: string]: unknown }
export interface TraceEntry { command: number; type: string; started: number; state: View; [key: string]: unknown }

export interface OracleGame {
  over: boolean;
  started: number;
  session: { turns: unknown[] };
  trace: TraceEntry[];
  draws: { value: number; max?: number; result?: number; raw?: boolean }[];
  legal(): Command[];
  apply(command: Command): void;
  state(): View;
  /** IDs of each player's dead minions, in the order one would be picked from. */
  fallen(): number[][];
}

export const { Oracle } = require('../../oracle/src/oracle.js') as {
  Oracle: new (options: { decks: number[][]; rng: { next(): number }; startingMana?: number }) => OracleGame;
};
export const { SeededRng } = require('../../oracle/src/rng.js') as {
  SeededRng: new (seed: number) => { next(): number; int(max: number): number; pick<T>(list: T[]): T };
};
