// Random games of the trial's cards, on the kernel and on Duelyst II itself.
//
//   DUELYST_REFERENCE=<checkout> DUELYST_GAME_TYPE=Ranked node --stack-size=8000 packages/duelyst2/src/cli.ts [first seed] [games] [card...]

import { PLAIN_UNITS } from '../../cards/src/index.ts';
import { playOut, shrink, WEIGHTS } from '../../parity/src/compare.ts';
import { SeededRng } from '../../parity/src/oracle.ts';
import { MINIONS, SPELLS } from './cards.ts';
import { DUELYST2 } from './game.ts';

if (!process.env.DUELYST_REFERENCE || process.env.DUELYST_GAME_TYPE !== 'Ranked') throw new Error('Set DUELYST_REFERENCE to a checkout of Duelyst II, and DUELYST_GAME_TYPE to Ranked');
const [from = 1, games = 5, ...only] = process.argv.slice(2).map(Number);
const generals = PLAIN_UNITS.filter((u) => u.general).map((u) => u.id);
const plain = PLAIN_UNITS.filter((u) => !u.general && ![100029, 100030].includes(u.id)).map((u) => u.id); // those two have other stats
const trial = [...MINIONS, ...SPELLS].map((c) => c.id);
/** Dispel, and taking control. */
const disruptive = [20064, 20028];

const played: Record<string, number> = {};
let same = 0;
for (let seed = from; seed < from + games; seed += 1) {
  const bot = new SeededRng(seed ^ 0x2d2d2d);
  const focus = only.length ? only : Array.from({ length: 5 }, () => bot.pick(trial));
  const deck = () => [bot.pick(generals), ...Array.from({ length: bot.next() < 0.3 ? 14 : 39 }, () => {
    const roll = bot.next();
    return bot.pick(roll < 0.65 ? focus : roll < 0.8 ? trial : roll < 0.9 ? disruptive : plain);
  })];
  const setup = { seed, decks: [deck(), deck()] as [number[], number[]], ...(seed % 3 ? { startingMana: 9 } : {}) };
  const { mismatch, script, coverage } = playOut(setup, bot, { weights: { ...WEIGHTS, play: 14 }, sensible: seed % 2 === 0, maxTurns: 40, game: DUELYST2 });
  for (const [type, count] of Object.entries(coverage.types)) played[type] = (played[type] ?? 0) + count;
  if (!mismatch) { same += 1; continue; }
  console.log(`DIFF ${seed}: ${mismatch.what} | ${mismatch.differences.slice(0, 3).join(' ; ')} | ${script.commands.length} commands`); // shortening can take minutes
  if (!process.env.SHORTEN) continue;
  const small = shrink(script, mismatch, DUELYST2) ?? { script, mismatch };
  console.log(`  shortened: ${small.mismatch!.what} | ${small.mismatch!.differences.slice(0, 3).join(' ; ')} | ${small.script.commands.length} commands, last ${JSON.stringify(small.script.commands.slice(-2))}`);
}
console.log(`SAME ${same} of ${games}`);
if (process.env.VERBOSE) console.log(JSON.stringify(played));
process.exit();
