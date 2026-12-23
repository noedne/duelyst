// npm run recorded                    replay every recorded game on the new engine alone
// npm run recorded -- minions costs   only those files of packages/parity/recorded
//
// Takes seconds, because it leaves the original out. A game that differs means a change to the rules, or to
// something the original was never asked about. It is saved to out/, where `npm run replay` shows which.

import { mkdirSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { isMainThread, parentPort, Worker, workerData } from 'node:worker_threads';
import { firstDifference, recorded, recordingsIn, type Recording } from './recording.ts';

interface Difference { name: string; line: number; command: number }
interface Share { names: string[]; part: number; parts: number; brief: boolean }

const SHOWN = 10;

/** Calls `visit` with each game of one share out of several, until it returns false. */
function eachGame({ names, part, parts }: Share, visit: (name: string, line: number, game: Recording) => boolean): void {
  let i = 0;
  for (const name of names) {
    for (const [line, game] of recordingsIn(name).entries()) {
      if (i % parts === part && !visit(name, line + 1, game)) return;
      i += 1;
    }
  }
}

function work(share: Share): void {
  const found: Difference[] = [];
  let games = 0;
  let commands = 0;
  eachGame(share, (name, line, game) => {
    games += 1;
    commands += game.commands.length;
    const command = firstDifference(game);
    if (command !== null) found.push({ name, line, command });
    return command === null || !share.brief;
  });
  parentPort!.postMessage({ found, games, commands });
}

async function main(): Promise<void> {
  const args = process.argv.slice(2).filter((arg) => arg !== '--brief');
  const brief = process.argv.includes('--brief'); // for planted bugs: one core, and no further than the first difference
  const all = recorded();
  const unknown = args.filter((name) => !all.includes(name) && !name.endsWith('.jsonl'));
  if (unknown.length || !all.length) throw new Error(`No recordings called ${unknown.join(', ')}. There are: ${all.join(', ')}`);
  const names = args.length ? args : all;

  const parts = brief ? 1 : availableParallelism();
  const total = { found: [] as Difference[], games: 0, commands: 0 };
  await Promise.all(Array.from({ length: parts }, (_, part) => new Promise<void>((done, fail) => {
    const worker = new Worker(new URL(import.meta.url), { workerData: { names, part, parts, brief } satisfies Share });
    worker.on('message', ({ found, games, commands }: typeof total) => {
      total.found.push(...found);
      total.games += games;
      total.commands += commands;
    });
    worker.on('error', fail);
    worker.on('exit', () => done());
  })));

  const { found, games, commands } = total;
  if (!found.length) {
    console.log(`${games.toLocaleString('en')} recorded games are the same, with ${commands.toLocaleString('en')} commands`);
    return;
  }
  process.exitCode = 1;
  console.error(`${found.length} of ${games} recorded games differ:`);
  if (!brief) mkdirSync('out', { recursive: true });
  const shown = found.sort((a, b) => a.command - b.command).slice(0, SHOWN);
  for (const { name, line, command } of shown) {
    console.error(`  ${name}, line ${line}, at command ${command}`);
    if (brief) continue;
    const { hashes: _, commands: played, ...setup } = recordingsIn(name)[line - 1]!;
    writeFileSync(`out/${name}-${line}.json`, JSON.stringify({ ...setup, commands: played.slice(0, command) }));
  }
  if (brief) return;
  if (found.length > SHOWN) console.error(`  and ${found.length - SHOWN} more`);
  console.error(`Compare one with the original: npm run replay -- out/${shown[0]!.name}-${shown[0]!.line}.json`);
  console.error('If the engines agree on it, the recording is out of date: npm run record, with the names above.');
}

if (isMainThread) await main();
else work(workerData as Share);
