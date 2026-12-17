// node scripts/difference-issue.ts
//
// Turns out/difference.json, written by `npm run parity` when the engines differ, into an issue:
// prints its title and writes its body to out/issue.md. The nightly workflow opens it, and sets
// RUN_URL so that the issue can link to the run.

import { readFileSync, writeFileSync } from 'node:fs';
import type { Mismatch, Script } from '../packages/parity/src/compare.ts';

interface Report { seed: number; theme: string | null; game: string; mismatch: Mismatch; short: string | null }
const { seed, theme, mismatch, short } = JSON.parse(readFileSync('out/difference.json', 'utf8')) as Report;

const shrunk = short === null ? null : JSON.parse(readFileSync(short, 'utf8')) as Script;
const body = [
  `Seed ${seed}${theme ? `, theme "${theme}"` : ''}, found by the nightly run. Play it again with:`,
  '',
  '```',
  theme ? `npm run parity -- themes 1 ${seed}` : `npm run parity -- 1 ${seed}`,
  '```',
  '',
  `At command ${mismatch.command}, ${mismatch.what}:`,
  '',
  '```',
  ...mismatch.differences.slice(0, 12).map((line) => line.slice(0, 400)),
  '```',
  '',
  shrunk === null
    ? 'Replaying it did not show the same difference, so there is no shorter example.'
    : `Shrunk to ${shrunk.commands.length} commands. Once fixed, add it to \`packages/parity/corpus\`.`,
  ...(shrunk === null ? [] : ['', '<details><summary>The shrunk game</summary>', '', '```json',
    JSON.stringify(shrunk).slice(0, 50_000), '```', '', '</details>']),
  '',
  `The saved games are attached to ${process.env.RUN_URL ? `[the workflow run](${process.env.RUN_URL})` : 'the workflow run'} as \`differences\`.`,
].join('\n');

writeFileSync('out/issue.md', body);
console.log(`Themed games differ: ${theme ?? 'random game'}`);
