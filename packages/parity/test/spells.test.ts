import test from 'node:test';
import assert from 'node:assert/strict';
import { Pair } from '../src/compare.ts';
import { at, scenario } from './scenario.ts';

const SQUIRE = 14; // 1/4, no abilities
const HEARTSEEKER = 108; // 1/1 Ranged
const PULVERIZER = 19026; // 1/4 Provoke
const ENSLAVE = 20028;
const EGG = 411;
const RIPPER = 442; // what Magmar eggs hatch into
const KNIGHT = 43; // 1/2 Zeal: Provoke
const HUSK = 346;
const WRAITHLING = 315;
const RAKUSHI = 142; // hidden: 2 damage to the next enemy minion
const CREEP = 40004;
const SPIRAL_TECHNIQUE = 20084; // 8 damage to anything
const TRUE_STRIKE = 20066; // 2 damage to a minion
const SUN_BLOOM = 20064; // dispels 2x2
const BEAM_SHOCK = 20109; // stuns an enemy
const FLASH_FREEZE = 20139; // stuns any minion, then 1 damage
const TREMOR = 20114; // stuns 2x2
const DAEMONIC_LURE = 20049; // 1 damage, then teleport it anywhere
const NUMB = 20138; // moves an enemy 1 tile
const ELEMENTAL_FURY = 20137; // +2 attack, no damage this turn
const WAR_SURGE = 20047;
const INNER_OASIS = 20153;
const DARK_TRANSFORMATION = 20061;
const ABYSSIAN_STRENGTH = 20089; // Wraithlings only
const ASTRAL_PHASING = 20076; // Flying, +0/+5

// Player 1's Bloodbound Spell is ready after four turns, player 2's after five.

test('shadow creep: left by a scarred minion, hurts enemies, stacks no higher than one per tile', () => {
  scenario([HEARTSEEKER, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(HEARTSEEKER, at(1, 2)).play(HEARTSEEKER, at(1, 3)).end(4);
    s.spell(at(1, 2)); // dies at once
    assert.equal(s.tile(at(1, 2))?.id, CREEP);
    assert.equal(s.tile(at(1, 2))?.owner, 0);
    s.move(at(1, 3), at(1, 2)).end(4);
    assert.equal(s.unit(at(1, 2))?.damage, 0, 'your own creep is harmless');
    const first = s.tile(at(1, 2));
    s.spell(at(1, 2));
    assert.notEqual(s.tile(at(1, 2))?.index, first?.index, 'new creep replaces old');
    s.end();
    s.play(SQUIRE, at(7, 2)).end(2).move(at(7, 2), at(5, 2)).end(2).move(at(5, 2), at(3, 2)).end(2);
    s.move(at(3, 2), at(1, 2)).end();
    assert.equal(s.unit(at(1, 2))?.damage, 0, 'not yet: it hurts as its owner\'s turn ends');
    s.end();
    assert.equal(s.unit(at(1, 2))?.damage, 1);
  }, [323, 101]);
});

test('dispelling shadow creep or a mana tile destroys it', () => {
  scenario([HEARTSEEKER, SUN_BLOOM], [SQUIRE], (s) => {
    s.play(HEARTSEEKER, at(1, 2)).end(4);
    s.spell(at(1, 2)).play(SUN_BLOOM, at(1, 1));
    assert.equal(s.tile(at(1, 2)), undefined);
    assert.ok(s.tile(at(4, 0)));
    s.end(2).play(SUN_BLOOM, at(3, 0));
    assert.equal(s.tile(at(4, 0)), undefined);
  }, [323, 101]);
});

test('cancelling a follow-up with shadow creep in play', () => {
  scenario([HEARTSEEKER, NUMB], [SQUIRE], (s) => {
    s.play(HEARTSEEKER, at(1, 2)).end(4).spell(at(1, 2)).end(2);
    for (let i = 0; i < 2; i += 1) s.play(NUMB, at(8, 2)).do({ type: 'cancelFollowup' });
    s.play(NUMB, at(8, 2)).end(3);
  }, [323, 101]);
});

test('a scar outlasts neither the turn nor a change of sides', () => {
  scenario([SQUIRE, TRUE_STRIKE, ENSLAVE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(4);
    s.spell(at(1, 2)).end(2).play(TRUE_STRIKE, at(1, 2)).play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.tile(at(1, 2)), undefined);
  }, [323, 101]);
  scenario([TRUE_STRIKE, ENSLAVE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end(2).move(at(7, 2), at(5, 2)).end(2).move(at(5, 2), at(3, 2)).end(2);
    s.move(at(3, 2), at(1, 2)).end();
    s.spell(at(1, 2)).play(ENSLAVE, at(1, 2)).end(2).play(TRUE_STRIKE, at(1, 2));
    s.play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
  }, [323, 101]);
});

test('eggs hatch at the end of the next enemy turn, ready to act, and can be reborn', () => {
  scenario([SQUIRE, TRUE_STRIKE], [SQUIRE], (s) => {
    s.end(4).spell(at(1, 2));
    assert.equal(s.unit(at(1, 2))?.id, EGG);
    s.end();
    assert.equal(s.unit(at(1, 2))?.id, EGG);
    s.end();
    assert.equal(s.unit(at(1, 2))?.id, RIPPER);
    assert.ok(s.canMove(at(1, 2)));
    s.play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.unit(at(1, 2))?.id, EGG, 'Rebirth');
    s.play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
  }, [449, 101]);
});

test('no egg where something else is about to appear', () => {
  scenario([DARK_TRANSFORMATION], [RIPPER], (s) => {
    s.end().play(RIPPER, at(7, 2)).end().play(DARK_TRANSFORMATION, at(7, 2));
    assert.equal(s.unit(at(7, 2))?.id, WRAITHLING);
  });
});

test('a stolen egg hatches for the thief, and a dispelled one never does', () => {
  scenario([SQUIRE], [ENSLAVE, SUN_BLOOM], (s) => {
    s.end(3).move(at(8, 2), at(6, 2)).end(2).move(at(6, 2), at(4, 2)).end();
    s.spell(at(1, 2)).end();
    s.move(at(4, 2), at(2, 2)).play(ENSLAVE, at(1, 2)).end();
    assert.equal(s.unit(at(1, 2))?.id, EGG);
    s.end();
    assert.equal(s.unit(at(1, 2))?.id, RIPPER);
    assert.equal(s.unit(at(1, 2))?.owner, 1);
    s.end().spell(at(0, 1)).end();
    s.play(SUN_BLOOM, at(0, 0)).end(4);
    assert.equal(s.unit(at(0, 1))?.id, EGG);
  }, [449, 101]);
});

test('Zeal works only beside your general', () => {
  scenario([SQUIRE], [PULVERIZER, ENSLAVE], (s) => {
    s.end(3).move(at(8, 2), at(6, 2)).end(1);
    s.spell(at(5, 0));
    assert.equal(s.unit(at(1, 2))?.id, KNIGHT);
    s.end().move(at(6, 2), at(4, 2)).end(2).move(at(4, 2), at(2, 2));
    assert.equal(s.canMove(at(2, 2)), false);
    s.end().move(at(0, 2), at(0, 4)).end();
    assert.ok(s.canMove(at(2, 2)), 'the general walked away');
    s.play(ENSLAVE, at(1, 2)).end().move(at(0, 4), at(0, 3));
    s.end();
  }, [51, 101]);
});

test('stuns last through the victim\'s next turn, whoever\'s turn it was', () => {
  scenario([BEAM_SHOCK, SQUIRE, FLASH_FREEZE], [SQUIRE], (s) => {
    s.play(BEAM_SHOCK, at(8, 2)).end();
    assert.equal(s.canMove(at(8, 2)), false);
    assert.deepEqual(s.targets(at(8, 2)), []);
    s.end(2);
    assert.ok(s.canMove(at(8, 2)));
  });
  scenario([SQUIRE, FLASH_FREEZE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2).play(FLASH_FREEZE, at(1, 2)).end(2);
    assert.equal(s.canMove(at(1, 2)), false, 'stunning your own unit costs it a turn too');
    s.end(2);
    assert.ok(s.canMove(at(1, 2)));
  });
});

test('Tremor and Sun Bloom need a whole square on the board', () => {
  scenario([TREMOR, SUN_BLOOM], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).end();
    const aimable = (id: number) => s.pair.legal().flatMap((c) => (
      c.type === 'play' && s.state.cards[s.state.players[0].hand[c.hand]!]!.id === id ? [`${c.at.x},${c.at.y}`] : []));
    for (const id of [TREMOR, SUN_BLOOM]) {
      assert.ok(!aimable(id).includes('8,2'));
      assert.ok(!aimable(id).includes('2,4'));
    }
    s.play(TREMOR, at(7, 2)).end();
    assert.equal(s.canMove(at(7, 2)), false);
    assert.equal(s.canMove(at(7, 3)), false);
    assert.ok(s.canMove(at(8, 2)), 'generals are spared');
  });
});

test('Sun Bloom dispels tile by tile', () => {
  scenario([SUN_BLOOM, ASTRAL_PHASING, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 1)).play(SQUIRE, at(0, 1)).end(2);
    s.play(ASTRAL_PHASING, at(1, 2)).play(ASTRAL_PHASING, at(0, 1)).end(2).play(SUN_BLOOM, at(0, 1));
    assert.deepEqual([at(1, 2), at(0, 1)].map((p) => s.stats(p)), ['1/4', '1/4']);
  });
});

test('Kinetic Surge buffs what you summoned this turn, before and after', () => {
  scenario([SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 3)).end(4);
    s.play(SQUIRE, at(1, 1)).spell(at(5, 0)).play(SQUIRE, at(1, 2));
    assert.deepEqual([at(1, 3), at(1, 1), at(1, 2)].map((p) => s.stats(p)), ['1/4', '2/5', '2/5']);
    s.end(2).play(SQUIRE, at(0, 1));
    assert.equal(s.stats(at(0, 1)), '1/4');
  }, [527, 101]);
});

test('Kinetic Surge ignores enemy units, and units that turned into something else', () => {
  scenario([SQUIRE, TRUE_STRIKE], [RIPPER], (s) => {
    s.end().play(RIPPER, at(7, 2)).end(3).spell(at(5, 0)).play(TRUE_STRIKE, at(7, 2));
    assert.equal(s.unit(at(7, 2))?.id, EGG);
    assert.equal(s.stats(at(7, 2)), '0/1');
  }, [527, 101]);
  scenario([SQUIRE, ENSLAVE], [RAKUSHI], (s) => {
    s.end().move(at(8, 2), at(6, 2)).end(2).move(at(6, 2), at(4, 2)).end(2);
    s.move(at(4, 2), at(2, 2)).play(RAKUSHI, at(1, 3)).end();
    s.play(SQUIRE, at(0, 1)).play(ENSLAVE, at(1, 3)).spell(at(5, 0));
    assert.deepEqual([s.stats(at(0, 1)), s.unit(at(1, 3))?.owner], ['2/3', 0]);
    assert.ok(!s.unit(at(1, 3))!.modifiers.some((m) => m.type === 'Modifier'));
  }, [527, 101]);
});

test('Shadowspawn fills two different tiles, and one if only one is free', () => {
  scenario([SQUIRE], [SQUIRE], (s) => {
    const around = () => [at(0, 1), at(0, 3), at(1, 1), at(1, 2), at(1, 3)].map((p) => s.unit(p)?.id);
    const spawned = () => around().filter((id) => id === WRAITHLING).length;
    s.end(4).spell(at(5, 0));
    assert.equal(spawned(), 2);
    s.end(4).spell(at(5, 0));
    assert.equal(spawned(), 4);
    s.end(4).spell(at(5, 0));
    assert.equal(spawned(), 5);
  }, [301, 101]);
});

test('player 2\'s King\'s Guard appears on the other side', () => {
  scenario([SQUIRE], [SQUIRE], (s) => {
    s.end(5).spell(at(0, 0));
    assert.equal(s.unit(at(7, 2))?.id, KNIGHT);
  }, [1, 51]);
});

test('Seeking Eye: an opponent without cards left is hurt', () => {
  const small = (general: number) => [general, ...Array<number>(9).fill(SQUIRE)];
  const pair = new Pair({ decks: [[418, ...Array<number>(39).fill(SQUIRE)], small(101)], seed: 1, startingMana: 9 });
  pair.apply({ type: 'mulligan', player: 1, indices: [] });
  pair.apply({ type: 'mulligan', player: 2, indices: [] });
  const health = () => Object.values(pair.state.cards).filter((c) => c.general).map((c) => c.damage);
  while (pair.state.turn < 8 || pair.state.current !== 0) {
    const play = pair.legal().find((c) => c.type === 'play');
    pair.apply(play ?? { type: 'endTurn' });
    if (play) pair.apply({ type: 'endTurn' });
  }
  const before = health();
  pair.apply({ type: 'spell', at: at(5, 0) });
  assert.equal(pair.mismatch, null);
  assert.equal(health()[0], before[0]);
  assert.ok(health()[1]! > before[1]!);
});

test('Blink: up to two tiles, and cancelling gives the spell back', () => {
  scenario([SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(4).spell(at(1, 2));
    assert.ok(s.choices('followup').includes('3,2'));
    assert.ok(!s.choices('followup').includes('3,3'), 'diagonals count as two');
    s.do({ type: 'cancelFollowup' });
    assert.ok(s.state.players[0].spellActive);
    s.spell(at(1, 2)).choose(at(3, 2));
    assert.equal(s.unit(at(3, 2))?.id, SQUIRE);
    assert.equal(s.state.players[0].spellActive, false);
  }, [101, 1]);
});

test('a lure that kills its target leaves nothing to move', () => {
  scenario([DAEMONIC_LURE], [HEARTSEEKER, SQUIRE], (s) => {
    s.end().play(HEARTSEEKER, at(7, 2)).play(SQUIRE, at(7, 3)).end();
    s.play(DAEMONIC_LURE, at(7, 2));
    assert.deepEqual(s.choices('followup'), []);
    assert.equal(s.unit(at(7, 2)), undefined);
    s.play(DAEMONIC_LURE, at(7, 3)).choose(at(1, 2));
    assert.equal(s.unit(at(1, 2))?.damage, 1);
  });
});

test('Sacrifice: a Husk beside the tile, unless it kills you first', () => {
  scenario([SQUIRE, SPIRAL_TECHNIQUE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(4).spell(at(1, 2)).choose(at(2, 3));
    assert.equal(s.unit(at(2, 3))?.id, HUSK);
  }, [355, 101]);
  scenario([SPIRAL_TECHNIQUE, SPIRAL_TECHNIQUE, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2);
    for (let i = 0; i < 3; i += 1) s.play(SPIRAL_TECHNIQUE, at(0, 2)).end(2);
    s.spell(at(1, 2)).choose(at(2, 2));
    assert.equal(s.state.status, 'over');
    assert.ok(s.state.players[1].winner);
  }, [355, 101]);
});

test('Five Arts gives a sword that cannot be replaced', () => {
  scenario([SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 1)).play(SQUIRE, at(1, 3)).end(4).spell(at(5, 0)); // room in hand
    const slot = s.state.players[0].hand.findIndex((i) => i !== null && s.state.cards[i]!.id !== SQUIRE);
    assert.notEqual(slot, -1);
    assert.ok(!s.pair.legal().some((c) => c.type === 'replace' && c.hand === slot));
    assert.ok(s.pair.legal().some((c) => c.type === 'replace'));
  }, [152, 101]);
});

test('Elemental Fury: no damage this turn', () => {
  scenario([ELEMENTAL_FURY, SQUIRE, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2).play(ELEMENTAL_FURY, at(1, 2)).play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/4');
    s.end(2).play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/2');
  });
});

test('spells over a group: units only once, minions only, one card drawn', () => {
  scenario([SQUIRE, WAR_SURGE, INNER_OASIS], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 1)).end(2);
    const cards = () => s.state.players[0].hand.filter((i) => i !== null).length;
    const before = cards();
    s.play(INNER_OASIS, at(5, 0));
    assert.equal(cards(), before, 'one played, one drawn');
    assert.deepEqual([s.stats(at(1, 2)), s.stats(at(1, 1)), s.stats(at(0, 2))], ['1/7', '1/7', '2/25']);
  });
});

test('Dark Transformation leaves a Wraithling of yours, which Abyssian Strength accepts', () => {
  scenario([DARK_TRANSFORMATION, ABYSSIAN_STRENGTH], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(DARK_TRANSFORMATION, at(7, 2));
    assert.equal(s.unit(at(7, 2))?.owner, 0);
    s.end(2).play(ABYSSIAN_STRENGTH, at(7, 2));
    assert.equal(s.stats(at(7, 2)), '5/5');
  });
});

test('a keyword given twice works once, and losing one copy keeps the other', () => {
  scenario([ASTRAL_PHASING, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2).play(ASTRAL_PHASING, at(1, 2)).end(2).play(ASTRAL_PHASING, at(1, 2));
    const flying = s.unit(at(1, 2))!.modifiers.filter((m) => m.type === 'ModifierFlying').map((m) => m.active);
    assert.deepEqual(flying, [true, false]);
    assert.equal(s.stats(at(1, 2)), '1/14');
    s.move(at(1, 2), at(6, 4));
  });
});

test('Backstab adds its bonus before a Bluetip Scorpion doubles the damage', () => {
  const SCORPION = 19029; // 3/1, double damage to minions
  const BACKSTAB_SWORD = 20310;
  scenario([SCORPION, BACKSTAB_SWORD], [RIPPER, PULVERIZER], (s) => {
    s.play(SCORPION, at(0, 1)).play(SCORPION, at(1, 1)).end(2);
    s.play(BACKSTAB_SWORD, at(0, 1)).attack(at(0, 1), at(1, 1));
    assert.equal(s.lastEvents().find((e) => e.type === 'AttackAction')?.damage, 10);
  });
});
