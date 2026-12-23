// npm run solve                            the original's puzzles, 20 seconds each
// npm run solve -- Magmar 60               those with this in their name, a minute each
// npm run solve -- my-puzzle.json 60       a position in a file, as createPosition() takes it
//
// Tries several ways at once, each on its own core, and stops at the first answer. Only solve() can prove that there is no win.

import { existsSync, readFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { Worker } from 'node:worker_threads';
import { definitionOf, type Command, type GameState, type Position, type PositionSetup } from '../../kernel/src/index.ts';
import { engine, PUZZLES, type Puzzle } from './puzzles.ts';
import type { Plan, Solution } from './solve.ts';
import type { Task, Way } from './worker.ts';

const [name = '', seconds = '20'] = process.argv.slice(2);
const milliseconds = Number(seconds) * 1000;
if (!(milliseconds > 0)) throw new Error('Usage: npm run solve -- [name or file] [seconds]');

/** Practice wins more of the puzzles, and gains from more seeds. The other styles are for computers with cores to spare. */
const WAYS: Way[] = [{ style: 0 }, { seed: 1 }, { seed: 2 }, { seed: 3 }, { style: 1 }, { seed: 4 }, { style: 2 }, { seed: 5 }];

function attempt(position: PositionSetup): Promise<Solution> {
  return new Promise((done, fail) => {
    const workers = WAYS.slice(0, Math.max(4, availableParallelism())).map((way) => (
      new Worker(new URL('./worker.ts', import.meta.url), { workerData: { position, way, milliseconds } satisfies Task })));
    let waiting = workers.length;
    for (const worker of workers) {
      worker.on('error', fail);
      worker.on('message', (solution: Solution) => {
        waiting -= 1;
        if (solution.result === 'unknown' && waiting > 0) return;
        for (const other of workers) void other.terminate();
        done(solution);
      });
    }
  });
}

const tile = ({ x, y }: Position) => `${x},${y}`;
const nameAt = (state: GameState, at: Position) => {
  const unit = state.board.map((i) => state.cards[i]!).find((c) => c.kind === 'unit' && c.x === at.x && c.y === at.y);
  return `${unit ? definitionOf(engine.context, unit.id).name : 'the tile'} on ${tile(at)}`;
};
function inWords(state: GameState, command: Command): string {
  switch (command.type) {
    case 'move': return `move ${nameAt(state, command.from)} to ${tile(command.to)}`;
    case 'attack': return `attack ${nameAt(state, command.to)} with ${nameAt(state, command.from)}`;
    case 'play': return `play ${definitionOf(engine.context, state.cards[state.players[state.current].hand[command.hand]!]!.id).name} on ${tile(command.at)}`;
    case 'followup': return `  then choose ${tile(command.at)}`;
    case 'spell': return `cast the Bloodbound Spell on ${tile(command.at)}`;
    default: return command.type;
  }
}

/** The steps up to the first that is random. What to do next then depends on how it goes. */
function show(position: PositionSetup, plan: Plan): void {
  let state = engine.createPosition(position);
  for (let next = plan; next; ) {
    console.log(`    ${inWords(state, next.command)}`);
    if ('results' in next) {
      if (next.results.some((result) => result.next)) console.log(`    then it depends on luck, with a way to win for each of ${next.results.length} results`);
      return;
    }
    const step = engine.step(state, next.command);
    if (!step.ok) throw new Error(step.reason);
    ({ state } = step);
    next = next.next;
  }
}

const chosen: Omit<Puzzle, 'solution'>[] = existsSync(name)
  ? [{ name, position: JSON.parse(readFileSync(name, 'utf8')) as PositionSetup }]
  : PUZZLES.filter((puzzle) => puzzle.name.includes(name));
if (chosen.length === 0) throw new Error(`No puzzle or file is called ${name}`);
const ANSWERS = { win: 'won', none: 'there is no win that is certain', unknown: 'no answer in time' };
let won = 0;
for (const puzzle of chosen) {
  const { result, plan, steps, milliseconds: took } = await attempt(puzzle.position);
  if (result === 'win') won += 1;
  console.log(`${puzzle.name}: ${ANSWERS[result]}, ${(took / 1000).toFixed(1)} s, ${steps.toLocaleString('en')} commands tried`);
  if (chosen.length < 5) show(puzzle.position, plan);
}
if (chosen.length > 1) console.log(`${won} of ${chosen.length} won`);
