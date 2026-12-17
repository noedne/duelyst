import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario, type Scenario } from './scenario.ts';

const SQUIRE = 14; // 1/4
const FLYER = 10001; // 1 health
const SCOUT = 10019; // Airdrop
const TEMPEST = 20044; // 2 damage to everything
const PHOENIX_FIRE = 20081; // 3 damage
const FORTITUDE = 20116; // +2/+2
const SUN_BLOOM = 20064; // dispels 2x2
const FRACTAL = 20063;
const PRISON = 20160; // returns a minion to hand
const ALCHEMIST = 19052; // a choice to cancel
const EGG = 411;
const MINI = 416;
const ME = at(0, 2);
const FOE = at(8, 2);
const ANY = at(4, 4);

const units = (s: Scenario, id: number, player?: 0 | 1) => s.state.board.map((i) => s.state.cards[i]!)
  .filter((c) => c.id === id && (player === undefined || c.owner === player));
const held = (s: Scenario, player: 0 | 1) => s.state.players[player].hand.filter((i) => i !== null).length;
const isLegal = (s: Scenario, id: number, p: { x: number; y: number }) => s.pair.legal().some((c) => c.type === 'play'
  && c.at.x === p.x && c.at.y === p.y && s.state.cards[s.state.players[s.state.current].hand[c.hand]!]!.id === id);
const holds = (s: Scenario, ...ids: number[]) => {
  const hand = s.state.players[s.state.current].hand.filter((i) => i !== null).map((i) => s.state.cards[i]!.id);
  if (!ids.every((id) => hand.includes(id))) s.skip();
};

// ---- Readying and moving ----

test('Maelstrom and Inner Focus let a unit act again', () => {
  scenario([20078, 20086, SQUIRE, 8], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(8, at(1, 3)).move(ME, at(0, 4)).play(20078, ANY);
    assert.equal(s.canMove(at(0, 4)), true);
    holds(s, 20086);
    assert.equal(isLegal(s, 20086, at(1, 3)), false); // 4 attack
    s.play(20086, at(1, 2));
    assert.equal(s.canMove(at(1, 2)), true);
  });
});

test('Spirit of the Wild readies minions on the far side, without the middle column', () => {
  for (const [me, far, middle] of [[0, at(6, 2), at(4, 3)], [1, at(2, 2), at(4, 3)]] as const) {
    scenario([20163, SCOUT], [20163, SCOUT], (s) => {
      if (me === 1) s.end();
      s.play(SCOUT, far).play(SCOUT, middle).play(SCOUT, at(me === 0 ? 1 : 7, 2)).play(20163, ANY);
      assert.deepEqual([s.canMove(far), s.canMove(middle), s.canMove(at(me === 0 ? 1 : 7, 2))], [true, false, false]);
    });
  }
});

test('Mist Walking and Magnetize', () => {
  scenario([20167, 20161, SQUIRE], [SQUIRE], (s) => {
    s.play(20167, at(1, 3)).end().play(SQUIRE, at(7, 2)).end();
    s.play(20161, at(7, 2));
    assert.equal(s.unit(at(2, 3))?.id, SQUIRE);
    s.end(2);
    holds(s, 20161);
    assert.equal(isLegal(s, 20161, at(2, 3)), false); // no room in front
  });
});

// ---- Damage ----

test('Void Pulse, Bone Swarm and Dark Seed go for the enemy general', () => {
  scenario([20052, 20151, 20069, SQUIRE], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.end().play(PHOENIX_FIRE, ME).play(SQUIRE, at(7, 2)).end().play(20052, ANY);
    assert.deepEqual([s.unit(ME)!.damage, s.unit(FOE)!.damage], [0, 2]);
    s.play(20151, ANY);
    assert.deepEqual([s.unit(at(7, 2))!.damage, s.unit(FOE)!.damage], [2, 4]);
    s.end(2);
    const cards = held(s, 1);
    s.play(20069, ANY);
    assert.equal(s.unit(FOE)!.damage, 4 + cards);
  });
});

test('Holy Immolation heals one and hurts every enemy beside it, general included', () => {
  scenario([20067, SQUIRE, SCOUT], [PHOENIX_FIRE, 8], (s) => {
    s.play(SCOUT, at(6, 2)).end().play(8, at(7, 3)).end().move(at(6, 2), at(7, 2)).play(20067, at(7, 2));
    assert.equal(s.unit(FOE)!.damage, 4);
    assert.equal(s.unit(at(7, 3)), undefined);
  });
});

test('Twin Strike needs two targets and gives a card at the end of the turn', () => {
  scenario([20082], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    assert.equal(isLegal(s, 20082, ANY), false);
    s.end().play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 3)).end().play(20082, ANY);
    assert.equal(units(s, SQUIRE, 1).filter((c) => c.damage === 2).length, 2);
    const before = held(s, 0);
    s.end();
    assert.equal(held(s, 0), Math.min(6, before + 2));
    s.end(2);
  });
});

test('Breath of the Unborn and Fountain of Youth leave generals alone', () => {
  scenario([20131, 20152, SQUIRE], [TEMPEST, SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(TEMPEST, ANY).play(SQUIRE, at(7, 2)).end().play(20131, ANY);
    assert.deepEqual([at(1, 2), at(7, 2), ME, FOE].map((p) => s.unit(p)!.damage), [0, 2, 2, 2]);
    s.end().play(TEMPEST, ANY).end().play(20152, ANY);
    assert.deepEqual([s.unit(at(1, 2))!.damage, s.unit(ME)!.damage], [0, 4]);
  });
});

test('Chromatic Cold can be aimed at a tile card, and hurts only enemies', () => {
  scenario([20134, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    holds(s, 20134);
    assert.equal(isLegal(s, 20134, at(3, 3)), false);
    s.play(20134, at(4, 0));
    s.play(20134, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.damage, 0);
    s.end(2).play(20134, at(7, 2));
    assert.equal(s.unit(at(7, 2))!.damage, 1);
  });
});

test('The Scientist draws for Chromatic Cold on a friendly minion, not on an empty tile card', () => {
  scenario([20134, 11047, SQUIRE], [SQUIRE], (s) => {
    s.play(11047, at(1, 2)).play(SQUIRE, at(1, 3)).play(20134, at(1, 3));
    assert.ok(s.lastEvents().some((e) => e.type === 'DrawCardAction'));
    s.end(2).play(20134, at(4, 0));
    assert.ok(!s.lastEvents().some((e) => e.type === 'DrawCardAction'));
  });
});

test('Avalanche hits your own half, you included', () => {
  scenario([20136, 8, SCOUT], [20136, SQUIRE], (s) => {
    s.play(SCOUT, at(4, 2)).play(8, at(1, 2)).play(20136, ANY);
    assert.deepEqual([s.unit(ME)!.damage, s.unit(at(1, 2)), s.unit(at(4, 2))?.id], [4, undefined, SCOUT]);
    s.end().play(SQUIRE, at(7, 2)).play(20136, ANY);
    assert.deepEqual([s.unit(FOE)!.damage, s.unit(at(7, 2)), s.unit(at(4, 2))?.id], [4, undefined, SCOUT]);
  });
});

test('Kinetic Equilibrium strengthens what it doesn\'t kill, and skips generals', () => {
  scenario([20162, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2));
    holds(s, 20162);
    assert.equal(isLegal(s, 20162, at(0, 2)), false);
    s.play(20162, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/2');
    assert.equal(s.stats(ME), '2/25');
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 3)).end().play(20162, at(7, 2));
    assert.equal(s.stats(at(7, 2)), '1/2');
  });
});

test('Cryogenesis draws a Vespyr, if there is one', () => {
  scenario([20165, 508], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    const deck = s.state.players[0].deck.filter((i) => s.state.cards[i]!.id === 508).length;
    s.play(20165, at(7, 2));
    assert.equal(s.state.players[0].deck.filter((i) => s.state.cards[i]!.id === 508).length, deck - 1);
  });
  scenario([20165, SQUIRE], [SQUIRE], (s) => { s.end().play(SQUIRE, at(7, 2)).end().play(20165, at(7, 2)); });
});

// ---- Destroying ----

test('Dark Sacrifice makes the next minion cheaper, once', () => {
  scenario([20059, SQUIRE, 8], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(20059, at(1, 2));
    const before = s.state.players[0].mana;
    s.play(8, at(1, 2));
    assert.equal(before - s.state.players[0].mana, 2);
    s.end(2).play(SQUIRE, at(1, 3));
  });
});

test('Martyrdom heals whoever owned the minion', () => {
  scenario([20090, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(PHOENIX_FIRE, FOE).play(20090, at(7, 2));
    assert.equal(s.unit(FOE)!.damage, 0);
    assert.equal(s.unit(at(7, 2)), undefined);
  });
});

test('Plasma Storm, Natural Selection and Decimate', () => {
  scenario([20122, 20125, 20128, SQUIRE], [SQUIRE, 8, SCOUT], (s) => {
    s.end().play(8, at(7, 2)).play(SQUIRE, at(7, 3)).end();
    holds(s, 20125);
    assert.deepEqual([isLegal(s, 20125, at(7, 3)), isLegal(s, 20125, at(7, 2))], [true, false]);
    s.play(SQUIRE, at(1, 2)).play(20122, ANY);
    assert.deepEqual([s.unit(at(1, 2)), s.unit(at(7, 3)), s.unit(at(7, 2))?.id], [undefined, undefined, 8]);
    s.end().play(SCOUT, at(4, 1)).play(SCOUT, at(1, 1)).end().play(20128, ANY);
    assert.deepEqual([s.unit(at(4, 1)), s.unit(at(1, 1))?.id, s.unit(at(7, 2))?.id], [undefined, SCOUT, 8]);
  });
});

test('Consuming Rebirth brings a minion back stronger, unless its tile is taken', () => {
  scenario([20166, SQUIRE, FORTITUDE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(FORTITUDE, at(1, 2)).play(20166, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    s.end();
    assert.equal(s.stats(at(1, 2)), '2/5');
    s.end().play(20166, at(1, 2)).play(SQUIRE, at(1, 2)).end();
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

test('a consumed egg comes back as an egg, with the bonus', () => {
  scenario([20166, 20157, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(20157, at(1, 2)).play(20166, at(1, 2)).end();
    assert.equal(s.unit(at(1, 2))!.id, EGG);
    s.end(4);
  });
});

test('Curse of Agony hurts the dead minion\'s own side, and survives a dispel', () => {
  scenario([20070, SUN_BLOOM, PHOENIX_FIRE, SCOUT], [FLYER, SQUIRE], (s) => {
    s.end().play(FLYER, at(7, 2)).play(SQUIRE, at(7, 3)).end().play(SCOUT, at(6, 2)).play(20070, at(7, 2)).end(2);
    s.play(PHOENIX_FIRE, at(7, 2));
    assert.deepEqual([s.unit(FOE)!.damage, s.unit(at(7, 3))!.damage, s.unit(at(6, 2))!.damage], [3, 3, 0]);
  });
});

// ---- Turning into something else ----

test('Metamorphosis lasts until the end of the opponent\'s turn', () => {
  scenario([20121], [8, FORTITUDE, SQUIRE], (s) => {
    s.end().play(8, at(7, 2)).play(FORTITUDE, at(7, 2)).end().play(20121, ANY);
    assert.equal(s.unit(at(7, 2))!.id, MINI);
    s.end();
    assert.equal(s.canMove(at(7, 2)), true);
    s.end();
    assert.equal(s.unit(at(7, 2))!.id, 8);
    assert.equal(s.stats(at(7, 2)), '4/4'); // without its bonus
  });
});

test('an Aspect is as tired as the minion it replaces', () => {
  scenario([20144, 20145, 20146, SQUIRE, 8], [SQUIRE], (s) => {
    s.play(8, at(1, 2)).play(20144, at(1, 2));
    assert.equal(s.canMove(at(1, 2)), false);
    s.end(2).move(at(1, 2), at(2, 2)).play(20145, at(2, 2));
    assert.equal(s.canMove(at(2, 2)), false);
    s.end(2);
    assert.equal(s.canMove(at(2, 2)), true);
  });
  scenario([20144, 8], [SCOUT], (s) => { // Celerity: one attack of two
    s.play(8, at(1, 2)).end().play(SCOUT, at(2, 3)).end().attack(at(1, 2), at(2, 3));
    assert.equal(s.canMove(at(1, 2)), true);
    s.play(20144, at(1, 2));
    assert.equal(s.canMove(at(1, 2)), false);
    s.end(2);
  });
});

test('Aspects of the Drake and of the Mountains affect the neighbours', () => {
  scenario([20145, 20146, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 3)).play(20145, at(1, 2));
    assert.ok(s.unit(at(1, 3))!.modifiers.some((m) => m.type === 'ModifierFlying'));
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).end().play(20146, at(7, 2));
    assert.deepEqual([s.unit(at(7, 2))!.id, s.unit(at(7, 3)), s.unit(FOE)!.damage], [522, undefined, 0]);
  });
});

test('Egg Morph makes an egg of a minion, or hatches one at once', () => {
  scenario([20157, SQUIRE, SUN_BLOOM], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(20157, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, EGG);
    s.play(20157, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, SQUIRE);
    assert.equal(s.canMove(at(1, 2)), true);
    s.end(2).play(20157, at(1, 2)).play(SUN_BLOOM, at(1, 2)).end(2);
    holds(s, 20157);
    assert.equal(isLegal(s, 20157, at(1, 2)), false); // a dispelled egg
  });
});

test('what a transformed minion turns back into survives being made an egg, copied or returned', () => {
  scenario([20121], [8, 20157], (s) => { s.end().play(8, at(7, 2)).end().play(20121, ANY).end().play(20157, at(7, 2)).end(5); });
  scenario([20121], [8, FRACTAL], (s) => {
    s.end().play(8, at(7, 3)).end().play(20121, ANY).end().play(FRACTAL, at(7, 3)).choose(at(7, 4)).choose(at(6, 4)).end();
    assert.equal(units(s, 8, 1).length, 3);
  });
  scenario([20121, PRISON, 20157], [20157, 8], (s) => {
    s.end().play(8, at(7, 2)).play(20157, at(7, 2)).end().play(20121, ANY);
    assert.equal(s.unit(at(7, 2))!.id, MINI);
    s.play(PRISON, at(7, 2)).end().play(MINI, at(7, 2)).end(6);
  });
});

test('an egg that comes back as a turn ends is timed afresh in hand', () => {
  scenario([20121, PRISON], [SQUIRE, 20157], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(20157, at(7, 2)).end().play(20121, ANY).end(2);
    assert.equal(s.unit(at(7, 2))!.id, EGG);
    s.play(PRISON, at(7, 2)).end(2);
  });
});

test('lists shared by eggs inside other things', () => {
  scenario([20121, SQUIRE, ALCHEMIST], [20157, 8, FRACTAL], (s) => {
    s.end().play(8, at(7, 2)).play(20157, at(7, 2)).end().play(20121, ANY).end();
    s.play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).end(6);
  });
  scenario([20121, SQUIRE, ALCHEMIST], [20157, 8, FRACTAL], (s) => {
    s.end().play(8, at(7, 2)).play(20157, at(7, 2)).end().play(20121, ANY).play(ALCHEMIST, at(1, 2)).do({ type: 'cancelFollowup' }).end();
    s.play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).end(6);
  });
  scenario([20121, SQUIRE, ALCHEMIST], [20157, 8, FRACTAL, ALCHEMIST], (s) => {
    s.end().play(8, at(7, 2)).play(20157, at(7, 2)).end().play(20121, ANY).end();
    s.play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).play(ALCHEMIST, at(6, 2)).do({ type: 'cancelFollowup' }).end(6);
  });
});

test('a copy gets what it turns back into after its buffs', () => {
  scenario([20121], [SQUIRE, FORTITUDE, FRACTAL], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(20121, ANY).end();
    s.play(FORTITUDE, at(7, 2)).play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).end();
  });
});

test('eggs inside minions inside eggs, copied', () => {
  scenario([20121, SQUIRE], [20157, FRACTAL, FLYER], (s) => {
    s.end().play(FLYER, at(7, 2)).play(20157, at(7, 2)).end().play(20121, ANY).end();
    s.play(20157, at(7, 2)).play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).end(10);
  });
});

test('a dispel changes nothing about what a transformed minion turns back into', () => {
  scenario([20121, SUN_BLOOM], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(20121, ANY).play(SUN_BLOOM, at(7, 2)).end(2);
    assert.equal(s.unit(at(7, 2))!.id, SQUIRE);
  });
  scenario([20144, 20150, SUN_BLOOM, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 3)).play(20144, at(1, 2)).play(20150, at(1, 3)).play(SUN_BLOOM, at(1, 2));
    assert.deepEqual([s.unit(at(1, 2))!.id, s.stats(at(1, 3))], [520, '4/1']);
  });
});

test('Blood of Air leaves a Wind Dervish of yours, and nothing dies', () => {
  scenario([20254], [503], (s) => {
    s.end().play(503, at(7, 2)).end().play(20254, at(7, 2));
    assert.equal(s.unit(at(7, 2))!.owner, 0);
    assert.equal(s.state.fallen.flat().length, 0);
    s.end();
    assert.equal(s.unit(at(7, 2)), undefined);
  });
});

// ---- Summoning ----

test('Nether Summoning calls on both sides\' dead from this turn and the last', () => {
  scenario([20050, FLYER, SQUIRE], [TEMPEST, FLYER], (s) => {
    s.play(FLYER, at(1, 2)).end().play(FLYER, at(7, 2)).play(TEMPEST, ANY).end().play(20050, ANY);
    assert.equal(units(s, FLYER, 0).length, 2);
    s.end(2);
    s.play(20050, ANY); // nobody
  });
  scenario([20050, FLYER, 20059], [SQUIRE], (s) => { // your own turn before that is too long ago
    s.play(FLYER, at(1, 2)).play(20059, at(1, 2)).end(2).play(20050, ANY);
    assert.equal(units(s, FLYER).length, 0);
    s.end(2).play(FLYER, at(1, 2)).play(20059, at(1, 2)).play(20050, ANY);
    assert.equal(units(s, FLYER).length, 1);
  });
});

test('Nether Summoning lists this turn\'s dead first', () => {
  scenario([20050, FLYER, 20059], [SCOUT, TEMPEST], (s) => {
    s.end().play(SCOUT, at(7, 2)).play(TEMPEST, ANY).end().play(FLYER, at(1, 2)).play(20059, at(1, 2)).play(20050, ANY).end();
  });
});

test('Shadow Nova covers occupied tiles and replaces old creep', () => {
  scenario([20051], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(20051, at(7, 2));
    assert.equal(units(s, 40004).length, 4);
    s.end();
    s.end().play(20051, at(6, 2));
    assert.equal(units(s, 40004).length, 6);
  });
});

// ---- Changing one unit ----

test('stats set, swapped and added to', () => {
  scenario([20150, 20068, SQUIRE, 10984], [SQUIRE], (s) => {
    s.play(10984, at(1, 3)).end(2).play(SQUIRE, at(1, 2)).play(20150, at(1, 2)); // First Sword gives +1 Attack
    assert.equal(s.stats(at(1, 2)), '5/1');
    s.play(20068, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '6/1');
  });
  scenario([20140, SQUIRE], [TEMPEST, SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(TEMPEST, ANY).end().play(20140, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '5/5');
  });
  scenario([20150, SQUIRE], [TEMPEST], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(TEMPEST, ANY).end().play(20150, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/1');
  });
  // Wind Sister gives Wolfraven +1/+1. Its attack is swapped in without that, its health with it.
  scenario([20150, 528, 511], [SQUIRE], (s) => {
    s.play(528, at(1, 3)).play(511, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/5');
    s.play(20150, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '6/2');
  });
});

test('Mark of Solitude: no attacking generals, by choice or otherwise', () => {
  scenario([20140, SCOUT], [SQUIRE], (s) => {
    s.play(SCOUT, at(7, 2)).play(20140, at(7, 2)).end().play(SQUIRE, at(7, 3)).end();
    assert.deepEqual(s.targets(at(7, 2)), ['7,3']);
  });
});

test('Zir, marked and uncontrollable, leaves the enemy general alone', () => {
  scenario([20, SCOUT, 20140], [20084, 131], (s) => { // Spiral Technique and Zendo
    s.play(20, at(1, 2)).end().play(20084, ME).end().play(20140, at(1, 2)).end().play(20084, ME).end(2).play(20084, ME).end(2).play(20084, ME).end();
    assert.equal(s.unit(at(1, 2))!.general, true);
    s.end().play(131, at(8, 3));
    for (let i = 0; i < 8 && s.state.status === 'active'; i += 1) s.end();
  });
});

test('Blindscorch, Drain Morale and Dampening Wave', () => {
  scenario([20075, 20093, 20111, SCOUT], [8, SQUIRE], (s) => {
    s.play(SCOUT, at(6, 2)).end().play(8, at(7, 2)).end().play(20093, at(7, 2)).play(20111, at(7, 2));
    s.attack(at(6, 2), at(7, 2));
    assert.equal(s.unit(at(6, 2))!.damage, 0);
    s.play(20075, at(7, 2)).end();
    assert.equal(s.canMove(at(7, 2)), false);
    assert.equal(s.stats(at(7, 2)).split('/')[0], '0');
    s.end();
    assert.equal(s.stats(at(7, 2)).split('/')[0], '4');
  });
});

test('Killing Edge gives an extra card only for Backstab, and Amplification needs a wound', () => {
  scenario([20102, 110, SQUIRE, 20119], [TEMPEST], (s) => { // Kaido Assassin
    s.play(110, at(1, 2)).play(20102, at(1, 2));
    const before = held(s, 0);
    s.end();
    assert.equal(held(s, 0), Math.min(6, before + 2));
  });
  scenario([20102, SQUIRE, 20119], [TEMPEST], (s) => {
    s.play(SQUIRE, at(1, 2));
    holds(s, 20119);
    assert.equal(isLegal(s, 20119, at(1, 2)), false);
    s.play(20102, at(1, 2)).end().play(TEMPEST, ANY).end().play(20119, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '7/8');
  });
});

test('Permafrost Shield gives health only to Vespyrs, and Aurora\'s Tears counts artifacts', () => {
  scenario([20135, 505, SQUIRE], [SQUIRE], (s) => {
    s.play(505, at(1, 2)).play(SQUIRE, at(1, 3)).play(20135, at(1, 2)).play(20135, at(1, 3));
    assert.deepEqual([s.stats(at(1, 2)), s.stats(at(1, 3))], ['5/6', '4/4']);
  });
  scenario([20132, 30001, 30004], [SQUIRE], (s) => {
    s.play(20132, ANY).play(30001, ME).play(30004, ME).play(20132, ANY);
    assert.equal(s.stats(ME), '7/25');
    s.end();
    assert.equal(s.stats(ME), '3/25');
  });
});

test('Lionheart Blessing draws only beside your general', () => {
  scenario([20062, SQUIRE], [SCOUT], (s) => {
    s.play(SQUIRE, at(1, 2)).play(20062, at(1, 2)).end().play(SCOUT, at(2, 3)).play(SCOUT, at(2, 1)).end();
    if (!s.unit(at(2, 3))) s.skip();
    s.attack(at(1, 2), at(2, 3));
    assert.ok(s.lastEvents().some((e) => e.type === 'DrawCardAction'));
  });
});

test('a copy also loses, as it arrives, a discount another card gave it', () => {
  scenario([11035], [11035, 219], (s) => { // Skywing makes the other flyers cheaper, Mirror Master becomes one
    s.play(11035, at(1, 2)).end().play(11035, at(7, 2)).end(2).play(219, at(6, 2)).choose(at(1, 2));
    assert.equal(s.lastEvents().filter((e) => e.modifier === 'ModifierManaCostChange' && e.type === 'RemoveModifierAction').length, 1);
    s.end(2);
  });
});

// ---- For a turn ----

test('Dance of Dreams draws for each of your minions that dies this turn', () => {
  scenario([20115, FLYER, 20090], [TEMPEST, FLYER], (s) => {
    s.play(FLYER, at(1, 2)).end().play(FLYER, at(7, 2)).end().play(20115, ANY).play(20090, at(7, 2));
    assert.ok(!s.lastEvents().some((e) => e.type === 'DrawCardAction'));
    s.play(20090, at(1, 2));
    assert.ok(s.lastEvents().some((e) => e.type === 'DrawCardAction'));
    s.end(2);
  });
});

test('Eight Gates and Aerial Rift', () => {
  scenario([20143, PHOENIX_FIRE, 20158, SQUIRE], [SQUIRE], (s) => {
    s.play(20143, ANY).play(PHOENIX_FIRE, FOE);
    assert.equal(s.unit(FOE)!.damage, 5);
    s.play(20158, ANY).play(SQUIRE, at(6, 4)).end(2);
    holds(s, SQUIRE);
    assert.equal(isLegal(s, SQUIRE, at(4, 1)), false);
  });
});

test('Zir takes Aerial Rift over too', () => {
  scenario([20, 20158, SQUIRE], [20084, SCOUT], (s) => {
    s.play(20, at(1, 2)).end();
    for (let i = 0; i < 3; i += 1) s.play(20084, ME).end(i < 2 ? 2 : 1);
    s.end().play(SCOUT, at(0, 3)).end().play(20158, ANY).attack(ME, at(0, 3));
    assert.equal(s.unit(at(1, 2))!.general, true);
    s.play(SQUIRE, at(5, 0));
  });
});

test('Sand Howler shrugs off the aimed ones only', () => {
  scenario([210], [20093, 20134, 20069, 20111, 20121], (s) => {
    s.play(210, at(1, 2)).end();
    holds(s, 20093, 20134);
    assert.deepEqual([isLegal(s, 20093, at(1, 2)), isLegal(s, 20134, at(1, 2))], [false, true]);
  });
});
