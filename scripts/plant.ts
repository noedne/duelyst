// Plants the bugs listed in scripts/mutations. Used by mutate.ts, and by a quick test that checks every
// bug can still be planted.
//
// A bug's `from` text is matched ignoring the indentation of its lines, so that reindenting code
// leaves it in date. Its `to` text is reindented by as much as the code it replaces was.

import { readdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

export interface Mutation {
  name: string;
  /** From the root of the repository. */
  file: string;
  /** Replaced once by `to`. Must occur exactly once. */
  from: string;
  to: string;
  /** Can't be noticed with the cards there are, as docs/unproven.md explains. */
  known?: true;
}
export interface List { themes: string[]; mutations: Mutation[] }

export const ROOT = resolve(import.meta.dirname, '..');
const LISTS = join(ROOT, 'scripts/mutations');

/** Every list, by the name of the test file it goes with. */
export function lists(): Record<string, List> {
  return Object.fromEntries(readdirSync(LISTS).filter((file) => file.endsWith('.json')).map((file) => [
    file.replace('.json', ''), JSON.parse(readFileSync(join(LISTS, file), 'utf8')) as List,
  ]));
}

/** Bugs in the constraints of the logic solver, for mutate-logic.ts. */
export interface LogicList {
  /** Parts of the names of the rule tests that should notice. */
  tests: string[];
  /** `known` says why one can't be noticed. */
  mutations: (Omit<Mutation, 'known'> & { known?: string })[];
}
export function logicLists(): Record<string, LogicList> {
  const folder = join(LISTS, 'logic');
  return Object.fromEntries(readdirSync(folder).filter((file) => file.endsWith('.json')).map((file) => [
    file.replace('.json', ''), JSON.parse(readFileSync(join(folder, file), 'utf8')) as LogicList,
  ]));
}

const indentOf = (line: string) => /^[ \t]*/.exec(line)![0];
const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/**
 * `from` as a pattern. Each line's indentation becomes a group that matches any. The first line may
 * also start in the middle of one, after at least the space it starts with.
 */
function patternOf(from: string): RegExp {
  const [first = '', ...rest] = from.split('\n');
  const head = indentOf(first) ? `(^[ \\t]*|[ \\t]+)` : '()';
  // A last line of only spaces is the start of a line the bug leaves alone, so it is matched as written.
  const lines = rest.map((line, i) => i === rest.length - 1 && line.trim() === ''
    ? `\n(${literal(line)})`
    : `\n([ \\t]*)${literal(line.slice(indentOf(line).length))}`);
  return new RegExp(head + literal(first.trimStart()) + lines.join(''), 'gm');
}

/** How many times `from` occurs in `text`, matched as when it is planted. */
export const occurrences = (text: string, from: string): number => [...text.matchAll(patternOf(from))].length;

/** `text` with the bug planted, or null if `from` doesn't occur exactly once. */
export function plant(text: string, { from, to }: Pick<Mutation, 'from' | 'to'>): string | null {
  const found = [...text.matchAll(patternOf(from))];
  if (found.length !== 1) return null;
  const match = found[0]!;
  const fromLines = from.split('\n');
  // The first line counts only if it starts a line in the code too.
  const startsLine = match.index === 0 || text[match.index - 1] === '\n';
  const shifts = match.slice(1).map((indent, i) => ({ indent: indent ?? '', line: fromLines[i]! }))
    .filter(({ line }, i) => (i > 0 || startsLine) && line.trim() !== '')
    .map(({ indent, line }) => indent.length - indentOf(line).length);
  const shift = shifts[0] ?? 0;
  const reindent = (line: string, i: number) => {
    if (i === 0 && !startsLine) return line;
    if (line.trim() === '') return line;
    if (shift >= 0) return ' '.repeat(shift) + line;
    return line.slice(Math.min(-shift, indentOf(line).length));
  };
  const replacement = to.split('\n').map(reindent).join('\n');
  return text.slice(0, match.index) + replacement + text.slice(match.index + match[0].length);
}
