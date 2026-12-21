// First Watch.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, type Scenario, scenario } from './scenario.ts';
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
