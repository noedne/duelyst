// npm run mutate:random                    bugs on the lines changed since main
// npm run mutate:random -- 50              50 bugs from anywhere in the kernel and the cards
// npm run mutate:random -- 50 7            50 others: the second number is a seed
// npm run mutate:random -- 50 spells.ts    from files whose path ends so, or from one line, as in spells.ts:120
//
// Makes up small bugs (see invent.ts), plants them one at a time and lists those that nothing notices. Each is tried on the
// recorded games that run the changed code or look at the changed card, then on new games between bots. A new
// game that notices one shows that it matters, though nothing we keep checks it.
//
// Not every bug listed is a gap: some changes make no difference, and those need no script. That is why this only lists them,
// where `npm run mutate` fails.

import { execFile, execFileSync } from 'node:child_process';
import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { ALL_CARDS } from '../packages/cards/src/index.ts';
import { nextRandom } from '../packages/kernel/src/rng.ts';
import { inCopies, RECORDED, trouble } from './copies.ts';
import { bugsIn, FILES, isCards, withBug, type Bug } from './invent.ts';
import { ROOT } from './plant.ts';
import { reach, type Reached } from './reach.ts';

const MOST = 100; // bugs on changed lines
const NEW_GAMES = 40;

const args = process.argv.slice(2);
const numbers = args.filter((arg) => /^\d+$/.test(arg)).map(Number);
const places = args.filter((arg) => !/^\d+$/.test(arg));
const [count = MOST, seed = 1] = numbers;

const git = (...command: string[]) => execFileSync('git', command, { cwd: ROOT, encoding: 'utf8' });

/** Whether a line has changed since main, committed or not. */
function changedLines(): (file: string, line: number) => boolean {
  const main = ['origin/main', 'main'].find((name) => {
    try { return git('rev-parse', '--verify', '--quiet', name); } catch { return false; }
  });
  if (!main) throw new Error('There is no main branch to compare with. Fetch it, or say how many bugs to plant');
  const changed = new Set<string>();
  let file = '';
  for (const text of git('diff', '--unified=0', git('merge-base', main, 'HEAD').trim(), '--', 'packages').split('\n')) {
    if (text.startsWith('+++ ')) file = text.slice('+++ b/'.length);
    const added = /^@@ .* \+(\d+)(?:,(\d+))? @@/.exec(text);
    if (added) for (let i = 0; i < Number(added[2] ?? 1); i += 1) changed.add(`${file}:${Number(added[1]) + i}`);
  }
  const unknown = new Set(git('ls-files', '--others', '--exclude-standard', 'packages').split('\n'));
  return (name, line) => changed.has(`${name}:${line}`) || unknown.has(name);
}

function choose(): Bug[] {
  const all = FILES.flatMap(bugsIn);
  const wanted = places.length > 0 ? ({ file, line }: Bug) => places.some((place) => `${file}:${line}`.endsWith(place) || file.endsWith(place))
    : numbers.length > 0 ? () => true
      : ((changed) => ({ file, line }: Bug) => changed(file, line))(changedLines());
  let rng = seed;
  const order = () => {
    const { state, value } = nextRandom(rng);
    rng = state;
    return value;
  };
  return all.filter(wanted).map((bug) => ({ bug, at: order() })).sort((a, b) => a.at - b.at).slice(0, count).map(({ bug }) => bug);
}

const cardsAsText = (cards: { id: number }[]) => new Map(cards.map((card) => [card.id, JSON.stringify(card)]));
const CARDS = cardsAsText(ALL_CARDS);
/** The cards a copy defines differently, or null if they no longer load. */
const cardsChanged = (copy: string) => new Promise<number[] | null>((done) => {
  const print = "import { ALL_CARDS } from './packages/cards/src/index.ts'; console.log(JSON.stringify(ALL_CARDS));";
  execFile(process.execPath, ['--input-type=module', '-e', print], { cwd: copy, maxBuffer: 2 ** 28 }, (error, stdout) => {
    if (error) return done(null);
    const now = cardsAsText(JSON.parse(stdout) as { id: number }[]);
    return done([...new Set([...CARDS.keys(), ...now.keys()])].filter((id) => CARDS.get(id) !== now.get(id)));
  });
});

/** The first of these games that notices what is planted in a copy, shortest first, or how it went wrong. */
async function noticedBy(copy: string, games: Reached[]): Promise<string | null> {
  if (games.length === 0) return null;
  const sorted = games.toSorted((a, b) => a.game.commands.length - b.game.commands.length);
  const file = join(copy, 'games.jsonl');
  writeFileSync(file, sorted.map(({ game }) => `${JSON.stringify(game)}\n`).join(''));
  const found = await trouble(copy, [RECORDED, file, '--brief']);
  rmSync(file);
  const line = /line (\d+), at command/.exec(found ?? '')?.[1];
  return line ? sorted[Number(line) - 1]!.label : found;
}

const bugs = choose();
if (bugs.length === 0) {
  console.log('No bugs to plant there');
  process.exit();
}
console.log(`Planting ${bugs.length} bugs, once it is known which games reach them`);
// Every game asks whether something is damage, unless it only sets up a position. If one seems not to, games are being missed, and bugs would wrongly be listed.
const always = bugsIn('packages/kernel/src/behaviour.ts').find(({ to }) => to === 'isAttack(action)')!;
const games = await reach([...bugs, always], Array.from({ length: NEW_GAMES }, (_, i) => seed * 1000 + i));
const missed = games.filter(({ bugs: reached, game }) => game.commands.length > 0 && !reached.has(bugs.length)).length;
if (missed > 0) throw new Error(`Can't tell what games run: ${missed} of ${games.length} seem not to ask whether something is damage`);

const counts = { noticed: 0, 'noticed only by a new game': 0, 'not noticed': 0, 'never run': 0, 'without effect on any card': 0 };
// Those that few games reach come first: they are quickest to try, and likeliest to be a gap.
const runs = bugs.map((_, i) => games.filter((game) => game.bugs.has(i)).length);
const queue = [...bugs.entries()].sort(([a], [b]) => runs[a]! - runs[b]!);
await inCopies(queue, async (copy, [i, bug]) => {
  const good = readFileSync(join(ROOT, bug.file), 'utf8');
  const report = (result: keyof typeof counts, more = '') => {
    counts[result] += 1;
    if (result === 'noticed') return;
    const bad = withBug(good, bug);
    // A number says little without its line. A condition can span several, so it is shown by itself.
    const wide = isCards(bug.file);
    const from = wide ? good.lastIndexOf('\n', bug.start) + 1 : bug.start;
    const toLineEnd = (text: string, at: number) => (wide ? text.indexOf('\n', at) : at);
    const short = (text: string, end: number) => text.slice(from, toLineEnd(text, end)).trim().replace(/\s+/g, ' ').slice(0, 250);
    console.log(`\n${bug.file}:${bug.line} ${result}${more}\n  - ${short(good, bug.end)}\n  + ${short(bad, bug.start + bug.to.length)}`);
  };
  writeFileSync(join(copy, bug.file), withBug(good, bug));
  try {
    let reached = games.filter((game) => game.bugs.has(i));
    if (isCards(bug.file)) {
      const changed = await cardsChanged(copy);
      if (changed === null) return report('noticed');
      if (changed.length === 0) return report('without effect on any card');
      reached = games.filter(({ cards }) => changed.some((id) => cards.has(id)));
    }
    if (reached.length === 0) return report('never run');
    const recorded = reached.filter(({ fresh }) => !fresh);
    if (await noticedBy(copy, recorded)) return report('noticed');
    const by = await noticedBy(copy, reached.filter(({ fresh }) => fresh));
    if (by) return report('noticed only by a new game', `: ${by}`);
    return report('not noticed', `. Recorded games that reach it: ${recorded.length}, new ones: ${reached.length - recorded.length}`);
  } finally {
    writeFileSync(join(copy, bug.file), good);
  }
});
console.log(`\n${Object.entries(counts).filter(([, n]) => n > 0).map(([result, n]) => `${n} ${result}`).join(', ')}`);
