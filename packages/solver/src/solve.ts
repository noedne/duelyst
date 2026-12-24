// Finds a way to win this turn, or proves that there is none.
//
//   const found = solve(engine, engine.createPosition(puzzle));
//   if (found.result === 'win') console.log(found.plan);
//
// From each position it tries the commands that look best first. It begins by trusting its first impression, then
// allows ever more doubt: a command far down the list uses up more of it. Once there is doubt enough for
// everything and still no win, there is none. A win that depends on luck doesn't count: it must work whatever is drawn.

import type { Card, Command, Engine, GameState, PlayerIndex, Position } from '../../kernel/src/index.ts';
import { statsOf } from '../../kernel/src/index.ts';
import { positionKey } from './key.ts';

/** What to do, or null once it is won. After a command whose result is random there is a plan for each result, by the positionKey() it gives. */
export type Plan = { command: Command; next: Plan } | { command: Command; results: { key: string; next: Plan }[] } | null;

export interface Solution {
  /** `none` is a proof. `unknown` means it ran out of time, or left out something with too many random results. */
  result: 'win' | 'none' | 'unknown';
  plan: Plan;
  /** Commands tried, and different positions looked at. */
  steps: number;
  positions: number;
  milliseconds: number;
}

/** What counts towards a first impression, in health of the enemy general. No style is best at every puzzle. */
export interface Style {
  /** For a card still in hand. */
  card: number;
  /** For an enemy minion, and for each health it has. */
  guard: number;
  guardHealth: number;
  /** The share of its attack that a unit threatens with while something is in its way. */
  blocked: number;
  /** For each better use of the same card or unit. */
  again: number;
}

export const STYLES: readonly [Style, ...Style[]] = [
  { card: 0.5, guard: 0, guardHealth: 0, blocked: 0.6, again: 0.6 },
  { card: 0, guard: 0.5, guardHealth: 0.2, blocked: 0.6, again: 0.6 },
  { card: 0.5, guard: 0, guardHealth: 0, blocked: 0.9, again: 0.2 },
  { card: 1.5, guard: 0.3, guardHealth: 0.1, blocked: 0.3, again: 1.5 },
];

export interface Limits {
  style?: Style;
  milliseconds?: number;
  /** The most commands to try, for a search that ends in the same place however fast the computer is. */
  commands?: number;
  /** A command with more random results than this is left out. */
  outcomes?: number;
}

interface Option { command: Command; key: string; score: number; random: boolean }
interface Outcome { key: string; state: GameState }

/** `none`: there is no win from here. `unsure`: none with so little doubt. */
type Verdict = 'none' | 'unsure';
type Found = Plan | Verdict;

class OutOfTime extends Error {}

export function solve(engine: Engine, start: GameState, { milliseconds = 60_000, commands = Infinity, outcomes: most = 60, style = STYLES[0] }: Limits = {}): Solution {
  const began = performance.now();
  const me = start.current;
  const options = new Map<string, Option[]>();
  /** How much doubt a position has been tried with, in vain. */
  const failed = new Map<string, number>();
  let steps = 0;
  let leftOut = false;

  /** Runs a command, with these results for its first random draws and the first possible one for the rest. */
  const run = (state: GameState, command: Command, wanted: number[] = []): { state: GameState; draws: number[]; sizes: number[] } => {
    if (steps >= commands || performance.now() - began > milliseconds) throw new OutOfTime();
    steps += 1;
    const draws: number[] = [];
    const sizes: number[] = [];
    const choose = (max: number) => {
      if (max < 2) return 0;
      const drawn = wanted[draws.length] ?? 0;
      draws.push(drawn);
      sizes.push(max);
      return drawn;
    };
    const result = engine.step(state, command, { choose });
    if (!result.ok) throw new Error(`Not legal after all: ${JSON.stringify(command)}, ${result.reason}`);
    return { state: result.state, draws, sizes };
  };

  /** Every result a command can have, or null if there are too many. */
  const outcomesOf = (state: GameState, command: Command): Outcome[] | null => {
    const found: Outcome[] = [];
    const seen = new Set<string>();
    let tried = 0; // many draws can give the same result
    for (let wanted: number[] | null = []; wanted; ) {
      const { state: after, draws, sizes } = run(state, command, wanted);
      const key = positionKey(after);
      if (!seen.has(key)) found.push({ key, state: after });
      seen.add(key);
      tried += 1;
      if (found.length > most || tried > most * 10) return null;
      const last = draws.findLastIndex((drawn, i) => drawn + 1 < sizes[i]!); // on to the next, as on an odometer
      wanted = last === -1 ? null : [...draws.slice(0, last), draws[last]! + 1];
    }
    return found;
  };

  const optionsFor = (state: GameState, key: string): Option[] => {
    const known = options.get(key);
    if (known) return known;
    const seen = new Set([key]);
    const found: Option[] = [];
    for (const command of engine.legalCommands(state)) {
      if (command.type === 'endTurn' || command.type === 'cancelFollowup') continue; // too late, and nowhere new
      const { state: after, sizes } = run(state, command);
      const random = sizes.length > 0;
      const lost = after.status === 'over' && !after.players[me].winner;
      if (lost && !random) continue;
      const next = positionKey(after);
      if (!random) { // a random one only might lead there, so it doesn't count as having been
        if (seen.has(next)) continue;
        seen.add(next);
      }
      found.push({ command, key: next, random, score: impression(engine, after, me, style) + (random ? 1 : 0) });
    }
    found.sort((a, b) => a.score - b.score);
    // Each further use of the same card or unit waits a little longer, so that twenty tiles for one minion don't hide the rest.
    const uses = new Map<string, number>();
    for (const option of found) {
      const user = userOf(option.command);
      const before = uses.get(user) ?? 0;
      option.score += style.again * before;
      uses.set(user, before + 1);
    }
    found.sort((a, b) => a.score - b.score);
    options.set(key, found);
    return found;
  };

  /** What is known after trying a position in vain with this much doubt. */
  const verdictSoFar = (key: string, doubt: number): Verdict | undefined => {
    const tried = failed.get(key) ?? -1;
    return tried === Infinity ? 'none' : tried >= doubt ? 'unsure' : undefined;
  };

  const search = (state: GameState, key: string, doubt: number): Found => {
    if (state.status === 'over') return state.players[me].winner ? null : 'none';
    const known = verdictSoFar(key, doubt);
    if (known) return known;
    let verdict: Verdict = 'none';
    for (const [i, option] of optionsFor(state, key).entries()) {
      const left = doubt - Math.ceil(Math.log2(i + 1));
      const found = left < 0 ? 'unsure' : follow(state, option, left);
      if (typeof found !== 'string') return found;
      if (found === 'unsure') verdict = 'unsure';
      if (left < 0) break;
    }
    failed.set(key, verdict === 'none' ? Infinity : doubt);
    return verdict;
  };

  const follow = (state: GameState, { command, key, random }: Option, doubt: number): Found => {
    if (!random) {
      const next = verdictSoFar(key, doubt) ?? search(run(state, command).state, key, doubt);
      return typeof next === 'string' ? next : { command, next };
    }
    const all = outcomesOf(state, command);
    if (!all) { leftOut = true; return 'none'; }
    const results: { key: string; next: Plan }[] = [];
    for (const outcome of all) {
      const next = search(outcome.state, outcome.key, doubt);
      if (typeof next === 'string') return next;
      results.push({ key: outcome.key, next });
    }
    return { command, results };
  };

  const done = (result: Solution['result'], plan: Plan = null): Solution => (
    { result, plan, steps, positions: options.size, milliseconds: Math.round(performance.now() - began) });
  try {
    const key = positionKey(start);
    for (let doubt = 0; ; doubt += 1) {
      const found = search(start, key, doubt);
      if (typeof found !== 'string') return done('win', found);
      if (found === 'none') return done(leftOut ? 'unknown' : 'none');
    }
  } catch (error) {
    if (error instanceof OutOfTime) return done('unknown');
    throw error;
  }
}

const userOf = (command: Command): string => (
  'from' in command ? `${command.type} ${command.from.x},${command.from.y}` : 'hand' in command ? `${command.type} ${command.hand}` : command.type);

/**
 * How far a position looks from won: the health the enemy general keeps if everything that might reach it hits, and
 * something for what is still to do.
 */
function impression(engine: Engine, state: GameState, me: PlayerIndex, style: Style): number {
  if (state.players[me].winner) return -Infinity;
  const units = state.board.map((i) => state.cards[i]!).filter((c) => c.kind === 'unit');
  const enemy = units.find((c) => c.general && c.owner !== me);
  if (!enemy) return 0;
  const threat = units.filter((c) => c.owner === me).reduce((sum, unit) => sum + threatOf(engine, state, unit, enemy, style), 0);
  const { hp } = statsOf(engine.context, enemy);
  const cards = state.players[me].hand.filter((card) => card !== null).length;
  const guards = units.filter((c) => c.owner !== me && c !== enemy).reduce((sum, c) => sum + style.guard + style.guardHealth * statsOf(engine.context, c).hp, 0);
  return hp - threat + cards * style.card + guards;
}

function threatOf(engine: Engine, state: GameState, unit: Card, enemy: Card, style: Style): number {
  const { atk, attacks, moves, speed, reach } = statsOf(engine.context, unit);
  const hits = attacks - unit.attacksMade;
  if (unit.exhausted || hits <= 0) return 0;
  const away = ({ x, y }: Position) => Math.max(Math.abs(x - enemy.x), Math.abs(y - enemy.y));
  const provoked = unit.modifiers.some((m) => m.type === 'ModifierProvoked');
  if (away(unit) <= reach) return atk * hits * (provoked ? style.blocked : 1);
  if (unit.movesMade >= moves || unit.attacksMade > 0) return 0;
  const steps = Math.max(0, Math.abs(unit.x - enemy.x) - reach) + Math.max(0, Math.abs(unit.y - enemy.y) - reach);
  if (steps > speed && !unit.modifiers.some((m) => m.type === 'ModifierFlying')) return -0.01 * steps;
  return atk * hits * (state.followUp || engine.movesFrom(state, unit).some((to) => away(to) <= reach) ? 0.9 : style.blocked);
}
