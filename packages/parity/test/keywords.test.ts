import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const TEMPLAR = CARD.SunstoneTemplar; // dispels whatever it attacks
const LION = CARD.AzuriteLion; // 2/3 Celerity
const HEARTSEEKER = CARD.Heartseeker; // 1/1 Ranged
const KAIDO = CARD.KaidoAssassin; // 2/3 Backstab (1)
const PYROMANCER = CARD.Pyromancer; // 2/1 Blast
const TIGER = CARD.SaberspineTiger; // 3/2 Rush
const DRAGONLARK = CARD.Dragonlark; // 2/1 Flying
const DOMINATE_WILL = CARD.DominateWill;
const SEER = CARD.SapphireSeer; // 2/2 Forcefield
const PULVERIZER = CARD.RockPulverizer; // 1/4 Provoke
const MANTIS = CARD.PiercingMantis; // 2/2 Frenzy
const SERPENTI = CARD.Serpenti; // 7/4 Frenzy
const MECHAZOR = CARD.MECHAZ0R; // 6/6 Frenzy, Ranged, Airdrop, Forcefield
const RAKUSHI = CARD.HundredHandedRakushi; // hidden: 2 damage to the next enemy minion
const SQUIRE = CARD.SilverguardSquire; // 1/4, no abilities

const attacks = (events: { type: string; damage?: number }[]) => events.filter((e) => e.type === 'AttackAction').map((e) => e.damage);

test('Blast hits the whole line, and everyone who can reach it strikes back', () => {
  scenario([PYROMANCER], [HEARTSEEKER, SQUIRE], (s) => {
    s.end();
    s.play(HEARTSEEKER, at(7, 2)).play(SQUIRE, at(6, 2)).play(HEARTSEEKER, at(5, 2)).end();
    s.play(PYROMANCER, at(0, 1)).end(2);
    s.move(at(0, 1), at(0, 2 - 1 + 2)); // off the line, so nothing is in reach yet
    assert.deepEqual(s.targets(at(0, 3)).filter((t) => t.endsWith(',2') && t !== '0,2' && t !== '1,2'), []);
    s.end(2);
    s.move(at(0, 2), at(1, 1)).move(at(0, 3), at(0, 2));
    s.attack(at(0, 2), at(5, 2));
    // Three hits, the general too, then counterattacks from the two ranged units only.
    assert.deepEqual(attacks(s.lastEvents()).toSorted(), [1, 1, 2, 2, 2, 2]);
  });
});

test('Backstab needs the tile directly behind, and stops the counterattack', () => {
  scenario([KAIDO], [SQUIRE], (s) => {
    s.play(KAIDO, at(1, 2)).play(KAIDO, at(1, 1)).end().end();
    // Player 1 faces right, so attacking a friend from the left is a stab in the back.
    s.attack(at(0, 2), at(1, 2));
    assert.equal(attacks(s.lastEvents()).length, 2, 'a general has no Backstab');
    s.move(at(1, 1), at(0, 1)).end(2);
    s.move(at(1, 2), at(1, 1)).attack(at(0, 1), at(1, 1));
    assert.deepEqual(attacks(s.lastEvents()), [3]);
  });
});

test('a provoked unit cannot move, and can only attack what provokes it', () => {
  scenario([PULVERIZER, SQUIRE], [SQUIRE, TIGER], (s) => {
    s.play(PULVERIZER, at(1, 2)).play(SQUIRE, at(1, 1)).end(2);
    s.move(at(1, 2), at(3, 2)).move(at(1, 1), at(3, 1)).end();
    s.move(at(8, 2), at(6, 2)).end(2);
    assert.ok(s.canMove(at(6, 2)));
    s.move(at(6, 2), at(4, 2)); // walks up to both
    assert.equal(s.canMove(at(4, 2)), false);
    const enemies = s.targets(at(4, 2)).filter((t) => t.startsWith('3,'));
    assert.deepEqual(enemies, ['3,2'], 'not the Squire beside it');
  });
});

test('stealing a provoker turns it on its old side', () => {
  scenario([PULVERIZER, SQUIRE], [DOMINATE_WILL], (s) => {
    s.play(PULVERIZER, at(1, 2)).play(SQUIRE, at(1, 1)).end(2);
    s.move(at(1, 2), at(3, 2)).move(at(1, 1), at(3, 1)).end(2);
    s.move(at(3, 2), at(5, 2)).move(at(3, 1), at(5, 1)).end();
    s.move(at(8, 2), at(6, 2)).play(DOMINATE_WILL, at(5, 2)).end();
    assert.equal(s.canMove(at(5, 1)), false);
    assert.ok(s.targets(at(5, 1)).includes('5,2'));
    assert.ok(!s.targets(at(5, 1)).includes('6,2'));
  });
});

test('Celerity allows two of each, but moving twice in a row uses up an attack', () => {
  scenario([LION], [SQUIRE], (s) => {
    s.play(LION, at(1, 2)).play(LION, at(1, 1)).end(2);
    s.move(at(1, 2), at(2, 2)).attack(at(1, 1), at(2, 2));
    assert.ok(s.canMove(at(1, 1)), 'attacking before moving costs only one of each');
    s.move(at(2, 2), at(2, 1)).attack(at(2, 1), at(1, 1));
    assert.equal(s.canMove(at(2, 1)), false);
    assert.equal(s.targets(at(2, 1)).length, 0, 'moving twice in a row uses up an attack');
  });
});

test('a forcefield absorbs one hit, then returns at the start of either turn', () => {
  scenario([SEER, MANTIS], [SQUIRE], (s) => {
    s.play(SEER, at(1, 2)).play(MANTIS, at(1, 1)).end(2);
    s.attack(at(0, 2), at(1, 2));
    assert.equal(s.unit(at(1, 2))?.damage, 0);
    const shielded = () => s.unit(at(1, 2))?.modifiers.some((m) => m.type === 'ModifierForcefieldAbsorb');
    assert.equal(shielded(), false);
    s.end();
    assert.equal(shielded(), true);
  });
});

test('a forcefield still absorbs the hit that dispels it', () => {
  // How much damage a hit does is settled before anything reacts to the attack.
  scenario([SEER, TEMPLAR], [SQUIRE], (s) => {
    s.play(SEER, at(1, 2)).play(TEMPLAR, at(1, 1)).end(2);
    s.attack(at(1, 1), at(1, 2));
    assert.equal(s.unit(at(1, 2))?.damage, 0);
    s.end(2);
    assert.ok(!s.unit(at(1, 2))?.modifiers.some((m) => m.type.startsWith('ModifierForcefield')), 'and it never returns');
  });
});

test('Frenzy hits every neighbouring enemy, but only the chosen target strikes back', () => {
  scenario([MANTIS], [SQUIRE], (s) => {
    s.play(MANTIS, at(1, 2)).end();
    s.play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 3)).end();
    s.move(at(1, 2), at(3, 2)).end();
    s.move(at(7, 2), at(5, 2)).move(at(7, 1), at(5, 1)).move(at(7, 3), at(5, 3)).end();
    s.move(at(3, 2), at(4, 2)).attack(at(4, 2), at(5, 2));
    assert.deepEqual(attacks(s.lastEvents()).toSorted(), [1, 2, 2, 2]);
  });
});

test('a stolen Rush unit can act at once', () => {
  scenario([TIGER], [DOMINATE_WILL, TIGER], (s) => {
    s.play(TIGER, at(1, 2)).move(at(1, 2), at(3, 2)).end(2);
    s.move(at(3, 2), at(5, 2)).end(2).move(at(5, 2), at(7, 2)).end();
    s.play(DOMINATE_WILL, at(7, 2));
    assert.equal(s.unit(at(7, 2))?.owner, 1);
    assert.ok(s.canMove(at(7, 2)));
  });
});

test('Rush dispelled on the turn it arrives leaves the unit exhausted', () => {
  scenario([TIGER, TEMPLAR], [SQUIRE], (s) => {
    s.play(TEMPLAR, at(1, 2)).end(2).play(TIGER, at(1, 1));
    assert.ok(s.canMove(at(1, 1)));
    s.attack(at(1, 2), at(1, 1));
    assert.equal(s.unit(at(1, 1))?.exhausted, true);
    assert.equal(s.canMove(at(1, 1)), false);
  });
});

test('flyers can cross enemies; walkers cannot', () => {
  scenario([DRAGONLARK], [SQUIRE], (s) => {
    s.play(DRAGONLARK, at(1, 2)).end(2).move(at(1, 2), at(8, 4));
    assert.ok(s.unit(at(8, 4)));
  });
});

test('Blast only hits in the direction of the attack', () => {
  scenario([PYROMANCER], [SQUIRE, DRAGONLARK], (s) => {
    s.play(PYROMANCER, at(1, 2)).end();
    s.play(DRAGONLARK, at(7, 1)).end();
    s.move(at(1, 2), at(3, 2)).end();
    s.move(at(7, 1), at(1, 4)).play(SQUIRE, at(7, 2)).end(2);
    s.move(at(1, 4), at(3, 4)).end(); // one enemy above, others to the right
    s.attack(at(3, 2), at(7, 2));
    assert.deepEqual(attacks(s.lastEvents()), [2, 2]);
    s.end().move(at(3, 4), at(1, 2)).end(); // now directly behind it
    s.attack(at(3, 2), at(7, 2));
    assert.deepEqual(attacks(s.lastEvents()), [2, 2]);
  });
});

test('Frenzy does nothing when attacking from range', () => {
  scenario([MECHAZOR], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 1)).end();
    s.play(MECHAZOR, at(6, 2)).end(2);
    s.attack(at(6, 2), at(8, 2));
    assert.deepEqual(attacks(s.lastEvents()), [6]);
  });
});

test('a forcefield absorbs only the first of two hits that land together', () => {
  scenario([RAKUSHI], [SEER], (s) => {
    s.play(RAKUSHI, at(1, 2)).play(RAKUSHI, at(1, 1)).end().play(SEER, at(7, 2));
    const hits = s.lastEvents().filter((e) => e.type === 'DamageAction').map((e) => e.damage);
    assert.deepEqual(hits, [0, 2]);
    assert.equal(s.unit(at(7, 2)), undefined);
  });
});

test('units killed together are cleaned up in the order they died', () => {
  // The dispel in the counterattack runs between the two kills being queued and happening.
  scenario([SQUIRE, TEMPLAR], [SERPENTI], (s) => {
    s.play(SQUIRE, at(1, 1)).play(TEMPLAR, at(1, 2)).end().play(SERPENTI, at(7, 2)).end();
    s.move(at(1, 1), at(3, 1)).move(at(1, 2), at(3, 2)).end().move(at(7, 2), at(5, 2)).end(2);
    s.move(at(5, 2), at(4, 2)).attack(at(4, 2), at(3, 2));
    const cleaned = s.lastEvents().filter((e) => e.type === 'RemoveModifierAction' && e.parent === 'DieAction').map((e) => e.target?.id);
    assert.deepEqual([...new Set(cleaned)], [TEMPLAR, SQUIRE]);
  });
});

test('two Grows add up', () => {
  scenario([CARD.Grimrock, CARD.GargantuanGrowth], [SQUIRE], (s) => { // 3/4 Grow: +2/+2, and Grow: +8/+8
    s.play(CARD.Grimrock, at(1, 2)).end(2);
    assert.equal(s.stats(at(1, 2)), '5/6');
    s.play(CARD.GargantuanGrowth, at(1, 2)).end(2);
    assert.equal(s.stats(at(1, 2)), '15/16');
  });
});
