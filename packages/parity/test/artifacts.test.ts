import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario, type Scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4, no abilities
const HEARTSEEKER = CARD.Heartseeker; // 1/1 Ranged
const SEER = CARD.SapphireSeer; // 2/2 Forcefield
const WRAITHLING = CARD.Wraithling;
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage to anything
const TRUE_STRIKE = CARD.TrueStrike; // 2 damage to a minion
const SUN_BLOOM = CARD.SunBloom; // dispels 2x2
const WAR_SURGE = CARD.WarSurge; // +1/+1 to all your minions
const MESMERIZE = CARD.Mesmerize; // moves an enemy 1 tile
const GLAIVES = CARD.SkywindGlaives; // nearby friendly minions +2 attack
const GRIMWAR = CARD.SoulGrimwar; // +2 attack whenever another unit dies
const BRACERS = CARD.SunstoneBracers; // +1 attack
const HORN = CARD.HornOfTheForsaken; // Wraithling whenever the general deals damage
const CYCLONE_MASK = CARD.CycloneMask; // Ranged
const BLOODRAGE_MASK = CARD.BloodrageMask; // 1 damage to the enemy general per spell
const HEXBLADE = CARD.Hexblade; // +3 attack, damaged minions drop to 1 attack
const SPECTRAL_BLADE = CARD.SpectralBlade; // +2 attack, heal 2 per kill
const COLDBITER = CARD.Coldbiter; // 2 damage to nearby enemy minions each turn
const TWIN_FANG = CARD.TwinFang; // +2 attack whenever your side is damaged
const REGALIA = CARD.ArclyteRegalia; // +2 attack, absorb 2 of the first damage each turn
const WINTERBLADE = CARD.Winterblade; // +2 attack, stuns damaged minions

const ME = at(0, 2);
const FOE = at(8, 2);
const worn = (s: Scenario, p = ME) => s.unit(p)!.modifiers.filter((m) => m.durability !== undefined);
const wraithlings = (s: Scenario) => s.state.board.filter((i) => s.state.cards[i]!.id === WRAITHLING).length;

test('an artifact breaks on the third hit, however hard, taking all it gave', () => {
  scenario([REGALIA, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(REGALIA, at(5, 4)).play(PHOENIX_FIRE, ME).end(2); // 1 of 3 gets through
    assert.deepEqual([s.stats(ME), ...worn(s).map((m) => m.durability)], ['4/24', 2, 2]);
    s.play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME);
    assert.deepEqual([s.stats(ME), worn(s).length], ['2/20', 0]);
  });
});

test('a hit that is absorbed completely does no wear, and absorbing renews every turn', () => {
  scenario([REGALIA, SQUIRE], [SQUIRE], (s) => {
    s.play(REGALIA, at(5, 4)).play(SQUIRE, at(1, 2)).play(SQUIRE, at(0, 1)).end(2);
    s.attack(at(1, 2), ME);
    assert.deepEqual([s.unit(ME)!.damage, worn(s)[0]!.durability], [0, 3]);
    s.attack(at(0, 1), ME);
    assert.deepEqual([s.unit(ME)!.damage, worn(s)[0]!.durability], [1, 2]);
    s.end();
    assert.ok(!worn(s)[1]!.used);
  });
});

test('fatigue ignores absorption', () => {
  scenario([REGALIA], [SQUIRE], (s) => {
    let before = 0;
    while (s.state.players[0].deck.length > 0) s.end();
    s.end(s.state.current);
    s.play(REGALIA, at(5, 4));
    before = s.unit(ME)!.damage;
    s.end();
    assert.equal(s.unit(ME)!.damage, before + 2);
  });
});

test('a fourth artifact replaces the oldest, and only that one', () => {
  scenario([BRACERS, REGALIA], [SQUIRE], (s) => {
    s.play(REGALIA, at(5, 4)).play(BRACERS, at(5, 4)).play(BRACERS, at(5, 4)).end(2);
    assert.equal(worn(s).length, 4, 'three artifacts, four abilities');
    s.play(BRACERS, at(5, 4));
    assert.deepEqual([s.stats(ME), worn(s).length], ['5/25', 3]);
  });
});

test('artifacts and what they built up survive a dispel, but the gains go with the artifact', () => {
  scenario([GRIMWAR, PHOENIX_FIRE, SUN_BLOOM, PHOENIX_FIRE, HEARTSEEKER], [SQUIRE], (s) => {
    s.play(GRIMWAR, at(5, 4)).play(HEARTSEEKER, at(1, 1)).end(2).play(PHOENIX_FIRE, at(1, 1));
    assert.equal(s.stats(ME), '4/25');
    s.end(2).play(SUN_BLOOM, ME);
    assert.equal(s.stats(ME), '4/25');
    for (let i = 0; i < 3; i += 1) s.end(2).play(PHOENIX_FIRE, ME);
    assert.equal(s.stats(ME), '2/16');
  });
});

test('several Horns share out the free tiles', () => {
  const surrounded = (free: number, horns: number, expected: number) => scenario([HORN, SQUIRE], [SQUIRE], (s) => {
    const around = [at(1, 2), at(0, 1), at(0, 3), at(1, 1), at(1, 3)].slice(free);
    for (let i = 0; i < horns; i += 1) s.play(HORN, at(5, 4)).end(2);
    for (const p of around) s.play(SQUIRE, p).end(2);
    s.attack(ME, at(1, 3));
    assert.equal(wraithlings(s), expected);
  });
  surrounded(0, 1, 0);
  surrounded(1, 2, 1);
  surrounded(1, 3, 1);
  surrounded(2, 3, 2);
  surrounded(3, 3, 3);
  surrounded(4, 2, 2);
});

test('Horn counts counterattacks', () => {
  scenario([HORN, SQUIRE], [SQUIRE], (s) => {
    s.play(HORN, at(5, 4)).end(2).play(SQUIRE, at(1, 2)).end(2).attack(at(1, 2), ME);
    assert.equal(wraithlings(s), 1);
  });
});

test('Horn counts any damage its wearer does, but not a blow that a Forcefield stops', () => {
  scenario([HORN, BLOODRAGE_MASK, TRUE_STRIKE, SEER], [SQUIRE], (s) => {
    s.play(HORN, at(5, 4)).play(SEER, at(1, 2)).end(2).attack(ME, at(1, 2));
    assert.equal(wraithlings(s), 0);
    s.play(BLOODRAGE_MASK, at(5, 4)).play(TRUE_STRIKE, at(1, 2));
    assert.equal(wraithlings(s), 1);
  });
});

test('Soul Grimwar does not count tiles', () => {
  scenario([GRIMWAR, SUN_BLOOM], [SQUIRE], (s) => {
    s.play(GRIMWAR, at(5, 4)).end(2).play(SUN_BLOOM, at(3, 0));
    assert.equal(s.tile(at(4, 0)), undefined);
    assert.equal(s.stats(ME), '2/25');
  });
});

/** Walks a Squire of the opponent's from their side to x = 1 or 2, ending on player 1's turn. */
function approach(s: Scenario, count = 1): void {
  s.end();
  for (let i = 0; i < count; i += 1) s.play(SQUIRE, at(7, 1 + i));
  for (let x = 7; x > 1; x -= 2) {
    s.end(2);
    for (let i = 0; i < count; i += 1) s.move(at(x, 1 + i), at(x - 2, 1 + i));
  }
  s.end();
}

test('Hexblade: attack is set to 1 once, and can be raised again', () => {
  scenario([HEXBLADE, SQUIRE, MESMERIZE], [SQUIRE, WAR_SURGE], (s) => {
    approach(s);
    s.end().play(WAR_SURGE, at(5, 4)).play(WAR_SURGE, at(5, 4)).end();
    assert.equal(s.stats(at(1, 1)), '3/6');
    s.play(HEXBLADE, at(5, 4)).attack(ME, at(1, 1));
    assert.equal(s.stats(at(1, 1)), '1/1');
    s.end().play(WAR_SURGE, at(5, 4));
    assert.equal(s.stats(at(1, 1)), '2/2');
  });
});

test('Hexblade and Winterblade leave your own minions alone', () => {
  scenario([HEXBLADE, WINTERBLADE, WAR_SURGE, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2).play(WAR_SURGE, at(5, 4)).play(WINTERBLADE, at(5, 4)).end(2);
    s.attack(ME, at(1, 2)); // 4 damage of 5
    assert.equal(s.stats(at(1, 2)), '2/1');
    assert.ok(s.canMove(at(1, 2)));
  });
});

test('Winterblade stuns what its wearer damages, generals excepted', () => {
  scenario([WINTERBLADE, CYCLONE_MASK], [SQUIRE, WAR_SURGE], (s) => {
    approach(s);
    s.end().play(WAR_SURGE, at(5, 4)).end();
    s.play(WINTERBLADE, at(5, 4)).attack(ME, at(1, 1)).end();
    assert.equal(s.canMove(at(1, 1)), false);
    s.end().play(CYCLONE_MASK, at(5, 4)).attack(ME, FOE).end();
    assert.ok(s.canMove(FOE));
  });
});

test('of two Cyclone Masks one works, and losing it leaves the other', () => {
  scenario([CYCLONE_MASK, BRACERS], [SQUIRE], (s) => {
    s.play(CYCLONE_MASK, at(5, 4)).play(CYCLONE_MASK, at(5, 4)).end(2).play(BRACERS, at(5, 4)).play(BRACERS, at(5, 4));
    assert.deepEqual(worn(s).filter((m) => m.type === 'ModifierRanged').map((m) => m.active), [true]);
    s.attack(ME, FOE);
  });
  scenario([CYCLONE_MASK, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CYCLONE_MASK, at(5, 4)).play(CYCLONE_MASK, at(5, 4)).play(PHOENIX_FIRE, ME);
    assert.deepEqual(worn(s).map((m) => [m.active, m.durability]), [[true, 2], [false, 2]], 'the idle one wears out too');
  });
});

test('Bloodrage Mask counts Bloodbound Spells, but not artifacts or enemy spells', () => {
  scenario([BLOODRAGE_MASK, TRUE_STRIKE, SQUIRE], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(BLOODRAGE_MASK, at(5, 4)).play(SQUIRE, at(1, 2)).end(2).play(BLOODRAGE_MASK, at(5, 4));
    assert.equal(s.unit(FOE)!.damage, 0);
    s.play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.unit(FOE)!.damage, 2);
    s.end().play(PHOENIX_FIRE, at(1, 2)).end();
    assert.equal(s.unit(FOE)!.damage, 2);
    s.spell(at(5, 0));
    assert.equal(s.unit(FOE)!.damage, 4);
  }, [CARD.VaathTheImmortal, CARD.KaleosXaan]);
});

test('Coldbiter: at the end of your turn only, sparing generals and friends', () => {
  scenario([COLDBITER, SQUIRE], [SQUIRE], (s) => {
    approach(s, 2);
    s.play(COLDBITER, at(5, 4)).play(SQUIRE, at(0, 1)).end();
    assert.deepEqual([at(1, 1), at(1, 2), at(0, 1)].map((p) => s.unit(p)!.damage), [2, 2, 0]);
    s.end();
    assert.equal(s.unit(at(1, 1))!.damage, 2);
  });
});

test('Twin Fang grows with every hit on your side, once the dust settles', () => {
  scenario([TWIN_FANG, SQUIRE], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.play(TWIN_FANG, at(5, 4)).play(SQUIRE, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, FOE).end();
    assert.equal(s.stats(ME), '4/25');
    s.attack(ME, at(1, 2)); // the attack deals 4, not more
    assert.equal(s.lastEvents().find((e) => e.type === 'AttackAction' && !e.parent)?.damage, 4);
  });
});

test('Spectral Blade heals for enemies its wearer kills', () => {
  scenario([SPECTRAL_BLADE, PHOENIX_FIRE, SQUIRE], [SQUIRE], (s) => {
    s.play(PHOENIX_FIRE, ME).play(SQUIRE, at(0, 3));
    approach(s);
    s.play(SPECTRAL_BLADE, at(5, 4)).attack(ME, at(0, 3)).end(2);
    assert.equal(s.unit(at(0, 3)), undefined);
    assert.equal(s.unit(ME)!.damage, 4, 'nothing for your own');
    s.attack(ME, at(1, 1));
    assert.equal(s.unit(at(1, 1)), undefined);
    assert.equal(s.unit(ME)!.damage, 3, '1 more from the counterattack, then 2 healed');
  });
});

test('Skywind Glaives: friendly minions beside the general, and only there', () => {
  scenario([GLAIVES, SQUIRE], [SQUIRE], (s) => {
    s.play(GLAIVES, at(5, 4)).play(SQUIRE, at(1, 2)).end(2);
    assert.deepEqual([s.stats(at(1, 2)), s.stats(ME)], ['3/4', '2/25']);
    s.move(at(1, 2), at(2, 2));
    assert.equal(s.stats(at(2, 2)), '1/4');
  });
});

test('artifacts survive a cancelled follow-up with their wear and used absorption', () => {
  scenario([REGALIA, PHOENIX_FIRE, MESMERIZE], [SQUIRE], (s) => {
    s.play(REGALIA, at(5, 4)).play(PHOENIX_FIRE, ME).end(2).play(PHOENIX_FIRE, ME);
    s.play(MESMERIZE, FOE).do({ type: 'cancelFollowup' });
    assert.deepEqual(worn(s).map((m) => m.durability), [1, 1]);
    assert.ok(worn(s)[1]!.used);
    s.play(MESMERIZE, FOE).choose(at(7, 2));
  });
});
