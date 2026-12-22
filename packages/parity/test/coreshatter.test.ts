// Coreshatter.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, everySeed, type Scenario, scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const DISPEL = CARD.EphemeralShroud; // 1/1, dispels a tile next to it
const SHADOW_CREEP = 40004;
const [ME, THEM] = [at(0, 2), at(8, 2)];
const level = (s: Scenario, player: 0 | 1, id: number) => s.state.players[player].hand.filter((i) => i !== null).map((i) => s.state.cards[i]!)
  .find((c) => c.id === id)?.modifiers.find((m) => m.type === 'ModifierCounterIntensifyDescription')?.amount;

// ---- Intensify ----

test('Bonecrusher grows with each one its owner has played, and the opponent\'s don\'t count', () => {
  scenario([CARD.Bonecrusher], [CARD.Bonecrusher], (s) => {
    s.play(CARD.Bonecrusher, at(1, 2)).play(CARD.Bonecrusher, at(1, 1));
    assert.equal(s.stats(at(1, 2)), '5/3');
    assert.equal(s.stats(at(1, 1)), '10/3');
    assert.equal(level(s, 0, CARD.Bonecrusher), 3);
    assert.equal(level(s, 1, CARD.Bonecrusher), 1);
    s.end().play(CARD.Bonecrusher, at(7, 2));
    assert.equal(s.stats(at(7, 2)), '5/3');
  });
});

test('a unit turning into a copy counts too, though a cancelled choice does not', () => {
  scenario([CARD.AngeredOkkadok, CARD.MirageMaster], [CARD.AngeredOkkadok], (s) => {
    s.end().play(CARD.AngeredOkkadok, at(7, 2)).end().play(CARD.MirageMaster, at(1, 3)).do({ type: 'cancelFollowup' });
    s.play(CARD.MirageMaster, at(1, 3)).choose(at(7, 2));
    assert.equal(s.stats(at(1, 3)), '3/4'); // its buff copied, and another
    s.play(CARD.AngeredOkkadok, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/4');
  });
});

test('the label keeps counting after a cancelled choice', () => {
  scenario([CARD.AngeredOkkadok, DISPEL], [SQUIRE], (s) => {
    s.play(CARD.AngeredOkkadok, at(1, 2)).play(DISPEL, at(1, 3)).do({ type: 'cancelFollowup' });
    assert.equal(level(s, 0, CARD.AngeredOkkadok), 2);
    s.play(CARD.AngeredOkkadok, at(1, 1));
    s.end(2);
  });
});

test('Legion puts another in the deck and a Crestfallen in hand for each', () => {
  scenario([CARD.Legion], [SQUIRE], (s) => {
    const deck = s.state.players[0].deck.length;
    s.play(CARD.Legion, at(1, 2));
    assert.equal(s.copiesInHand(0, CARD.Crestfallen), 1);
    s.play(CARD.Legion, at(1, 1));
    assert.equal(s.copiesInHand(0, CARD.Crestfallen), 3);
    assert.equal(s.state.players[0].deck.length, deck + 2);
  });
});

test('Coalfist helps a minion beside it until the end of the turn, never your general', () => {
  scenario([CARD.Coalfist, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Coalfist, at(1, 2)).play(SQUIRE, at(1, 3)).end(2);
    assert.equal(s.stats(ME), '2/25');
    s.play(CARD.Coalfist, at(0, 3));
    const raised = [at(1, 2), at(1, 3)].map((p) => s.stats(p));
    assert.ok(raised.includes('9/4') || raised.includes('5/4'), raised.join());
    s.end();
    assert.equal(s.stats(at(1, 3)), '1/4');
  });
});

test('Dustdrinker and Riftwalker', () => {
  scenario([CARD.Dustdrinker, CARD.Riftwalker, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Dustdrinker, at(1, 2)).play(CARD.Dustdrinker, at(1, 1)).play(SQUIRE, at(0, 1));
    assert.equal(s.damageTo(THEM), 3);
    assert.equal(s.stats(at(1, 1)), '2/3');
    s.end(2).play(CARD.Riftwalker, at(0, 0));
    assert.deepEqual([at(0, 1), at(1, 1), at(1, 2)].map((p) => s.damageTo(p)), [1, 1, 0]);
    s.play(CARD.Riftwalker, at(7, 2));
    assert.equal(s.damageTo(THEM), 5);
  });
});

test('Thicket Augur plants more Treants as long as there is room', () => {
  scenario([CARD.ThicketAugur], [SQUIRE], (s) => {
    s.play(CARD.ThicketAugur, at(1, 2));
    assert.equal(s.units(CARD.Treant).length, 1);
    s.play(CARD.ThicketAugur, s.unit(at(1, 1)) ? at(0, 1) : at(1, 1));
    assert.equal(s.units(CARD.Treant).length, 3);
  });
});

test('Bolster is for minions only and lasts', () => {
  scenario([CARD.Bolster, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.Bolster, ME).play(CARD.Bolster, ME).end(2);
    assert.equal(s.stats(at(1, 2)), '1/10');
    assert.equal(s.stats(ME), '2/25');
  });
});

test('Knucklestorm, Invigoration and Accumulonimbus', () => {
  scenario([CARD.Knucklestorm, CARD.Invigoration, CARD.Accumulonimbus], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Knucklestorm, THEM).play(CARD.Knucklestorm, THEM);
    assert.equal(s.damageTo(THEM), 3);
    s.end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end();
    s.play(CARD.Invigoration, ME).play(CARD.Accumulonimbus, ME);
    assert.equal(s.damageTo(ME), 6);
    assert.equal(s.units(CARD.WindDervish).length, 2);
    s.end(2).play(CARD.Invigoration, ME);
    assert.equal(s.damageTo(ME), 0);
  });
});

test('Painful Pluck puts creep under enemies first, then anywhere', () => {
  everySeed(6, [CARD.PainfulPluck], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 1)).end();
    s.play(CARD.PainfulPluck, ME).play(CARD.PainfulPluck, ME);
    assert.equal(s.units(SHADOW_CREEP).length, 3);
    assert.ok(s.tile(at(7, 2)) && s.tile(at(7, 1)));
    s.play(CARD.PainfulPluck, ME);
    assert.equal(s.units(SHADOW_CREEP).length, 6);
  });
});

test('Wanderlust brings minions over to your half, generals never', () => {
  everySeed(6, [SQUIRE], [CARD.Wanderlust], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 1)).end().play(CARD.Wanderlust, THEM);
    const crossed = () => s.units(SQUIRE).filter((u) => u.x > 4).length;
    assert.equal(crossed(), 1);
    s.play(CARD.Wanderlust, THEM);
    assert.equal(crossed(), 2);
    assert.deepEqual([s.unit(ME)!.general, s.unit(THEM)!.general], [true, true]);
  });
});
