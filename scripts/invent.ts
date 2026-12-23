// Thinks up bugs, by small changes to the code: a comparison flipped, a condition dropped, or on a card a number changed,
// a false made true or a true left out. Used by mutate-random.ts, which plants them.

import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import ts from 'typescript';
import { ROOT } from './plant.ts';

export interface Bug {
  /** From the root of the repository. */
  file: string;
  line: number;
  /** Where the changed text is, and what replaces it. */
  start: number;
  end: number;
  to: string;
  /** Where the function around it starts, or null if it runs as the file loads. */
  inside: number | null;
}

const { SyntaxKind: Kind } = ts;
const FLIPPED = new Map<ts.SyntaxKind, string>([
  [Kind.EqualsEqualsEqualsToken, '!=='], [Kind.ExclamationEqualsEqualsToken, '==='],
  [Kind.LessThanToken, '<='], [Kind.LessThanEqualsToken, '<'], [Kind.GreaterThanToken, '>='], [Kind.GreaterThanEqualsToken, '>'],
]);
/** What defines a card. The first thing each is given is a card's ID. */
const DEFINES = new Set([
  'unit', 'minion', 'targeted', 'spell', 'artifact', 'mechaz0rPart', 'makesMechaz0r', 'obelysk', 'mythron', 'intensifies', 'sentinel', 'build', 'allMinions',
]);
const FIRST_ID = 100; // numbers from here up are cards or colours of the original, not amounts

export const isCards = (file: string) => file.startsWith('packages/cards/');
/** Nothing to change in these: types, and tables of IDs. */
const LEFT_OUT = /\/(types|names|ids|printed|index)\.ts$/;
export const FILES = globSync(['packages/kernel/src/*.ts', 'packages/cards/src/*.ts'], { cwd: ROOT })
  .filter((file) => !LEFT_OUT.test(file) || file.endsWith('kernel/src/index.ts')).sort();

/** The text that would replace a node, for each bug it could have. */
function changesTo(node: ts.Node, source: ts.SourceFile): string[] {
  if (ts.isBinaryExpression(node)) {
    const { left, right, operatorToken: { kind } } = node;
    const [a, b] = [left.getText(source), right.getText(source)];
    const flipped = FLIPPED.get(kind);
    if (flipped) return [`${a} ${flipped} ${b}`];
    return kind === Kind.AmpersandAmpersandToken || kind === Kind.BarBarToken ? [a, b] : [];
  }
  if (!isCards(source.fileName)) return [];
  // Most fields that can be true are left out rather than false, and some are looked for by name.
  if (ts.isPropertyAssignment(node)) return node.initializer.kind === Kind.TrueKeyword ? ['...{}'] : [];
  if (node.kind === Kind.FalseKeyword) return ['true'];
  return ts.isNumericLiteral(node) && Number(node.text) < FIRST_ID && !isId(node) ? [String(Number(node.text) + 1)] : [];
}

function isId(node: ts.NumericLiteral): boolean {
  const { parent } = node;
  if (ts.isCallExpression(parent)) return parent.arguments[0] === node && ts.isIdentifier(parent.expression) && DEFINES.has(parent.expression.text);
  return ts.isVariableDeclaration(parent) || ts.isArrayLiteralExpression(parent) || (ts.isPropertyAssignment(parent) && (parent.name === node || parent.name.getText() === 'id'));
}

/** A check that only ever throws guards against mistakes in our own code. */
const isGuard = (node: ts.Node): boolean => ts.isIfStatement(node) && ts.isThrowStatement(node.thenStatement);

/** Every bug that could be planted in a file. */
export const bugsIn = (file: string): Bug[] => bugsInText(file, readFileSync(join(ROOT, file), 'utf8'));

export function bugsInText(file: string, text: string): Bug[] {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const found: Bug[] = [];
  const visit = (node: ts.Node, inside: number | null): void => {
    if (ts.isTypeNode(node) || isGuard(node)) return;
    const start = node.getStart(source);
    for (const to of changesTo(node, source)) {
      // A dropped condition is reported where it was, not where the whole expression starts.
      const at = ts.isBinaryExpression(node) && to === node.left.getText(source) ? node.right.getStart(source) : start;
      found.push({ file, line: source.getLineAndCharacterOfPosition(at).line + 1, start, end: node.getEnd(), to, inside });
    }
    const within = ts.isFunctionLike(node) ? node.getFullStart() : inside;
    ts.forEachChild(node, (child) => visit(child, within));
  };
  visit(source, null);
  return found;
}

/** A file's text with the bug planted. */
export const withBug = (text: string, { start, end, to }: Bug): string => text.slice(0, start) + to + text.slice(end);
