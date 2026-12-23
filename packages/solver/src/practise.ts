// Finds a way to win this turn by practice. It can't prove that there is none: solve() does that.
//
// It plays the turn again and again, at first almost at random, and grows ever more likely to do what the best try so
// far did. Then it forgets everything and starts over, with other settings. This is nested rollout policy adaptation,
// by Rosin. It suits the puzzles solve() is slow at, where an early step only pays off much later.
//
// A try ends as soon as anything is drawn at random, so a win it finds never depends on luck.

import type { Command, Engine, GameState, Position } from '../../kernel/src/index.ts';
import { statsOf } from '../../kernel/src/index.ts';
import type { Plan, Solution } from './solve.ts';

/** How to practise. No setting is best at every puzzle. */
interface Setting {
  /** How much more likely the steps of the best try become each time. */
  learn: number;
  /** How much to prefer the enemy general, and tiles close to it, before anything is learnt. */
  bias: number;
  /** Tries in a round, and rounds before starting over. */
  tries: number;
}

const SETTINGS: readonly Setting[] = [
  { learn: 1, bias: 1, tries: 40 },
  { learn: 1, bias: 0.3, tries: 40 },
  { learn: 0.5, bias: 1, tries: 60 },
  { learn: 2, bias: 0.6, tries: 25 },
];

/** A position on the way, with what can be done there. Kept, because the same steps are taken often. */
interface Place { state: GameState; choices: Choice[]; next: (Place | null)[] }
interface Choice { command: Command; name: string; bias: number }
interface Try { score: number; steps: { place: Place; chosen: number }[] }
/** How inclined it is to each step, by name. */
type Habits = Map<string, number>;

const WON = -1;
const LOST = 1000;
/** Places to keep before starting over. Each holds a whole game. */
const ROOM = 5000;

class OutOfTime extends Error {}

export function practise(engine: Engine, start: GameState, { milliseconds = 60_000, seed = 1 } = {}): Solution {
  const began = performance.now();
  const me = start.current;
  const random = mulberry32(seed);
  let steps = 0;
  let places = 0;

  const enemyOf = (state: GameState) => state.board.map((i) => state.cards[i]!).find((c) => c.kind === 'unit' && c.general && c.owner !== me);

  const placeOf = (state: GameState): Place => {
    places += 1;
    const enemy = enemyOf(state);
    const commands = state.status === 'over' || !enemy ? [] : engine.legalCommands(state).filter(({ type }) => !SKIPPED.has(type));
    const choices = commands.map((command) => ({ command, name: nameOf(state, command), bias: enemy ? biasOf(command, enemy) : 0 }));
    return { state, choices, next: [] };
  };

  /** Null if anything was drawn at random. */
  const take = (place: Place, chosen: number): Place | null => {
    const known = place.next[chosen];
    if (known !== undefined) return known;
    if (performance.now() - began > milliseconds) throw new OutOfTime();
    steps += 1;
    let lucky = false;
    const result = engine.step(place.state, place.choices[chosen]!.command, { choose: (max) => { lucky ||= max > 1; return 0; } });
    if (!result.ok) throw new Error(`Not legal after all: ${result.reason}`);
    const next = lucky ? null : placeOf(result.state);
    if (places < ROOM) place.next[chosen] = next;
    return next;
  };

  /** How far the end of a try is from won: the enemy general's health, and a little for each minion beside it. */
  const scoreOf = (state: GameState): number => {
    if (state.players[me].winner) return WON;
    const enemy = enemyOf(state);
    if (state.status === 'over' || !enemy) return LOST;
    const guards = state.board.filter((i) => state.cards[i]!.kind === 'unit' && state.cards[i]!.owner !== me).length - 1;
    return statsOf(engine.context, enemy).hp + 0.2 * guards;
  };

  const attempt = (first: Place, habits: Habits, bias: number): Try => {
    const taken: Try['steps'] = [];
    for (let place = first; ; ) {
      if (place.choices.length === 0) return { score: scoreOf(place.state), steps: taken };
      const weights = place.choices.map((choice) => Math.exp((habits.get(choice.name) ?? 0) + bias * choice.bias));
      const chosen = pick(weights, random());
      taken.push({ place, chosen });
      const next = take(place, chosen);
      if (!next) return { score: LOST, steps: taken };
      place = next;
    }
  };

  /** The best of many tries, learning from the best so far after each. */
  const round = (first: Place, habits: Habits, { learn, bias, tries }: Setting, level: number): Try => {
    let best: Try = { score: Infinity, steps: [] };
    for (let i = 0; i < tries && best.score !== WON; i += 1) {
      const one = level === 1 ? attempt(first, habits, bias) : round(first, new Map(habits), { learn, bias, tries }, level - 1);
      if (one.score <= best.score) best = one;
      adapt(habits, best, learn);
    }
    return best;
  };

  const done = (result: Solution['result'], plan: Plan = null): Solution => (
    { result, plan, steps, positions: places, milliseconds: Math.round(performance.now() - began) });
  try {
    for (let i = seed; ; i += 1) {
      places = 0;
      const first = placeOf(start);
      if (first.choices.length === 0) return done('unknown');
      const best = round(first, new Map(), SETTINGS[i % SETTINGS.length]!, 2);
      if (best.score === WON) return done('win', best.steps.reduceRight<Plan>((next, { place, chosen }) => ({ command: place.choices[chosen]!.command, next }), null));
    }
  } catch (error) {
    if (error instanceof OutOfTime) return done('unknown');
    throw error;
  }
}

/** Too late, nowhere new, and always random. */
const SKIPPED: ReadonlySet<Command['type']> = new Set(['endTurn', 'cancelFollowup', 'replace']);

/** The same step has the same name wherever in the turn it is taken, so that what is learnt about it carries over. */
function nameOf(state: GameState, command: Command): string {
  const target = 'to' in command ? command.to : 'at' in command ? command.at : { x: -1, y: -1 };
  const unit = 'from' in command && state.board.find((i) => {
    const card = state.cards[i]!;
    return card.kind === 'unit' && card.x === command.from.x && card.y === command.from.y;
  });
  const what = 'hand' in command ? state.players[state.current].hand[command.hand] : unit;
  const card = command.type === 'followup' ? `choice ${state.followUp?.choice.spell}` : what;
  return `${command.type} ${card} ${target.x},${target.y}`;
}

function biasOf(command: Command, enemy: Position): number {
  const away = ({ x, y }: Position) => Math.max(Math.abs(x - enemy.x), Math.abs(y - enemy.y));
  if (command.type === 'attack') return away(command.to) === 0 ? 3 : 1;
  return command.type === 'move' ? -0.3 * away(command.to) : 0.5;
}

/** Makes each step of a try more likely, and what else could have been done there less. */
function adapt(habits: Habits, { steps }: Try, learn: number): void {
  const before = new Map(habits);
  const add = (name: string, amount: number) => habits.set(name, (habits.get(name) ?? 0) + amount);
  for (const { place: { choices }, chosen } of steps) {
    const weights = choices.map(({ name }) => Math.exp(before.get(name) ?? 0));
    const total = weights.reduce((sum, weight) => sum + weight, 0);
    choices.forEach(({ name }, i) => add(name, learn * ((i === chosen ? 1 : 0) - weights[i]! / total)));
  }
}

function pick(weights: number[], random: number): number {
  let left = random * weights.reduce((sum, weight) => sum + weight, 0);
  const found = weights.findIndex((weight) => (left -= weight) < 0);
  return found === -1 ? weights.length - 1 : found;
}

/** A small random number generator, so that a run can be repeated. */
function mulberry32(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let mixed = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}
