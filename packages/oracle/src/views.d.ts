// What the wrapper takes and gives: plain data, with no object IDs. The parity package compares
// these with the kernel's, so their shapes are the contract between the two engines.

import type { Position } from './original';

export type { Position };
export type { PositionSetup } from '../../kernel/src/types.ts';

export type Command =
  | { type: 'mulligan'; player: 1 | 2; indices: number[] }
  | { type: 'move' | 'attack'; from: Position; to: Position }
  | { type: 'play'; hand: number; at: Position }
  | { type: 'spell' | 'followup'; at: Position }
  | { type: 'cancelFollowup' | 'endTurn' }
  | { type: 'replace'; hand: number };

export interface ModifierView {
  type: string;
  active: boolean;
  buffs?: Record<string, number>;
  attributeBuffsAbsolute?: string[];
  attributeBuffsRebased?: string[];
  attributeBuffsFixed?: string[];
  durability?: number;
  canAbsorb?: boolean;
  /** What an Intensify card's label says. */
  level?: number;
  /** What the label of a Mythron's trial says. */
  trial?: { completed: boolean; count?: number };
  endTurnsLeft?: number;
  startTurnsLeft?: number;
  bonusMana?: number;
  fromAura?: true;
}

/** A card in a hand, or a general's Bloodbound Spell. */
export interface HeldView { id: number; cost: number; modifiers?: ModifierView[] }

/** A card on the board. Units also have their stats. */
export interface CardView {
  id: number;
  kind: 'unit' | 'spell' | 'artifact' | 'tile' | 'other';
  /** 1 or 2, or null for neutral cards such as mana tiles. */
  owner: 1 | 2 | null;
  x: number;
  y: number;
  atk?: number;
  hp?: number;
  maxHp?: number;
  damage?: number;
  speed?: number;
  reach?: number;
  attacks?: number;
  moves?: number;
  exhausted?: boolean;
  movesMade?: number;
  attacksMade?: number;
  general?: true;
  modifiers?: ModifierView[];
}

export interface PlayerView {
  mana: number;
  maxMana: number;
  winner: boolean;
  spellActive: boolean;
  spell: HeldView | null;
  replaced: number;
  hand: (HeldView | null)[];
  deck: number[];
}

export interface StateView {
  status: 'new' | 'active' | 'over';
  turn: number;
  /** 1 or 2, or 0 before the game has started. */
  current: number;
  buffering: boolean;
  players: PlayerView[];
  /** In the order the engine sends them events, which decides which trigger goes first. */
  board: CardView[];
}

export interface CardRef { id: number; x?: number; y?: number }

/** One action, as it finished. `state` is there unless the oracle was told not to record. */
export interface ActionEntry {
  command: number;
  type: string;
  /** The order actions began in. */
  started: number;
  depth: number;
  parent: string | null;
  player: 1 | 2 | null;
  source: CardRef | null;
  target: CardRef | null;
  to: Position | null;
  damage?: number;
  modifier?: string;
  state?: StateView;
}

/** Closes each command, after cleanup, auras and the end of the game have settled. */
export interface SettledEntry { command: number; type: 'CommandSettled'; state?: StateView }

export type TraceEntry = ActionEntry | SettledEntry;

/** A value taken from the random stream. */
export interface Draw {
  command: number;
  /** The action that took it, or 'setup'. */
  during: string;
  value: number;
  /** For random integers: the range asked for, and what came out. */
  min?: number;
  max?: number;
  result?: number;
  /** Taken through Math.random rather than a random integer. */
  raw?: true;
}
