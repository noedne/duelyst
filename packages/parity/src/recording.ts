// Games in which both engines agreed, kept so that the new engine can be checked against them by itself. The
// original takes most of the time in a comparison, so this is many times faster.
//
// A recording is a script and a short hash of what the comparison checks: once for the starting state, once for every
// command, and once for the moves left at the end. Only what the original agreed with is in it, so a change to how
// the engine stores its state leaves recordings alone.

import { createHash } from 'node:crypto';
import { globSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { createEngine, fallenMinions, type GameEvent, type GameState, type RandomDraw, type Ruleset } from '../../kernel/src/index.ts';
import { DUELYST } from '../../cards/src/game.ts';
import type { Script } from './compare.ts';
import { comparable, viewOf } from './view.ts';

export interface Recording extends Script { hashes: string }
/**
 * A game with other rules than the original's, or with an extra turn given before some commands, by their place in the list.
 * Only the engines of this repository can play it.
 */
export interface OtherRules extends Script { rules?: Ruleset; extraTurns?: number[] }

export const FOLDER = join(import.meta.dirname, '../recorded');
/** Characters for each hash. One change in 16 million would go unnoticed. */
const SIZE = 4;

/** As JSON, whatever order an object's fields were set in. */
export function canonical(value: unknown): string {
  if (value === null || typeof value !== 'object') return JSON.stringify(value) ?? 'null';
  if (Array.isArray(value)) return `[${value.map(canonical).join()}]`;
  const fields = value as Record<string, unknown>;
  return `{${Object.keys(fields).filter((key) => fields[key] !== undefined).sort().map((key) => `${key}:${canonical(fields[key])}`).join()}}`;
}
export const hashOf = (...seen: unknown[]) => createHash('sha256').update(canonical(seen)).digest('base64url').slice(0, SIZE);

/** Plays a script on the new engine alone, for as long as `keep` accepts each hash. `onCard` hears of each card looked up. */
function play(
  { decks, seed, rules = DUELYST.rules, startingMana = rules.startingMana, position, commands, extraTurns = [] }: OtherRules,
  keep: (hash: string) => boolean, onCard?: (id: number) => void,
): void {
  const engine = createEngine({ ...DUELYST, rules: { ...rules, startingMana } });
  if (onCard) {
    const { cards } = engine.context;
    const get = cards.get.bind(cards);
    Object.assign(cards, { get: (id: number) => { onCard(id); return get(id); } });
  }
  let draws: RandomDraw[] = [];
  let steps: { event: GameEvent; view: unknown }[] = [];
  const observer = {
    onDraw: (draw: RandomDraw) => { draws.push(draw); },
    onAction: (event: GameEvent, state: GameState) => { steps.push({ event, view: comparable(viewOf(engine.context, state)) }); },
  };
  const moves = (state: GameState) => (state.status === 'active' ? engine.legalCommands(state).map(canonical).sort() : []);

  let state = position ? engine.createPosition({ ...position, seed }, observer) : engine.createGame({ decks, seed }, observer);
  if (!keep(hashOf(draws, viewOf(engine.context, state)))) return;
  for (const [i, command] of commands.entries()) {
    if (extraTurns.includes(i)) state = { ...state, extraTurn: true };
    const before = moves(state);
    [draws, steps] = [[], []];
    const result = engine.step(state, command, observer);
    if (!result.ok) {
      keep(hashOf('refused', result.reason));
      return;
    }
    state = result.state;
    const fallen = state.status === 'active' ? ([0, 1] as const).map((p) => fallenMinions(engine.context, state, p).map((c) => c.id)) : [];
    if (!keep(hashOf(before, steps, draws, comparable(viewOf(engine.context, state)), fallen))) return;
  }
  keep(hashOf(moves(state)));
}

/** Records a script. To be kept, it must be one that both engines have just played, and agreed on all the way. */
export function record(script: OtherRules, onCard?: (id: number) => void): Recording {
  const hashes: string[] = [];
  play(script, (hash) => hashes.push(hash) > 0, onCard);
  if (hashes.length !== script.commands.length + 2) throw new Error(`Seed ${script.seed}: a command was refused`);
  return { ...script, hashes: hashes.join('') };
}

/**
 * How many commands a recorded game plays before it differs, counting that one, or null if it is the same throughout.
 * A crash is a difference like any other: `npm run replay` shows it.
 */
export function firstDifference({ hashes, ...script }: Recording): number | null {
  let at = 0;
  let same = true;
  try {
    play(script, (hash) => {
      same = hashes.slice(at * SIZE, (at + 1) * SIZE) === hash;
      if (same) at += 1;
      return same;
    });
  } catch {
    same = false;
  }
  return same ? null : at;
}

const TESTS = join(import.meta.dirname, '../test');
/** The test files that are made of scripts, by name. */
export const scripted = (): string[] => globSync('*.test.ts', { cwd: TESTS })
  .filter((file) => readFileSync(join(TESTS, file), 'utf8').includes("from './scenario.ts'")).map((file) => basename(file, '.test.ts')).sort();
/** Each file of recordings, by name. A line is a game. */
export const recorded = (): string[] => globSync('*.jsonl', { cwd: FOLDER }).map((file) => basename(file, '.jsonl')).sort();
/** The games in one of those, or in any file whose path ends in `.jsonl`. */
export const recordingsIn = (name: string): Recording[] => readFileSync(name.endsWith('.jsonl') ? name : join(FOLDER, `${name}.jsonl`), 'utf8').split('\n')
  .filter(Boolean).map((line) => JSON.parse(line) as Recording);
