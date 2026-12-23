// Which games run the code a bug would change, or look at the card. Only those can notice it, and replaying
// a few games in place of them all is what makes planting hundreds of bugs quick.
//
// V8 counts what each game runs. Node strips types by blanking them out, so places in the running code
// are the same as in the source.

import { Session, type Profiler } from 'node:inspector';
import { availableParallelism } from 'node:os';
import { setFlagsFromString } from 'node:v8';
import { isMainThread, parentPort, Worker, workerData } from 'node:worker_threads';
import type { Script } from '../packages/parity/src/compare.ts';
import type { Recording } from '../packages/parity/src/recording.ts';
import type { Bug } from './invent.ts';

export interface Reached {
  /** What to call the game. */
  label: string;
  game: Recording;
  /** By their place in the list of bugs. */
  bugs: Set<number>;
  cards: Set<number>;
  /** Made up now rather than recorded, so nothing has compared it with the original. */
  fresh: boolean;
}
/** A share of the recorded games, and seeds for fresh ones. */
interface Share { bugs: Bug[]; part: number; parts: number; seeds: number[] }

/** Plays every recorded game, and a fresh one for each seed, and says what each reaches. */
export async function reach(bugs: Bug[], seeds: number[]): Promise<Reached[]> {
  setFlagsFromString('--no-opt'); // optimised code doesn't count its calls, so a third of the games that ran a line seemed not to
  const parts = availableParallelism();
  const shares = await Promise.all(Array.from({ length: parts }, (_, part) => new Promise<Reached[]>((done, fail) => {
    const worker = new Worker(new URL(import.meta.url), { workerData: { bugs, part, parts, seeds: seeds.filter((__, i) => i % parts === part) } satisfies Share });
    worker.on('message', done);
    worker.on('error', fail);
  })));
  return shares.flat();
}

/** Whether the code at a bug was run, given what V8 saw run. */
function wasRun({ start, inside }: Bug, functions: Profiler.FunctionCoverage[]): boolean {
  let best: Profiler.CoverageRange | undefined;
  for (const { ranges } of functions) {
    // A function that wasn't called may be missing, so one that starts before the bug's own says nothing.
    if (ranges[0]!.startOffset < inside!) continue;
    for (const range of ranges) {
      if (range.startOffset <= start && start < range.endOffset && (!best || range.endOffset - range.startOffset <= best.endOffset - best.startOffset)) best = range;
    }
  }
  return best !== undefined && best.count > 0;
}

async function work({ bugs, part, parts, seeds }: Share): Promise<Reached[]> {
  const session = new Session();
  session.connect();
  session.post('Profiler.enable');
  session.post('Profiler.startPreciseCoverage', { callCount: true, detailed: true });
  const take = (): Set<number> => {
    const byFile = new Map<string, Profiler.FunctionCoverage[]>();
    session.post('Profiler.takePreciseCoverage', (error, taken) => {
      if (error) throw error;
      for (const { url, functions } of taken.result) byFile.set(url.slice(url.lastIndexOf('/packages/') + 1), functions);
    });
    return new Set(bugs.flatMap((bug, i) => (bug.inside !== null && wasRun(bug, byFile.get(bug.file) ?? []) ? [i] : [])));
  };

  const { record, recorded, recordingsIn } = await import('../packages/parity/src/recording.ts');
  const { botEngine, botGame } = await import('../packages/parity/src/bot.ts');
  // Whatever runs as the files load is behind every game.
  const loaded = new Set([...take(), ...bugs.flatMap((bug, i) => (bug.inside === null ? [i] : []))]);

  const play = (label: string, script: Script, fresh: boolean): Reached => {
    take();
    const cards = new Set<number>();
    const game = record(script, (id) => cards.add(id));
    return { label, game, bugs: new Set([...take(), ...loaded]), cards, fresh };
  };
  const all = recorded().flatMap((name) => recordingsIn(name).map((game, i) => ({ label: `${name}, line ${i + 1}`, game })));
  return [
    ...all.filter((_, i) => i % parts === part).map(({ label, game }) => play(label, game, false)),
    ...seeds.map((seed) => play(`seed ${seed}`, botGame(botEngine(), seed), true)),
  ];
}

if (!isMainThread) parentPort!.postMessage(await work(workerData as Share));
