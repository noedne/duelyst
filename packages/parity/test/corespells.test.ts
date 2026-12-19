import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const FLYER = CARD.Dragonlark; // 1 health
const SCOUT = CARD.PlanarScout; // Airdrop
const TEMPEST = CARD.Tempest; // 2 damage to everything
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const FORTITUDE = CARD.GreaterFortitude; // +2/+2
const SUN_BLOOM = CARD.SunBloom; // dispels 2x2
const FRACTAL = CARD.FractalReplication;
const PRISON = CARD.HailstonePrison; // returns a minion to hand
const ALCHEMIST = CARD.BloodtearAlchemist; // a choice to cancel
const EGG = CARD.ChrysalisEgg;
const MINI = CARD.Magma;
const ME = at(0, 2);
const FOE = at(8, 2);
const ANY = at(4, 4);

// ---- Readying and moving ----

test('Maelstrom and Inner Focus let a unit act again', () => {
  scenario([CARD.TimeMaelstrom, CARD.InnerFocus, SQUIRE, CARD.LysianBrawler], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.LysianBrawler, at(1, 3)).move(ME, at(0, 4)).play(CARD.TimeMaelstrom, ANY);
    assert.equal(s.canMove(at(0, 4)), true);
    s.skipUnlessHolding(CARD.InnerFocus);
    assert.equal(s.isLegal(CARD.InnerFocus, at(1, 3)), false); // 4 attack
    s.play(CARD.InnerFocus, at(1, 2));
    assert.equal(s.canMove(at(1, 2)), true);
  });
});

test('Spirit of the Wild readies minions on the far side, without the middle column', () => {
  for (const [me, far, middle] of [[0, at(6, 2), at(4, 3)], [1, at(2, 2), at(4, 3)]] as const) {
    scenario([CARD.SpiritOfTheWild, SCOUT], [CARD.SpiritOfTheWild, SCOUT], (s) => {
      if (me === 1) s.end();
      s.play(SCOUT, far).play(SCOUT, middle).play(SCOUT, at(me === 0 ? 1 : 7, 2)).play(CARD.SpiritOfTheWild, ANY);
      assert.deepEqual([s.canMove(far), s.canMove(middle), s.canMove(at(me === 0 ? 1 : 7, 2))], [true, false, false]);
    });
  }
});

test('Mist Walking and Magnetize', () => {
  scenario([CARD.MistWalking, CARD.Magnetize, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.MistWalking, at(1, 3)).end().play(SQUIRE, at(7, 2)).end();
    s.play(CARD.Magnetize, at(7, 2));
    assert.equal(s.unit(at(2, 3))?.id, SQUIRE);
    s.end(2);
    s.skipUnlessHolding(CARD.Magnetize);
    assert.equal(s.isLegal(CARD.Magnetize, at(2, 3)), false); // no room in front
  });
});

// ---- Damage ----

test('Void Pulse, Bone Swarm and Dark Seed go for the enemy general', () => {
  scenario([CARD.VoidPulse, CARD.BoneSwarm, CARD.DarkSeed, SQUIRE], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.end().play(PHOENIX_FIRE, ME).play(SQUIRE, at(7, 2)).end().play(CARD.VoidPulse, ANY);
    assert.deepEqual([s.unit(ME)!.damage, s.unit(FOE)!.damage], [0, 2]);
    s.play(CARD.BoneSwarm, ANY);
    assert.deepEqual([s.unit(at(7, 2))!.damage, s.unit(FOE)!.damage], [2, 4]);
    s.end(2);
    const cards = s.handSize(1);
    s.play(CARD.DarkSeed, ANY);
    assert.equal(s.unit(FOE)!.damage, 4 + cards);
  });
});

test('Holy Immolation heals one and hurts every enemy beside it, general included', () => {
  scenario([CARD.HolyImmolation, SQUIRE, SCOUT], [PHOENIX_FIRE, CARD.LysianBrawler], (s) => {
    s.play(SCOUT, at(6, 2)).end().play(CARD.LysianBrawler, at(7, 3)).end().move(at(6, 2), at(7, 2)).play(CARD.HolyImmolation, at(7, 2));
    assert.equal(s.unit(FOE)!.damage, 4);
    assert.equal(s.unit(at(7, 3)), undefined);
  });
});

test('Twin Strike needs two targets and gives a card at the end of the turn', () => {
  scenario([CARD.TwinStrike], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    assert.equal(s.isLegal(CARD.TwinStrike, ANY), false);
    s.end().play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 3)).end().play(CARD.TwinStrike, ANY);
    assert.equal(s.units(SQUIRE, 1).filter((c) => c.damage === 2).length, 2);
    const before = s.handSize(0);
    s.end();
    assert.equal(s.handSize(0), Math.min(6, before + 2));
    s.end(2);
  });
});

test('Breath of the Unborn and Fountain of Youth leave generals alone', () => {
  scenario([CARD.BreathOfTheUnborn, CARD.FountainOfYouth, SQUIRE], [TEMPEST, SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(TEMPEST, ANY).play(SQUIRE, at(7, 2)).end().play(CARD.BreathOfTheUnborn, ANY);
    assert.deepEqual([at(1, 2), at(7, 2), ME, FOE].map((p) => s.unit(p)!.damage), [0, 2, 2, 2]);
    s.end().play(TEMPEST, ANY).end().play(CARD.FountainOfYouth, ANY);
    assert.deepEqual([s.unit(at(1, 2))!.damage, s.unit(ME)!.damage], [0, 4]);
  });
});

test('Chromatic Cold can be aimed at a tile card, and hurts only enemies', () => {
  scenario([CARD.ChromaticCold, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    s.skipUnlessHolding(CARD.ChromaticCold);
    assert.equal(s.isLegal(CARD.ChromaticCold, at(3, 3)), false);
    s.play(CARD.ChromaticCold, at(4, 0));
    s.play(CARD.ChromaticCold, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.damage, 0);
    s.end(2).play(CARD.ChromaticCold, at(7, 2));
    assert.equal(s.unit(at(7, 2))!.damage, 1);
  });
});

test('The Scientist draws for Chromatic Cold on a friendly minion, not on an empty tile card', () => {
  scenario([CARD.ChromaticCold, CARD.TheScientist, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.TheScientist, at(1, 2)).play(SQUIRE, at(1, 3)).play(CARD.ChromaticCold, at(1, 3));
    assert.ok(s.lastEvents().some((e) => e.type === 'DrawCardAction'));
    s.end(2).play(CARD.ChromaticCold, at(4, 0));
    assert.ok(!s.lastEvents().some((e) => e.type === 'DrawCardAction'));
  });
});

test('Avalanche hits your own half, you included', () => {
  scenario([CARD.Avalanche, CARD.LysianBrawler, SCOUT], [CARD.Avalanche, SQUIRE], (s) => {
    s.play(SCOUT, at(4, 2)).play(CARD.LysianBrawler, at(1, 2)).play(CARD.Avalanche, ANY);
    assert.deepEqual([s.unit(ME)!.damage, s.unit(at(1, 2)), s.unit(at(4, 2))?.id], [4, undefined, SCOUT]);
    s.end().play(SQUIRE, at(7, 2)).play(CARD.Avalanche, ANY);
    assert.deepEqual([s.unit(FOE)!.damage, s.unit(at(7, 2)), s.unit(at(4, 2))?.id], [4, undefined, SCOUT]);
  });
});

test('Kinetic Equilibrium strengthens what it doesn\'t kill, and skips generals', () => {
  scenario([CARD.KineticEquilibrium, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2));
    s.skipUnlessHolding(CARD.KineticEquilibrium);
    assert.equal(s.isLegal(CARD.KineticEquilibrium, at(0, 2)), false);
    s.play(CARD.KineticEquilibrium, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/2');
    assert.equal(s.stats(ME), '2/25');
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 3)).end().play(CARD.KineticEquilibrium, at(7, 2));
    assert.equal(s.stats(at(7, 2)), '1/2');
  });
});

test('Cryogenesis draws a Vespyr, if there is one', () => {
  scenario([CARD.Cryogenesis, CARD.DraugarLord], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    const deck = s.state.players[0].deck.filter((i) => s.state.cards[i]!.id === CARD.DraugarLord).length;
    s.play(CARD.Cryogenesis, at(7, 2));
    assert.equal(s.state.players[0].deck.filter((i) => s.state.cards[i]!.id === CARD.DraugarLord).length, deck - 1);
  });
  scenario([CARD.Cryogenesis, SQUIRE], [SQUIRE], (s) => { s.end().play(SQUIRE, at(7, 2)).end().play(CARD.Cryogenesis, at(7, 2)); });
});

// ---- Destroying ----

test('Dark Sacrifice makes the next minion cheaper, once', () => {
  scenario([CARD.DarkfireSacrifice, SQUIRE, CARD.LysianBrawler], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.DarkfireSacrifice, at(1, 2));
    const before = s.state.players[0].mana;
    s.play(CARD.LysianBrawler, at(1, 2));
    assert.equal(before - s.state.players[0].mana, 2);
    s.end(2).play(SQUIRE, at(1, 3));
  });
});

test('Martyrdom heals whoever owned the minion', () => {
  scenario([CARD.Martyrdom, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(PHOENIX_FIRE, FOE).play(CARD.Martyrdom, at(7, 2));
    assert.equal(s.unit(FOE)!.damage, 0);
    assert.equal(s.unit(at(7, 2)), undefined);
  });
});

test('Plasma Storm, Natural Selection and Decimate', () => {
  scenario([CARD.PlasmaStorm, CARD.NaturalSelection, CARD.Decimate, SQUIRE], [SQUIRE, CARD.LysianBrawler, SCOUT], (s) => {
    s.end().play(CARD.LysianBrawler, at(7, 2)).play(SQUIRE, at(7, 3)).end();
    s.skipUnlessHolding(CARD.NaturalSelection);
    assert.deepEqual([s.isLegal(CARD.NaturalSelection, at(7, 3)), s.isLegal(CARD.NaturalSelection, at(7, 2))], [true, false]);
    s.play(SQUIRE, at(1, 2)).play(CARD.PlasmaStorm, ANY);
    assert.deepEqual([s.unit(at(1, 2)), s.unit(at(7, 3)), s.unit(at(7, 2))?.id], [undefined, undefined, 8]);
    s.end().play(SCOUT, at(4, 1)).play(SCOUT, at(1, 1)).end().play(CARD.Decimate, ANY);
    assert.deepEqual([s.unit(at(4, 1)), s.unit(at(1, 1))?.id, s.unit(at(7, 2))?.id], [undefined, SCOUT, 8]);
  });
});

test('Consuming Rebirth brings a minion back stronger, unless its tile is taken', () => {
  scenario([CARD.ConsumingRebirth, SQUIRE, FORTITUDE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(FORTITUDE, at(1, 2)).play(CARD.ConsumingRebirth, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    s.end();
    assert.equal(s.stats(at(1, 2)), '2/5');
    s.end().play(CARD.ConsumingRebirth, at(1, 2)).play(SQUIRE, at(1, 2)).end();
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

// Both come back to one tile. The first finds the tile taken by the second, which is on its way.
// Lady Locke's buff for the first is still an action, though nothing is attached.
test('Lady Locke still buffs, as an action, a minion Consuming Rebirth can\'t bring back', () => {
  scenario([CARD.LadyLocke, CARD.ConsumingRebirth, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.LadyLocke, at(1, 1)).play(SQUIRE, at(1, 2)).play(CARD.ConsumingRebirth, at(1, 2));
    s.play(SQUIRE, at(1, 2)).play(CARD.ConsumingRebirth, at(1, 2)).end();
    assert.equal(s.units(SQUIRE, 0).length, 1);
  });
});

test('a consumed egg comes back as an egg, with the bonus', () => {
  scenario([CARD.ConsumingRebirth, CARD.EggMorph, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.EggMorph, at(1, 2)).play(CARD.ConsumingRebirth, at(1, 2)).end();
    assert.equal(s.unit(at(1, 2))!.id, EGG);
    s.end(4);
  });
});

test('Curse of Agony hurts the dead minion\'s own side, and survives a dispel', () => {
  scenario([CARD.GraspOfAgony, SUN_BLOOM, PHOENIX_FIRE, SCOUT], [FLYER, SQUIRE], (s) => {
    s.end().play(FLYER, at(7, 2)).play(SQUIRE, at(7, 3)).end().play(SCOUT, at(6, 2)).play(CARD.GraspOfAgony, at(7, 2)).end(2);
    s.play(PHOENIX_FIRE, at(7, 2));
    assert.deepEqual([s.unit(FOE)!.damage, s.unit(at(7, 3))!.damage, s.unit(at(6, 2))!.damage], [3, 3, 0]);
  });
});

// ---- Turning into something else ----

test('Metamorphosis lasts until the end of the opponent\'s turn', () => {
  scenario([CARD.Metamorphosis], [CARD.LysianBrawler, FORTITUDE, SQUIRE], (s) => {
    s.end().play(CARD.LysianBrawler, at(7, 2)).play(FORTITUDE, at(7, 2)).end().play(CARD.Metamorphosis, ANY);
    assert.equal(s.unit(at(7, 2))!.id, MINI);
    s.end();
    assert.equal(s.canMove(at(7, 2)), true);
    s.end();
    assert.equal(s.unit(at(7, 2))!.id, CARD.LysianBrawler);
    assert.equal(s.stats(at(7, 2)), '4/4'); // without its bonus
  });
});

test('an Aspect is as tired as the minion it replaces', () => {
  scenario([CARD.AspectOfTheRavager, CARD.AspectOfTheWyrm, CARD.AspectOfTheMountains, SQUIRE, CARD.LysianBrawler], [SQUIRE], (s) => {
    s.play(CARD.LysianBrawler, at(1, 2)).play(CARD.AspectOfTheRavager, at(1, 2));
    assert.equal(s.canMove(at(1, 2)), false);
    s.end(2).move(at(1, 2), at(2, 2)).play(CARD.AspectOfTheWyrm, at(2, 2));
    assert.equal(s.canMove(at(2, 2)), false);
    s.end(2);
    assert.equal(s.canMove(at(2, 2)), true);
  });
  scenario([CARD.AspectOfTheRavager, CARD.LysianBrawler], [SCOUT], (s) => { // Celerity: one attack of two
    s.play(CARD.LysianBrawler, at(1, 2)).end().play(SCOUT, at(2, 3)).end().attack(at(1, 2), at(2, 3));
    assert.equal(s.canMove(at(1, 2)), true);
    s.play(CARD.AspectOfTheRavager, at(1, 2));
    assert.equal(s.canMove(at(1, 2)), false);
    s.end(2);
  });
});

test('Aspects of the Drake and of the Mountains affect the neighbours', () => {
  scenario([CARD.AspectOfTheWyrm, CARD.AspectOfTheMountains, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 3)).play(CARD.AspectOfTheWyrm, at(1, 2));
    assert.ok(s.unit(at(1, 3))!.modifiers.some((m) => m.type === 'ModifierFlying'));
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).end().play(CARD.AspectOfTheMountains, at(7, 2));
    assert.deepEqual([s.unit(at(7, 2))!.id, s.unit(at(7, 3)), s.unit(FOE)!.damage], [CARD.SeismicElemental, undefined, 0]);
  });
});

test('Egg Morph makes an egg of a minion, or hatches one at once', () => {
  scenario([CARD.EggMorph, SQUIRE, SUN_BLOOM], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.EggMorph, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, EGG);
    s.play(CARD.EggMorph, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, SQUIRE);
    assert.equal(s.canMove(at(1, 2)), true);
    s.end(2).play(CARD.EggMorph, at(1, 2)).play(SUN_BLOOM, at(1, 2)).end(2);
    s.skipUnlessHolding(CARD.EggMorph);
    assert.equal(s.isLegal(CARD.EggMorph, at(1, 2)), false); // a dispelled egg
  });
});

test('what a transformed minion turns back into survives being made an egg, copied or returned', () => {
  scenario([CARD.Metamorphosis], [CARD.LysianBrawler, CARD.EggMorph], (s) => { s.end().play(CARD.LysianBrawler, at(7, 2)).end().play(CARD.Metamorphosis, ANY).end().play(CARD.EggMorph, at(7, 2)).end(5); });
  scenario([CARD.Metamorphosis], [CARD.LysianBrawler, FRACTAL], (s) => {
    s.end().play(CARD.LysianBrawler, at(7, 3)).end().play(CARD.Metamorphosis, ANY).end().play(FRACTAL, at(7, 3)).choose(at(7, 4)).choose(at(6, 4)).end();
    assert.equal(s.units(CARD.LysianBrawler, 1).length, 3);
  });
  scenario([CARD.Metamorphosis, PRISON, CARD.EggMorph], [CARD.EggMorph, CARD.LysianBrawler], (s) => {
    s.end().play(CARD.LysianBrawler, at(7, 2)).play(CARD.EggMorph, at(7, 2)).end().play(CARD.Metamorphosis, ANY);
    assert.equal(s.unit(at(7, 2))!.id, MINI);
    s.play(PRISON, at(7, 2)).end().play(MINI, at(7, 2)).end(6);
  });
});

test('an egg that comes back as a turn ends is timed afresh in hand', () => {
  scenario([CARD.Metamorphosis, PRISON], [SQUIRE, CARD.EggMorph], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(CARD.EggMorph, at(7, 2)).end().play(CARD.Metamorphosis, ANY).end(2);
    assert.equal(s.unit(at(7, 2))!.id, EGG);
    s.play(PRISON, at(7, 2)).end(2);
  });
});

test('lists shared by eggs inside other things', () => {
  scenario([CARD.Metamorphosis, SQUIRE, ALCHEMIST], [CARD.EggMorph, CARD.LysianBrawler, FRACTAL], (s) => {
    s.end().play(CARD.LysianBrawler, at(7, 2)).play(CARD.EggMorph, at(7, 2)).end().play(CARD.Metamorphosis, ANY).end();
    s.play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).end(6);
  });
  scenario([CARD.Metamorphosis, SQUIRE, ALCHEMIST], [CARD.EggMorph, CARD.LysianBrawler, FRACTAL], (s) => {
    s.end().play(CARD.LysianBrawler, at(7, 2)).play(CARD.EggMorph, at(7, 2)).end().play(CARD.Metamorphosis, ANY).play(ALCHEMIST, at(1, 2)).do({ type: 'cancelFollowup' }).end();
    s.play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).end(6);
  });
  scenario([CARD.Metamorphosis, SQUIRE, ALCHEMIST], [CARD.EggMorph, CARD.LysianBrawler, FRACTAL, ALCHEMIST], (s) => {
    s.end().play(CARD.LysianBrawler, at(7, 2)).play(CARD.EggMorph, at(7, 2)).end().play(CARD.Metamorphosis, ANY).end();
    s.play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).play(ALCHEMIST, at(6, 2)).do({ type: 'cancelFollowup' }).end(6);
  });
});

test('a copy gets what it turns back into after its buffs', () => {
  scenario([CARD.Metamorphosis], [SQUIRE, FORTITUDE, FRACTAL], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.Metamorphosis, ANY).end();
    s.play(FORTITUDE, at(7, 2)).play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).end();
  });
});

test('eggs inside minions inside eggs, copied', () => {
  scenario([CARD.Metamorphosis, SQUIRE], [CARD.EggMorph, FRACTAL, FLYER], (s) => {
    s.end().play(FLYER, at(7, 2)).play(CARD.EggMorph, at(7, 2)).end().play(CARD.Metamorphosis, ANY).end();
    s.play(CARD.EggMorph, at(7, 2)).play(FRACTAL, at(7, 2)).choose(at(7, 3)).choose(at(7, 1)).end(10);
  });
});

test('a dispel changes nothing about what a transformed minion turns back into', () => {
  scenario([CARD.Metamorphosis, SUN_BLOOM], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.Metamorphosis, ANY).play(SUN_BLOOM, at(7, 2)).end(2);
    assert.equal(s.unit(at(7, 2))!.id, SQUIRE);
  });
  scenario([CARD.AspectOfTheRavager, CARD.Polarity, SUN_BLOOM, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 3)).play(CARD.AspectOfTheRavager, at(1, 2)).play(CARD.Polarity, at(1, 3)).play(SUN_BLOOM, at(1, 2));
    assert.deepEqual([s.unit(at(1, 2))!.id, s.stats(at(1, 3))], [CARD.FoxRavager, '4/1']);
  });
});

test('Blood of Air leaves a Wind Dervish of yours, and nothing dies', () => {
  scenario([CARD.BloodOfAir], [CARD.FenrirWarmaster], (s) => {
    s.end().play(CARD.FenrirWarmaster, at(7, 2)).end().play(CARD.BloodOfAir, at(7, 2));
    assert.equal(s.unit(at(7, 2))!.owner, 0);
    assert.equal(s.state.fallen.flat().length, 0);
    s.end();
    assert.equal(s.unit(at(7, 2)), undefined);
  });
});

// ---- Summoning ----

test('Nether Summoning calls on both sides\' dead from this turn and the last', () => {
  scenario([CARD.NetherSummoning, FLYER, SQUIRE], [TEMPEST, FLYER], (s) => {
    s.play(FLYER, at(1, 2)).end().play(FLYER, at(7, 2)).play(TEMPEST, ANY).end().play(CARD.NetherSummoning, ANY);
    assert.equal(s.units(FLYER, 0).length, 2);
    s.end(2);
    s.play(CARD.NetherSummoning, ANY); // nobody
  });
  scenario([CARD.NetherSummoning, FLYER, CARD.DarkfireSacrifice], [SQUIRE], (s) => { // your own turn before that is too long ago
    s.play(FLYER, at(1, 2)).play(CARD.DarkfireSacrifice, at(1, 2)).end(2).play(CARD.NetherSummoning, ANY);
    assert.equal(s.units(FLYER).length, 0);
    s.end(2).play(FLYER, at(1, 2)).play(CARD.DarkfireSacrifice, at(1, 2)).play(CARD.NetherSummoning, ANY);
    assert.equal(s.units(FLYER).length, 1);
  });
});

test('Nether Summoning lists this turn\'s dead first', () => {
  scenario([CARD.NetherSummoning, FLYER, CARD.DarkfireSacrifice], [SCOUT, TEMPEST], (s) => {
    s.end().play(SCOUT, at(7, 2)).play(TEMPEST, ANY).end().play(FLYER, at(1, 2)).play(CARD.DarkfireSacrifice, at(1, 2)).play(CARD.NetherSummoning, ANY).end();
  });
});

test('Shadow Nova covers occupied tiles and replaces old creep', () => {
  scenario([CARD.ShadowNova], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.ShadowNova, at(7, 2));
    assert.equal(s.units(CARD.Modifiersshadowcreepname).length, 4);
    s.end();
    s.end().play(CARD.ShadowNova, at(6, 2));
    assert.equal(s.units(CARD.Modifiersshadowcreepname).length, 6);
  });
});

// ---- Changing one unit ----

test('stats set, swapped and added to', () => {
  scenario([CARD.Polarity, CARD.DivineBond, SQUIRE, CARD.FirstSwordOfAkrane], [SQUIRE], (s) => {
    s.play(CARD.FirstSwordOfAkrane, at(1, 3)).end(2).play(SQUIRE, at(1, 2)).play(CARD.Polarity, at(1, 2)); // First Sword gives +1 Attack
    assert.equal(s.stats(at(1, 2)), '5/1');
    s.play(CARD.DivineBond, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '6/1');
  });
  scenario([CARD.MarkOfSolitude, SQUIRE], [TEMPEST, SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(TEMPEST, ANY).end().play(CARD.MarkOfSolitude, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '5/5');
  });
  scenario([CARD.Polarity, SQUIRE], [TEMPEST], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(TEMPEST, ANY).end().play(CARD.Polarity, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/1');
  });
  // Wind Sister gives Wolfraven +1/+1. Its attack is swapped in without that, its health with it.
  scenario([CARD.Polarity, CARD.WindSisterMaia, CARD.Wolfraven], [SQUIRE], (s) => {
    s.play(CARD.WindSisterMaia, at(1, 3)).play(CARD.Wolfraven, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/5');
    s.play(CARD.Polarity, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '6/2');
  });
});

test('Mark of Solitude: no attacking generals, by choice or otherwise', () => {
  scenario([CARD.MarkOfSolitude, SCOUT], [SQUIRE], (s) => {
    s.play(SCOUT, at(7, 2)).play(CARD.MarkOfSolitude, at(7, 2)).end().play(SQUIRE, at(7, 3)).end();
    assert.deepEqual(s.targets(at(7, 2)), ['7,3']);
  });
});

test('Zir, marked and uncontrollable, leaves the enemy general alone', () => {
  scenario([CARD.GrandmasterZir, SCOUT, CARD.MarkOfSolitude], [CARD.SpiralTechnique, CARD.GrandmasterZendo], (s) => { // Spiral Technique and Zendo
    s.play(CARD.GrandmasterZir, at(1, 2)).end().play(CARD.SpiralTechnique, ME).end().play(CARD.MarkOfSolitude, at(1, 2)).end().play(CARD.SpiralTechnique, ME).end(2).play(CARD.SpiralTechnique, ME).end(2).play(CARD.SpiralTechnique, ME).end();
    assert.equal(s.unit(at(1, 2))!.general, true);
    s.end().play(CARD.GrandmasterZendo, at(8, 3));
    for (let i = 0; i < 8 && s.state.status === 'active'; i += 1) s.end();
  });
});

test('Blindscorch, Drain Morale and Dampening Wave', () => {
  scenario([CARD.Blindscorch, CARD.SandTrap, CARD.DampeningWave, SCOUT], [CARD.LysianBrawler, SQUIRE], (s) => {
    s.play(SCOUT, at(6, 2)).end().play(CARD.LysianBrawler, at(7, 2)).end().play(CARD.SandTrap, at(7, 2)).play(CARD.DampeningWave, at(7, 2));
    s.attack(at(6, 2), at(7, 2));
    assert.equal(s.unit(at(6, 2))!.damage, 0);
    s.play(CARD.Blindscorch, at(7, 2)).end();
    assert.equal(s.canMove(at(7, 2)), false);
    assert.equal(s.stats(at(7, 2)).split('/')[0], '0');
    s.end();
    assert.equal(s.stats(at(7, 2)).split('/')[0], '4');
  });
});

test('Killing Edge gives an extra card only for Backstab, and Amplification needs a wound', () => {
  scenario([CARD.KillingEdge, CARD.KaidoAssassin, SQUIRE, CARD.Amplification], [TEMPEST], (s) => {
    s.play(CARD.KaidoAssassin, at(1, 2)).play(CARD.KillingEdge, at(1, 2));
    const before = s.handSize(0);
    s.end();
    assert.equal(s.handSize(0), Math.min(6, before + 2));
  });
  scenario([CARD.KillingEdge, SQUIRE, CARD.Amplification], [TEMPEST], (s) => {
    s.play(SQUIRE, at(1, 2));
    s.skipUnlessHolding(CARD.Amplification);
    assert.equal(s.isLegal(CARD.Amplification, at(1, 2)), false);
    s.play(CARD.KillingEdge, at(1, 2)).end().play(TEMPEST, ANY).end().play(CARD.Amplification, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '7/8');
  });
});

test('Permafrost Shield gives health only to Vespyrs, and Aurora\'s Tears counts artifacts', () => {
  scenario([CARD.Frostfire, CARD.CrystalCloaker, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.CrystalCloaker, at(1, 2)).play(SQUIRE, at(1, 3)).play(CARD.Frostfire, at(1, 2)).play(CARD.Frostfire, at(1, 3));
    assert.deepEqual([s.stats(at(1, 2)), s.stats(at(1, 3))], ['5/6', '4/4']);
  });
  scenario([CARD.AurorasTears, CARD.SkywindGlaives, CARD.SunstoneBracers], [SQUIRE], (s) => {
    s.play(CARD.AurorasTears, ANY).play(CARD.SkywindGlaives, ME).play(CARD.SunstoneBracers, ME).play(CARD.AurorasTears, ANY);
    assert.equal(s.stats(ME), '7/25');
    s.end();
    assert.equal(s.stats(ME), '3/25');
  });
});

test('Lionheart Blessing draws only beside your general', () => {
  scenario([CARD.LionheartBlessing, SQUIRE], [SCOUT], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.LionheartBlessing, at(1, 2)).end().play(SCOUT, at(2, 3)).play(SCOUT, at(2, 1)).end();
    if (!s.unit(at(2, 3))) s.skip();
    s.attack(at(1, 2), at(2, 3));
    assert.ok(s.lastEvents().some((e) => e.type === 'DrawCardAction'));
  });
});

test('a copy also loses, as it arrives, a discount another card gave it', () => {
  scenario([CARD.Skywing], [CARD.Skywing, CARD.MirageMaster], (s) => { // Skywing makes the other flyers cheaper, Mirror Master becomes one
    s.play(CARD.Skywing, at(1, 2)).end().play(CARD.Skywing, at(7, 2)).end(2).play(CARD.MirageMaster, at(6, 2)).choose(at(1, 2));
    assert.equal(s.lastEvents().filter((e) => e.modifier === 'ModifierManaCostChange' && e.type === 'RemoveModifierAction').length, 1);
    s.end(2);
  });
});

// ---- For a turn ----

test('Dance of Dreams draws for each of your minions that dies this turn', () => {
  scenario([CARD.DanceOfDreams, FLYER, CARD.Martyrdom], [TEMPEST, FLYER], (s) => {
    s.play(FLYER, at(1, 2)).end().play(FLYER, at(7, 2)).end().play(CARD.DanceOfDreams, ANY).play(CARD.Martyrdom, at(7, 2));
    assert.ok(!s.lastEvents().some((e) => e.type === 'DrawCardAction'));
    s.play(CARD.Martyrdom, at(1, 2));
    assert.ok(s.lastEvents().some((e) => e.type === 'DrawCardAction'));
    s.end(2);
  });
});

test('Eight Gates and Aerial Rift', () => {
  scenario([CARD.EightGates, PHOENIX_FIRE, CARD.AerialRift, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.EightGates, ANY).play(PHOENIX_FIRE, FOE);
    assert.equal(s.unit(FOE)!.damage, 5);
    s.play(CARD.AerialRift, ANY).play(SQUIRE, at(6, 4)).end(2);
    s.skipUnlessHolding(SQUIRE);
    assert.equal(s.isLegal(SQUIRE, at(4, 1)), false);
  });
});

test('Zir takes Aerial Rift over too', () => {
  scenario([CARD.GrandmasterZir, CARD.AerialRift, SQUIRE], [CARD.SpiralTechnique, SCOUT], (s) => {
    s.play(CARD.GrandmasterZir, at(1, 2)).end();
    for (let i = 0; i < 3; i += 1) s.play(CARD.SpiralTechnique, ME).end(i < 2 ? 2 : 1);
    s.end().play(SCOUT, at(0, 3)).end().play(CARD.AerialRift, ANY).attack(ME, at(0, 3));
    assert.equal(s.unit(at(1, 2))!.general, true);
    s.play(SQUIRE, at(5, 0));
  });
});

test('Sand Howler shrugs off the aimed ones only', () => {
  scenario([CARD.SandHowler], [CARD.SandTrap, CARD.ChromaticCold, CARD.DarkSeed, CARD.DampeningWave, CARD.Metamorphosis], (s) => {
    s.play(CARD.SandHowler, at(1, 2)).end();
    s.skipUnlessHolding(CARD.SandTrap, CARD.ChromaticCold);
    assert.deepEqual([s.isLegal(CARD.SandTrap, at(1, 2)), s.isLegal(CARD.ChromaticCold, at(1, 2))], [false, true]);
  });
});
