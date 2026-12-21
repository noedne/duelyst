// First Watch.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const ME = at(0, 2);

// ---- Cards that need nothing new ----

test('War Judicator keeps enemy spells off the minions next to it, but not off itself', () => {
  scenario([CARD.WarJudicator, SQUIRE, CARD.EmpyrealCongregation], [PHOENIX_FIRE], (s) => {
    s.play(CARD.WarJudicator, at(1, 2)).play(SQUIRE, at(2, 2)).play(SQUIRE, at(3, 3)).end();
    assert.ok(!s.isLegal(PHOENIX_FIRE, at(2, 2)));
    assert.ok(s.isLegal(PHOENIX_FIRE, at(3, 3)));
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 3);
    s.end().play(CARD.EmpyrealCongregation, at(1, 2)); // your own spells still reach them
    assert.equal(s.stats(at(2, 2)), '3/6');
  });
});

test('Empyreal Congregation buffs only friendly minions in the square', () => {
  scenario([CARD.EmpyrealCongregation, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 1)).end().play(SQUIRE, at(7, 2)).end();
    s.move(ME, at(0, 1)).play(CARD.EmpyrealCongregation, at(0, 1)); // reaches (0,1) to (1,2)
    assert.equal(s.stats(at(1, 2)), '3/6');
    assert.equal(s.stats(at(1, 1)), '3/6');
    assert.equal(s.stats(at(0, 1)), '2/25');
  });
});

test('Halo Bulwark gives Forcefield to minions only while they are next to your general', () => {
  scenario([CARD.HaloBulwark, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.HaloBulwark, ME).end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 0);
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 3);
    s.end().move(ME, at(0, 4)).end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined); // 4 health
  });
});

test('Unbounded Energy Amulet lets your general move three tiles', () => {
  scenario([CARD.UnboundedEnergyAmulet], [SQUIRE], (s) => {
    s.play(CARD.UnboundedEnergyAmulet, ME);
    assert.equal(s.stats(ME), '3/25');
    s.move(ME, at(3, 2));
  });
});

test('Sinister Silhouette cannot be attacked, by a general either', () => {
  scenario([CARD.UnboundedEnergyAmulet], [CARD.SinisterSilhouette], (s) => {
    s.play(CARD.UnboundedEnergyAmulet, ME).move(ME, at(3, 2)).end().play(CARD.SinisterSilhouette, at(7, 2)).end();
    s.move(at(3, 2), at(6, 2));
    assert.deepEqual(s.targets(at(6, 2)), []);
  });
});

test('Trygon Obelysk summons three Dervishes each turn', () => {
  scenario([CARD.TrygonObelysk], [SQUIRE], (s) => {
    s.play(CARD.TrygonObelysk, at(1, 2)).end().end();
    assert.equal(s.units(CARD.WindDervish, 0).length, 3);
  });
});
