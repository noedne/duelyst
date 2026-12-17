// npm run parity                    compare 100 random games
// npm run parity -- 500             compare 500
// npm run parity -- 500 2000        compare 500, starting from seed 2000
// npm run parity -- themes 100      the same, with decks built around one mechanic (see themes.ts)

import { randomGame, shrink, themedGame } from './compare.ts';

const args = process.argv.slice(2);
const themed = args[0] === 'themes';
if (themed) args.shift();
const count = Number(args[0] ?? 100);
const first = Number(args[1] ?? 1);
if (!Number.isInteger(count) || !Number.isInteger(first) || count < 1) {
  console.error('Usage: npm run parity -- [themes] [games] [first seed]');
  process.exit(1);
}

const total = { commands: 0, actions: 0, draws: 0, legalMoves: 0, finished: 0, drawn: 0, burned: 0 };
const types: Record<string, number> = {};
for (let seed = first; seed < first + count; seed += 1) {
  const { script, mismatch, coverage } = themed ? themedGame(seed) : randomGame(seed);
  if (mismatch) {
    console.error(`Seed ${seed} differs at command ${mismatch.command}: ${mismatch.what}`);
    const small = shrink(script);
    const shown = small.mismatch ?? mismatch;
    console.error(`Shortest example found (${small.script.commands.length} commands):`);
    for (const command of small.script.commands) console.error(`  ${JSON.stringify(command)}`);
    console.error(`${shown.what}:`);
    for (const line of shown.differences.slice(0, 12)) console.error(`  ${line}`);
    process.exit(1);
  }
  total.commands += coverage.commands;
  total.actions += coverage.actions;
  total.draws += coverage.draws;
  total.legalMoves += coverage.legalMoves;
  total.finished += Number(coverage.finished);
  total.drawn += Number(coverage.drawnGame);
  total.burned += coverage.burned;
  for (const [type, n] of Object.entries(coverage.types)) types[type] = (types[type] ?? 0) + n;
}
const n = (value: number) => value.toLocaleString('en');
console.log(`${n(count)} games identical (${n(total.finished)} played to a finish, ${n(total.drawn)} of them drawn)`);
console.log(`${n(total.commands)} commands, ${n(total.actions)} actions, ${n(total.draws)} random draws, ${n(total.legalMoves)} legal moves compared, ${n(total.burned)} cards burned`);
for (const [type, seen] of Object.entries(types).sort((a, b) => b[1] - a[1])) console.log(`  ${type.padEnd(30)}${n(seen).padStart(9)}`);
