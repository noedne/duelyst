// Games that start in the middle. Both engines set up the same position, and are compared from there.

import test from 'node:test';
import assert from 'node:assert/strict';
import { createEngine, statsOf, type Command, type GameState, type PlacedCard, type PlayerSetup, type Position, type PositionSetup } from '../../kernel/src/index.ts';
import { DUELYST } from '../../cards/src/game.ts';
import { CARD } from '../../cards/src/index.ts';
import { Pair } from '../src/compare.ts';
import { positionGame } from '../src/positions.ts';
import { at, finish, writeDown } from './scenario.ts';

const engine = createEngine(DUELYST);

const position = (mine: Partial<PlayerSetup>, theirs: Partial<PlayerSetup>, board: PlacedCard[] = []): PositionSetup => ({
  players: [
    { general: CARD.ArgeonHighmayne, at: at(2, 2), mana: 9, ...mine },
    { general: CARD.KaleosXaan, at: at(6, 2), mana: 9, ...theirs },
  ],
  board,
});

/** Sets up a position on both engines and plays these commands, comparing all the way. */
function play(setup: PositionSetup, ...commands: Command[]): Pair {
  const pair = new Pair({ seed: 1, decks: [[], []], position: setup });
  for (const command of commands) {
    pair.legal();
    assert.equal(pair.mismatch, null);
    pair.apply(command);
  }
  finish(pair);
  return pair;
}

const unitAt = (state: GameState, { x, y }: Position) => state.board.map((i) => state.cards[i]!).find((c) => c.kind === 'unit' && c.x === x && c.y === y);
const stats = (state: GameState, where: Position) => {
  const { atk, hp, maxHp } = statsOf(engine.context, unitAt(state, where)!);
  return `${atk}/${hp} of ${maxHp}`;
};

test('a puzzle: win this turn', () => {
  const setup = position({ hand: [CARD.PhoenixFire] }, { health: 6 }, [{ id: CARD.SilverguardSquire, player: 1, at: at(5, 2), buffs: { atk: 2 } }]);
  const { state } = play(setup, { type: 'play', hand: 0, at: at(6, 2) }, { type: 'attack', from: at(5, 2), to: at(6, 2) });
  assert.equal(state.status, 'over');
  assert.equal(state.players[0].winner, true);
});

test('health is what is left once buffs and auras are counted', () => {
  const { state } = play(position({ health: 7, maxHealth: 30 }, {}, [
    { id: CARD.SilverguardSquire, player: 1, at: at(3, 2), buffs: { atk: 1, health: 3 }, health: 2 },
    { id: CARD.FirstSwordOfAkrane, player: 1, at: at(4, 2) },
  ]));
  assert.equal(stats(state, at(2, 2)), '2/7 of 30');
  assert.equal(stats(state, at(3, 2)), '3/2 of 7');
});

test('minions can act unless exhausted', () => {
  const { state } = play(position({}, {}, [
    { id: CARD.SilverguardSquire, player: 1, at: at(4, 0) }, { id: CARD.SilverguardSquire, player: 1, at: at(4, 4), exhausted: true },
  ]));
  const movers = new Set(engine.legalCommands(state).flatMap((c) => (c.type === 'move' ? [`${c.from.x},${c.from.y}`] : [])));
  assert.deepEqual([...movers].sort(), ['2,2', '4,0']);
});

test('a minion that was given Provoke holds its enemies, until it is dispelled', () => {
  const golem = { id: CARD.SkyrockGolem, player: 2 as const, at: at(3, 2), buffs: { health: 1 }, provoke: true };
  const setup = position({ hand: [CARD.EphemeralShroud] }, {}, [golem, { id: CARD.SilverguardSquire, player: 1, at: at(3, 3) }]);
  const mayLeave = (state: GameState) => engine.legalCommands(state).some((c) => c.type === 'move' && c.from.x === 3 && c.from.y === 3);
  assert.ok(!mayLeave(engine.createPosition(setup)));
  const { state } = play(setup, { type: 'play', hand: 0, at: at(4, 3) }, { type: 'followup', at: at(3, 2) });
  assert.ok(mayLeave(state));
  assert.equal(stats(state, at(3, 2)), '3/2 of 2');
});

test('a rooted minion stays where it is, until it is dispelled', () => {
  const setup = position({ hand: [CARD.EphemeralShroud] }, {}, [{ id: CARD.SilverguardSquire, player: 1, at: at(4, 3), rooted: true }]);
  const mayMove = (state: GameState) => engine.legalCommands(state).some((c) => c.type === 'move' && c.from.x === 4);
  assert.ok(!mayMove(engine.createPosition(setup)));
  assert.ok(mayMove(play(setup, { type: 'play', hand: 0, at: at(3, 3) }, { type: 'followup', at: at(4, 3) }).state));
});

test('a minion that was given Frenzy hits all around it, until it is dispelled', () => {
  const squire = (x: number, y: number) => ({ id: CARD.SkyrockGolem, player: 2 as const, at: at(x, y) });
  const setup = position({ hand: [CARD.EphemeralShroud] }, {}, [{ id: CARD.SilverguardSquire, player: 1, at: at(4, 3), frenzy: true }, squire(5, 3), squire(4, 4)]);
  const attack: Command = { type: 'attack', from: at(4, 3), to: at(5, 3) };
  assert.equal(stats(play(setup, attack).state, at(4, 4)), '3/1 of 2');
  const dispel: Command[] = [{ type: 'play', hand: 0, at: at(3, 3) }, { type: 'followup', at: at(4, 3) }];
  assert.equal(stats(play(setup, ...dispel, attack).state, at(4, 4)), '3/2 of 2');
});

test('a minion that was given a Dying Wish summons that, unless it is dispelled', () => {
  const doomed = { id: CARD.SilverguardSquire, player: 2 as const, at: at(4, 3), health: 1, dyingWish: CARD.SkyrockGolem };
  const setup = position({ hand: [CARD.PhoenixFire, CARD.EphemeralShroud] }, {}, [doomed]);
  const fire: Command = { type: 'play', hand: 0, at: at(4, 3) };
  assert.equal(unitAt(play(setup, fire).state, at(4, 3))!.id, CARD.SkyrockGolem);
  assert.equal(unitAt(play(setup, { type: 'play', hand: 1, at: at(3, 3) }, { type: 'followup', at: at(4, 3) }, fire).state, at(4, 3)), undefined);
});

test('spells that cost more do so until the turn ends', () => {
  const setup = position({ mana: 6, hand: [CARD.PhoenixFire, CARD.PhoenixFire, CARD.SilverguardSquire], spellCost: 2, spellReady: true }, {});
  const fire = (hand: number): Command => ({ type: 'play', hand, at: at(6, 2) });
  const { state } = play(setup, fire(0));
  assert.equal(state.players[0].mana, 6 - 4);
  assert.ok(!engine.legalCommands(state).some((c) => c.type === 'spell' || (c.type === 'play' && c.hand === 1)));
  assert.ok(engine.legalCommands(state).some((c) => c.type === 'play' && c.hand === 2));
  assert.equal(play(setup, fire(0), { type: 'endTurn' }, { type: 'endTurn' }, fire(1)).state.players[0].mana, 7 - 2);
});

test("the second player's spells cost more until its own turn ends", () => {
  const setup = position({}, { mana: 4, hand: [CARD.PhoenixFire], spellCost: 2 });
  const [end, fire]: Command[] = [{ type: 'endTurn' }, { type: 'play', hand: 0, at: at(2, 2) }];
  assert.equal(play(setup, end!, fire!).state.players[1].mana, 4 - 4);
  assert.equal(play(setup, end!, end!, end!, fire!).state.players[1].mana, 5 - 2);
});

test('MECHAZ0R comes with the last of its parts, those from before included', () => {
  const setup = (mechaz0rParts: number) => position({ hand: [CARD.WingsOfMECHAZ0R], mechaz0rParts }, {});
  const wings: Command = { type: 'play', hand: 0, at: at(3, 2) };
  const isAsked = (state: GameState) => engine.legalCommands(state).some((c) => c.type === 'followup');
  assert.ok(!isAsked(play(setup(3), wings).state));
  const pair = play(setup(4), wings, { type: 'followup', at: at(4, 2) });
  assert.equal(unitAt(pair.state, at(4, 2))!.id, CARD.MECHAZ0R);
});

test("the second player's parts of MECHAZ0R are its own", () => {
  const setup = position({ hand: [CARD.WingsOfMECHAZ0R], mechaz0rParts: 1 }, { hand: [CARD.WingsOfMECHAZ0R], mechaz0rParts: 4 });
  const { state } = play(setup, { type: 'play', hand: 0, at: at(3, 2) }, { type: 'endTurn' }, { type: 'play', hand: 0, at: at(5, 2) }, { type: 'followup', at: at(5, 3) });
  assert.equal(unitAt(state, at(5, 3))!.id, CARD.MECHAZ0R);
});

test('a spent mana tile gives nothing, and a unit may stand on it', () => {
  const setup = position({ mana: 3 }, {}, [
    { id: 40001, at: at(3, 2), spent: true }, { id: 40001, at: at(4, 4), spent: true }, { id: CARD.SilverguardSquire, player: 1, at: at(4, 4) },
  ]);
  assert.equal(play(setup, { type: 'move', from: at(2, 2), to: at(3, 2) }).state.players[0].mana, 3);
});

test('what Soul Grimwar has given is lost with it', () => {
  const grimwar = { id: CARD.SoulGrimwar, durability: 1, triggered: 2 };
  const setup = position({ at: at(5, 2), hand: [CARD.PhoenixFire] }, { artifacts: [grimwar] });
  assert.equal(stats(engine.createPosition(setup), at(6, 2)), '6/25 of 25');
  assert.equal(stats(play(setup, { type: 'play', hand: 0, at: at(6, 2) }).state, at(6, 2)), '2/22 of 25');
});

test('what a card does as it is played has been done', () => {
  const quiet = [CARD.BloodtearAlchemist, CARD.Lightbender, CARD.Legion, CARD.Coalfist, CARD.SunElemental, CARD.Nightshroud];
  const board = quiet.map((id, i): PlacedCard => ({ id, player: 1, at: at(i, 4) }));
  const { state, coverage } = play(position({}, {}, [...board, { id: CARD.OwlbeastSage, player: 1, at: at(0, 0) }]));
  assert.equal(coverage.draws, 0);
  assert.equal(state.players[0].hand.filter((card) => card !== null).length, 0);
  assert.equal(stats(state, at(6, 2)), '2/25 of 25');
});

test('artifacts are told apart, and the oldest goes first', () => {
  const worn = [{ id: CARD.SunstoneBracers, durability: 1 }, { id: CARD.ArclyteRegalia }, { id: CARD.AdamantiteClaws }];
  const { state } = play(position({ artifacts: worn, hand: [CARD.SunstoneBracers] }, {}), { type: 'play', hand: 0, at: at(2, 2) });
  const durabilities = unitAt(state, at(2, 2))!.modifiers.filter((m) => m.durability !== undefined).map((m) => m.durability);
  assert.ok(!durabilities.includes(1), 'the worn-out one should be gone');
});

test('a Bloodbound Spell that a minion on the board changes', () => {
  const { state } = play(position({ spellReady: true }, {}, [{ id: CARD.Sunbreaker, player: 1, at: at(3, 3) }]));
  assert.equal(state.cards[state.players[0].spell!]!.id, CARD.Tempest20247);
  assert.ok(engine.legalCommands(state).some((c) => c.type === 'spell'));
});

test('a changed Bloodbound Spell is discounted, until what discounts it leaves', () => {
  const setup = position({ mana: 5, spellReady: true }, {}, [
    { id: CARD.Sunbreaker, player: 1, at: at(3, 3) }, { id: CARD.Sanguinar, player: 1, at: at(5, 3), health: 1 },
  ]);
  play(setup, { type: 'spell', at: at(3, 3) }, { type: 'endTurn' }, { type: 'endTurn' }); // Tempest hits every minion
});

test('the crystal from a mana tile counts when others are gained or lost', () => {
  const tile = { id: 40001, at: at(3, 2) };
  const step: Command = { type: 'move', from: at(2, 2), to: at(3, 2) };
  const wisp: Command = { type: 'play', hand: 0, at: at(3, 3) };
  const crystals = (mana: number, theirs: number) => play(position({ mana, hand: [CARD.MaliciousWisp] }, { mana: theirs }, [tile]), step, wisp)
    .state.players.map((player) => player.maxMana);
  assert.deepEqual(crystals(8, 5), [8, 4]); // the tile's was the ninth
  assert.deepEqual(crystals(7, 5), [8, 4]);
  // Its Dying Wish takes one of yours, and with only the tile's that leaves you one short of none.
  const { state } = play(position({ mana: 0 }, {}, [
    tile, { id: CARD.MaliciousWisp, player: 1, at: at(4, 3), health: 1 }, { id: CARD.SilverguardSquire, player: 2, at: at(5, 3) },
  ]), step, { type: 'attack', from: at(4, 3), to: at(5, 3) }, { type: 'endTurn' }, { type: 'endTurn' });
  assert.equal(state.players[0].maxMana, 0);
});

test('no more crystals are lost than there are', () => {
  const { state } = play(position({ hand: [CARD.SaurianFinality] }, { mana: 2 }), { type: 'play', hand: 0, at: at(6, 2) }, { type: 'endTurn' });
  assert.deepEqual(state.players.map((player) => player.maxMana), [6, 0]); // it takes three from each
});

test('Unseven is twice as likely to summon a minion with two Dying Wishes', () => {
  const setup = position({ hand: [CARD.MaliciousWisp, CARD.TrueStrike] }, {}, [
    { id: CARD.Unseven, player: 1, at: at(3, 3), health: 1 }, { id: CARD.SilverguardSquire, player: 2, at: at(4, 3) },
  ]);
  const { state } = play(setup, { type: 'attack', from: at(3, 3), to: at(4, 3) }); // the original draws one of two, though only one can come
  assert.equal(unitAt(state, at(3, 3))!.id, CARD.MaliciousWisp);
});

test('Metalmeld remakes an artifact that was worn from the start', () => {
  const setup = position({ artifacts: [{ id: CARD.SunstoneBracers, durability: 1 }], hand: [CARD.Metalmeld], mana: 9 }, {}, [
    { id: CARD.BloodtearAlchemist, player: 2, at: at(3, 2) },
  ]);
  const { state } = play(setup, { type: 'attack', from: at(2, 2), to: at(3, 2) }, { type: 'play', hand: 0, at: at(2, 2) });
  assert.equal(unitAt(state, at(2, 2))!.modifiers.filter((m) => m.durability === 3).length, 1);
});

test('a trial that asks for a deck without two alike is told what is left of it', () => {
  for (const deck of [[CARD.PhoenixFire, CARD.TrueStrike], [CARD.PhoenixFire, CARD.PhoenixFire]]) {
    const { state } = play(position({ hand: [CARD.MythronWanderer], deck }, {}));
    assert.equal(state.players[0].noTwoAlike, deck[0] !== deck[1]);
  }
});

test('tiles: creep under a minion, and mana to pick up', () => {
  const { state } = play(position({ mana: 2 }, {}, [
    { id: 40004, player: 2, at: at(4, 4) }, { id: CARD.SilverguardSquire, player: 1, at: at(4, 4) }, { id: 40001, at: at(3, 2) },
  ]), { type: 'move', from: at(2, 2), to: at(3, 2) }, { type: 'endTurn' }, { type: 'endTurn' });
  assert.equal(state.board.map((i) => state.cards[i]!).find((c) => c.id === 40001)!.modifiers.length, 0, 'the tile should be spent');
  assert.equal(stats(state, at(4, 4)), '1/3 of 4');
});

test('a cancelled choice goes back to the position', () => {
  const setup = position({ hand: [CARD.BloodtearAlchemist], maxHealth: 12, health: 9, artifacts: [{ id: CARD.SunstoneBracers }] }, {}, [
    { id: CARD.Legion, player: 1, at: at(4, 4) }, { id: CARD.Sunbreaker, player: 1, at: at(0, 0), buffs: { health: 2 } },
  ]);
  const { state } = play(setup, { type: 'play', hand: 0, at: at(3, 2) }, { type: 'cancelFollowup' }, { type: 'endTurn' }, { type: 'endTurn' });
  assert.equal(stats(state, at(2, 2)), '3/7 of 12'); // 2 from fatigue
});

test('random positions play on alike', () => {
  for (let seed = 1; seed <= 12; seed += 1) {
    const { mismatch, script, coverage } = positionGame(seed);
    assert.equal(mismatch, null, mismatch ? `seed ${seed}, ${mismatch.what}: ${mismatch.differences.slice(0, 3).join('; ')}` : '');
    if (!coverage.crashed) writeDown(script);
  }
});

test('a position is plain data, and its description is left alone', () => {
  const setup = position({ hand: [CARD.TrueStrike] }, {}, [{ id: CARD.Sunbreaker, player: 1, at: at(3, 3), health: 1 }]);
  const before = structuredClone(setup);
  const state = engine.createPosition(setup);
  assert.deepEqual(setup, before);
  assert.deepStrictEqual(JSON.parse(JSON.stringify(state)), state);
});

test('what no game could contain is refused', () => {
  const squire = { id: CARD.SilverguardSquire, player: 1 as const, at: at(3, 3) };
  const refused: [RegExp, PositionSetup][] = [
    [/off the board/, position({}, {}, [{ ...squire, at: at(9, 0) }])],
    [/two units on 2,2/, position({}, {}, [{ ...squire, at: at(2, 2) }])],
    [/not a general/i, position({ general: CARD.SilverguardSquire }, {})],
    [/a second general/, position({}, {}, [{ ...squire, id: CARD.KaleosXaan }])],
    [/can't stay on the board/, position({}, {}, [{ ...squire, id: CARD.TrueStrike }])],
    [/not an artifact/, position({ artifacts: [{ id: CARD.TrueStrike }] }, {})],
    [/durability 4/, position({ artifacts: [{ id: CARD.SunstoneBracers, durability: 4 }] }, {})],
    [/4 artifacts/, position({ artifacts: Array(4).fill({ id: CARD.SunstoneBracers }) }, {})],
    [/7 cards in a hand/, position({ hand: Array(7).fill(CARD.TrueStrike) }, {})],
    [/can't be in a hand/, position({ deck: [CARD.KaleosXaan] }, {})],
    [/10 mana/, position({ mana: 10 }, {})],
    [/-1 mana/, position({ mana: -1 }, {})],
    [/durability 0/, position({ artifacts: [{ id: CARD.SunstoneBracers, durability: 0 }] }, {})],
    [/at least 1 health/, position({ maxHealth: 0 }, {})],
    [/can't be in a hand/, position({ hand: [40001] }, {})],
    [/can't have 26 health, only 25/, position({ health: 26 }, {})],
    [/0 health/, position({}, {}, [{ ...squire, health: 0 }])],
    [/at least 1 health/, position({ health: 0 }, {})],
    [/belongs to nobody/, position({}, {}, [{ id: CARD.SilverguardSquire, at: at(3, 3) }])],
    [/can't belong to a player/, position({}, {}, [{ id: 40001, player: 1, at: at(3, 3) }])],
    [/taken the mana/, position({}, {}, [{ id: 40001, at: at(2, 2) }])],
    [/has no stats/, position({}, {}, [{ id: 40001, at: at(3, 3), health: 1 }])],
    [/can't provoke or move/, position({}, {}, [{ id: 40001, at: at(3, 3), rooted: true }])],
    [/can't attack or die/, position({}, {}, [{ id: 40001, at: at(3, 3), frenzy: true }])],
    [/can't attack or die/, position({}, {}, [{ id: 40001, at: at(3, 3), dyingWish: CARD.SilverguardSquire }])],
    [/can't be summoned by a Dying Wish/, position({}, {}, [{ ...squire, dyingWish: CARD.TrueStrike }])],
    [/can't be summoned by a Dying Wish/, position({}, {}, [{ ...squire, dyingWish: CARD.KaleosXaan }])],
    [/cost 0 more/, position({ spellCost: 0 }, {})],
    [/5 parts of MECHAZ0R/, position({ mechaz0rParts: 5 }, {})],
    [/-1 parts of MECHAZ0R/, position({}, { mechaz0rParts: -1 })],
    [/holds no mana/, position({}, {}, [{ ...squire, spent: true }])],
    [/nothing to trigger/, position({ artifacts: [{ id: CARD.SunstoneBracers, triggered: 1 }] }, {})],
    [/triggered -1 times/, position({ artifacts: [{ id: CARD.SoulGrimwar, triggered: -1 }] }, {})],
    [/can't provoke/, position({}, {}, [{ id: 40001, at: at(3, 3), provoke: true }])],
    [/Unknown card/, position({ hand: [999999] }, {})],
  ];
  engine.createPosition(position({ health: 1, mana: 0 }, { maxHealth: 1 })); // the least there can be
  for (const [reason, setup] of refused) assert.throws(() => engine.createPosition(setup), reason);
});

// ---- Kinetic Surge goes by what was played this turn ----

const KARA = { general: CARD.KaraWinterblade, spellReady: true };
const buffedIds = (pair: Pair) => pair.lastEvents().filter((e) => e.type === 'ApplyModifierAction' && e.modifier === 'Modifier').map((e) => e.target!.id);

test('Kinetic Surge also buffs a Wind Dervish that found its tile taken', () => {
  const pair = play(position({ ...KARA, hand: [CARD.WhisperOfTheSands] }, {}, [
    { id: CARD.WindstormObelysk, player: 1, at: at(0, 2) }, { id: CARD.WindstormObelysk, player: 1, at: at(0, 3) },
  ]), { type: 'play', hand: 0, at: at(2, 2) }, { type: 'spell', at: at(5, 0) });
  assert.equal(pair.state.board.filter((i) => pair.state.cards[i]!.id === CARD.WindDervish).length, 1);
  assert.deepEqual(buffedIds(pair), [CARD.WindDervish, CARD.WindDervish]);
});

test('Kinetic Surge buffs a minion twice if two Radiant Standards summoned it', () => {
  const pair = play(position({ ...KARA, artifacts: [{ id: CARD.RadiantStandard }, { id: CARD.RadiantStandard }], deck: [CARD.Prongbok] }, { at: at(3, 2) }),
    { type: 'attack', from: at(2, 2), to: at(3, 2) }, { type: 'spell', at: at(5, 0) });
  assert.equal(pair.state.board.filter((i) => pair.state.cards[i]!.id === CARD.Prongbok).length, 1);
  assert.deepEqual(buffedIds(pair), [CARD.Prongbok, CARD.Prongbok]);
});

test('Kinetic Surge buffs no tiles', () => {
  const pair = play(position({ ...KARA, hand: [CARD.ShadowNova] }, {}), { type: 'play', hand: 0, at: at(0, 0) }, { type: 'spell', at: at(5, 0) });
  assert.equal(pair.state.board.filter((i) => pair.state.cards[i]!.kind === 'tile').length, 4);
  assert.deepEqual(buffedIds(pair), []);
});
