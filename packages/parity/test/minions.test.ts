import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario, type Scenario } from './scenario.ts';
import type { Position } from '../../kernel/src/index.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4, no abilities
const SEER = CARD.SapphireSeer; // 2/2 Forcefield
const WRAITHLING = CARD.Wraithling;
const EGG = CARD.ChrysalisEgg;
const CREEP = CARD.Modifiersshadowcreepname;
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage to anything
const TRUE_STRIKE = CARD.TrueStrike; // 2 damage to a minion
const SUNDROP = CARD.SundropElixir; // heals anything for 5
const DOMINATE_WILL = CARD.DominateWill;
const BOUNDLESS_COURAGE = CARD.BoundlessCourage; // +2 attack, no damage this turn
const SUN_BLOOM = CARD.SunBloom; // dispels 2x2
const MESMERIZE = CARD.Mesmerize; // moves an enemy 1 tile
const DARK_TRANSFORMATION = CARD.DarkTransformation; // turns an enemy minion into a Wraithling
const ALCHEMIST = CARD.BloodtearAlchemist; // Opening Gambit: 1 damage to any enemy
const CYCLONE_MASK = CARD.CycloneMask; // your general is Ranged

const ME = at(0, 2);
const FOE = at(8, 2);
const ANY = at(5, 4); // for spells and artifacts aimed at nothing

const count = (s: Scenario, id: number) => s.state.board.filter((i) => s.state.cards[i]!.id === id).length;
const handOf = (s: Scenario, player: 0 | 1) => s.state.players[player].hand.filter((i) => i !== null).map((i) => s.state.cards[i!]!.id);

// ---- Opening Gambits ----

test('an Opening Gambit happens once', () => {
  const GLOOMCHASER = CARD.Gloomchaser; // summons a Wraithling
  scenario([GLOOMCHASER], [SQUIRE], (s) => {
    s.play(GLOOMCHASER, at(1, 2));
    assert.equal(count(s, WRAITHLING), 1);
    s.end(2);
    assert.equal(count(s, WRAITHLING), 1);
  });
});

test('Dancing Blades hits the minion in front, friend or foe; Dust Wailer every enemy in the row', () => {
  const BLADES = CARD.DancingBlades;
  const WAILER = CARD.DustWailer;
  scenario([BLADES, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).end(2).play(BLADES, at(0, 1));
    assert.equal(s.damageTo(at(1, 1)), 3);
  });
  scenario([WAILER, SQUIRE], [SQUIRE, BLADES], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().move(at(0, 2), at(0, 1)).play(WAILER, ME);
    assert.deepEqual([at(1, 2), at(7, 2), FOE].map((p) => s.damageTo(p)), [0, 3, 3]);
    s.end().play(BLADES, at(7, 1));
    assert.equal(s.damageTo(FOE), 3);
  });
});

test('Sunset Paragon: every minion around it hits itself', () => {
  const PARAGON = CARD.SunsetParagon;
  scenario([PARAGON, SQUIRE, SEER], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SEER, at(0, 1)).end(2).play(PARAGON, at(1, 1));
    assert.deepEqual([at(1, 2), at(0, 1), ME].map((p) => s.damageTo(p)), [1, 0, 0]);
  });
});

test('Lightbender dispels friends, generals and tiles around it', () => {
  const LIGHTBENDER = CARD.Lightbender;
  scenario([LIGHTBENDER, SEER], [SQUIRE], (s) => {
    s.play(SEER, at(1, 2)).move(ME, at(2, 2)).end(2).play(LIGHTBENDER, at(1, 1));
    assert.ok(!s.unit(at(1, 2))!.modifiers.some((m) => m.type === 'ModifierForcefield'));
    s.end(2).move(at(2, 2), at(3, 1)).end(2).play(LIGHTBENDER, at(3, 0));
    assert.equal(s.tile(at(4, 0)), undefined);
  });
});

test('Deepfire Devourer grows for each friend it destroys', () => {
  const DEVOURER = CARD.DeepfireDevourer;
  scenario([DEVOURER, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(0, 1)).end(2).play(DEVOURER, at(1, 1));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.stats(at(1, 1)), '8/8');
    assert.ok(s.unit(ME));
  });
});

test('Nightsorrow Assassin and Crossbones are picky', () => {
  const ASSASSIN = CARD.NightsorrowAssassin; // adjacent, 2 attack or less
  const CROSSBONES = CARD.Crossbones; // Ranged
  const AVENGER = CARD.SwornAvenger; // 1/3 Ranged
  const SKORN = CARD.BlisteringSkorn; // 4/5 once its damage is done
  scenario([ASSASSIN, CROSSBONES], [AVENGER, SKORN, SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end(2).move(at(7, 2), at(5, 2)).play(AVENGER, at(7, 1)).end(2);
    s.move(at(5, 2), at(3, 2)).end(2).move(at(3, 2), at(1, 2)).end();
    s.play(ASSASSIN, at(0, 1));
    assert.deepEqual(s.choices('followup'), ['1,2']);
    s.do({ type: 'cancelFollowup' }).play(CROSSBONES, at(0, 3));
    assert.deepEqual(s.choices('followup'), ['7,1']);
    s.choose(at(7, 1));
    assert.equal(s.unit(at(7, 1)), undefined);
  });
});

test('Healing Mystic cannot heal itself', () => {
  const MYSTIC = CARD.HealingMystic;
  scenario([MYSTIC, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(PHOENIX_FIRE, ME).play(MYSTIC, at(1, 2));
    assert.deepEqual(s.choices('followup'), ['0,2', '8,2']);
    s.choose(ME);
    assert.equal(s.damageTo(ME), 1);
  });
});

test('Nightsorrow Assassin judges attack as it is now', () => {
  const ASSASSIN = CARD.NightsorrowAssassin;
  scenario([ASSASSIN, SQUIRE], [SQUIRE, BOUNDLESS_COURAGE], (s) => {
    approach(s);
    s.end().play(BOUNDLESS_COURAGE, at(1, 1)).end().play(ASSASSIN, at(0, 1));
    assert.equal(s.stats(at(1, 1)), '3/4');
    assert.deepEqual(s.choices('followup'), []);
  });
});

// ---- Dying Wishes ----

test('a Dying Wish finds its tile already promised to someone else', () => {
  const FENRIR = CARD.FenrirWarmaster;
  scenario([DARK_TRANSFORMATION], [FENRIR], (s) => {
    s.end().play(FENRIR, at(7, 2)).end().play(DARK_TRANSFORMATION, at(7, 2));
    assert.equal(s.unit(at(7, 2))?.id, WRAITHLING);
  });
});

test('Sarlac comes back anywhere but where it fell', () => {
  const SARLAC = CARD.SarlacTheEternal;
  scenario([SARLAC, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(SARLAC, at(1, 2)).play(TRUE_STRIKE, at(1, 2));
    assert.equal(count(s, SARLAC), 1);
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});

test('Ancient Grove plants Dying Wishes, and each Treant lands where its minion fell', () => {
  const GROVE = CARD.AncientGrove;
  const TREANT = CARD.Treant;
  scenario([GROVE, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2).play(GROVE, at(1, 1)).end(2);
    s.play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))?.id, TREANT);
  });
});

test('a dispelled minion has no Dying Wish', () => {
  const VOID_HUNTER = CARD.VoidHunter;
  scenario([VOID_HUNTER, SUN_BLOOM, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(VOID_HUNTER, at(1, 2)).play(VOID_HUNTER, at(0, 1)).end(2).play(PHOENIX_FIRE, at(0, 1));
    const cards = handOf(s, 0).length;
    s.play(SUN_BLOOM, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(handOf(s, 0).length, cards - 2, 'two played, none drawn');
  });
});

test('Aymara Healer hurts one general and heals the other', () => {
  const AYMARA = CARD.AymaraHealer;
  scenario([AYMARA, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(PHOENIX_FIRE, ME).play(AYMARA, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.deepEqual([s.damageTo(ME), s.damageTo(FOE)], [0, 5]);
  });
});

// ---- Damage ----

test('two Jade Monks hit each other once, not for ever', () => {
  const MONK = CARD.JadeMonk; // 1 damage to a random enemy minion when hurt
  scenario([MONK, TRUE_STRIKE], [MONK], (s) => {
    s.play(MONK, at(1, 2)).end().play(MONK, at(7, 2)).end().play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.damageTo(at(7, 2)), 1);
    assert.equal(s.unit(at(1, 2)), undefined, 'hit back once, and that was the end of it');
  });
});

// The original asks only that the target's owner isn't hers, and nobody has no owner.
test('Shadow Sister heals her general for random damage that finds nobody to hit', () => {
  scenario([CARD.ShadowSisterKelaino, CARD.JadeMonk], [PHOENIX_FIRE], (s) => {
    s.skipUnlessHolding(CARD.ShadowSisterKelaino, CARD.JadeMonk);
    s.play(CARD.ShadowSisterKelaino, at(1, 2)).play(CARD.JadeMonk, at(1, 3)).end();
    s.play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, at(1, 3));
    assert.equal(s.damageTo(ME), 2);
  });
});

test('Earth Sister passes damage on to the enemies around her', () => {
  const EARTH_SISTER = CARD.EarthSisterTaygete;
  scenario([EARTH_SISTER, MESMERIZE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end(2);
    for (const x of [5, 3]) s.move(at(x + 2, 2), at(x, 2)).end(2);
    s.move(at(3, 2), at(1, 2)).end().play(EARTH_SISTER, at(1, 1)).end();
    s.attack(at(1, 2), at(1, 1));
    assert.equal(s.damageTo(at(1, 1)), 1);
    assert.equal(s.unit(at(1, 2)), undefined, '3 from the counterattack, 1 passed on');
  });
});

test('Sand Burrower goes back to hand, healthy, if it survives', () => {
  const BURROWER = CARD.SandBurrower;
  scenario([BURROWER, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(BURROWER, at(1, 2)).play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.ok(handOf(s, 0).includes(BURROWER));
    s.end(2).play(BURROWER, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/4');
  });
});

test('Silvertongue Corsair ignores generals, Quartermaster Gauj minions too, even their Opening Gambits', () => {
  const CORSAIR = CARD.SilvertongueCorsair;
  const GAUJ = CARD.QuartermasterGauj;
  scenario([CORSAIR, GAUJ, SQUIRE, PHOENIX_FIRE], [ALCHEMIST], (s) => {
    s.play(CORSAIR, at(1, 2)).end(2).attack(ME, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 0);
    s.play(GAUJ, at(1, 1)).end().play(ALCHEMIST, at(7, 2)).choose(at(1, 1));
    assert.equal(s.damageTo(at(1, 1)), 0);
    s.play(ALCHEMIST, at(7, 1)).choose(at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 1);
    s.end().play(PHOENIX_FIRE, at(1, 1));
    assert.equal(s.unit(at(1, 1)), undefined, 'spells still work');
  });
});

test('Tethermancer dispels whichever minion hurt it, even through an Opening Gambit', () => {
  const TETHERMANCER = CARD.Tethermancer;
  scenario([TETHERMANCER], [ALCHEMIST], (s) => {
    s.play(TETHERMANCER, at(1, 2)).end().play(ALCHEMIST, at(7, 2)).choose(at(1, 2));
    assert.ok(s.unit(at(7, 2))!.modifiers.some((m) => m.type === 'ModifierSilence'));
  });
});

test('Syvrel pulls what it hits in front of it, if there is room', () => {
  const SYVREL = CARD.SyvrelTheExile;
  scenario([SYVREL, SQUIRE], [SQUIRE], (s) => {
    s.play(SYVREL, at(1, 1)).end().play(SQUIRE, at(7, 3)).end().attack(at(1, 1), at(7, 3));
    assert.equal(s.unit(at(2, 1))?.id, SQUIRE);
    s.end().play(SQUIRE, at(7, 3)).end().attack(at(1, 1), at(7, 3));
    assert.equal(s.unit(at(7, 3))?.id, SQUIRE, 'the tile was taken');
  });
});

test('Syvrel pulls even as it dies, but never off the board', () => {
  const SYVREL = CARD.SyvrelTheExile; // 1/4
  const AVENGER = CARD.SwornAvenger; // 1/3 Ranged
  scenario([SYVREL, PHOENIX_FIRE], [AVENGER], (s) => {
    s.play(SYVREL, at(1, 1)).play(PHOENIX_FIRE, at(1, 1)).end().play(AVENGER, at(7, 3)).end().attack(at(1, 1), at(7, 3));
    assert.equal(s.unit(at(1, 1)), undefined);
    assert.equal(s.unit(at(2, 1))?.id, AVENGER);
  });
  scenario([SYVREL, SQUIRE], [SQUIRE], (s) => {
    s.play(SYVREL, at(1, 1)).play(SQUIRE, at(0, 1)).end(2);
    for (const x of [1, 3, 5]) s.move(at(x, 1), at(x + 2, 1)).end(2);
    s.move(at(7, 1), at(8, 1)).attack(at(8, 1), at(0, 1));
    assert.equal(s.unit(at(0, 1))?.id, SQUIRE);
  });
});

test('who acts when a counterattack sets something off on the enemy turn', () => {
  const REVENANT = CARD.SpectralRevenant;
  const HANK = CARD.CaptainHankHart;
  scenario([REVENANT, HANK, TRUE_STRIKE], [SQUIRE], (s) => {
    approach(s);
    s.play(HANK, at(0, 1)).play(TRUE_STRIKE, at(0, 1)).end();
    s.attack(at(1, 1), at(0, 1)); // Hank heals as he strikes back
    assert.equal(s.damageTo(at(0, 1)), 1);
    s.end().play(REVENANT, at(1, 2)).end().attack(at(1, 1), at(1, 2));
    assert.equal(s.damageTo(FOE), 4);
  });
});

test('the Corsair is only safe from a general\'s attacks, not from Coldbiter', () => {
  const CORSAIR = CARD.SilvertongueCorsair;
  const COLDBITER = CARD.Coldbiter;
  scenario([COLDBITER, SQUIRE], [CORSAIR], (s) => {
    s.play(COLDBITER, ANY).end().play(CORSAIR, at(7, 1));
    for (let x = 7; x > 1; x -= 2) s.end(2).move(at(x, 1), at(x - 2, 1));
    s.end(2);
    assert.equal(s.damageTo(at(1, 1)), 2);
  });
});

test('Celestial Phantom kills minions it hurts, but not generals or a Forcefield', () => {
  const PHANTOM = CARD.CelestialPhantom;
  scenario([PHANTOM, SQUIRE, SEER], [SQUIRE], (s) => {
    s.play(PHANTOM, at(1, 1)).play(SEER, at(1, 2)).end(2).attack(at(1, 1), at(1, 2));
    assert.ok(s.unit(at(1, 2)));
    s.end(2).attack(at(1, 1), ME);
    assert.ok(s.unit(ME));
  });
});

test('Hank Hart heals for what he deals, but only wounds he already had', () => {
  const HANK = CARD.CaptainHankHart; // 2/4
  scenario([HANK, SQUIRE], [ALCHEMIST], (s) => {
    s.play(HANK, at(1, 2)).play(SQUIRE, at(1, 1)).end().play(ALCHEMIST, at(7, 2)).choose(at(1, 2)).end();
    s.attack(at(1, 2), at(1, 1)); // deals 2, takes 1, heals 1
    assert.equal(s.stats(at(1, 2)), '2/3');
  });
});

test('Spectral Revenant also hits the general, Facestriker hits generals twice as hard', () => {
  const REVENANT = CARD.SpectralRevenant;
  const FACESTRIKER = CARD.Facestriker; // 4/6
  scenario([REVENANT, SQUIRE, FACESTRIKER], [SQUIRE], (s) => {
    approach(s);
    s.play(REVENANT, at(1, 2)).attack(at(1, 2), at(1, 1));
    assert.equal(s.damageTo(FOE), 4);
    s.end(2).play(FACESTRIKER, at(0, 1)).end(2).attack(at(0, 1), ME);
    assert.equal(s.damageTo(ME), 8);
  });
});

/** Walks a Squire of the opponent's from their side to (1, 1), ending on player 1's turn. */
function approach(s: Scenario): void {
  s.end().play(SQUIRE, at(7, 1));
  for (let x = 7; x > 1; x -= 2) s.end(2).move(at(x, 1), at(x - 2, 1));
  s.end();
}

test('Envybaer sends enemies it hits to a corner', () => {
  const ENVYBAER = CARD.Envybaer;
  scenario([ENVYBAER, SQUIRE], [SQUIRE], (s) => {
    approach(s);
    s.play(ENVYBAER, at(1, 2)).play(SQUIRE, at(0, 1)).end(2).attack(at(1, 2), at(0, 1));
    assert.ok(s.unit(at(0, 1)), 'friends stay');
    s.end(2).attack(at(1, 2), at(1, 1));
    assert.ok([at(0, 0), at(0, 4), at(8, 0), at(8, 4)].some((p) => s.unit(p)?.owner === 1));
  });
});

// ---- Healing ----

test('healing abilities need real healing, and react to the enemy\'s too', () => {
  const LIGHTCHASER = CARD.Lightchaser; // +1/+1
  const LANCER = CARD.SunforgeLancer; // your general +1 attack
  const SUNRISER = CARD.Sunriser; // 2 damage to nearby enemies
  scenario([LIGHTCHASER, LANCER, SUNDROP, PHOENIX_FIRE], [SUNDROP, PHOENIX_FIRE], (s) => {
    s.play(LIGHTCHASER, at(1, 2)).play(LANCER, at(1, 1)).play(SUNDROP, ME);
    assert.equal(s.stats(at(1, 2)), '3/2', 'nothing to heal');
    s.end().play(PHOENIX_FIRE, FOE).play(SUNDROP, FOE);
    assert.equal(s.stats(at(1, 2)), '4/3');
    assert.equal(s.stats(ME), '3/25');
  });
  scenario([SUNRISER, SUNDROP, PHOENIX_FIRE], [SQUIRE], (s) => {
    approach(s);
    s.play(SUNRISER, at(1, 2)).play(PHOENIX_FIRE, ME).end(2).play(SUNDROP, ME);
    assert.equal(s.damageTo(at(1, 1)), 2);
  });
});

test('Sworn Defender heals completely whenever your general is hurt', () => {
  const DEFENDER = CARD.SwornDefender;
  scenario([DEFENDER, TRUE_STRIKE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(DEFENDER, at(1, 2)).play(TRUE_STRIKE, at(1, 2)).end(2).play(PHOENIX_FIRE, ME);
    assert.equal(s.damageTo(at(1, 2)), 0);
  });
});

test('damage to your general is answered only once everything has landed', () => {
  const DEFENDER = CARD.SwornDefender;
  const HEARTSEEKER = CARD.Heartseeker; // 1/1
  scenario([DEFENDER, TRUE_STRIKE, HEARTSEEKER], [SQUIRE], (s) => {
    s.play(DEFENDER, at(1, 2)).play(TRUE_STRIKE, at(1, 2)).play(HEARTSEEKER, at(0, 1)).attack(ME, at(0, 1));
    assert.deepEqual([s.damageTo(ME), s.damageTo(at(1, 2))], [1, 0]);
    const types = s.lastEvents().map((e) => e.type);
    assert.ok(types.indexOf('DieAction') < types.indexOf('HealAction'));
  });
});

test('Vindicator counts the enemy\'s cards, not yours', () => {
  const VINDICATOR = CARD.Vindicator; // 1/3, +2/+2
  scenario([VINDICATOR], [SQUIRE], (s) => {
    s.play(VINDICATOR, at(1, 2)).end();
    assert.equal(s.stats(at(1, 2)), '1/3');
    s.end();
    assert.equal(s.stats(at(1, 2)), '3/5');
  });
});

test('healing a minion that is already past saving does not count', () => {
  const HANK = CARD.CaptainHankHart; // 2/4 Ranged
  const LIGHTCHASER = CARD.Lightchaser;
  const SKORN = CARD.BlisteringSkorn; // 4/5 once its damage is done
  scenario([HANK, LIGHTCHASER, SKORN], [SQUIRE], (s) => {
    s.play(SKORN, at(1, 1)).play(HANK, at(1, 2)).end(2).play(SKORN, at(0, 3)).play(LIGHTCHASER, at(0, 1)).end(2);
    s.attack(at(1, 2), at(1, 1)); // hurt for 1 already, then 4 more, then heals 1: still 0 health
    assert.ok(s.lastEvents().some((e) => e.type === 'HealAction'));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.stats(at(0, 1)), '3/2');
  });
});

// ---- Summoning ----

test('Borean Bear wants Vespyr, Mirkblood Devourer wants neighbours', () => {
  const BEAR = CARD.BoreanBear; // 1/3, a Vespyr itself
  const DEVOURER = CARD.MirkbloodDevourer;
  scenario([BEAR, DEVOURER, SQUIRE], [SQUIRE], (s) => {
    s.play(BEAR, at(1, 2)).play(SQUIRE, at(0, 1));
    assert.equal(s.stats(at(1, 2)), '1/3');
    s.end(2).play(BEAR, at(1, 1));
    assert.equal(s.stats(at(1, 2)), '2/3');
    s.play(DEVOURER, at(2, 3)).end(2).play(SQUIRE, at(1, 3));
    assert.equal(s.stats(at(1, 3)), '2/5');
    s.end(2).play(SQUIRE, at(0, 3));
    assert.equal(s.stats(at(0, 3)), '1/4');
  });
});

test('summon abilities: silent or not, whose, and what kind', () => {
  const GUARDIAN = CARD.PortalGuardian; // 0/8, +1 attack per summon
  const OCULUS = CARD.CrimsonOculus; // 2/3, +1/+1 per enemy summon
  const SOLUS = CARD.BlackSolus; // 4/7, +2 attack per Wraithling
  const GLOOMCHASER = CARD.Gloomchaser;
  scenario([GUARDIAN, SOLUS, GLOOMCHASER], [OCULUS], (s) => {
    s.play(GUARDIAN, at(1, 2)).end().play(OCULUS, at(7, 2)).end();
    s.play(SOLUS, at(1, 1)).end(2).play(GLOOMCHASER, at(0, 1));
    assert.deepEqual([s.stats(at(1, 2)), s.stats(at(1, 1)), s.stats(at(7, 2))], ['3/8', '6/7', '5/6']);
  });
});

test('Voice of the Wind answers cards from your hand only', () => {
  const VOICE = CARD.VoiceOfTheWind;
  const WINTER_MAERID = CARD.WinterMaerid;
  const GLOOMCHASER = CARD.Gloomchaser; // brings a Wraithling along
  scenario([VOICE, GLOOMCHASER], [SQUIRE], (s) => {
    s.play(VOICE, at(1, 2)).end(2).play(GLOOMCHASER, at(0, 1));
    assert.equal(count(s, WINTER_MAERID), 1);
  });
});

test('two Bloodtide Priestesses share the last tiles between them', () => {
  const PRIESTESS = CARD.BloodtidePriestess;
  scenario([PRIESTESS, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).move(ME, at(0, 1)).end(2).move(at(0, 1), at(0, 0)).play(PRIESTESS, at(0, 1)).end(2);
    s.play(PRIESTESS, at(1, 0)).end(2).play(PHOENIX_FIRE, at(1, 1));
    s.end(2).play(PHOENIX_FIRE, at(1, 1));
    assert.ok(count(s, WRAITHLING) >= 1);
  });
});

test('a Spell Watch can take the tile the spell was aimed at', () => {
  const FIRESTARTER = CARD.Firestarter; // summons a Spellspark per spell
  const SPELLSPARK = CARD.Spellspark;
  scenario([FIRESTARTER, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(0, 1)).play(SQUIRE, at(0, 3)).end(2).play(SQUIRE, at(1, 1)).play(SQUIRE, at(2, 1)).end(2);
    s.play(FIRESTARTER, at(1, 2)).end(2).play(SQUIRE, at(2, 2)).play(SQUIRE, at(2, 3)).spell(at(1, 3));
    assert.equal(s.unit(at(1, 3))?.id, SPELLSPARK);
    assert.equal(count(s, EGG), 0);
  }, [CARD.RagnoraTheRelentless, CARD.KaleosXaan]);
});

// ---- Every turn ----

test('end-of-turn summoners plan together, and roll again for what they summon', () => {
  const PANDORA = CARD.Pandora;
  const CRAWLER = CARD.AbyssalCrawler;
  const ELDER = CARD.SilitharElder;
  scenario([PANDORA, CRAWLER, ELDER], [SQUIRE], (s) => {
    s.play(PANDORA, at(1, 2)).play(CRAWLER, at(1, 1)).end(2).play(ELDER, at(1, 3)).end(2);
    for (let i = 0; i < 4; i += 1) s.end(2);
    assert.ok(count(s, CREEP) >= 3);
  });
});

test('Abyssal Crawler never covers your own creep, but does cover enemy creep', () => {
  const CRAWLER = CARD.AbyssalCrawler;
  scenario([CRAWLER], [CRAWLER], (s) => {
    s.play(CRAWLER, at(0, 1)).end(12);
    const tiles = s.state.board.map((i) => s.state.cards[i]!).filter((c) => c.id === CREEP && c.owner === 0);
    assert.equal(new Set(tiles.map((t) => `${t.x},${t.y}`)).size, tiles.length);
    assert.equal(tiles.length, 5, 'in the corner there are only five places');
  });
});

test('Crawlers side by side do not pick the same tile twice', () => {
  const CRAWLER = CARD.AbyssalCrawler;
  scenario([CRAWLER], [SQUIRE], (s) => {
    s.play(CRAWLER, at(0, 1)).play(CRAWLER, at(0, 3)).play(CRAWLER, at(1, 2)).end(10);
  });
});

test('an Elder\'s egg hatches into an Elder, and the Elder is reborn as an egg', () => {
  const ELDER = CARD.SilitharElder;
  scenario([ELDER, DARK_TRANSFORMATION, PHOENIX_FIRE], [SQUIRE, DARK_TRANSFORMATION, PHOENIX_FIRE], (s) => {
    s.play(ELDER, at(1, 2)).end();
    assert.equal(count(s, EGG), 1);
    s.end();
    assert.equal(count(s, ELDER), 2);
    s.play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))?.id, EGG);
  });
});

test('Tusk Boar returns at the start of its owner\'s turn, and a stolen one to the thief', () => {
  const BOAR = CARD.TuskBoar;
  scenario([BOAR, SQUIRE], [DOMINATE_WILL, SQUIRE], (s) => {
    s.play(BOAR, at(1, 2)).end();
    assert.ok(s.unit(at(1, 2)));
    s.end();
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.ok(handOf(s, 0).includes(BOAR));
  });
  scenario([BOAR, SQUIRE], [DOMINATE_WILL, SQUIRE], (s) => {
    for (const x of [6, 4, 2]) s.end().move(at(x + 2, 2), at(x, 2)).end();
    s.play(BOAR, at(1, 2)).end().play(DOMINATE_WILL, at(1, 2));
    s.play(SQUIRE, at(3, 2)).play(SQUIRE, at(3, 1)).end(2); // room in hand
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.ok(handOf(s, 1).includes(BOAR));
  });
});

test('growth lasts until it is dispelled', () => {
  const GRIMROCK = CARD.Grimrock;
  scenario([GRIMROCK, SUN_BLOOM], [SQUIRE], (s) => {
    s.play(GRIMROCK, at(1, 2)).end(4);
    assert.equal(s.stats(at(1, 2)), '7/8');
    s.play(SUN_BLOOM, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/4');
  });
});

// ---- Standing in the right place ----

test('Zeal: attack and healing only beside your general', () => {
  const SECOND_SUN = CARD.SecondSun; // 0/8, Zeal: +8 attack
  const MAIDEN = CARD.SuntideMaiden; // 3/6, Zeal: heals at the end of your turn
  scenario([SECOND_SUN, MAIDEN, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(SECOND_SUN, at(1, 2)).end(2).play(MAIDEN, at(1, 1)).play(TRUE_STRIKE, at(1, 1));
    assert.equal(s.stats(at(1, 2)), '8/8');
    s.end();
    assert.equal(s.damageTo(at(1, 1)), 0);
    s.end().play(TRUE_STRIKE, at(1, 1)).move(ME, at(0, 4));
    assert.equal(s.stats(at(1, 2)), '0/8');
    s.end();
    assert.equal(s.damageTo(at(1, 1)), 2);
  });
});

test('Infiltrate: the enemy half, not the middle column', () => {
  const WOLFRAVEN = CARD.Wolfraven; // 1/4 Flying, Infiltrate: +3 attack
  scenario([WOLFRAVEN, SUN_BLOOM], [WOLFRAVEN], (s) => {
    s.play(WOLFRAVEN, at(1, 1)).end().play(WOLFRAVEN, at(7, 1)).end();
    s.move(at(1, 1), at(4, 1));
    assert.equal(s.stats(at(4, 1)), '1/4');
    s.end().move(at(7, 1), at(3, 1));
    assert.equal(s.stats(at(3, 1)), '4/4');
    s.end().move(at(4, 1), at(5, 1));
    assert.equal(s.stats(at(5, 1)), '4/4');
    s.play(SUN_BLOOM, at(5, 1));
    assert.equal(s.stats(at(5, 1)), '1/4');
  });
});

test('auras that look for a tribe or an ability', () => {
  const VANQUISHER = CARD.GolemVanquisher; // your other Golems have Provoke
  const JUSTICAR = CARD.GoldenJusticar; // your other minions with Provoke move 2 further
  const ELYX = CARD.ElyxStormblade; // everyone, your general included, moves 1 further
  scenario([VANQUISHER, JUSTICAR, ELYX, SQUIRE], [SQUIRE], (s) => {
    s.play(VANQUISHER, at(1, 2)).play(SQUIRE, at(1, 1)).end(2).play(JUSTICAR, at(1, 3)).end(2);
    const speed = (p: { x: number; y: number }) => s.pair.legal()
      .filter((c) => c.type === 'move' && c.from.x === p.x && c.from.y === p.y).length;
    const [fast, slow] = [speed(at(1, 2)), speed(at(1, 1))];
    assert.ok(fast > slow);
    s.play(ELYX, at(0, 1)).end(2);
    assert.ok(speed(at(1, 1)) > slow);
  });
});

test('Khymera can call a Panddo, which nobody can attack', () => {
  const KHYMERA = CARD.Khymera;
  const PANDDO = CARD.Panddo;
  scenario([KHYMERA, CYCLONE_MASK, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(KHYMERA, at(1, 2)).end(2).play(CYCLONE_MASK, ANY);
    for (let i = 0; i < 4; i += 1) s.play(TRUE_STRIKE, at(1, 2)).end(2);
    const panddo = s.state.board.map((i) => s.state.cards[i]!).find((c) => c.id === PANDDO);
    if (!panddo) s.skip();
    assert.ok(!s.targets(ME).includes(`${panddo!.x},${panddo!.y}`));
  });
});

// ---- How much ----
// Each of these was once wrong by one without any script or recorded game noticing.

const GRIMROCK = CARD.Grimrock; // 3/4, and grows by 2/2 as its owner's turn starts

test('Blood Siren takes 2 attack for a turn from any enemy beside it, generals too', () => {
  const SIREN = CARD.BloodSiren;
  scenario([SIREN], [GRIMROCK], (s) => {
    s.march([GRIMROCK, at(7, 1)]);
    s.play(SIREN, at(7, 2));
    assert.deepEqual(s.choices('followup'), ['7,1', '8,2']);
    s.choose(at(7, 1));
    assert.equal(s.stats(at(7, 1)), '1/4');
    s.end();
    assert.equal(s.stats(at(7, 1)), '5/6');
  });
});

test('opening damage: 2 from Maw, 3 from Deathblighter to every enemy minion around it', () => {
  scenario([CARD.Maw], [SQUIRE], (s) => {
    approach(s);
    s.play(CARD.Maw, at(1, 2)).choose(at(1, 1));
    assert.equal(s.damageTo(at(1, 1)), 2);
  });
  scenario([CARD.Deathblighter, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 3));
    approach(s);
    s.play(CARD.Deathblighter, at(1, 2));
    assert.deepEqual([at(1, 1), at(1, 3)].map((p) => s.damageTo(p)), [3, 0]);
  });
});

test('Zen\'Rui takes a minion with 2 attack, but not one with 3', () => {
  scenario([CARD.ZenRuiTheBlightspawned], [SEER, GRIMROCK], (s) => {
    s.march([GRIMROCK, at(7, 1)], [SEER, at(7, 3)]);
    s.play(CARD.ZenRuiTheBlightspawned, at(7, 2));
    assert.deepEqual(s.choices('followup'), ['7,3']);
    s.choose(at(7, 3));
    assert.equal(s.unit(at(7, 3))!.owner, 0);
  });
});

test('The High Hand gains 1/1 for each card your opponent holds', () => {
  scenario([CARD.TheHighHand], [SQUIRE], (s) => {
    const held = s.handSize(1);
    s.play(CARD.TheHighHand, at(1, 2));
    assert.ok(held > 1);
    assert.equal(s.stats(at(1, 2)), `${2 + held}/${3 + held}`);
  });
});

test('Sun Elemental gives 2 health to two others, however many there are', () => {
  scenario([CARD.SunElemental, SQUIRE], [SQUIRE], (s) => {
    const squires = [at(1, 1), at(1, 2), at(1, 3)];
    for (const p of squires) s.play(SQUIRE, p).end(2);
    s.play(CARD.SunElemental, at(0, 1));
    assert.deepEqual(squires.map((p) => s.stats(p)).sort(), ['1/4', '1/6', '1/6']);
  });
});

test('Wind Runner helps only those beside where it stops', () => {
  scenario([CARD.WindRunner, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(CARD.WindRunner, at(1, 2)).end(2).play(SQUIRE, at(2, 3)).move(at(1, 2), at(3, 2));
    assert.deepEqual([at(1, 1), at(2, 3)].map((p) => s.stats(p)), ['1/4', '2/5']);
  });
});

test('Shadow Watcher gains 1/1 for a death, and Kolossus 4/4 every turn', () => {
  scenario([CARD.ShadowWatcher, WRAITHLING, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(CARD.ShadowWatcher, at(1, 2)).play(WRAITHLING, at(1, 1)).play(TRUE_STRIKE, at(1, 1));
    assert.equal(s.stats(at(1, 2)), '3/3');
  });
  scenario([CARD.Kolossus], [SQUIRE], (s) => {
    s.play(CARD.Kolossus, at(1, 2)).end(2);
    assert.equal(s.stats(at(1, 2)), '5/11');
  });
});

test('Red Synja deals 7 to an enemy minion beside it when your general is hurt', () => {
  const SECOND_SUN = CARD.SecondSun; // 0/8
  scenario([CARD.RedSynja, PHOENIX_FIRE], [SECOND_SUN], (s) => {
    s.march([SECOND_SUN, at(7, 1)]);
    s.play(CARD.RedSynja, at(7, 2)).end(2).play(PHOENIX_FIRE, at(6, 2));
    assert.deepEqual([at(7, 1), FOE].map((p) => s.damageTo(p)), [7, 0]);
  });
});

test('Glacial Elemental deals 2 to an enemy minion when you summon a Vespyr', () => {
  scenario([CARD.GlacialElemental, CARD.BoreanBear], [SQUIRE], (s) => {
    s.play(CARD.GlacialElemental, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().play(CARD.BoreanBear, at(1, 1));
    assert.equal(s.damageTo(at(7, 2)), 2);
  });
});

test('at the end of your turn, Bonereaper deals 2 around it and Lux Ignis heals 2', () => {
  scenario([CARD.Bonereaper], [SQUIRE], (s) => {
    approach(s);
    s.play(CARD.Bonereaper, at(1, 2)).end();
    assert.equal(s.damageTo(at(1, 1)), 2);
  });
  scenario([CARD.LuxIgnis, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(PHOENIX_FIRE, at(1, 1)).end(2).play(CARD.LuxIgnis, at(1, 2)).end();
    assert.equal(s.damageTo(at(1, 1)), 1);
  });
});

test('Rook\'s Backstab adds 5, and its Zeal heals 5', () => {
  const { Rook: ROOK, Kolossus: KOLOSSUS } = CARD;
  const gained = (s: Scenario, type: string) => s.units(ROOK, 0)[0]!.modifiers.some((m) => m.type === type);
  scenario([ROOK], [KOLOSSUS], (s) => {
    s.play(ROOK, at(1, 2)).end().play(KOLOSSUS, at(7, 1));
    for (let x = 7; x > 1; x -= 2) s.end(2).move(at(x, 1), at(x - 2, 1));
    s.end();
    if (!gained(s, 'ModifierBackstab') || gained(s, 'ModifierGrow')) s.skip(); // grown, it kills what it hits
    s.move(at(1, 2), at(2, 1));
    const attack = Number(s.stats(at(2, 1)).split('/')[0]);
    s.attack(at(2, 1), at(1, 1));
    assert.equal(s.damageTo(at(1, 1)), attack + 5);
  });
  scenario([ROOK, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(ROOK, at(1, 2)).end(2);
    if (!gained(s, 'ModifierBandingHealSelfAndGeneral')) s.skip();
    s.play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end();
    assert.equal(s.damageTo(ME), 1);
  });
});

test('Skywing makes only flyers beside it cheaper', () => {
  const FLYER = CARD.Dragonlark;
  const cheaper = (s: Scenario, p: Position) => s.unit(p)!.modifiers.some((m) => m.type === 'ModifierManaCostChange');
  scenario([CARD.Skywing, FLYER, SQUIRE], [SQUIRE], (s) => {
    s.play(FLYER, at(1, 3)).end(2).play(FLYER, at(1, 1)).play(CARD.Skywing, at(0, 1));
    assert.deepEqual([at(1, 1), at(1, 3)].map((p) => cheaper(s, p)), [true, false]);
  });
});

test('Zir, once your general, is passed over by auras for your other minions', () => {
  const ZIR = CARD.GrandmasterZir;
  const { SpiralTechnique: SPIRAL, CosmicFlesh: PROVOKES, AstralPhasing: FLIES, Skywing: SKYWING, GoldenJusticar: JUSTICAR } = CARD;
  /** Zir with an ability takes over, and then a minion whose aura looks for it arrives. */
  const reign = (ability: number, aura: number, granted: (s: Scenario) => boolean) =>
    scenario([ZIR, ability, aura], [SPIRAL], (s) => {
      s.play(ZIR, at(1, 2)).end(2).play(ability, at(1, 2));
      while (s.unit(ME)?.general) s.end().play(SPIRAL, ME).end();
      assert.ok(s.unit(at(1, 2))!.general);
      s.play(aura, at(1, 1));
      assert.ok(!granted(s));
    });
  reign(FLIES, SKYWING, (s) => s.unit(at(1, 2))!.modifiers.some((m) => m.type === 'ModifierManaCostChange'));
  reign(PROVOKES, JUSTICAR, (s) => s.unit(at(1, 2))!.modifiers.some((m) => m.buffs?.speed === 2));
});
