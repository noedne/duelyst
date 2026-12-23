// Plays games on every core. Each worker loads its own copy of the original engine, which takes a
// few seconds, so this only pays off for more than a handful of games.

import { availableParallelism } from 'node:os';
import { Worker, isMainThread, parentPort } from 'node:worker_threads';
import { randomGame, runScript, themedGame, type Result, type Script } from './compare.ts';

/** `theme: true` picks a theme by seed. No theme means an ordinary random game, unless there is a script to play. */
export interface Job { seed: number; theme?: string | true; script?: Script }
export interface Played extends Result { job: Job; theme?: string }

export const CORES = availableParallelism();

/** Results arrive in no particular order. `onResult` returns false to stop early. */
export function playAll(jobs: Job[], onResult: (played: Played) => boolean, workers = CORES): Promise<void> {
  const waiting = [...jobs];
  return new Promise((resolve, reject) => {
    let running = Math.min(workers, jobs.length);
    if (running === 0) return resolve();
    const pool = Array.from({ length: running }, () => new Worker(new URL(import.meta.url)));
    const stop = (then: () => void) => { void Promise.all(pool.map((w) => w.terminate())).then(then); };
    for (const worker of pool) {
      const next = () => {
        const job = waiting.shift();
        if (job) worker.postMessage(job);
        else if ((running -= 1) === 0) stop(resolve);
      };
      worker.on('message', (played: Played) => {
        if (onResult(played) === false) stop(resolve);
        else next();
      });
      worker.on('error', (error) => stop(() => reject(error)));
      next();
    }
  });
}

if (!isMainThread) {
  parentPort?.on('message', (job: Job) => {
    try {
      const { seed, theme, script } = job;
      const result = script ? runScript(script) : theme ? themedGame(seed, theme === true ? undefined : theme) : randomGame(seed);
      parentPort!.postMessage({ job, ...result } satisfies Played);
    } catch (cause) {
      throw new Error(`Crashed on ${JSON.stringify(job)}`, { cause });
    }
  });
}
