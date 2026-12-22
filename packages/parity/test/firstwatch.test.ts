// First Watch.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, everySeed, type Scenario, scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const ME = at(0, 2);
const THEM = at(8, 2);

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

// ---- Sentinels ----

const AMULET = CARD.UnboundedEnergyAmulet;

/** Leaves your general at (4,2) and theirs at (5,2), with your Sentinel just played at (4,3) and their turn begun. */
const faceOff = (s: Scenario, sentinel: number) => {
  s.move(ME, at(2, 2)).end().play(AMULET, THEM).move(THEM, at(5, 2)).end();
  s.move(at(2, 2), at(4, 2)).play(sentinel, at(4, 3)).end();
};

test('Mizuchi wakes when the enemy general attacks it, and takes the blow itself', () => {
  scenario([CARD.Mizuchi], [AMULET], (s) => {
    faceOff(s, CARD.Mizuchi);
    assert.equal(s.unit(at(4, 3))!.id, CARD.WatchfulSentinel141);
    s.attack(at(5, 2), at(4, 3));
    assert.equal(s.unit(at(4, 3))!.id, CARD.Mizuchi);
    assert.equal(s.damageTo(at(4, 3)), 3);
  });
});

test('Skullprophet wakes when the enemy general attacks anything, and weakens it', () => {
  scenario([CARD.Skullprophet], [AMULET], (s) => {
    faceOff(s, CARD.Skullprophet);
    s.attack(at(5, 2), at(4, 2));
    assert.equal(s.unit(at(4, 3))!.id, CARD.Skullprophet);
    assert.equal(s.stats(at(5, 2)), '2/23'); // 3 Attack with the amulet, struck back for 2
  });
});

test('Drake Dowager calls an Azure Drake when it attacks, once revealed', () => {
  scenario([CARD.DrakeDowager], [AMULET], (s) => {
    faceOff(s, CARD.DrakeDowager);
    s.move(at(5, 2), at(6, 2)).end(); // moving doesn't wake it
    assert.equal(s.unit(at(4, 3))!.id, CARD.WatchfulSentinel546);
    s.move(at(4, 2), at(5, 2)).end().attack(at(6, 2), at(5, 2)).end();
    s.attack(at(4, 3), at(6, 2));
    assert.equal(s.units(CARD.WhyteDrake, 0).length, 1);
    s.end().move(at(6, 2), at(5, 3)).attack(at(5, 3), at(4, 3)); // being attacked doesn't count
    assert.equal(s.units(CARD.WhyteDrake, 0).length, 1);
  });
});

test('A Sentinel waits through its owner\'s own spells', () => {
  scenario([CARD.MindCageOni, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.MindCageOni, at(1, 2)).play(PHOENIX_FIRE, THEM);
    assert.equal(s.unit(at(1, 2))!.id, CARD.WatchfulSentinel141);
  });
});

test('A Sentinel waiting for spells sleeps through the second choice of a minion', () => {
  scenario([CARD.MindCageOni], [SQUIRE, CARD.SandswirlReader], (s) => {
    s.play(CARD.MindCageOni, at(1, 2)).end();
    s.play(SQUIRE, at(7, 2)).play(CARD.SandswirlReader, at(7, 1)).choose(at(7, 2));
    assert.equal(s.tile(at(7, 2))?.id, CARD.Modifiersexhumingsandname); // the choice was made
    assert.equal(s.unit(at(1, 2))!.id, CARD.WatchfulSentinel141);
  });
});

test('Mind Cage Oni wakes on an enemy spell, and copies it into your hand', () => {
  scenario([CARD.MindCageOni], [PHOENIX_FIRE], (s) => {
    s.play(CARD.MindCageOni, at(1, 2)).end().play(PHOENIX_FIRE, ME);
    assert.equal(s.unit(at(1, 2))!.id, CARD.MindCageOni);
    assert.equal(s.copiesInHand(0, PHOENIX_FIRE), 1);
  });
});

test('Xerroloth wakes on an enemy spell and gives you a Fiend for it', () => {
  scenario([CARD.Xerroloth], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Xerroloth, at(1, 2)).end().play(PHOENIX_FIRE, ME);
    assert.equal(s.unit(at(1, 2))!.id, CARD.Xerroloth);
    assert.equal(s.copiesInHand(0, CARD.Fiend), 1);
  });
});

test('Moonlit Basilysk wakes on the spell aimed at it, and grows before it lands', () => {
  scenario([CARD.MoonlitBasilysk], [PHOENIX_FIRE], (s) => {
    s.play(CARD.MoonlitBasilysk, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, CARD.MoonlitBasilysk);
    assert.equal(s.stats(at(1, 2)), '5/2');
  });
});

test('Pureblade Enforcer grows on enemy spells only', () => {
  scenario([CARD.PurebladeEnforcer, PHOENIX_FIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.PurebladeEnforcer, at(1, 2)).play(PHOENIX_FIRE, THEM);
    assert.equal(s.stats(at(1, 2)), '1/3');
    s.end().play(PHOENIX_FIRE, ME);
    assert.equal(s.stats(at(1, 2)), '2/4');
  });
});

test('Bound Tormentor wakes on an enemy summon and copies the minion into your hand, 2 cheaper', () => {
  scenario([CARD.BoundTormentor], [SQUIRE], (s) => {
    s.play(CARD.BoundTormentor, at(1, 2)).end().play(SQUIRE, at(7, 2));
    assert.equal(s.unit(at(1, 2))!.id, CARD.BoundTormentor);
    assert.equal(s.copiesInHand(0, SQUIRE), 1);
  });
});

test('Freeblade wakes on an enemy summon and swaps places with the minion', () => {
  scenario([CARD.Freeblade], [SQUIRE], (s) => {
    s.play(CARD.Freeblade, at(1, 2)).end().play(SQUIRE, at(7, 2));
    assert.equal(s.unit(at(7, 2))!.id, CARD.Freeblade);
    assert.equal(s.unit(at(1, 2))!.id, SQUIRE);
  });
});

test('What a Sentinel gained in hand goes to what it turns into', () => {
  scenario([CARD.AerialRift, CARD.MoonlitBasilysk], [PHOENIX_FIRE], (s) => {
    s.play(CARD.AerialRift, ME).play(CARD.MoonlitBasilysk, at(4, 0)).end().play(PHOENIX_FIRE, ME);
    assert.ok(s.unit(at(4, 0))!.modifiers.some((m) => m.type === 'ModifierAirdrop'));
  });
});

test('What a Sentinel gained in hand goes to what it turns into, except changes to its cost', () => {
  scenario([CARD.DarkfireSacrifice, SQUIRE, CARD.MindCageOni], [PHOENIX_FIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.DarkfireSacrifice, at(1, 2)).play(CARD.MindCageOni, at(1, 2)); // 2 cheaper
    s.end().play(PHOENIX_FIRE, ME);
    const oni = s.unit(at(1, 2))!;
    assert.equal(oni.id, CARD.MindCageOni);
    assert.ok(!oni.modifiers.some((m) => m.type === 'ModifierManaCostChange'));
  });
});

test('A Sentinel sleeps through what the opponent summons on your turn', () => {
  scenario([CARD.BoundTormentor, PHOENIX_FIRE], [CARD.FenrirWarmaster], (s) => {
    s.end().play(CARD.FenrirWarmaster, at(7, 2)).end();
    s.play(CARD.BoundTormentor, at(1, 2)).play(PHOENIX_FIRE, at(7, 2)); // its Dying Wish summons a wolf
    assert.equal(s.units(CARD.GhostWolf, 1).length, 1);
    assert.equal(s.unit(at(1, 2))!.id, CARD.WatchfulSentinel342);
  });
});

test('A Sentinel about to be destroyed does not wake for a summon in the same spell', () => {
  scenario([CARD.Freeblade, SQUIRE], [AMULET, CARD.NecroticSphere], (s) => {
    faceOff(s, CARD.Freeblade); // the token is next to their general
    s.end().play(SQUIRE, at(4, 1)).end(); // so is the squire, on an earlier tile
    s.play(CARD.NecroticSphere, at(5, 2));
    assert.equal(s.units(CARD.Freeblade).length, 0);
  });
});

test('Two Freeblades that swap with the same copy end up on one tile, and either can attack it', () => {
  scenario([CARD.Freeblade], [SQUIRE, CARD.FractalReplication], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    s.play(CARD.Freeblade, at(1, 2)).play(CARD.Freeblade, at(1, 1)).end();
    s.play(CARD.FractalReplication, at(7, 2)).choose(at(6, 2)).choose(at(6, 1)); // both wake on the second copy
    const [a, b] = s.units(CARD.Freeblade);
    assert.ok(a && b && a.x === 6 && a.y === 2 && b.x === 6 && b.y === 2);
    s.end();
    assert.ok(s.targets(at(6, 2)).includes('6,2'));
  });
});

// ---- Exhuming Sands ----

test('Arid Unmaking leaves sands that raise an Iron Dervish when you play a minion, if nothing stands there', () => {
  scenario([CARD.AridUnmaking, SQUIRE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end(); // theirs don't count
    s.play(SQUIRE, at(1, 2)).play(CARD.AridUnmaking, at(1, 2));
    assert.equal(s.tile(at(1, 2))!.id, CARD.Modifiersexhumingsandname);
    s.play(SQUIRE, at(1, 1));
    assert.equal(s.unit(at(1, 2))!.id, CARD.IronDervish);
    s.play(SQUIRE, at(0, 1));
    assert.equal(s.units(CARD.IronDervish).length, 1);
  });
});

test('Cataclysmic Fault fills the middle column with sands, under units too', () => {
  scenario([CARD.CataclysmicFault, SQUIRE], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).end().end().move(at(2, 2), at(4, 2)).play(CARD.CataclysmicFault, at(0, 0));
    assert.equal([0, 1, 2, 3, 4].filter((y) => s.tile(at(4, y))?.id === CARD.Modifiersexhumingsandname).length, 5);
    s.play(SQUIRE, at(3, 2));
    assert.equal(s.units(CARD.IronDervish).length, 4);
  });
});

test('Sandswirl Reader bounces a minion next to it and leaves sands, which ignore the Reader itself', () => {
  scenario([CARD.SandswirlReader, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(0, 1)).play(CARD.SandswirlReader, at(1, 2)).choose(at(0, 1));
    assert.equal(s.tile(at(0, 1))!.id, CARD.Modifiersexhumingsandname);
    assert.equal(s.unit(at(0, 1)), undefined); // the Reader's own summon reached the sands, held back by the choice
    assert.equal(s.copiesInHand(0, SQUIRE) >= 1, true);
    s.play(SQUIRE, at(1, 1));
    assert.equal(s.unit(at(0, 1))!.id, CARD.IronDervish);
  });
});

test('Oblivion Sickle leaves sands where your general kills an enemy', () => {
  scenario([CARD.OblivionSickle, PHOENIX_FIRE, SQUIRE], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).end().move(THEM, at(6, 2)).play(SQUIRE, at(5, 2)).end();
    s.move(at(2, 2), at(4, 2)).play(CARD.OblivionSickle, at(4, 2)).play(PHOENIX_FIRE, at(5, 2)).attack(at(4, 2), at(5, 2));
    assert.equal(s.tile(at(5, 2))!.owner, 0);
    s.play(SQUIRE, at(3, 2));
    assert.equal(s.unit(at(5, 2))!.id, CARD.IronDervish);
  });
});

test('Oblivion Sickle leaves your own sands as they are where it kills', () => {
  scenario([CARD.CataclysmicFault, CARD.OblivionSickle, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).play(CARD.CataclysmicFault, at(0, 0)).end().move(THEM, at(6, 2)).end();
    s.move(at(2, 2), at(3, 2)).end().move(at(6, 2), at(5, 2)).play(SQUIRE, at(4, 2)).end();
    const sands = s.tile(at(4, 2))!.index;
    s.play(CARD.OblivionSickle, at(3, 2)).play(PHOENIX_FIRE, at(4, 2)).attack(at(3, 2), at(4, 2));
    assert.equal(s.unit(at(4, 2)), undefined);
    assert.equal(s.tile(at(4, 2))!.index, sands);
  });
});

// ---- Ranged, and Zeal's Ranged ----

test('Solpiercer is Ranged only next to your general', () => {
  scenario([CARD.Solpiercer], [SQUIRE], (s) => {
    s.play(CARD.Solpiercer, at(1, 2)).end().end();
    assert.ok(s.targets(at(1, 2)).includes('8,2'));
    s.move(ME, at(0, 4));
    assert.ok(!s.targets(at(1, 2)).includes('8,2'));
  });
});

test('Zeal\'s Ranged counts for Wind Stopper and Crossbones, but not for Arrow Whistler', () => {
  scenario([CARD.Solpiercer, CARD.ArrowWhistler], [CARD.WindStopper, CARD.Crossbones], (s) => {
    s.play(CARD.Solpiercer, at(1, 2)).play(CARD.ArrowWhistler, at(1, 1)).end();
    assert.equal(s.stats(at(1, 2)), '3/4');
    s.play(CARD.WindStopper, at(7, 2)).end();
    assert.deepEqual(s.targets(at(1, 2)), ['7,2']);
    s.end().play(CARD.Crossbones, at(7, 1));
    assert.ok(s.choices('followup').includes('1,2'));
  });
});

test('Bombard readies a Solpiercer next to your general', () => {
  scenario([CARD.Solpiercer, CARD.Bombard], [SQUIRE], (s) => {
    s.play(CARD.Solpiercer, at(1, 2)).end().end();
    s.attack(at(1, 2), THEM).play(CARD.Bombard, at(0, 0)).attack(at(1, 2), THEM);
    assert.equal(s.damageTo(THEM), 6);
  });
});

test('Letigress summons a Saberspine Cub beside itself when your general attacks', () => {
  scenario([CARD.Letigress], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).play(CARD.Letigress, at(1, 2)).end();
    s.move(THEM, at(6, 2)).play(SQUIRE, at(5, 2)).end();
    s.move(at(2, 2), at(4, 2)).attack(at(4, 2), at(5, 2));
    const [cub] = s.units(CARD.SaberspineCub, 0);
    assert.ok(cub && Math.abs(cub.x - 1) <= 1 && Math.abs(cub.y - 2) <= 1);
  });
});

// ---- Obelysks, and other one-off minions ----

test('Lavastorm Obelysk burns the enemy minions in its row at the start of your turn, but not their general', () => {
  scenario([CARD.LavastormObelysk], [SQUIRE], (s) => {
    s.play(CARD.LavastormObelysk, at(1, 2)).end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 1)).end();
    assert.equal(s.unit(at(7, 2)), undefined);
    assert.equal(s.damageTo(at(7, 1)), 0);
    assert.equal(s.damageTo(THEM), 0);
    assert.equal(s.units(CARD.WindDervish, 0).length, 1);
  });
});

test('Lavastorm Obelysk burns rightwards first', () => {
  scenario([CARD.LavastormObelysk, AMULET], [SQUIRE], (s) => {
    s.play(AMULET, ME).move(ME, at(3, 2)).end().move(THEM, at(6, 2)).play(SQUIRE, at(5, 1)).play(SQUIRE, at(7, 1)).end();
    s.move(at(3, 2), at(5, 2)).play(CARD.LavastormObelysk, at(6, 1)).end().end();
    assert.equal(s.unit(at(5, 1)), undefined);
    assert.equal(s.unit(at(7, 1)), undefined);
  });
});

test('Crystal Arbiter has 3 more Attack during the opponent\'s turn only', () => {
  scenario([CARD.CrystalArbiter], [SQUIRE], (s) => {
    s.play(CARD.CrystalArbiter, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '1/4');
    s.end();
    assert.equal(s.stats(at(1, 2)), '4/4');
    s.end();
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

test('Crystal Arbiter arriving on the opponent\'s turn has 3 more Attack for the rest of it', () => {
  scenario([CARD.EggMorph], [CARD.CrystalArbiter], (s) => {
    s.end().play(CARD.CrystalArbiter, at(7, 2)).end();
    s.play(CARD.EggMorph, at(7, 2)).play(CARD.EggMorph, at(7, 2)); // into an egg and out again
    assert.equal(s.unit(at(7, 2))!.id, CARD.CrystalArbiter);
    assert.equal(s.stats(at(7, 2)), '4/4');
  });
});

test('Catalyst Quillbeast hurts every minion, itself too, before your spell lands', () => {
  scenario([CARD.CatalystQuillbeast, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    s.play(CARD.CatalystQuillbeast, at(1, 2)).play(PHOENIX_FIRE, at(7, 2));
    assert.equal(s.unit(at(7, 2)), undefined); // 1 and then 3 is all of its 4 health
    assert.equal(s.damageTo(at(1, 2)), 1);
    assert.equal(s.damageTo(ME), 0);
  });
});

test('Reassemble returns an obelysk to your hand for nothing, and draws a card', () => {
  scenario([CARD.Reassemble, CARD.TrygonObelysk, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.TrygonObelysk, at(1, 2)).play(SQUIRE, at(1, 1));
    assert.ok(!s.isLegal(CARD.Reassemble, at(1, 1)));
    const held = s.handSize(0);
    s.play(CARD.Reassemble, at(1, 2));
    assert.equal(s.handSize(0), held + 1); // the obelysk and a new card, less Reassemble
    const { hand } = s.state.players[0];
    const obelysk = hand.map((i) => (i === null ? undefined : s.state.cards[i])).find((c) => c?.id === CARD.TrygonObelysk)!;
    assert.ok(obelysk.modifiers.some((m) => m.type === 'ModifierManaCostChange' && m.buffs?.manaCost === 0));
  });
});

test('Desolator takes 2 health from the enemy general, and comes back to your hand when it dies', () => {
  scenario([CARD.Desolator], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Desolator, at(1, 2));
    assert.equal(s.damageTo(THEM), 2);
    s.end(); // after the card you draw at the end of your turn
    const held = s.copiesInHand(0, CARD.Desolator);
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.copiesInHand(0, CARD.Desolator), held + 1);
  });
});

test('Flamewreath burns the enemy units it moves next to, a general too', () => {
  scenario([CARD.Flamewreath], [SQUIRE], (s) => {
    s.play(CARD.Flamewreath, at(1, 2)).end().move(THEM, at(6, 2)).play(SQUIRE, at(5, 1)).end();
    s.move(at(1, 2), at(3, 2)).end().end().move(at(3, 2), at(5, 2));
    assert.equal(s.damageTo(at(5, 1)), 2);
    assert.equal(s.damageTo(at(6, 2)), 2);
  });
});

test('Quahog sends what it kills back to its owner\'s hand', () => {
  scenario([CARD.Quahog], [SQUIRE], (s) => {
    s.play(CARD.Quahog, at(1, 2)).end().move(THEM, at(6, 2)).end().move(at(1, 2), at(3, 2)).end();
    s.move(at(6, 2), at(5, 1)).play(SQUIRE, at(4, 1)).play(SQUIRE, at(5, 2)).play(SQUIRE, at(6, 1)).play(SQUIRE, at(4, 0)).end(); // room in hand
    const held = s.copiesInHand(1, SQUIRE);
    s.attack(at(3, 2), at(4, 1));
    assert.equal(s.copiesInHand(1, SQUIRE), held + 1);
  });
});

test('Komodo Hunter gives the opponent two Komodo Chargers next to their general', () => {
  scenario([CARD.KomodoHunter], [SQUIRE], (s) => {
    s.play(CARD.KomodoHunter, at(1, 2));
    const chargers = s.units(CARD.KomodoCharger, 1);
    assert.equal(chargers.length, 2);
    assert.ok(chargers.every((c) => Math.abs(c.x - 8) <= 1 && Math.abs(c.y - 2) <= 1));
  });
});

test('A spell that hits every unit hits a tile two units share once', () => {
  scenario([CARD.Freeblade, CARD.Tempest], [SQUIRE, CARD.FractalReplication], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    s.play(CARD.Freeblade, at(1, 2)).play(CARD.Freeblade, at(1, 1)).end();
    s.play(CARD.FractalReplication, at(7, 2)).choose(at(6, 2)).choose(at(6, 1)).end();
    s.play(CARD.Tempest, at(0, 0));
    const [a, b] = s.units(CARD.Freeblade);
    assert.equal(a!.damage + b!.damage, 2);
  });
});

test('Flamewreath burns when it is swapped next to enemies, not only when it walks', () => {
  scenario([CARD.Flamewreath, CARD.Juxtaposition], [SQUIRE], (s) => {
    s.play(CARD.Flamewreath, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    s.play(CARD.Juxtaposition, at(1, 2)).choose(at(7, 2));
    assert.equal(s.unit(at(7, 2))!.id, CARD.Flamewreath);
    assert.equal(s.damageTo(THEM), 2);
  });
});

test('Wasteland Wraith destroys itself and the enemy minions at the start of your next turn, sparing generals', () => {
  scenario([CARD.WastelandWraith], [SQUIRE], (s) => {
    s.play(CARD.WastelandWraith, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    assert.equal(s.units(CARD.WastelandWraith).length, 0);
    assert.equal(s.units(SQUIRE).length, 0);
    assert.equal(s.damageTo(THEM), 0);
  });
});

test('Shivers gains you a mana crystal when it attacks from the enemy side', () => {
  scenario([CARD.Shivers], [SQUIRE], (s) => {
    s.play(CARD.Shivers, at(1, 2)).end().end().move(at(1, 2), at(7, 1)).attack(at(7, 1), THEM);
    assert.ok(s.lastEvents().some((e) => e.type === 'BonusManaCoreAction'));
  });
});

test('Rizen lays an egg of itself next to it when the opponent summons, which hatches into another Rizen', () => {
  scenario([CARD.Rizen], [SQUIRE], (s) => {
    s.play(CARD.Rizen, at(1, 2)).end().play(SQUIRE, at(7, 2));
    const [egg] = s.units(CARD.ChrysalisEgg, 0);
    assert.ok(egg && Math.abs(egg.x - 1) <= 1 && Math.abs(egg.y - 2) <= 1);
    s.end().end();
    assert.equal(s.units(CARD.Rizen, 0).length, 2);
  });
});

test('Phantasm buffs only a minion in your hand when the opponent summons, so with only spells there it does nothing', () => {
  scenario([CARD.Phantasm, PHOENIX_FIRE], [SQUIRE], (s) => {
    for (const p of [at(1, 2), at(1, 1), at(1, 3), at(0, 1)]) if (s.copiesInHand(0, CARD.Phantasm) > 0) s.play(CARD.Phantasm, p);
    s.end();
    if (s.copiesInHand(0, CARD.Phantasm) > 0) s.skip(); // drawn at the end of the turn
    s.play(SQUIRE, at(7, 2)); // only spells in hand
    const buffed = s.state.players[0].hand.filter((i) => i !== null).map((i) => s.state.cards[i]!)
      .filter((c) => c.modifiers.some((m) => m.type === 'Modifier'));
    assert.deepEqual(buffed, []);
  });
});

test('Battle Pets pass over a general that Matron Elveiti keeps from minions', () => {
  scenario([CARD.MatronElveiti], [CARD.Gor], (s) => {
    s.play(CARD.MatronElveiti, at(1, 1)).move(ME, at(2, 2)).end().play(CARD.Gor, at(7, 2)).end();
    s.end(4); // Gor walks up to your general, closer than Matron, and never attacks it
    const [gor] = s.units(CARD.Gor, 1);
    assert.ok(gor && Math.abs(gor.x - 2) + Math.abs(gor.y - 2) <= 2);
    assert.equal(s.damageTo(at(2, 2)), 0);
  });
});
test('Matron Elveiti keeps enemy minions from attacking your general, but not the enemy general', () => {
  scenario([CARD.MatronElveiti], [SQUIRE], (s) => {
    s.play(CARD.MatronElveiti, at(1, 1)).move(ME, at(2, 2)).end().play(SQUIRE, at(7, 2)).move(THEM, at(6, 2)).end();
    s.move(at(2, 2), at(4, 2)).end().move(at(7, 2), at(5, 2)).move(at(6, 2), at(5, 3));
    assert.ok(!s.targets(at(5, 2)).includes('4,2'));
    assert.ok(s.targets(at(5, 3)).includes('4,2'));
  });
});

test('A Rizen keeps the labels its eggs left when a cancelled choice rebuilds the game', () => {
  scenario([CARD.Rizen, CARD.SandswirlReader], [SQUIRE], (s) => {
    s.play(CARD.Rizen, at(1, 2)).end().play(SQUIRE, at(7, 2)).end(); // its egg hatches
    s.play(CARD.SandswirlReader, at(2, 2)).do({ type: 'cancelFollowup' }).end();
    s.play(SQUIRE, at(7, 1)).end();
    const labels = s.units(CARD.Rizen, 0).map((c) => c.modifiers.filter((m) => m.type === 'ModifierSpawnedFromEgg').length);
    assert.ok(labels.includes(2));
  });
});

// ---- One-off minions, and what they need ----

test('Auroara goes by the Attack on the card, not by what buffs have made of it', () => {
  scenario([CARD.Auroara, CARD.WindbladeAdept, CARD.PrimusFist], [SQUIRE], (s) => {
    s.play(CARD.Auroara, at(1, 1)).play(CARD.WindbladeAdept, at(1, 2)); // 2 Attack, 3 beside the general
    assert.equal(s.stats(at(1, 1)), '3/5');
  });
  scenario([CARD.Auroara, CARD.PrimusFist, CARD.HailstoneGolem], [SQUIRE], (s) => {
    s.play(CARD.Auroara, at(1, 1)).play(CARD.HailstoneGolem, at(1, 2)); // 4 Attack
    assert.equal(s.stats(at(1, 1)), '1/5');
  });
});

test('Auroara goes by what replaced a minion\'s Attack', () => {
  scenario([CARD.Auroara, SQUIRE, CARD.MarkOfSolitude, CARD.FractalReplication], [SQUIRE], (s) => {
    s.play(CARD.Auroara, at(1, 1)).play(SQUIRE, at(1, 3)).end().end();
    s.skipUnlessHolding(CARD.MarkOfSolitude);
    const before = s.stats(at(1, 1));
    s.play(CARD.MarkOfSolitude, at(1, 3)).end().end(); // 5/5
    s.skipUnlessHolding(CARD.FractalReplication);
    s.play(CARD.FractalReplication, at(1, 3)).choose(at(2, 3)).choose(at(2, 4));
    assert.equal(s.stats(at(1, 1)), before);
  });
});

test('Alabaster Titan arms your general only when there is no spell left in the deck', () => {
  scenario([CARD.AlabasterTitan], [SQUIRE], (s) => {
    s.play(CARD.AlabasterTitan, at(1, 2));
    assert.ok(s.unit(ME)!.modifiers.filter((m) => m.durability !== undefined).length >= 3);
  });
  scenario([CARD.AlabasterTitan, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.AlabasterTitan, at(1, 2));
    assert.ok(!s.lastEvents().some((e) => e.type === 'PlayCardSilentlyAction'));
  });
});

test('Eternity Painter turns the enemy minions around it into Panddos, all as tired as the first', () => {
  scenario([CARD.EternityPainter, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.EternityPainter, at(1, 2)).end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).end();
    s.end().move(at(7, 2), at(5, 2)).end(); // one that has moved, one that has not
    s.move(at(1, 2), at(3, 2)).end().move(at(7, 3), at(5, 3)).end();
    s.move(at(3, 2), at(4, 2)).end();
    assert.equal(s.units(CARD.Panddo, 1).length, 2);
    s.end();
  });
});

test('Eternity Painter leaves generals as they are', () => {
  scenario([CARD.EternityPainter], [SQUIRE], (s) => {
    s.play(CARD.EternityPainter, at(1, 2)).end().move(THEM, at(6, 2)).end().move(at(1, 2), at(3, 2)).end();
    s.move(at(6, 2), at(4, 2)).end().end();
    assert.equal(s.units(CARD.Panddo).length, 0);
    assert.ok(s.unit(at(4, 2))!.general);
  });
});

test('Eternity Painter remembers its earlier models, turn after turn and through a cancelled choice', () => {
  scenario([CARD.EternityPainter, CARD.SandswirlReader], [SQUIRE], (s) => {
    s.play(CARD.EternityPainter, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    s.end().move(at(7, 2), at(5, 2)).end();
    s.move(at(1, 2), at(3, 2)).end().play(SQUIRE, at(7, 1)).end();
    s.move(at(3, 2), at(4, 2)).end().move(at(7, 1), at(6, 2)).end(); // the first Panddo stands at (5,2)
    s.move(at(4, 2), at(4, 3)).play(CARD.SandswirlReader, at(4, 2)).do({ type: 'cancelFollowup' }).end().play(SQUIRE, at(7, 2)).end().end();
    const counts = s.units(CARD.Panddo, 1).map((c) => c.modifiers.filter((m) => m.type === 'ModifierTransformed').length);
    assert.ok(counts.some((n) => n > 1));
  });
});

test('Scroll Bandit steals a spell from the enemy deck when it attacks from behind', () => {
  scenario([CARD.ScrollBandit], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(CARD.ScrollBandit, at(1, 2)).play(CARD.ScrollBandit, at(0, 1)).play(CARD.ScrollBandit, at(1, 1)).end().play(SQUIRE, at(7, 2)).end();
    s.move(at(1, 2), at(3, 2)).end().move(at(7, 2), at(6, 1)).end();
    s.move(at(3, 2), at(5, 2)).end().move(at(6, 1), at(4, 1)).end();
    const before = s.state.players[1].deck.length;
    s.move(at(5, 2), at(5, 1)).attack(at(5, 1), at(4, 1));
    assert.equal(s.copiesInHand(0, PHOENIX_FIRE), 1);
    assert.equal(s.state.players[1].deck.length, before - 1);
  });
});

test('Scroll Bandit steals nothing from the front', () => {
  scenario([CARD.ScrollBandit], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(CARD.ScrollBandit, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    s.move(at(1, 2), at(3, 2)).end().move(at(7, 2), at(5, 2)).end();
    s.move(at(3, 2), at(4, 2)).attack(at(4, 2), at(5, 2));
    assert.equal(s.copiesInHand(0, PHOENIX_FIRE), 0);
  });
});

test('Duskweaver leaves one of the Scion\'s wishes', () => {
  everySeed(6, [CARD.Duskweaver], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Duskweaver, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2));
    const wishes = [CARD.ScionsFirstWish, CARD.ScionsSecondWish, CARD.ScionsThirdWish].map((id) => s.copiesInHand(0, id));
    assert.equal(wishes.reduce((a, b) => a + b), 1);
  });
});

test('Fate Watcher gains an ability for each card the opponent draws', () => {
  everySeed(6, [CARD.FateWatcher], [SQUIRE], (s) => {
    s.play(CARD.FateWatcher, at(1, 2)).play(CARD.FateWatcher, at(1, 1));
    const abilities = () => s.unit(at(1, 2))!.modifiers.length;
    const before = abilities();
    s.end().play(SQUIRE, at(7, 2)).end(); // drawn as their turn ends
    assert.equal(abilities(), before + 1);
    s.end().play(SQUIRE, at(7, 1)).end();
    s.end().end();
  });
});

test('Nekomata draws only minions with Dying Wish', () => {
  scenario([CARD.Nekomata, SQUIRE, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Nekomata, at(1, 2));
    s.play(SQUIRE, at(1, 1)).end();
    const held = s.copiesInHand(0, CARD.Nekomata);
    const room = 6 - s.handSize(0);
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.copiesInHand(0, CARD.Nekomata), held + Math.min(room, 2));
  });
});

test('Wild Tahr grows until the end of its owner\'s next turn when an enemy attacks', () => {
  scenario([CARD.WildTahr], [AMULET], (s) => {
    s.move(ME, at(2, 2)).end().play(AMULET, THEM).move(THEM, at(5, 2)).end();
    s.move(at(2, 2), at(4, 2)).play(CARD.WildTahr, at(4, 3)).attack(at(4, 2), at(5, 2)); // your own attack doesn't count
    assert.equal(s.stats(at(4, 3)), '2/4');
    s.end().attack(at(5, 2), at(4, 2));
    assert.equal(s.stats(at(4, 3)), '5/4');
    s.end();
    assert.equal(s.stats(at(4, 3)), '5/4');
    s.end();
    assert.equal(s.stats(at(4, 3)), '2/4');
  });
});

test('Magesworn stops both players casting cheap spells, Bloodbound Spells too', () => {
  scenario([CARD.Magesworn, PHOENIX_FIRE, CARD.SaberspineTiger], [PHOENIX_FIRE, CARD.EphemeralShroud, CARD.SaberspineTiger], (s) => {
    s.end(4).play(CARD.SaberspineTiger, at(1, 1));
    assert.ok(s.choices('spell').length > 0);
    s.end(2).play(CARD.Magesworn, at(1, 2));
    assert.ok(!s.isLegal(PHOENIX_FIRE, THEM));
    assert.deepEqual(s.choices('spell'), []);
    s.end();
    assert.ok(!s.isLegal(PHOENIX_FIRE, ME));
    assert.deepEqual(s.choices('spell'), []);
  });
});

test('Rokadoptera gives you a boulder to throw', () => {
  scenario([CARD.Rokadoptera], [SQUIRE], (s) => {
    s.play(CARD.Rokadoptera, at(1, 2)).play(CARD.BoulderHurl, THEM);
    assert.equal(s.damageTo(THEM), 1);
  });
});

test('Theobule replaces your whole hand, and leaves you your own replace', () => {
  scenario([CARD.Theobule, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    const held = s.handSize(0);
    s.play(CARD.Theobule, at(1, 2));
    assert.equal(s.lastEvents().filter((e) => e.type === 'ReplaceCardFromHandAction').length, held - 1);
    assert.equal(s.state.players[0].replacesMade, 0);
    s.do({ type: 'replace', hand: s.state.players[0].hand.findIndex((i) => i !== null) });
  });
});

test('Theobule leaves a sword alone, which is bound to your hand', () => {
  scenario([CARD.Theobule, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2).play(SQUIRE, at(1, 1)).end(2).spell(ME);
    const sword = s.state.players[0].hand.find((i) => i !== null && s.state.cards[i]!.kind === 'spell')!;
    s.play(CARD.Theobule, at(1, 3));
    assert.ok(s.state.players[0].hand.includes(sword));
  }, [CARD.ShidaiStormblossom, CARD.KaleosXaan]);
});

test('Thunderhorn passes its damage along a line of enemies that touch', () => {
  scenario([CARD.Thunderhorn], [SQUIRE, CARD.BrightmossGolem], (s) => {
    s.play(CARD.Thunderhorn, at(1, 2)).end().play(CARD.BrightmossGolem, at(7, 2)).end().end();
    s.play(CARD.BrightmossGolem, at(7, 3)).end();
    s.move(at(1, 2), at(3, 2)).end().play(CARD.BrightmossGolem, at(7, 4)).end().move(at(3, 2), at(5, 2)).end().end();
    s.move(at(5, 2), at(6, 2)).attack(at(6, 2), at(7, 2));
    assert.equal(s.damageTo(at(7, 2)), 4);
    assert.equal(s.damageTo(at(7, 3)), 4);
    assert.equal(s.damageTo(at(7, 4)), 4); // joined only through the one between
    assert.equal(s.damageTo(THEM), 4);
    assert.equal(s.damageTo(ME), 0);
  });
});

test('Spriggin brings three animals to each general, a different kind each', () => {
  everySeed(8, [CARD.Spriggin], [SQUIRE], (s) => {
    s.play(CARD.Spriggin, at(1, 2));
    const kinds = ([0, 1] as const).map((player) => (
      [CARD.Glub, CARD.Binky, CARD.Zetta, CARD.Moro].filter((id) => s.units(id, player).length > 0)));
    assert.equal(kinds[0]!.length, 1);
    assert.equal(kinds[1]!.length, 1);
    assert.notEqual(kinds[0]![0], kinds[1]![0]);
    const [moro] = s.units(CARD.Moro);
    if (moro) assert.equal(s.stats(moro), '3/3');
  });
});

test('Glub grows and Moro shrinks when Spriggin dies', () => {
  everySeed(16, [CARD.Spriggin], [CARD.DarkTransformation, CARD.Decimate], (s) => {
    s.play(CARD.Spriggin, at(1, 2)).end();
    const [glub] = s.units(CARD.Glub);
    const [moro] = s.units(CARD.Moro);
    if (!glub && !moro) s.skip();
    s.play(CARD.DarkTransformation, at(1, 2));
    if (glub) assert.equal(s.stats(glub), '4/4');
    if (moro) assert.equal(s.stats(moro), '0/3');
  });
});

test('Binky heals nobody for hitting a general', () => {
  everySeed(16, [CARD.Spriggin], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.end().play(PHOENIX_FIRE, ME).end().play(CARD.Spriggin, at(1, 2));
    if (s.units(CARD.Binky, 0).length === 0) s.skip();
    s.end().end();
    const [binky] = s.units(CARD.Binky, 0);
    const beside = s.pair.legal().flatMap((c) => (
      c.type === 'move' && c.from.x === binky!.x && c.from.y === binky!.y && Math.max(Math.abs(c.to.x - THEM.x), Math.abs(c.to.y - THEM.y)) === 1 ? [c.to] : []));
    s.move(binky!, beside[0] ?? s.skip());
    if (!s.targets(beside[0]!).includes('8,2')) s.skip(); // Zetta provokes
    s.attack(beside[0]!, THEM);
    assert.equal(s.damageTo(ME), 3);
  });
});

test('Binky heals your general for hitting minions, not generals', () => {
  everySeed(16, [CARD.Spriggin, PHOENIX_FIRE], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.end().play(PHOENIX_FIRE, ME).end().play(CARD.Spriggin, at(1, 2));
    if (s.units(CARD.Binky, 0).length === 0) s.skip();
    s.end().end();
    const [binky] = s.units(CARD.Binky, 0);
    const [prey] = [CARD.Glub, CARD.Moro, CARD.Zetta].flatMap((id) => s.units(id, 1));
    const beside = s.pair.legal().flatMap((c) => (
      c.type === 'move' && c.from.x === binky!.x && c.from.y === binky!.y && Math.max(Math.abs(c.to.x - prey!.x), Math.abs(c.to.y - prey!.y)) === 1 ? [c.to] : []));
    s.move(binky!, beside[0]!);
    s.attack(beside[0]!, prey!);
    assert.equal(s.damageTo(ME), 1);
  });
});

// ---- Hallowed Ground and Primal Flourish ----

test('Hallowed Ground heals your unit on it as your turn ends, and not an enemy\'s', () => {
  scenario([CARD.SunriseCleric], [PHOENIX_FIRE], (s) => {
    s.play(CARD.SunriseCleric, at(1, 2)).choose(at(0, 1)).end().play(PHOENIX_FIRE, ME).end();
    s.move(ME, at(0, 1)).end();
    assert.equal(s.damageTo(at(0, 1)), 2);
    s.end(); // not as theirs ends
    assert.equal(s.damageTo(at(0, 1)), 2);
  });
});

test('Hallowed Ground does nothing for an enemy standing on it', () => {
  scenario([CARD.FortifiedAssault], [CARD.BrightmossGolem], (s) => {
    s.end().play(CARD.BrightmossGolem, at(7, 2)).end().play(CARD.FortifiedAssault, at(7, 2)).end();
    assert.equal(s.damageTo(at(7, 2)), 1);
  });
});

test('Primal Flourish makes your minion on it grow for good, and keeps going only while it stays', () => {
  scenario([CARD.Omniseer, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(CARD.Omniseer, at(1, 2)).choose(at(1, 3)).end().end();
    s.move(at(1, 1), at(1, 3)).end();
    assert.equal(s.stats(at(1, 3)), '1/4');
    s.end();
    assert.equal(s.stats(at(1, 3)), '3/6');
    s.move(at(1, 3), at(2, 3)).end().end();
    assert.equal(s.stats(at(2, 3)), '3/6');
  });
});

// ---- Spells ----

test('Sanctify leaves Hallowed Ground under the minion it buffs', () => {
  scenario([CARD.Sanctify, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.Sanctify, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/5');
    assert.equal(s.tile(at(1, 2))?.id, CARD.Modifiershallowedgroundname);
  });
});

test('Channeled Breath heals 2 for each of your minions, and no more for theirs', () => {
  scenario([CARD.ChanneledBreath, SQUIRE], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(PHOENIX_FIRE, ME).play(SQUIRE, at(7, 2)).end().play(CARD.ChanneledBreath, ME);
    assert.equal(s.damageTo(ME), 1);
  });
});

test('Aperion\'s Claim destroys minions on both sides, and hallows only where they stood', () => {
  scenario([CARD.AperionsClaim, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    s.play(CARD.AperionsClaim, at(1, 2));
    assert.equal(s.units(SQUIRE, 0).length, 0);
    assert.deepEqual(s.units(CARD.Modifiershallowedgroundname).map((t) => [t.x, t.y, t.owner]), [[1, 2, 0]]);
    s.end().end();
    s.skipUnlessHolding(CARD.AperionsClaim);
    s.play(CARD.AperionsClaim, at(7, 2));
    assert.equal(s.units(CARD.Modifiershallowedgroundname, 0).length, 2);
    assert.equal(s.damageTo(THEM), 0);
  });
});

test('Vale Ascension needs a dead minion and free Hallowed Ground of your own', () => {
  scenario([CARD.ValeAscension, CARD.SunriseCleric], [PHOENIX_FIRE], (s) => {
    s.play(CARD.SunriseCleric, at(1, 2)).choose(at(1, 3));
    assert.ok(!s.isLegal(CARD.ValeAscension, at(1, 3))); // nobody has died
    s.end().play(PHOENIX_FIRE, at(1, 2)).end();
    assert.ok(!s.isLegal(CARD.ValeAscension, at(1, 2)));
    s.play(CARD.ValeAscension, at(1, 3));
    assert.equal(s.unit(at(1, 3))!.id, CARD.SunriseCleric);
  });
});

test('Fortified Assault hits harder for each Hallowed Ground elsewhere', () => {
  scenario([CARD.FortifiedAssault, CARD.SunriseCleric], [CARD.BrightmossGolem], (s) => {
    s.play(CARD.SunriseCleric, at(1, 2)).choose(at(1, 3)).end().play(CARD.BrightmossGolem, at(7, 2)).end();
    s.play(CARD.FortifiedAssault, at(7, 2));
    assert.equal(s.damageTo(at(7, 2)), 2);
    s.skipUnlessHolding(CARD.FortifiedAssault);
    s.play(CARD.FortifiedAssault, at(7, 2)); // the tile it left there doesn't count twice
    assert.equal(s.damageTo(at(7, 2)), 4);
  });
});

test('Gotatsu can hit your own minion, and draws a card as the turn ends', () => {
  scenario([CARD.Gotatsu, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.Gotatsu, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 1);
    const held = s.handSize(0);
    s.end();
    assert.equal(s.handSize(0), held + 2);
  });
});

test('Flicker moves your general behind an enemy, but never off the board', () => {
  scenario([CARD.Flicker], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 1)).end();
    assert.ok(!s.isLegal(CARD.Flicker, at(7, 2)));
    s.play(CARD.Flicker, at(8, 1));
    assert.ok(s.unit(at(8, 1))!.general);
  });
  scenario([SQUIRE], [CARD.Flicker], (s) => { // behind is the other way for the second player
    s.play(SQUIRE, at(1, 2)).end();
    assert.ok(!s.isLegal(CARD.Flicker, at(2, 2)));
    s.move(THEM, at(7, 2)).end().move(at(1, 2), at(1, 1)).end().play(CARD.Flicker, at(0, 1));
  });
});

test('Nethermeld needs free Shadow Creep of yours, and moves any minion to it', () => {
  scenario([CARD.Nethermeld, CARD.ShadowNova, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    assert.ok(!s.isLegal(CARD.Nethermeld, at(7, 2)));
    s.play(CARD.ShadowNova, at(2, 2));
    s.play(CARD.Nethermeld, at(7, 2));
    assert.deepEqual(s.choices('followup'), ['2,2', '2,3', '3,2', '3,3']);
    s.choose(at(3, 3));
    assert.equal(s.unit(at(3, 3))!.owner, 1);
  });
});

test('Choking Tendrils destroys only an enemy minion on your Shadow Creep', () => {
  scenario([CARD.ChokingTendrils, CARD.ShadowNova, SQUIRE], [SQUIRE, CARD.ShadowNova], (s) => {
    s.play(SQUIRE, at(1, 1)).end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).end();
    assert.ok(!s.isLegal(CARD.ChokingTendrils, at(7, 2)));
    s.play(CARD.ShadowNova, at(7, 1)); // their general stands on it too
    assert.ok(!s.isLegal(CARD.ChokingTendrils, at(7, 3)));
    assert.ok(!s.isLegal(CARD.ChokingTendrils, THEM));
    s.play(CARD.ChokingTendrils, at(7, 2));
    assert.equal(s.unit(at(7, 2)), undefined);
  });
});

test('Inkling Surge draws only if you had a Wraithling already', () => {
  scenario([CARD.InklingSurge], [SQUIRE], (s) => {
    const held = s.handSize(0);
    s.play(CARD.InklingSurge, at(1, 2));
    assert.equal(s.handSize(0), held - 1);
    s.play(CARD.InklingSurge, at(1, 1));
    assert.equal(s.handSize(0), held - 1);
  });
});

test('Shadowstalk puts Wraithlings behind every enemy with room there', () => {
  scenario([CARD.Shadowstalk], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 2)).end().play(CARD.Shadowstalk, at(3, 3));
    assert.deepEqual(s.units(CARD.Wraithling, 0).map((w) => [w.x, w.y]), [[8, 1]]); // the edge and the general are in the way
  });
});

test('Corporeal Cadence hurts the enemy general by the Attack of the minion you destroy', () => {
  scenario([CARD.CorporealCadence, CARD.SaberspineTiger], [SQUIRE], (s) => {
    s.play(CARD.SaberspineTiger, at(1, 2)).play(CARD.CorporealCadence, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.damageTo(THEM), 3);
  });
});

test('Primal Ballast dispels before it buffs, and can be aimed at a general or a tile', () => {
  scenario([CARD.PrimalBallast, CARD.SaberspineTiger], [SQUIRE], (s) => {
    s.play(CARD.SaberspineTiger, at(1, 2)).play(CARD.PrimalBallast, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '5/4');
    assert.ok(!s.canMove(at(1, 2))); // no more Rush
    s.end().end();
    s.skipUnlessHolding(CARD.PrimalBallast);
    assert.ok(s.isLegal(CARD.PrimalBallast, at(4, 0)));
    s.play(CARD.PrimalBallast, ME);
    assert.equal(s.stats(ME), '2/25');
  });
});

test('Vaath\'s Brutality stuns an enemy minion and strengthens your general', () => {
  scenario([CARD.VaathsBrutality], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.VaathsBrutality, at(7, 2));
    assert.equal(s.stats(ME), '3/25');
    s.end();
    assert.ok(!s.canMove(at(7, 2)));
  });
});

test('Endure the Beastlands covers a square with Primal Flourish', () => {
  scenario([CARD.EndureTheBeastlands, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.EndureTheBeastlands, at(1, 2)).end().end();
    assert.equal(s.units(CARD.Modifiersprimalflourishname, 0).length, 4);
    assert.equal(s.stats(at(1, 2)), '3/6');
  });
});

test('Glacial Fissure hits everyone in the middle column, generals and friends included', () => {
  scenario([CARD.GlacialFissure, CARD.BrightmossGolem], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).end().end().move(at(2, 2), at(4, 2)).play(CARD.BrightmossGolem, at(4, 3)).play(CARD.GlacialFissure, at(0, 0));
    assert.equal(s.damageTo(at(4, 2)), 8);
    assert.equal(s.damageTo(at(4, 3)), 8);
    assert.equal(s.damageTo(THEM), 0);
  });
});

test('Luminous Charge places five charges, one after another', () => {
  scenario([CARD.LuminousCharge], [SQUIRE], (s) => {
    s.play(CARD.LuminousCharge, at(1, 2)).choose(at(2, 2)).choose(at(3, 2)).choose(at(4, 2)).choose(at(5, 2));
    assert.equal(s.units(CARD.LuminousChargeUnit, 0).length, 5);
    assert.deepEqual(s.choices('followup'), []);
  });
});

test('Vespyrian Might counts all your Vespyr, for a Vespyr on either side', () => {
  scenario([CARD.VespyrianMight, CARD.CrystalCloaker, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.CrystalCloaker, at(1, 2)).play(CARD.CrystalCloaker, at(1, 1)).play(SQUIRE, at(1, 3)).end().end();
    assert.ok(!s.isLegal(CARD.VespyrianMight, at(1, 3)));
    const before = s.unit(at(1, 2))!.modifiers.length;
    s.play(CARD.VespyrianMight, at(1, 2));
    assert.deepEqual(s.unit(at(1, 2))!.modifiers[before]!.buffs, { atk: 4, maxHP: 4 });
  });
});

test('Vespyrian Might on an enemy gives a buff of nothing when you have no Vespyr', () => {
  scenario([CARD.CrystalCloaker], [CARD.VespyrianMight], (s) => {
    s.play(CARD.CrystalCloaker, at(1, 2)).end().play(CARD.VespyrianMight, at(1, 2));
    assert.deepEqual(s.unit(at(1, 2))!.modifiers.at(-1)!.buffs, {});
  });
});

// ---- Spells with rules of their own ----

test('Blood Rage counts each blow this turn, blows struck back included', () => {
  scenario([CARD.BloodRage, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.BloodRage, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.modifiers.some((m) => m.buffs), false); // nobody was hurt
    s.end().move(THEM, at(6, 2)).end();
    s.move(ME, at(2, 2)).end().move(at(6, 2), at(4, 2)).end();
    s.skipUnlessHolding(CARD.BloodRage);
    s.move(at(2, 2), at(3, 2)).attack(at(3, 2), at(4, 2)).play(CARD.BloodRage, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/6');
  });
});

test('after a cancelled choice, Blood Rage counts a blow that a Forcefield took', () => {
  for (const cancelled of [false, true]) {
    scenario([CARD.BloodRage, PHOENIX_FIRE, CARD.HealingMystic, SQUIRE, CARD.HaloBulwark], [SQUIRE], (s) => {
      s.play(CARD.HaloBulwark, ME).play(SQUIRE, at(1, 2)).end().end();
      s.skipUnlessHolding(PHOENIX_FIRE, CARD.HealingMystic, CARD.BloodRage);
      s.play(PHOENIX_FIRE, at(1, 2));
      assert.equal(s.damageTo(at(1, 2)), 0);
      if (cancelled) s.play(CARD.HealingMystic, at(1, 1)).do({ type: 'cancelFollowup' });
      const before = s.unit(at(1, 2))!.modifiers.length;
      s.play(CARD.BloodRage, at(1, 2));
      assert.equal(s.unit(at(1, 2))!.modifiers.length, before + (cancelled ? 1 : 0));
    });
  }
});

test('Firestorm Mantra counts the spells you played this turn, not the choices they came with', () => {
  scenario([CARD.FirestormMantra, CARD.Juxtaposition, CARD.HealingMystic, CARD.ManaVortex], [CARD.PhoenixFire], (s) => {
    s.end().play(CARD.PhoenixFire, ME).end();
    s.skipUnlessHolding(CARD.FirestormMantra, CARD.ManaVortex, CARD.HealingMystic);
    s.play(CARD.ManaVortex, ME).play(CARD.HealingMystic, at(1, 2)).choose(THEM);
    s.play(CARD.FirestormMantra, at(4, 4));
    assert.equal(s.damageTo(THEM), 4);
    assert.equal(s.damageTo(ME), 0);
    s.end().end();
    s.skipUnlessHolding(CARD.FirestormMantra);
    s.play(CARD.FirestormMantra, at(4, 4));
    assert.equal(s.damageTo(THEM), 6);
  });
});

test('Spiral Counter hits only minions that attacked in the turn before', () => {
  scenario([CARD.SpiralCounter], [CARD.BrightmossGolem], (s) => {
    s.move(ME, at(2, 2)).end().play(CARD.BrightmossGolem, at(7, 2)).end();
    s.move(at(2, 2), at(4, 2)).end().move(at(7, 2), at(5, 2)).end();
    s.attack(at(4, 2), at(5, 2)).end().end(); // it struck back, but in your turn
    assert.ok(!s.isLegal(CARD.SpiralCounter, at(5, 2)));
    s.end().attack(at(5, 2), at(4, 2)).move(THEM, at(7, 2)).end();
    assert.ok(!s.isLegal(CARD.SpiralCounter, at(7, 2)));
    s.play(CARD.SpiralCounter, at(5, 2));
    assert.equal(s.unit(at(5, 2)), undefined);
  });
});

test('Doom takes the enemy general at the end of their third turn, and one is enough', () => {
  scenario([CARD.Doom, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Doom, at(4, 4)).end(2);
    s.skipUnlessHolding(CARD.Doom);
    s.play(CARD.Doom, at(4, 4)).end(3);
    assert.equal(s.state.status, 'active');
    s.end();
    assert.equal(s.state.status, 'over');
    assert.ok(s.state.players[0].winner);
  });
});

test('Verdant Fulmination makes minions on Primal Flourish grow, then puts it under all of yours', () => {
  scenario([CARD.VerdantFulmination, CARD.Omniseer, CARD.EarthWalker], [SQUIRE], (s) => {
    s.play(CARD.Omniseer, at(1, 2)).choose(at(1, 3)).play(CARD.EarthWalker, at(1, 3)).end().end();
    s.skipUnlessHolding(CARD.VerdantFulmination);
    const before = s.stats(at(1, 3));
    s.play(CARD.VerdantFulmination, at(4, 4));
    const [atk, hp] = before.split('/').map(Number);
    assert.equal(s.stats(at(1, 3)), `${atk! + 3}/${hp! + 3}`); // its own Grow, and the ground's
    assert.equal(s.units(CARD.Modifiersprimalflourishname, 0).length, 2);
  });
});

test('Evolutionary Apex empties both hands of minions, while there is room', () => {
  scenario([CARD.EvolutionaryApex, SQUIRE, CARD.PhoenixFire], [CARD.WindShrike], (s) => {
    const mine = s.copiesInHand(0, SQUIRE);
    const theirs = s.copiesInHand(1, CARD.WindShrike);
    s.play(CARD.EvolutionaryApex, at(4, 4));
    assert.equal(s.units(SQUIRE, 0).length, mine);
    assert.equal(s.units(CARD.WindShrike, 1).length, Math.min(5, theirs)); // the general stands at the edge
  });
});

test('Flawless Reflection copies a minion over its neighbours, whoever they belong to, as tired as they were', () => {
  scenario([CARD.FlawlessReflection, SQUIRE, CARD.BrightmossGolem], [CARD.WindShrike], (s) => {
    s.play(CARD.BrightmossGolem, at(1, 2)).play(SQUIRE, at(1, 3)).end();
    s.play(CARD.WindShrike, at(7, 2)).end().end().move(at(7, 2), at(2, 2)).end();
    s.skipUnlessHolding(CARD.FlawlessReflection);
    s.play(CARD.FlawlessReflection, at(1, 2));
    assert.equal(s.unit(at(2, 2))!.id, CARD.BrightmossGolem);
    assert.equal(s.unit(at(2, 2))!.owner, 1);
    assert.equal(s.units(CARD.BrightmossGolem, 0).length, 2);
    assert.ok(s.unit(ME)!.general);
    assert.ok(s.canMove(at(1, 3)));
  });
});

test('Icebreak Ambush lands four Vespyr on the enemy side, whichever that is', () => {
  scenario([CARD.IcebreakAmbush], [CARD.IcebreakAmbush], (s) => {
    s.play(CARD.IcebreakAmbush, at(4, 4));
    const mine = [CARD.Wolfraven, CARD.CrystalCloaker, CARD.SnowChaser, CARD.SnowChaser].flatMap((id, i, all) => (all.indexOf(id) === i ? s.units(id, 0) : []));
    assert.equal(mine.length, 4);
    assert.ok(mine.every((unit) => unit.x >= 5));
    s.end().play(CARD.IcebreakAmbush, at(4, 4));
    assert.ok([CARD.Wolfraven, CARD.CrystalCloaker, CARD.SnowChaser].flatMap((id) => s.units(id, 1)).every((unit) => unit.x <= 3));
  });
});

test('Blinding Snowstorm hurts every enemy and slows them until their turn is over', () => {
  scenario([CARD.BlindingSnowstorm, SQUIRE], [CARD.WindShrike], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(CARD.WindShrike, at(7, 2)).end().play(CARD.BlindingSnowstorm, at(4, 4));
    assert.equal(s.damageTo(at(7, 2)), 1);
    assert.equal(s.damageTo(THEM), 1);
    assert.equal(s.damageTo(at(1, 2)), 0);
    const steps = () => s.pair.legal().filter((c) => c.type === 'move' && c.from.x === 7 && c.from.y === 2).map((c) => (c.type === 'move' ? Math.abs(c.to.x - 7) + Math.abs(c.to.y - 2) : 0));
    s.end();
    assert.equal(Math.max(...steps()), 1);
    s.end().end();
    assert.ok(Math.max(...steps()) > 2);
  });
});

test('Azure Summoning draws a Flying minion for each one you play from your hand this turn', () => {
  scenario([CARD.AzureSummoning, CARD.WindShrike, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.AzureSummoning, at(4, 4));
    const held = s.copiesInHand(0, CARD.WindShrike);
    s.play(SQUIRE, at(1, 1));
    assert.equal(s.copiesInHand(0, CARD.WindShrike), held);
    s.play(CARD.WindShrike, at(1, 2));
    assert.equal(s.copiesInHand(0, CARD.WindShrike), held); // one out, one in
    s.end().end();
    s.skipUnlessHolding(CARD.WindShrike);
    const later = s.handSize(0);
    s.play(CARD.WindShrike, at(1, 3));
    assert.equal(s.handSize(0), later - 1);
  });
});

test('Superior Mirage makes three copies that vanish when attacked, without striking back', () => {
  scenario([CARD.SuperiorMirage, SQUIRE], [CARD.BrightmossGolem], (s) => {
    s.end().move(THEM, at(6, 2)).play(CARD.BrightmossGolem, at(5, 2)).end().play(CARD.SuperiorMirage, at(5, 2));
    const copies = s.units(CARD.BrightmossGolem, 0);
    assert.equal(copies.length, 3);
    s.end();
    const victim = copies.find((c) => Math.abs(c.x - 6) <= 1 && Math.abs(c.y - 2) <= 1) ?? s.skip();
    s.attack(at(6, 2), victim);
    assert.equal(s.units(CARD.BrightmossGolem, 0).length, 2);
    assert.equal(s.damageTo(at(6, 2)), 0);
  });
});

test('Droplift takes an artifact, as good as new, and does nothing if there is none', () => {
  scenario([CARD.Droplift, CARD.PhoenixFire], [CARD.SunstoneBracers], (s) => {
    s.play(CARD.Droplift, at(4, 4)).end().play(CARD.SunstoneBracers, THEM).end();
    s.skipUnlessHolding(CARD.Droplift, CARD.PhoenixFire);
    s.play(CARD.PhoenixFire, THEM).play(CARD.Droplift, at(4, 4));
    assert.equal(s.stats(ME), '3/25');
    assert.equal(s.stats(THEM), '2/22');
    assert.equal(s.unit(ME)!.modifiers.find((m) => m.durability !== undefined)!.durability, 3);
  });
});

// ---- Dagona, and artifacts ----

test('Dagona lands on any other minion, and gives it back to its owner when it dies', () => {
  scenario([CARD.Dagona, SQUIRE, CARD.DarkTransformation], [CARD.SaberspineTiger, CARD.PhoenixFire], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(CARD.SaberspineTiger, at(7, 2)).end();
    assert.ok(!s.isLegal(CARD.Dagona, at(1, 1)));
    assert.ok(!s.isLegal(CARD.Dagona, THEM));
    assert.ok(s.isLegal(CARD.Dagona, at(1, 2)));
    s.play(CARD.Dagona, at(7, 2));
    assert.equal(s.units(CARD.SaberspineTiger).length, 0);
    s.end().play(CARD.PhoenixFire, at(7, 2)).play(CARD.PhoenixFire, at(7, 2)).play(CARD.PhoenixFire, at(7, 2));
    assert.equal(s.unit(at(7, 2))!.id, CARD.SaberspineTiger);
    assert.equal(s.unit(at(7, 2))!.owner, 1);
  });
});

test('an enemy copy of Dagona gives back the same minion, to the same player', () => {
  scenario([CARD.Dagona, SQUIRE, PHOENIX_FIRE], [CARD.MirageMaster], (s) => {
    s.play(SQUIRE, at(1, 2)).end().end().play(CARD.Dagona, at(1, 2)).end().play(CARD.MirageMaster, at(7, 2)).choose(at(1, 2)).end();
    s.skipUnlessHolding(PHOENIX_FIRE);
    s.play(PHOENIX_FIRE, at(7, 2)).skipUnlessHolding(PHOENIX_FIRE);
    s.play(PHOENIX_FIRE, at(7, 2)).skipUnlessHolding(PHOENIX_FIRE);
    s.play(PHOENIX_FIRE, at(7, 2));
    assert.equal(s.unit(at(7, 2))!.id, SQUIRE);
    assert.equal(s.unit(at(7, 2))!.owner, 0); // it was yours when it was eaten
  });
});

test('Mindlathe borrows a minion its wearer hurts until the turn ends', () => {
  scenario([CARD.Mindlathe, SQUIRE], [CARD.BrightmossGolem], (s) => {
    s.play(CARD.Mindlathe, ME).move(ME, at(2, 2)).end().play(CARD.BrightmossGolem, at(7, 2)).end();
    s.move(at(2, 2), at(4, 2)).end().move(at(7, 2), at(5, 2)).end();
    s.attack(at(4, 2), at(5, 2));
    assert.equal(s.unit(at(5, 2))!.owner, 0);
    assert.ok(s.canMove(at(5, 2))); // ready at once
    s.end();
    assert.equal(s.unit(at(5, 2))!.owner, 1);
  });
});

test('Mindlathe keeps a minion that struck its wearer until the end of its own next turn', () => {
  scenario([CARD.Mindlathe], [CARD.BrightmossGolem, CARD.SaberspineTiger], (s) => {
    s.play(CARD.Mindlathe, ME).move(ME, at(2, 2)).end().play(CARD.BrightmossGolem, at(7, 2)).end();
    s.move(at(2, 2), at(4, 2)).end().move(at(7, 2), at(5, 2)).attack(at(5, 2), at(4, 2));
    assert.equal(s.unit(at(5, 2))!.owner, 0);
    s.end();
    assert.equal(s.unit(at(5, 2))!.owner, 0);
    s.end();
    assert.equal(s.unit(at(5, 2))!.owner, 1);
  });
});

test('The Dredger throws whatever enemy its wearer hurts back to your side', () => {
  for (const generals of [0, 1]) {
    scenario(generals === 0 ? [CARD.TheDredger] : [SQUIRE], generals === 0 ? [SQUIRE] : [CARD.TheDredger], (s) => {
      if (generals === 1) s.end();
      s.play(CARD.TheDredger, generals === 0 ? ME : THEM);
      if (generals === 1) s.end();
      s.move(ME, at(2, 2)).end().move(THEM, at(6, 2)).end().move(at(2, 2), at(4, 2)).end();
      if (generals === 0) s.end();
      const [from, to] = generals === 0 ? [at(4, 2), at(5, 2)] : [at(5, 2), at(4, 2)];
      if (generals === 0) { // their general has yet to close in
        s.end().move(at(6, 2), at(5, 2)).end();
      } else s.move(at(6, 2), at(5, 2));
      s.attack(from, to);
      const hit = s.state.board.map((i) => s.state.cards[i]!).find((c) => c.general && c.owner === 1 - generals)!;
      assert.ok(generals === 0 ? hit.x <= 3 : hit.x >= 5);
    });
  }
});

test('Eternal Heart leaves its wearer with 1 health, again and again until it breaks', () => {
  scenario([CARD.EternalHeart], [PHOENIX_FIRE], (s) => {
    s.play(CARD.EternalHeart, ME);
    for (let turn = 0; turn < 4; turn += 1) {
      s.end().skipUnlessHolding(PHOENIX_FIRE);
      s.play(PHOENIX_FIRE, ME);
      s.skipUnlessHolding(PHOENIX_FIRE);
      s.play(PHOENIX_FIRE, ME).end().skipUnlessHolding(CARD.EternalHeart);
      s.play(CARD.EternalHeart, ME);
    }
    assert.equal(s.stats(ME), '2/1');
    s.end().play(PHOENIX_FIRE, ME);
    assert.equal(s.stats(ME), '2/1');
    assert.equal(s.state.status, 'active');
  });
});

test('Eternal Heart still saves its wearer from the blow that breaks it, but not from the next', () => {
  scenario([CARD.EternalHeart], [PHOENIX_FIRE], (s) => {
    for (let hits = 0; hits < 8; hits += 2) { // 24 damage, two hits a turn
      s.end().skipUnlessHolding(PHOENIX_FIRE);
      s.play(PHOENIX_FIRE, ME).skipUnlessHolding(PHOENIX_FIRE);
      s.play(PHOENIX_FIRE, ME).end();
      if (hits === 4) s.play(CARD.EternalHeart, ME);
    }
    s.end().skipUnlessHolding(PHOENIX_FIRE);
    s.play(PHOENIX_FIRE, ME);
    assert.equal(s.stats(ME), '2/1');
    assert.equal(s.state.status, 'active');
    s.end().end().skipUnlessHolding(PHOENIX_FIRE);
    s.play(PHOENIX_FIRE, ME);
    assert.equal(s.state.status, 'over');
  });
});

test('two Nekomatas that die together can draw the same minion', () => {
  everySeed(40, [CARD.Nekomata, SQUIRE, SQUIRE, SQUIRE, SQUIRE, SQUIRE], [CARD.Tempest], (s) => {
    s.play(CARD.Nekomata, at(1, 2)).play(CARD.Nekomata, at(1, 1)).play(SQUIRE, at(1, 3)).end().play(CARD.Tempest, at(4, 4));
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});

test('Nethermeld needs Shadow Creep that nobody stands on', () => {
  scenario([CARD.Nethermeld, CARD.ShadowNova, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(SQUIRE, at(1, 2)).end().end();
    s.play(SQUIRE, at(0, 1)).play(CARD.ShadowNova, at(0, 1)); // your general has the fourth tile
    assert.equal(s.isLegal(CARD.Nethermeld, at(1, 1)), false);
  });
});

test('Inkling Surge ignores the enemy\'s Wraithlings', () => {
  scenario([CARD.InklingSurge], [CARD.InklingSurge], (s) => {
    s.play(CARD.InklingSurge, at(1, 2)).end();
    const held = s.handSize(1);
    s.play(CARD.InklingSurge, at(7, 2));
    assert.equal(s.handSize(1), held - 1);
  });
});

test('Azure Summoning takes no notice of a copy, which isn\'t played from the hand', () => {
  scenario([CARD.AzureSummoning, CARD.FractalReplication, CARD.WindShrike], [SQUIRE], (s) => {
    s.play(CARD.WindShrike, at(1, 2)).end().end().skipUnlessHolding(CARD.AzureSummoning, CARD.FractalReplication);
    s.play(CARD.AzureSummoning, at(4, 4));
    const held = s.handSize(0);
    s.play(CARD.FractalReplication, at(1, 2)).choose(at(1, 1)).choose(at(1, 3));
    assert.equal(s.units(CARD.WindShrike, 0).length, 3);
    assert.equal(s.handSize(0), held - 1);
  });
});

test('a mirage hit by Frenzy, rather than attacked, stays', () => {
  scenario([CARD.SuperiorMirage], [CARD.WildTahr], (s) => {
    s.end().play(CARD.WildTahr, at(7, 2)).end().play(CARD.SuperiorMirage, at(7, 2)).end();
    const [victim] = s.units(CARD.WildTahr, 0);
    s.attack(at(7, 2), victim!);
    const left = s.units(CARD.WildTahr, 0);
    assert.equal(left.length, 2);
    assert.ok(left.every((mirage) => mirage.damage > 0));
  });
});

test('a minion that Mindlathe borrowed goes home even if it is dispelled', () => {
  scenario([CARD.Mindlathe, CARD.SunBloom], [CARD.BrightmossGolem], (s) => {
    s.play(CARD.Mindlathe, ME).move(ME, at(2, 2)).end().play(CARD.BrightmossGolem, at(7, 2)).end();
    s.move(at(2, 2), at(4, 2)).end().move(at(7, 2), at(5, 2)).end();
    s.attack(at(4, 2), at(5, 2)).play(CARD.SunBloom, at(5, 2));
    assert.equal(s.unit(at(5, 2))!.owner, 0);
    s.end();
    assert.equal(s.unit(at(5, 2))!.owner, 1);
  });
});

test('Dagona gives back an egg that still hatches', () => {
  scenario([CARD.Dagona], [SQUIRE, CARD.EggMorph, PHOENIX_FIRE, PHOENIX_FIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(CARD.EggMorph, at(7, 2)).end().play(CARD.Dagona, at(7, 2)).end();
    for (let turn = 0; turn < 6 && s.unit(at(7, 2))!.id === CARD.Dagona; turn += 1) {
      s.skipUnlessHolding(PHOENIX_FIRE);
      s.play(PHOENIX_FIRE, at(7, 2));
      if (s.unit(at(7, 2))!.id === CARD.Dagona) s.end().end();
    }
    assert.equal(s.unit(at(7, 2))!.id, CARD.ChrysalisEgg);
    s.end().end();
    assert.equal(s.unit(at(7, 2))!.id, SQUIRE);
    assert.equal(s.unit(at(7, 2))!.owner, 1);
  });
});

test('Blood Rage counts a blow that casting it set off', () => {
  scenario([CARD.BloodRage, CARD.BloodrageMask, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.BloodrageMask, ME).play(SQUIRE, at(1, 2));
    const before = s.unit(at(1, 2))!.modifiers.length;
    s.play(CARD.BloodRage, at(1, 2));
    assert.deepEqual(s.unit(at(1, 2))!.modifiers[before]!.buffs, { atk: 1, maxHP: 1 });
  });
});
