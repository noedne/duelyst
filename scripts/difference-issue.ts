// node scripts/difference-issue.ts
//
// Turns out/difference.json, written by `npm run parity` when the engines differ, into an issue:
// prints its title and writes its body to out/issue.md. The nightly workflow opens it, and sets
// RUN_URL so that the issue can link to the run.
//
// Without that file the games crashed or never finished. Then the issue shows the end of out/nightly.log.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import type { Mismatch, Script } from '../packages/parity/src/compare.ts';

interface Report { seed: number; theme: string | null; game: string; mismatch: Mismatch; short: string | null }
interface Issue { title: string; body: string }

const RUN = process.env.RUN_URL ? `[the workflow run](${process.env.RUN_URL})` : 'the workflow run';

function difference(): Issue {
  const { seed, theme, mismatch, short } = JSON.parse(readFileSync('out/difference.json', 'utf8')) as Report;

  const shrunk = short === null ? null : JSON.parse(readFileSync(short, 'utf8')) as Script;
  return { title: `Themed games differ: ${theme ?? 'random game'}`, body: [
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
    `The saved games are attached to ${RUN} as \`differences\`.`,
  ].join('\n') };
}

function crash(): Issue {
  const log = existsSync('out/nightly.log') ? readFileSync('out/nightly.log', 'utf8').trimEnd().split('\n').slice(-40) : [];
  return {
    title: 'Themed games crashed',
    body: [
      'The nightly games stopped without finding a difference: something crashed, or they took too long.',
      `This is the end of the log. The rest is in ${RUN}.`,
      '', '```', ...log.map((line) => line.slice(0, 400)), '```',
    ].join('\n'),
  };
}

const { title, body } = existsSync('out/difference.json') ? difference() : crash();
writeFileSync('out/issue.md', body);
console.log(title);
