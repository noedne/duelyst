#!/usr/bin/env node
// node src/cli.js --seed 1            play a game, write its replay and trace to out/
// node src/cli.js --replay FILE       re-run a replay and compare it with its trace
// node src/cli.js --check 20          play 20 seeds and verify each one replays exactly

const fs = require('node:fs');
const path = require('node:path');
const { playGame, replay } = require('./game');

const COMMIT = 'df697549cad25dae6f7a2a863989e2e380841a5b';
/** @param {import('./views').TraceEntry[]} trace */
const lines = (trace) => `${trace.map((e) => JSON.stringify(e)).join('\n')}\n`;
const [flag = '--seed', value = '1'] = process.argv.slice(2);

/** @param {number} seed */
function play(seed) {
  const { decks, commands, game } = playGame(seed);
  const dir = path.join(__dirname, '..', 'out');
  fs.mkdirSync(dir, { recursive: true });
  const base = path.join(dir, `seed-${seed}`);
  fs.writeFileSync(`${base}.replay.json`, JSON.stringify({
    engine: COMMIT, seed, decks, commands, draws: game.draws,
  }, null, 1));
  fs.writeFileSync(`${base}.trace.jsonl`, lines(game.trace));
  const winner = game.state().players.findIndex((p) => p.winner) + 1;
  console.log(`Seed ${seed}: ${game.over ? `player ${winner || '-'} won` : 'unfinished'} on turn ${game.session.turns.length}`);
  console.log(`${commands.length} commands, ${game.started} actions, ${game.draws.length} random draws`);
  console.log(`Wrote ${base}.replay.json and .trace.jsonl`);
}

/** @param {string} file */
function rerun(file) {
  const game = replay(JSON.parse(fs.readFileSync(file, 'utf8')));
  const expected = fs.readFileSync(file.replace(/\.replay\.json$/, '.trace.jsonl'), 'utf8').split('\n');
  const actual = lines(game.trace).split('\n');
  const bad = actual.findIndex((line, i) => line !== expected[i]);
  if (bad !== -1 || actual.length !== expected.length) {
    console.error(`First difference at trace line ${bad + 1}`);
    process.exit(1);
  }
  console.log(`Identical: ${game.started} actions`);
}

/** @param {number} count */
function check(count) {
  let failures = 0;
  for (let seed = 1; seed <= count; seed += 1) {
    const { decks, commands, game } = playGame(seed);
    const again = replay({ decks, commands, draws: game.draws });
    if (lines(again.trace) !== lines(game.trace)) { failures += 1; console.error(`Seed ${seed} differs`); }
  }
  console.log(`${count - failures}/${count} games replayed exactly`);
  if (failures) process.exit(1);
}

if (flag === '--seed') play(Number(value));
else if (flag === '--replay') rerun(value);
else if (flag === '--check') check(Number(value));
else { console.error('Use --seed N, --replay FILE or --check N'); process.exit(1); }
