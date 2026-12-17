const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const { playGame, replay } = require('../src/game');
const { Oracle } = require('../src/oracle');
const { ScriptedRng } = require('../src/rng');
const { legalCommands } = require('../src/commands');

const SEEDS = [1, 2, 3, 17];
const games = new Map();
const game = (seed) => {
  if (!games.has(seed)) games.set(seed, playGame(seed));
  return games.get(seed);
};
const recording = (r) => ({ decks: r.decks, commands: r.commands, draws: r.game.draws });

for (const seed of SEEDS) {
  test(`seed ${seed}: the same seed gives the same game`, () => {
    assert.deepEqual(playGame(seed).game.trace, game(seed).game.trace);
  });

  test(`seed ${seed}: replays exactly from recorded randomness alone`, () => {
    assert.deepEqual(replay(recording(game(seed))).trace, game(seed).game.trace);
  });

  test(`seed ${seed}: recording and listing moves never change the outcome`, () => {
    const silent = replay(recording(game(seed)), { record: false });
    assert.deepEqual(silent.state(), game(seed).game.state());
  });

  test(`seed ${seed}: board stays valid after every command`, () => {
    playGame(seed, {
      record: false,
      onState: (g) => {
        const state = g.state();
        const units = state.board.filter((c) => c.kind === 'unit');
        assert.equal(new Set(units.map((u) => `${u.x},${u.y}`)).size, units.length, 'two units share a tile');
        for (const u of units) {
          assert.ok(u.x >= 0 && u.x < 9 && u.y >= 0 && u.y < 5, 'unit off the board');
          if (!state.buffering && !g.over) assert.ok(u.hp > 0, `dead unit ${u.id} left on the board`);
        }
        for (const p of state.players) assert.equal(p.hand.length, 6);
      },
    });
  });
}

test('forcing a different random value changes the outcome', () => {
  const r = game(1);
  const index = r.game.draws.findIndex((d) => d.during === 'DrawCardAction');
  const draws = r.game.draws.map((d) => d.value);
  draws[index] = (draws[index] + 0.5) % 1;
  const { command } = r.game.draws[index];
  const before = replay({ ...r, commands: r.commands.slice(0, command), draws: draws.slice(0, index + 1) });
  const original = r.game.trace.filter((e) => e.command === command).at(-1).state;
  assert.notDeepEqual(before.state().players, original.players);
});

// The timing rules the new kernel has to reproduce, checked against real games.
test('a killed defender still strikes back, before its death is processed', () => {
  let seen = 0;
  for (const seed of SEEDS) {
    const { trace } = game(seed).game;
    trace.forEach((attack, i) => {
      if (attack.type !== 'AttackAction' || attack.parent) return;
      const rest = trace.slice(i + 1).filter((e) => e.command === attack.command);
      const same = (a, b) => a && b && a.id === b.id && a.x === b.x && a.y === b.y;
      const strike = rest.findIndex((e) => e.type === 'AttackAction' && e.parent === 'AttackAction'
        && same(e.source, attack.target) && same(e.target, attack.source));
      const death = rest.findIndex((e) => e.type === 'DieAction' && same(e.target, attack.target));
      if (strike !== -1 && death !== -1) { seen += 1; assert.ok(strike < death); }
    });
  }
  assert.ok(seen > 5, `only ${seen} examples`);
});

test('one card is drawn per turn, while the turn is ending', () => {
  const { trace } = game(3).game;
  const ends = trace.filter((e) => e.type === 'EndTurnAction').length;
  const draws = trace.filter((e) => e.type === 'DrawCardAction' && e.parent === 'EndTurnAction').length;
  assert.equal(draws, ends);
});

test('a replay loaded from disk matches in a fresh process', () => {
  const cli = path.join(__dirname, '..', 'src', 'cli.js');
  execFileSync(process.execPath, [cli, '--seed', '1']);
  const file = path.join(__dirname, '..', 'out', 'seed-1.replay.json');
  assert.match(execFileSync(process.execPath, [cli, '--replay', file], { encoding: 'utf8' }), /^Identical/);
});

// Vale Ascension (a spell that resummons a dead minion) caches its list of dead units
// the first time its legality is checked. This documents that bug in the original, and
// why Oracle.legal() undoes its own caching.
test('in the raw engine, listing moves early can make Vale Ascension unplayable', () => {
  const VALE_ASCENSION = 20285;
  const r = game(17);
  const cast = r.game.trace.find((e) => e.type === 'PlayCardFromHandAction' && e.target.id === VALE_ASCENSION).command;
  const run = (listMoves) => {
    const g = new Oracle({ decks: r.decks, rng: new ScriptedRng(r.game.draws.map((d) => d.value)), record: false });
    for (const command of r.commands.slice(0, cast - 1)) {
      if (g.session.isActive()) listMoves(g);
      g.apply(command);
    }
    g.apply(r.commands[cast - 1]);
  };
  assert.doesNotThrow(() => run((g) => g.legal()));
  assert.throws(() => run((g) => legalCommands(g.session)), /Illegal command/);
});
