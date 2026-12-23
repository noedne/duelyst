// npm run replay -- out/123.json
//
// Plays a saved game up to where the engines differ, then shows the board before the last command
// and what each engine did with it, side by side. The original is on the left.

import { readFileSync } from 'node:fs';
import type { Command, GameEvent } from '../../kernel/src/index.ts';
import { Pair, type Script } from './compare.ts';

const file = process.argv[2];
if (!file) throw new Error('Usage: npm run replay -- <saved game>');
const script = JSON.parse(readFileSync(file, 'utf8')) as Script;
const { commands, ...setup } = script;
const pair = new Pair(setup);
let before = pair.state;
let seen = 0;
let last: Command | undefined;
for (const command of commands) {
  if (pair.mismatch) break;
  pair.legal();
  if (pair.mismatch) break;
  [before, seen, last] = [pair.state, pair.oracle.trace.length, command];
  pair.apply(command);
}
if (!pair.mismatch && !pair.oracle.over) pair.legal();

console.log('Board before the last command. "-" is not working, "^" came from another ability:');
for (const index of before.board) {
  const card = before.cards[index]!;
  const modifiers = card.modifiers.filter((m) => m.type !== 'ModifierStrikeback')
    .map((m) => `${m.type.replace('Modifier', '') || 'Buff'}${m.active ? '' : '-'}${m.parent === null ? '' : '^'}`);
  console.log(`  ${card.x},${card.y} card ${card.id}${card.owner === null ? '' : ` of player ${card.owner + 1}`}${card.damage ? `, hurt ${card.damage}` : ''}  ${modifiers.join(' ')}`);
}
console.log(`\nLast command: ${JSON.stringify(last)}\n`);

const describe = (event: Pick<GameEvent, 'type'> & Partial<GameEvent> | undefined): string => (event ? [
  event.type.replace('Action', ''), event.modifier?.replace('Modifier', ''),
  event.target && `${event.target.id}@${event.target.x ?? '-'},${event.target.y ?? '-'}`, event.damage !== undefined && `(${event.damage})`,
].filter(Boolean).join(' ') : '');
const original = (pair.oracle.trace.slice(seen) as unknown as GameEvent[]).filter((e) => (e.type as string) !== 'CommandSettled');
const ours = pair.lastEvents();
for (let i = 0; i < Math.max(original.length, ours.length); i += 1) {
  const [a, b] = [describe(original[i]), describe(ours[i])];
  console.log(`${a === b ? ' ' : '!'} ${a.padEnd(60)} ${b}`);
}
console.log(pair.mismatch ? `\n${pair.mismatch.what}:\n${pair.mismatch.differences.slice(0, 20).map((d) => `  ${d.slice(0, 400)}`).join('\n')}` : '\nNo difference.');
process.exitCode = pair.mismatch ? 1 : 0;
