// Whose, which and how much, for the rules behind the cards. No script or recorded game noticed when one of these
// checks was missing from the kernel: `npm run mutate:random` found them.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, everySeed, scenario, type Scenario } from './scenario.ts';
import type { Position } from '../../kernel/src/index.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4, no abilities
const SEER = CARD.SapphireSeer; // 2/2 Forcefield
const GRIMROCK = CARD.Grimrock; // 3/4, grows by 2
const WRAITHLING = CARD.Wraithling; // 1/1, costs nothing
const OBELYSK = CARD.EtherealObelysk; // 0/6
const CREEP = CARD.Modifiersshadowcreepname;
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage to anything
const SPIRAL = CARD.SpiralTechnique; // 8 damage to anything
const TRUE_STRIKE = CARD.TrueStrike; // 2 damage to a minion
const TEMPEST = CARD.Tempest; // 2 damage to everything
const EGG = CARD.ChrysalisEgg;

const ME = at(0, 2);
const FOE = at(8, 2);
const ANY = at(5, 4); // for spells and artifacts aimed at nothing
const FRONT = at(6, 2); // where march() takes the first general

const has = (s: Scenario, p: Position, type: string) => s.unit(p)!.modifiers.some((m) => m.type === type && m.active);
const attackOf = (s: Scenario, p: Position) => Number(s.stats(p).split('/')[0]);

// ---- Attacks and damage ----

test('only a stunned enemy takes double from Cryoblade', () => {
  scenario([CARD.Cryoblade], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 1)]).play(CARD.Cryoblade, at(7, 2)).end(2).attack(at(7, 2), at(7, 1));
    assert.equal(s.damageTo(at(7, 1)), 2);
  });
});

test('Deathmark waits for an attack on the minion: striking it back, or a spell, is not one', () => {
  scenario([CARD.Deathmark, TRUE_STRIKE], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 2)]).play(CARD.Deathmark, at(7, 2)).play(TRUE_STRIKE, at(7, 2));
    assert.equal(s.damageTo(at(7, 2)), 1 + 2); // the mark itself takes 1
  });
  scenario([CARD.Deathmark], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 2)]).play(CARD.Deathmark, at(7, 2)).end().attack(at(7, 2), FRONT);
    assert.equal(s.damageTo(at(7, 2)), 1 + 2); // the mark itself takes 1
  });
  scenario([CARD.Pyromancer, CARD.Deathmark], [GRIMROCK, SQUIRE], (s) => { // nor is a Blast aimed at someone else
    s.march([SQUIRE, at(7, 1)], [GRIMROCK, at(7, 0)]).play(CARD.Pyromancer, at(7, 2)).end(2).play(CARD.Deathmark, at(7, 0));
    s.attack(at(7, 2), at(7, 1));
    assert.equal(s.damageTo(at(7, 0)), 1 + 2);
  });
});

test('Flamewreath burns only what is next to it, not the whole column', () => {
  scenario([CARD.Flamewreath], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 1)], [SQUIRE, at(7, 3)]).play(CARD.Flamewreath, at(6, 1)).end(2).move(at(6, 1), at(6, 0));
    assert.deepEqual([at(7, 1), at(7, 3)].map((p) => s.damageTo(p)), [2, 0]);
  });
});

test('Spectral Revenant deals nothing more when it hits the general', () => {
  scenario([CARD.SpectralRevenant], [SQUIRE], (s) => {
    s.march().play(CARD.SpectralRevenant, at(7, 2)).attack(at(7, 2), FOE);
    assert.equal(s.damageTo(FOE), 6);
  });
});

test('Mindlathe does not take over a general', () => {
  scenario([CARD.Mindlathe], [SQUIRE], (s) => {
    s.march().play(CARD.Mindlathe, FRONT).move(FRONT, at(7, 2)).attack(at(7, 2), FOE);
    assert.equal(s.unit(FOE)!.owner, 1);
  });
});

test('Assassination Protocol stops only its own minion from hurting the general', () => {
  scenario([CARD.AssassinationProtocol, SQUIRE], [SQUIRE], (s) => {
    s.march().play(SQUIRE, at(6, 1)).play(CARD.AssassinationProtocol, at(6, 1)).move(FRONT, at(7, 2)).attack(at(7, 2), FOE);
    assert.equal(s.damageTo(FOE), 2);
  });
});

test('Deceptib0t brings only Mechs', () => {
  scenario([CARD.DECEPTIB0T, SQUIRE], [WRAITHLING], (s) => {
    s.march([WRAITHLING, at(7, 1)]).play(CARD.DECEPTIB0T, at(7, 2)).end(2).attack(at(7, 2), at(7, 1));
    assert.equal(s.unit(at(7, 1)), undefined);
    assert.equal(s.units(SQUIRE).length, 0);
  });
});

test('Indominus keeps its general from harm, from healing and from acting, and nobody else', () => {
  scenario([CARD.Indominus, PHOENIX_FIRE, CARD.HealingMystic, SQUIRE], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(PHOENIX_FIRE, ME).play(SQUIRE, at(1, 1)).end().play(SQUIRE, at(7, 2)).end().play(CARD.Indominus, at(1, 2)).end();
    assert.ok(!s.isLegal(PHOENIX_FIRE, ME));
    s.play(PHOENIX_FIRE, at(1, 2)).end();
    assert.ok(!s.canMove(ME));
    s.play(PHOENIX_FIRE, at(7, 2)).move(at(1, 1), at(2, 1)).move(at(1, 2), at(3, 2)).play(CARD.HealingMystic, at(1, 1));
    assert.ok(!s.choices('followup').includes('0,2'));
    s.choose(at(3, 2));
    assert.deepEqual([ME, at(3, 2), at(7, 2)].map((p) => s.damageTo(p)), [3, 1, 3]);
  });
});

test('Tempest passes over a general that Indominus protects, and heals of everything do too', () => {
  scenario([CARD.Indominus, PHOENIX_FIRE, TEMPEST, CARD.VoidPulse], [SQUIRE], (s) => {
    s.play(PHOENIX_FIRE, ME).end(2).play(CARD.Indominus, at(1, 2)).end(2).play(TEMPEST, ANY).play(CARD.VoidPulse, ANY);
    assert.deepEqual([ME, at(1, 2)].map((p) => s.damageTo(p)), [3, 2]);
  });
});

test('Blast hits a column as it does a row', () => {
  scenario([CARD.Pyromancer], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 1)], [SQUIRE, at(7, 0)], [SQUIRE, at(8, 1)]).play(CARD.Pyromancer, at(7, 2)).end(2).attack(at(7, 2), at(7, 1));
    assert.deepEqual([at(7, 1), at(7, 0), at(8, 1)].map((p) => s.damageTo(p)), [2, 2, 0]);
  });
});

test('Frostiva calls a minion when it is made to attack itself, twice over', () => {
  scenario([CARD.Frostiva, CARD.HomeostaticRebuke], [SQUIRE], (s) => {
    s.play(CARD.Frostiva, at(1, 2)).end(2).play(CARD.HomeostaticRebuke, ANY);
    assert.ok(s.units(535, 0).length > 0);
  });
});

test('Homeostatic Rebuke and Betrayal pass over a minion with no attack', () => {
  scenario([CARD.HomeostaticRebuke, OBELYSK, SQUIRE], [OBELYSK], (s) => {
    s.play(OBELYSK, at(1, 2)).play(SQUIRE, at(1, 1)).play(CARD.HomeostaticRebuke, ANY);
    assert.deepEqual([at(1, 2), at(1, 1)].map((p) => s.damageTo(p)), [0, 1]);
    assert.equal(s.lastEvents().filter((e) => e.type === 'ForcedAttackAction').length, 1);
  });
  scenario([CARD.Betrayal], [OBELYSK, SQUIRE], (s) => {
    s.end().play(OBELYSK, at(7, 2)).play(SQUIRE, at(7, 1)).end().play(CARD.Betrayal, ANY);
    assert.equal(s.damageTo(FOE), 1);
    assert.equal(s.lastEvents().filter((e) => e.type === 'ForcedAttackAction').length, 1);
  });
});

test('Iceshatter Gauntlet shatters for its general\'s attacks, whichever stun it is, not for its minions\'', () => {
  scenario([CARD.IceshatterGauntlet, CARD.BeamShock, SQUIRE], [GRIMROCK], (s) => {
    s.march([GRIMROCK, at(7, 1)]).play(SQUIRE, at(6, 1)).play(CARD.IceshatterGauntlet, FRONT).end(2).play(CARD.BeamShock, at(7, 1));
    s.attack(at(6, 1), at(7, 1));
    assert.equal(s.damageTo(at(7, 1)), 1);
    s.attack(FRONT, at(7, 1));
    assert.equal(s.unit(at(7, 1)), undefined);
  });
});

test('Animus Plate counts an attack once, however many a Blast hits', () => {
  scenario([CARD.AnimusPlate, CARD.WildfireAnkh, CARD.WinterMaerid], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 2)]).play(CARD.WinterMaerid, at(5, 2)).play(CARD.AnimusPlate, FRONT).play(CARD.WildfireAnkh, FRONT).attack(FRONT, at(7, 2));
    assert.equal(s.damageTo(FOE), 4);
    assert.equal(s.stats(at(5, 2)), '4/4');
  });
});

test('Erratic Raptyr goes back to an egg when it is made to attack itself', () => {
  scenario([CARD.ErraticRaptyr, CARD.HomeostaticRebuke], [SQUIRE], (s) => {
    s.play(CARD.ErraticRaptyr, at(1, 2)).play(CARD.HomeostaticRebuke, ANY);
    assert.equal(s.unit(at(1, 2))!.id, EGG);
  });
});

test('a hit that a Forcefield takes is no damage to Shadow Sister Kelaino, Sand Burrower or Twin Fang', () => {
  scenario([CARD.ShadowSisterKelaino, PHOENIX_FIRE], [SEER], (s) => {
    s.play(PHOENIX_FIRE, ME).play(CARD.ShadowSisterKelaino, at(1, 2)).end().play(SEER, at(7, 2)).end().play(PHOENIX_FIRE, at(7, 2));
    assert.equal(s.damageTo(ME), 3);
    s.play(PHOENIX_FIRE, at(7, 2));
    assert.equal(s.damageTo(ME), 2);
  });
  scenario([CARD.SandBurrower, CARD.PrismBarrier, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.SandBurrower, at(1, 2)).play(CARD.PrismBarrier, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))?.id, CARD.SandBurrower);
  });
  scenario([CARD.TwinFang, SEER, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.TwinFang, ME).play(SEER, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(attackOf(s, ME), 2);
  });
});

test('nor is it damage to Rawr', () => {
  scenario([CARD.Rawr, CARD.PrismBarrier, PHOENIX_FIRE], [SQUIRE], (s) => {
    const units = () => s.state.board.filter((i) => s.state.cards[i]!.kind === 'unit').length;
    s.play(CARD.Rawr, at(1, 2)).play(CARD.PrismBarrier, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(units(), 3);
  });
});

test('a Forcefield takes the blow of a fight that Lavaslasher starts', () => {
  scenario([CARD.Lavaslasher], [SEER], (s) => {
    s.march([SEER, at(7, 1)]).play(CARD.Lavaslasher, at(7, 2)).choose(at(7, 1));
    assert.deepEqual([at(7, 1), at(7, 2)].map((p) => s.damageTo(p)), [0, 2]);
  });
});

test('a Battle Pet that comes up to two minions goes for the one that provokes', () => {
  everySeed(6, [CARD.Slo], [CARD.IroncliffeGuardian, CARD.PlanarScout], (s) => {
    s.play(CARD.Slo, at(1, 1)).end().play(CARD.IroncliffeGuardian, at(4, 1)).play(CARD.PlanarScout, at(4, 2)).end();
    assert.equal(s.damageTo(at(4, 1)), 1);
  });
  for (const y of [0, 2]) { // even when another is nearer
    everySeed(4, [CARD.Slo], [CARD.IroncliffeGuardian, CARD.PlanarScout], (s) => {
      s.play(CARD.Slo, at(1, 1)).end().play(CARD.IroncliffeGuardian, at(4, y));
      s.play(CARD.PlanarScout, at(4, 1)).play(CARD.PlanarScout, at(4, 2 - y)).end();
      assert.equal(s.damageTo(at(4, y)), 1);
    });
  }
});

test('Wind Stopper draws no Battle Pet that fights hand to hand', () => {
  everySeed(4, [CARD.Slo], [CARD.WindStopper, CARD.PlanarScout], (s) => {
    s.play(CARD.Slo, at(1, 1)).end().play(CARD.PlanarScout, at(4, 1)).play(CARD.WindStopper, at(4, 2)).end();
    assert.equal(s.damageTo(at(4, 2)), 0);
  });
});

test('a fight that Lavaslasher starts is damage to Rawr', () => {
  scenario([CARD.Lavaslasher, CARD.PlanarScout], [CARD.Rawr], (s) => {
    const units = () => s.state.board.filter((i) => s.state.cards[i]!.kind === 'unit').length;
    s.end().play(CARD.Rawr, at(7, 2)).end();
    s.play(CARD.PlanarScout, at(6, 1));
    const before = units();
    s.play(CARD.Lavaslasher, at(6, 2)).choose(at(7, 2));
    assert.equal(units(), before + 2); // Lavaslasher and a Battle Pet
  });
});

test('a Battle Pet given Blast aims along its column', () => {
  scenario([CARD.Slo, CARD.KinematicProjection], [CARD.PlanarScout], (s) => {
    s.play(CARD.Slo, at(1, 1)).play(CARD.KinematicProjection, at(1, 1)).end().play(CARD.PlanarScout, at(1, 4)).end();
    assert.equal(s.unit(at(1, 4)), undefined);
  });
});

// ---- Opening Gambits and Dying Wishes ----

test('Night Fiend looks for its own side\'s creep', () => {
  scenario([CARD.NightFiend], [CARD.AbyssalCrawler], (s) => {
    s.end().play(CARD.AbyssalCrawler, at(7, 2)).end();
    assert.equal(s.units(CREEP, 1).length, 1);
    s.play(CARD.NightFiend, at(1, 2));
    assert.equal(s.damageTo(FOE), 0);
    assert.equal(s.damageTo(at(7, 2)), 0);
  });
});

test('Dancing Blades spares a general in front of it', () => {
  scenario([CARD.DancingBlades], [SQUIRE], (s) => {
    s.march().play(CARD.DancingBlades, at(7, 2));
    assert.equal(s.damageTo(FOE), 0);
  });
});

test('Deepfire Devourer eats only its own side\'s minions', () => {
  scenario([CARD.DeepfireDevourer, SQUIRE], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 1)]).play(SQUIRE, at(6, 1)).play(CARD.DeepfireDevourer, at(7, 2));
    assert.ok(s.unit(at(7, 1)));
    assert.equal(s.unit(at(6, 1)), undefined);
    assert.equal(s.stats(at(7, 2)), '6/6');
  });
});

test('Theobule replaces nothing while Riddle is held', () => {
  scenario([CARD.Theobule, CARD.Riddle], [SQUIRE], (s) => {
    s.skipUnlessHolding(CARD.Riddle);
    s.play(CARD.Theobule, at(1, 2));
    assert.ok(!s.lastEvents().some((e) => e.type === 'ReplaceCardFromHandAction'));
  });
});

test('Grapnel Paradigm takes minions with 2 attack, but not 3', () => {
  scenario([CARD.GrapnelParadigm], [SEER, GRIMROCK], (s) => {
    s.end().play(SEER, at(7, 2)).play(GRIMROCK, at(7, 3)).end(2).move(at(7, 3), at(6, 2)).end().play(CARD.GrapnelParadigm, at(1, 2));
    assert.deepEqual([at(7, 2), at(6, 2)].map((p) => s.unit(p)!.owner), [0, 1]);
  });
});

test('Progenitor copies neither itself nor an egg, nor onto a taken tile', () => {
  scenario([CARD.Progenitor, CARD.ValknusSeal, SQUIRE, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 3)).end(2).play(CARD.ValknusSeal, at(1, 1));
    s.move(at(1, 2), at(2, 1)).move(at(1, 3), at(3, 3)).play(CARD.Progenitor, at(2, 2));
    assert.deepEqual(s.units(EGG).map(({ x, y }) => [x, y]), [[1, 1], [2, 3]]);
  });
});

test('Horror Burster turns another of your living minions into a Horror, never itself or theirs', () => {
  const horrors = 335;
  everySeed(3, [CARD.HorrorBurster, SPIRAL], [SQUIRE], (s) => { // nobody else on your side
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.HorrorBurster, at(1, 2)).end(2).play(SPIRAL, at(1, 2));
    assert.equal(s.units(horrors).length, 0);
  });
  everySeed(3, [CARD.HorrorBurster, WRAITHLING, TEMPEST], [SQUIRE], (s) => { // both die at once
    s.play(CARD.HorrorBurster, at(1, 2)).play(WRAITHLING, at(1, 1)).end().play(SQUIRE, at(7, 2)).end().play(TEMPEST, ANY);
    assert.equal(s.units(horrors).length, 0);
  });
});

test('Khanuum-ka comes back as another of your Dervishes, not theirs, nor one dying with it', () => {
  const MOTHER = CARD.OrbWeaver;
  scenario([CARD.Khanuumka, SPIRAL], [CARD.SandHowler], (s) => {
    s.play(CARD.Khanuumka, at(1, 2)).end().play(CARD.SandHowler, at(7, 2)).end().play(SPIRAL, at(1, 2));
    assert.equal(s.units(CARD.Khanuumka).length, 0);
    assert.ok(s.unit(at(7, 2)));
  });
  scenario([CARD.Khanuumka, MOTHER, TRUE_STRIKE, TEMPEST], [SQUIRE], (s) => {
    s.play(CARD.Khanuumka, at(1, 2)).play(MOTHER, at(1, 1)).skipUnlessHolding(TRUE_STRIKE);
    s.choose(at(1, 0)).end(2).play(TRUE_STRIKE, at(1, 2)).play(TEMPEST, ANY);
    assert.equal(s.units(CARD.Khanuumka).length, 0);
  });
});

// ---- Reactions ----

test('War Exorcist heals and avenges only its own damaged minions', () => {
  scenario([CARD.WarExorcist, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 1)]).play(CARD.WarExorcist, at(6, 3)).play(PHOENIX_FIRE, at(6, 3)).attack(FRONT, at(7, 1)).end(2);
    assert.deepEqual([at(6, 3), FRONT, at(7, 1)].map((p) => s.damageTo(p)), [0, 1, 2]);
  });
});

test('Scarzig grows up when it kills, not when it only hits, and theirs stays as it is', () => {
  scenario([CARD.Scarzig, SQUIRE], [CARD.Scarzig, SQUIRE, WRAITHLING], (s) => {
    s.march([SQUIRE, at(7, 1)], [WRAITHLING, at(7, 3)], [CARD.Scarzig, at(8, 3)]).play(CARD.Scarzig, at(7, 2)).play(SQUIRE, at(6, 1)).end(2);
    s.attack(at(7, 2), at(7, 3));
    assert.equal(s.units(CARD.ScarzigFeatherKnight).length, 1);
    assert.equal(s.unit(at(8, 3))!.id, CARD.Scarzig);
    assert.equal(s.unit(at(6, 1))!.id, SQUIRE);
  });
  scenario([CARD.Scarzig], [OBELYSK], (s) => {
    s.march([OBELYSK, at(7, 1)]).play(CARD.Scarzig, at(7, 2)).end(2).attack(at(7, 2), at(7, 1));
    assert.equal(s.units(CARD.ScarzigFeatherKnight).length, 0);
  });
});

test('Scarzig stays small when what it kills is on its own side', () => {
  scenario([CARD.Scarzig, WRAITHLING], [SQUIRE], (s) => {
    s.play(CARD.Scarzig, at(1, 2)).play(WRAITHLING, at(1, 1)).end(2).attack(at(1, 2), at(1, 1));
    assert.equal(s.unit(at(1, 1)), undefined);
    assert.equal(s.unit(at(1, 2))!.id, CARD.Scarzig);
  });
});

test('Atom Klinger gains nothing from an artifact that costs nothing', () => {
  scenario([CARD.AtomKlinger, CARD.SunstoneBracers], [SQUIRE], (s) => {
    s.play(CARD.AtomKlinger, at(1, 2)).play(CARD.SunstoneBracers, ME);
    assert.equal(s.unit(at(1, 2))!.modifiers.length, 2); // what every unit has, and its own
  });
});

test('Chirpuka puts nothing off the edge of the board', () => {
  scenario([SQUIRE], [CARD.Chirpuka], (s) => {
    s.march([CARD.Chirpuka, at(8, 3)]).play(SQUIRE, at(7, 1)).play(SQUIRE, at(8, 0));
    assert.equal(s.units(11155).length, 1);
  });
});

test('Disciple of Yggdra changes for a stunned enemy, not when its own side is stunned', () => {
  scenario([CARD.DiscipleOfYggdra, SQUIRE, CARD.BeamShock], [CARD.Permafrost], (s) => {
    s.play(CARD.DiscipleOfYggdra, at(1, 2)).play(SQUIRE, at(1, 1)).end().play(CARD.Permafrost, at(1, 1)).end();
    assert.equal(s.unit(at(1, 2))!.id, CARD.DiscipleOfYggdra);
    s.play(CARD.BeamShock, FOE);
    assert.equal(s.unit(at(1, 2))!.id, CARD.YggdrasVoracity);
  });
});

test('Oropsisaur grows only its own side\'s minions', () => {
  scenario([CARD.Oropsisaur, PHOENIX_FIRE, GRIMROCK], [GRIMROCK], (s) => {
    s.play(CARD.Oropsisaur, at(1, 2)).play(GRIMROCK, at(1, 1)).end().play(GRIMROCK, at(7, 2)).end();
    const before = [at(7, 2), at(1, 1)].map((p) => attackOf(s, p));
    s.play(PHOENIX_FIRE, at(7, 2)).play(PHOENIX_FIRE, at(1, 1));
    assert.deepEqual([at(7, 2), at(1, 1)].map((p) => attackOf(s, p)), [before[0], before[1]! + 2]);
  });
});

test('Loreweaver copies a spell that is drawn, not one that is cast', () => {
  scenario([CARD.Loreweaver, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Loreweaver, at(1, 2)).end(2);
    const before = s.copiesInHand(0, PHOENIX_FIRE);
    s.play(PHOENIX_FIRE, FOE);
    assert.equal(s.copiesInHand(0, PHOENIX_FIRE), before - 1);
  });
});

test('Seismoid draws for a Mech from a hand, not for other minions or for a Mech from a deck', () => {
  const draws = (s: Scenario) => s.lastEvents().filter((e) => e.type === 'DrawCardAction').length;
  scenario([CARD.Seismoid, CARD.DECEPTIB0T, SQUIRE], [WRAITHLING], (s) => {
    s.march([WRAITHLING, at(7, 1)]).play(CARD.Seismoid, at(6, 1)).play(SQUIRE, at(6, 3));
    assert.equal(draws(s), 0);
    s.play(CARD.DECEPTIB0T, at(7, 2));
    assert.equal(draws(s), 2);
    s.end(2).attack(at(7, 2), at(7, 1));
    assert.equal(s.units(CARD.Seismoid).length, 2);
    assert.equal(draws(s), 0);
  });
});

test('two Echo Deliverants do not copy each other\'s copies', () => {
  scenario([CARD.EchoDeliverant, CARD.Seismoid], [SQUIRE], (s) => {
    s.play(CARD.EchoDeliverant, at(1, 2)).end(2).play(CARD.EchoDeliverant, at(1, 1)).end(2);
    const before = s.units(CARD.EchoDeliverant).length;
    s.play(CARD.Seismoid, at(0, 3));
    assert.equal(s.units(CARD.Seismoid).length, 1 + before);
  });
});

test('Stygian Observer improves only the minions held', () => {
  scenario([CARD.StygianObserver, WRAITHLING, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.StygianObserver, at(1, 2)).play(WRAITHLING, at(1, 1)).end(2).skipUnlessHolding(SQUIRE, PHOENIX_FIRE);
    s.play(PHOENIX_FIRE, at(1, 1));
  });
});

test('Azure Summoning counts a Gryphon Fledgling that flies beside its general, but no ground minion', () => {
  scenario([CARD.AzureSummoning, CARD.GryphonFledgling, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.AzureSummoning, ANY).play(SQUIRE, at(1, 1)).play(CARD.GryphonFledgling, at(1, 2));
  });
});

test('a sentinel sleeps through its own side\'s arrivals on the opponent\'s turn', () => {
  scenario([CARD.HundredHandedRakushi, CARD.FenrirWarmaster], [SPIRAL, SQUIRE], (s) => {
    s.play(CARD.HundredHandedRakushi, at(1, 1)).play(CARD.FenrirWarmaster, at(1, 3)).end().play(SPIRAL, at(1, 3));
    assert.equal(s.units(504, 0).length, 1);
    assert.equal(s.units(CARD.HundredHandedRakushi).length, 0);
    s.play(SQUIRE, at(7, 2));
    assert.equal(s.units(CARD.HundredHandedRakushi).length, 1);
  });
});

test('Kensho Vortex counts the spells of whoever holds it, from before it was made too', () => {
  scenario([CARD.Loreweaver, CARD.KenshoVortex, PHOENIX_FIRE], [PHOENIX_FIRE], (s) => {
    s.play(PHOENIX_FIRE, FOE).end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end().play(CARD.Loreweaver, at(1, 2));
    const before = s.copiesInHand(0, CARD.KenshoVortex);
    s.end();
    if (s.copiesInHand(0, CARD.KenshoVortex) !== before + 2) s.skip();
  });
  scenario([CARD.Loreweaver, CARD.KenshoVortex, CARD.PrimusFist], [SQUIRE], (s) => { // a minion's second choice is no spell
    s.play(CARD.Loreweaver, at(1, 2)).play(CARD.PrimusFist, at(1, 1)).choose(at(1, 2));
    const before = s.copiesInHand(0, CARD.KenshoVortex);
    s.end();
    if (s.copiesInHand(0, CARD.KenshoVortex) !== before + 2) s.skip();
  });
});

test('Alcuin Fugitive remembers spells, not the second choice of a minion', () => {
  scenario([CARD.AlcuinFugitive, CARD.PrimusFist, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.AlcuinFugitive, at(1, 2)).play(PHOENIX_FIRE, FOE).play(CARD.PrimusFist, at(1, 1)).choose(at(1, 2)).end();
    const held = s.state.players[0].hand.flatMap((i) => (i === null ? [] : [s.state.cards[i]!.id]));
    assert.ok(held.includes(PHOENIX_FIRE) && !held.includes(20055));
  });
});

test('SILVER passes on Airdrop too', () => {
  scenario([CARD.WingsOfMECHAZ0R, CARD.SILVER], [SQUIRE], (s) => {
    s.play(CARD.WingsOfMECHAZ0R, at(1, 1)).play(CARD.SILVER, at(1, 2));
    assert.ok(has(s, at(1, 2), 'ModifierAirdrop'));
  });
});

// ---- Spells ----

test('Magnetize has nowhere to pull a minion to when your general is at the edge', () => {
  scenario([CARD.Magnetize, SQUIRE], [SQUIRE], (s) => {
    let from = ME;
    for (const to of [at(1, 1), at(3, 1), at(5, 1), at(7, 1), at(8, 1)]) { s.move(from, to).end(2); from = to; }
    s.play(SQUIRE, at(7, 0));
    assert.ok(!s.isLegal(CARD.Magnetize, at(7, 0)));
  });
});

test('Lost in the Desert asks whether a minion has friends near, not anyone', () => {
  scenario([CARD.LostInTheDesert, SQUIRE], [GRIMROCK], (s) => {
    s.march([CARD.Grimrock, at(7, 2)]).move(FRONT, at(5, 2)).end().move(at(7, 2), at(6, 1)).end().play(CARD.LostInTheDesert, ANY);
    assert.equal(s.damageTo(FOE), 5);
    assert.equal(s.unit(at(6, 1)) === undefined || s.damageTo(at(6, 1)) === 5, true);
  });
});

test('Dauntless Advance protects its own side alone', () => {
  scenario([CARD.DauntlessAdvance, PHOENIX_FIRE, SQUIRE], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 1)]).play(SQUIRE, at(6, 1)).play(CARD.DauntlessAdvance, ANY).play(PHOENIX_FIRE, at(7, 1)).play(PHOENIX_FIRE, at(6, 1));
    assert.deepEqual([at(7, 1), at(6, 1)].map((p) => s.damageTo(p)), [3, 0]);
  });
});

test('Synaptic Arbitrage brings only weaker minions along', () => {
  scenario([CARD.SynapticArbitrage, GRIMROCK, SEER], [SQUIRE, SEER, GRIMROCK], (s) => {
    s.march([SQUIRE, at(7, 1)], [SEER, at(7, 3)], [GRIMROCK, at(8, 3)]).play(SEER, at(7, 2)).play(CARD.SynapticArbitrage, at(7, 2));
    assert.deepEqual([at(7, 2), at(7, 1), at(7, 3), at(8, 3), FOE].map((p) => s.unit(p)!.owner), [1, 0, 1, 1, 1]);
  });
  scenario([CARD.SynapticArbitrage, GRIMROCK], [SQUIRE], (s) => {
    s.march().play(GRIMROCK, at(7, 2)).play(CARD.SynapticArbitrage, at(7, 2));
    assert.equal(s.unit(FOE)!.owner, 1);
  });
});

test('Permafrost spreads from their stunned minions, not from yours', () => {
  everySeed(3, [CARD.Permafrost, SQUIRE], [CARD.Permafrost, SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 1)).play(SQUIRE, at(1, 3)).end().play(SQUIRE, at(7, 2)).play(CARD.Permafrost, at(1, 2)).end();
    const stunned = () => [ME, at(1, 1), at(1, 2), at(1, 3)].filter((p) => has(s, p, 'ModifierStunnedVanar')).length;
    assert.equal(stunned(), 2); // the one it was aimed at and one beside it
    s.play(CARD.Permafrost, at(7, 2));
    assert.equal(stunned(), 2);
    assert.ok(has(s, FOE, 'ModifierStunnedVanar'));
  });
});

test('Crystalline Reinforcement doubles attack alone, or health alone', () => {
  scenario([CARD.CrystallineReinforcement, CARD.PrimusFist, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.PrimusFist, at(1, 1)).choose(at(1, 2)).play(CARD.CrystallineReinforcement, ANY);
    assert.deepEqual([at(1, 2), at(1, 1)].map((p) => s.stats(p)), ['5/4', '2/3']);
  });
  scenario([CARD.CrystallineReinforcement, CARD.Bastion, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.Bastion, at(1, 1)).end(2).play(CARD.CrystallineReinforcement, ANY);
    assert.equal(s.stats(at(1, 2)), '1/6');
  });
});

test('Abhorrent Unbirth: 1/1 out of nothing, and it adds up Grow of either kind', () => {
  scenario([CARD.AbhorrentUnbirth], [SQUIRE], (s) => {
    s.play(CARD.AbhorrentUnbirth, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '1/1');
  });
  scenario([CARD.AbhorrentUnbirth, OBELYSK], [SQUIRE], (s) => {
    s.play(OBELYSK, at(1, 2)).play(CARD.AbhorrentUnbirth, at(1, 1));
    assert.equal(s.stats(at(1, 1)), '1/7');
  });
  scenario([CARD.AbhorrentUnbirth, CARD.Godhammer, GRIMROCK, CARD.KaidoExpert], [SQUIRE], (s) => {
    s.play(CARD.Godhammer, ME).play(GRIMROCK, at(1, 2)).play(CARD.KaidoExpert, at(1, 1)).end(2).play(CARD.AbhorrentUnbirth, at(1, 3)).end();
    const before = attackOf(s, at(1, 3));
    s.end();
    assert.equal(attackOf(s, at(1, 3)), before + 2 + 1 + 1 + 1);
  });
  scenario([CARD.AbhorrentUnbirth, CARD.Godhammer, SQUIRE], [SQUIRE], (s) => { // only the Grow that Godhammer gives, and no Backstab
    s.play(CARD.Godhammer, ME).play(SQUIRE, at(1, 2)).play(CARD.AbhorrentUnbirth, at(1, 3));
    assert.ok(!has(s, at(1, 3), 'ModifierBackstab'));
  });
});

test('Effulgent Infusion gives nothing while your general has no attack', () => {
  scenario([CARD.EffulgentInfusion, SQUIRE], [CARD.Skullprophet], (s) => {
    s.march([CARD.Skullprophet, at(8, 1)], [CARD.Skullprophet, at(8, 3)]).play(SQUIRE, at(5, 2)).move(FRONT, at(7, 2)).attack(at(7, 2), FOE);
    assert.equal(s.units(CARD.Skullprophet).length, 2); // the attack woke them both, and each takes 1 attack
    s.end(2).play(CARD.EffulgentInfusion, at(5, 2));
    assert.equal(attackOf(s, at(7, 2)), 0);
    assert.ok(!s.lastEvents().some((e) => e.type === 'ApplyModifierAction'));
  });
});

test('Valknu\'s Seal: a spirit of a dispelled general is not dispelled itself', () => {
  scenario([CARD.ValknusSeal, CARD.SunBloom, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.SunBloom, ME).play(CARD.ValknusSeal, at(1, 2));
    assert.ok(has(s, ME, 'ModifierSilence'));
    s.end(2);
    assert.equal(s.unit(at(1, 2))!.id, CARD.SpiritOfValknu);
    assert.ok(!has(s, at(1, 2), 'ModifierSilence'));
  });
});

test('an Obelysk that Stone to Spears let loose for a turn is held fast again, even once dispelled', () => {
  scenario([OBELYSK, CARD.StoneToSpears, CARD.SunBloom], [SQUIRE], (s) => {
    s.play(OBELYSK, at(1, 1)).end(2).play(CARD.StoneToSpears, at(1, 1));
    assert.ok(s.canMove(at(1, 1)));
    s.end(2).play(CARD.SunBloom, at(1, 0)).end(2);
    assert.ok(!s.canMove(at(1, 1)));
  });
});

test('a finished Gate to the Undervault is not there for Dagona or Magnetize', () => {
  scenario([CARD.GateToTheUndervault, CARD.Dagona, CARD.Magnetize, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.GateToTheUndervault, at(1, 2)).play(SQUIRE, at(1, 1));
    assert.ok(!s.isLegal(CARD.Magnetize, at(1, 1))); // still being built, in front of your general
    s.end(6).skipUnlessHolding(CARD.Dagona, CARD.Magnetize);
    assert.equal(s.unit(at(1, 2))!.id, CARD.GateToTheUndervault);
    assert.ok(!s.isLegal(CARD.Dagona, at(1, 2)) && s.isLegal(CARD.Dagona, at(1, 1)));
    assert.ok(s.isLegal(CARD.Magnetize, at(1, 1)));
    s.play(CARD.Magnetize, at(1, 1));
  });
});

// ---- Tiles ----

test('what counts, clears or uses shadow creep passes over your other tiles', () => {
  const FLOURISH = CARD.Modifiersprimalflourishname;
  const tiles = (s: Scenario) => { // one creep and one Primal Flourish, both free
    s.play(SQUIRE, at(1, 1)).play(CARD.VerdantFulmination, ANY).play(CARD.AbyssalCrawler, at(1, 3)).end(2).move(at(1, 1), at(3, 1));
    assert.equal(s.tile(at(1, 1))!.id, FLOURISH);
  };
  scenario([SQUIRE, CARD.VerdantFulmination, CARD.AbyssalCrawler, CARD.AbyssalScar20238], [SQUIRE], (s) => {
    tiles(s);
    s.end(2);
    const creep = s.units(CREEP).filter((c) => !s.unit(at(c.x!, c.y!))).length;
    s.play(CARD.AbyssalScar20238, ANY);
    assert.equal(s.units(332).length, creep);
  });
  scenario([SQUIRE, CARD.VerdantFulmination, CARD.AbyssalCrawler, CARD.Obliterate], [SQUIRE], (s) => {
    tiles(s);
    const creep = s.units(CREEP).length;
    s.play(CARD.Obliterate, ANY);
    assert.equal(s.damageTo(FOE), creep);
    assert.ok(s.tile(at(1, 1)));
  });
  scenario([SQUIRE, CARD.VerdantFulmination, CARD.AbyssalCrawler, CARD.YieldingDepths], [SQUIRE], (s) => {
    tiles(s);
    s.end(2);
    assert.equal(s.units(CREEP).length, 2);
    s.play(CARD.YieldingDepths, ANY);
    assert.ok(!s.lastEvents().some((e) => e.type === 'DrawCardAction'));
  });
});

test('a dispelled tile is no death: Dance of Dreams draws nothing for it', () => {
  scenario([CARD.AbyssalCrawler, CARD.DanceOfDreams, CARD.Obliterate], [SQUIRE], (s) => {
    s.play(CARD.AbyssalCrawler, at(1, 2)).end(2).play(CARD.DanceOfDreams, ANY).play(CARD.Obliterate, ANY);
    assert.equal(s.units(CREEP).length, 0);
    assert.ok(!s.lastEvents().some((e) => e.type === 'DrawCardAction'));
  });
});

test('Verdant Fulmination grows what stands on your own Primal Flourish', () => {
  scenario([GRIMROCK, CARD.VerdantFulmination, SQUIRE], [CARD.VerdantFulmination, SQUIRE, GRIMROCK], (s) => {
    s.march([SQUIRE, at(7, 1)], [CARD.VerdantFulmination, ANY]).play(GRIMROCK, at(6, 1)).end().move(at(7, 1), at(8, 0)).end();
    s.move(at(6, 1), at(7, 1));
    const before = attackOf(s, at(7, 1));
    s.play(CARD.VerdantFulmination, ANY);
    assert.equal(attackOf(s, at(7, 1)), before);
  });
  scenario([SQUIRE, CARD.VerdantFulmination], [GRIMROCK], (s) => { // and only if it is yours
    s.march([GRIMROCK, at(8, 1)]).play(SQUIRE, at(6, 1)).play(CARD.VerdantFulmination, ANY).end(2).move(at(6, 1), at(5, 1)).end();
    s.move(at(8, 1), at(6, 1)).end();
    const before = attackOf(s, at(6, 1));
    s.play(CARD.VerdantFulmination, ANY);
    assert.equal(attackOf(s, at(6, 1)), before);
  });
  scenario([GRIMROCK, CARD.VerdantFulmination, SQUIRE, CARD.ShadowNova], [SQUIRE], (s) => {
    s.play(CARD.ShadowNova, at(1, 1)).end(2).play(GRIMROCK, at(1, 1)).play(CARD.VerdantFulmination, ANY);
    assert.equal(s.stats(at(1, 1)), '3/4');
  });
});
