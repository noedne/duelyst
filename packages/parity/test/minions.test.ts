import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario, type Scenario } from './scenario.ts';

const SQUIRE = 14; // 1/4, no abilities
const SEER = 11027; // 2/2 Forcefield
const WRAITHLING = 315;
const EGG = 411;
const CREEP = 40004;
const PHOENIX_FIRE = 20081; // 3 damage to anything
const TRUE_STRIKE = 20066; // 2 damage to a minion
const SUNDROP = 20043; // heals anything for 5
const ENSLAVE = 20028;
const ELEMENTAL_FURY = 20137; // +2 attack, no damage this turn
const SUN_BLOOM = 20064; // dispels 2x2
const NUMB = 20138; // moves an enemy 1 tile
const DARK_TRANSFORMATION = 20061; // turns an enemy minion into a Wraithling
const ALCHEMIST = 19052; // Opening Gambit: 1 damage to any enemy
const CYCLONE_MASK = 30009; // your general is Ranged

const ME = at(0, 2);
const FOE = at(8, 2);
const ANY = at(5, 4); // for spells and artifacts aimed at nothing

const count = (s: Scenario, id: number) => s.state.board.filter((i) => s.state.cards[i]!.id === id).length;
const handOf = (s: Scenario, player: 0 | 1) => s.state.players[player].hand.filter((i) => i !== null).map((i) => s.state.cards[i!]!.id);
const damageTo = (s: Scenario, p: { x: number; y: number }) => s.unit(p)!.damage;

// ---- Opening Gambits ----

test('an Opening Gambit happens once, and never when summoned silently', () => {
  const GLOOMCHASER = 317; // summons a Wraithling
  scenario([GLOOMCHASER], [SQUIRE], (s) => {
    s.play(GLOOMCHASER, at(1, 2));
    assert.equal(count(s, WRAITHLING), 1);
    s.end(2);
    assert.equal(count(s, WRAITHLING), 1);
  });
});

test('Dancing Blades hits the minion in front, friend or foe; Dust Wailer every enemy in the row', () => {
  const BLADES = 10959;
  const WAILER = 11082;
  scenario([BLADES, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).end(2).play(BLADES, at(0, 1));
    assert.equal(damageTo(s, at(1, 1)), 3);
  });
  scenario([WAILER, SQUIRE], [SQUIRE, BLADES], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().move(at(0, 2), at(0, 1)).play(WAILER, ME);
    assert.deepEqual([at(1, 2), at(7, 2), FOE].map((p) => damageTo(s, p)), [0, 3, 3]);
    s.end().play(BLADES, at(7, 1));
    assert.equal(damageTo(s, FOE), 3);
  });
});

test('Sunset Paragon: every minion around it hits itself', () => {
  const PARAGON = 11030;
  scenario([PARAGON, SQUIRE, SEER], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SEER, at(0, 1)).end(2).play(PARAGON, at(1, 1));
    assert.deepEqual([at(1, 2), at(0, 1), ME].map((p) => damageTo(s, p)), [1, 0, 0]);
  });
});

test('Lightbender dispels friends, generals and tiles around it', () => {
  const LIGHTBENDER = 10306;
  scenario([LIGHTBENDER, SEER], [SQUIRE], (s) => {
    s.play(SEER, at(1, 2)).move(ME, at(2, 2)).end(2).play(LIGHTBENDER, at(1, 1));
    assert.ok(!s.unit(at(1, 2))!.modifiers.some((m) => m.type === 'ModifierForcefield'));
    s.end(2).move(at(2, 2), at(3, 1)).end(2).play(LIGHTBENDER, at(3, 0));
    assert.equal(s.tile(at(4, 0)), undefined);
  });
});

test('Deepfire Devourer grows for each friend it destroys', () => {
  const DEVOURER = 312;
  scenario([DEVOURER, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(0, 1)).end(2).play(DEVOURER, at(1, 1));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.stats(at(1, 1)), '8/8');
    assert.ok(s.unit(ME));
  });
});

test('Nightsorrow Assassin and Crossbones are picky', () => {
  const ASSASSIN = 319; // adjacent, 2 attack or less
  const CROSSBONES = 10953; // Ranged
  const AVENGER = 10954; // 1/3 Ranged
  const TROLL = 11043; // 4/5 once its damage is done
  scenario([ASSASSIN, CROSSBONES], [AVENGER, TROLL, SQUIRE], (s) => {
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
  const MYSTIC = 10981;
  scenario([MYSTIC, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(PHOENIX_FIRE, ME).play(MYSTIC, at(1, 2));
    assert.deepEqual(s.choices('followup'), ['0,2', '8,2']);
    s.choose(ME);
    assert.equal(damageTo(s, ME), 1);
  });
});

test('Nightsorrow Assassin judges attack as it is now', () => {
  const ASSASSIN = 319;
  scenario([ASSASSIN, SQUIRE], [SQUIRE, ELEMENTAL_FURY], (s) => {
    approach(s);
    s.end().play(ELEMENTAL_FURY, at(1, 1)).end().play(ASSASSIN, at(0, 1));
    assert.equal(s.stats(at(1, 1)), '3/4');
    assert.deepEqual(s.choices('followup'), []);
  });
});

// ---- Dying Wishes ----

test('a Dying Wish finds its tile already promised to someone else', () => {
  const FENRIR = 503;
  scenario([DARK_TRANSFORMATION], [FENRIR], (s) => {
    s.end().play(FENRIR, at(7, 2)).end().play(DARK_TRANSFORMATION, at(7, 2));
    assert.equal(s.unit(at(7, 2))?.id, WRAITHLING);
  });
});

test('Sarlac comes back anywhere but where it fell', () => {
  const SARLAC = 19045;
  scenario([SARLAC, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(SARLAC, at(1, 2)).play(TRUE_STRIKE, at(1, 2));
    assert.equal(count(s, SARLAC), 1);
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});

test('Ancient Grove plants Dying Wishes, and each Treant lands where its minion fell', () => {
  const GROVE = 514;
  const TREANT = 516;
  scenario([GROVE, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2).play(GROVE, at(1, 1)).end(2);
    s.play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))?.id, TREANT);
  });
});

test('a dispelled minion has no Dying Wish', () => {
  const VOID_HUNTER = 10982;
  scenario([VOID_HUNTER, SUN_BLOOM, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(VOID_HUNTER, at(1, 2)).play(VOID_HUNTER, at(0, 1)).end(2).play(PHOENIX_FIRE, at(0, 1));
    const cards = handOf(s, 0).length;
    s.play(SUN_BLOOM, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(handOf(s, 0).length, cards - 2, 'two played, none drawn');
  });
});

test('Aymara Healer hurts one general and heals the other', () => {
  const AYMARA = 220;
  scenario([AYMARA, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(PHOENIX_FIRE, ME).play(AYMARA, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.deepEqual([damageTo(s, ME), damageTo(s, FOE)], [0, 5]);
  });
});

// ---- Damage ----

test('two Jade Monks hit each other once, not for ever', () => {
  const MONK = 114; // 1 damage to a random enemy minion when hurt
  scenario([MONK, TRUE_STRIKE], [MONK], (s) => {
    s.play(MONK, at(1, 2)).end().play(MONK, at(7, 2)).end().play(TRUE_STRIKE, at(1, 2));
    assert.equal(damageTo(s, at(7, 2)), 1);
    assert.equal(s.unit(at(1, 2)), undefined, 'hit back once, and that was the end of it');
  });
});

test('Earth Sister passes damage on to the enemies around her', () => {
  const EARTH_SISTER = 419;
  scenario([EARTH_SISTER, NUMB], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end(2);
    for (const x of [5, 3]) s.move(at(x + 2, 2), at(x, 2)).end(2);
    s.move(at(3, 2), at(1, 2)).end().play(EARTH_SISTER, at(1, 1)).end();
    s.attack(at(1, 2), at(1, 1));
    assert.equal(damageTo(s, at(1, 1)), 1);
    assert.equal(s.unit(at(1, 2)), undefined, '3 from the counterattack, 1 passed on');
  });
});

test('Black Sand Burrower goes back to hand, healthy, if it survives', () => {
  const BURROWER = 10014;
  scenario([BURROWER, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(BURROWER, at(1, 2)).play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.ok(handOf(s, 0).includes(BURROWER));
    s.end(2).play(BURROWER, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/4');
  });
});

test('Silvertongue Corsair ignores generals, Quartermaster Gauj minions too, even their Opening Gambits', () => {
  const CORSAIR = 10009;
  const GAUJ = 11081;
  scenario([CORSAIR, GAUJ, SQUIRE, PHOENIX_FIRE], [ALCHEMIST], (s) => {
    s.play(CORSAIR, at(1, 2)).end(2).attack(ME, at(1, 2));
    assert.equal(damageTo(s, at(1, 2)), 0);
    s.play(GAUJ, at(1, 1)).end().play(ALCHEMIST, at(7, 2)).choose(at(1, 1));
    assert.equal(damageTo(s, at(1, 1)), 0);
    s.play(ALCHEMIST, at(7, 1)).choose(at(1, 2));
    assert.equal(damageTo(s, at(1, 2)), 1);
    s.end().play(PHOENIX_FIRE, at(1, 1));
    assert.equal(s.unit(at(1, 1)), undefined, 'spells still work');
  });
});

test('Tethermancer dispels whichever minion hurt it, even through an Opening Gambit', () => {
  const TETHERMANCER = 11025;
  scenario([TETHERMANCER], [ALCHEMIST], (s) => {
    s.play(TETHERMANCER, at(1, 2)).end().play(ALCHEMIST, at(7, 2)).choose(at(1, 2));
    assert.ok(s.unit(at(7, 2))!.modifiers.some((m) => m.type === 'ModifierSilence'));
  });
});

test('Syvrel pulls what it hits in front of it, if there is room', () => {
  const SYVREL = 10974;
  scenario([SYVREL, SQUIRE], [SQUIRE], (s) => {
    s.play(SYVREL, at(1, 1)).end().play(SQUIRE, at(7, 3)).end().attack(at(1, 1), at(7, 3));
    assert.equal(s.unit(at(2, 1))?.id, SQUIRE);
    s.end().play(SQUIRE, at(7, 3)).end().attack(at(1, 1), at(7, 3));
    assert.equal(s.unit(at(7, 3))?.id, SQUIRE, 'the tile was taken');
  });
});

test('Syvrel pulls even as it dies, but never off the board', () => {
  const SYVREL = 10974; // 1/4
  const AVENGER = 10954; // 1/3 Ranged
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
  const REVENANT = 320;
  const HANK = 10989;
  scenario([REVENANT, HANK, TRUE_STRIKE], [SQUIRE], (s) => {
    approach(s);
    s.play(HANK, at(0, 1)).play(TRUE_STRIKE, at(0, 1)).end();
    s.attack(at(1, 1), at(0, 1)); // Hank heals as he strikes back
    assert.equal(damageTo(s, at(0, 1)), 1);
    s.end().play(REVENANT, at(1, 2)).end().attack(at(1, 1), at(1, 2));
    assert.equal(damageTo(s, FOE), 4);
  });
});

test('the Corsair is only safe from a general\'s attacks, not from Coldbiter', () => {
  const CORSAIR = 10009;
  const COLDBITER = 30016;
  scenario([COLDBITER, SQUIRE], [CORSAIR], (s) => {
    s.play(COLDBITER, ANY).end().play(CORSAIR, at(7, 1));
    for (let x = 7; x > 1; x -= 2) s.end(2).move(at(x, 1), at(x - 2, 1));
    s.end(2);
    assert.equal(damageTo(s, at(1, 1)), 2);
  });
});

test('Celestial Phantom kills minions it hurts, but not generals or a Forcefield', () => {
  const PHANTOM = 117;
  scenario([PHANTOM, SQUIRE, SEER], [SQUIRE], (s) => {
    s.play(PHANTOM, at(1, 1)).play(SEER, at(1, 2)).end(2).attack(at(1, 1), at(1, 2));
    assert.ok(s.unit(at(1, 2)));
    s.end(2).attack(at(1, 1), ME);
    assert.ok(s.unit(ME));
  });
});

test('Hank Hart heals for what he deals, but only wounds he already had', () => {
  const HANK = 10989; // 2/4
  scenario([HANK, SQUIRE], [ALCHEMIST], (s) => {
    s.play(HANK, at(1, 2)).play(SQUIRE, at(1, 1)).end().play(ALCHEMIST, at(7, 2)).choose(at(1, 2)).end();
    s.attack(at(1, 2), at(1, 1)); // deals 2, takes 1, heals 1
    assert.equal(s.stats(at(1, 2)), '2/3');
  });
});

test('Spectral Revenant also hits the general, Bloodletter hits generals twice as hard', () => {
  const REVENANT = 320;
  const BLOODLETTER = 11032; // 4/6
  scenario([REVENANT, SQUIRE, BLOODLETTER], [SQUIRE], (s) => {
    approach(s);
    s.play(REVENANT, at(1, 2)).attack(at(1, 2), at(1, 1));
    assert.equal(damageTo(s, FOE), 4);
    s.end(2).play(BLOODLETTER, at(0, 1)).end(2).attack(at(0, 1), ME);
    assert.equal(damageTo(s, ME), 8);
  });
});

/** Walks a Squire of the opponent's from their side to (1, 1), ending on player 1's turn. */
function approach(s: Scenario): void {
  s.end().play(SQUIRE, at(7, 1));
  for (let x = 7; x > 1; x -= 2) s.end(2).move(at(x, 1), at(x - 2, 1));
  s.end();
}

test('Envybaer sends enemies it hits to a corner', () => {
  const ENVYBAER = 11048;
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
  const LIGHTCHASER = 15; // +1/+1
  const LANCER = 29; // your general +1 attack
  const SUNRISER = 22; // 2 damage to nearby enemies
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
    assert.equal(damageTo(s, at(1, 1)), 2);
  });
});

test('Sworn Defender heals completely whenever your general is hurt', () => {
  const DEFENDER = 10955;
  scenario([DEFENDER, TRUE_STRIKE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(DEFENDER, at(1, 2)).play(TRUE_STRIKE, at(1, 2)).end(2).play(PHOENIX_FIRE, ME);
    assert.equal(damageTo(s, at(1, 2)), 0);
  });
});

test('damage to your general is answered only once everything has landed', () => {
  const DEFENDER = 10955;
  const HEARTSEEKER = 108; // 1/1
  scenario([DEFENDER, TRUE_STRIKE, HEARTSEEKER], [SQUIRE], (s) => {
    s.play(DEFENDER, at(1, 2)).play(TRUE_STRIKE, at(1, 2)).play(HEARTSEEKER, at(0, 1)).attack(ME, at(0, 1));
    assert.deepEqual([damageTo(s, ME), damageTo(s, at(1, 2))], [1, 0]);
    const types = s.lastEvents().map((e) => e.type);
    assert.ok(types.indexOf('DieAction') < types.indexOf('HealAction'));
  });
});

test('Vindicator counts the enemy\'s cards, not yours', () => {
  const VINDICATOR = 417; // 1/3, +2/+2
  scenario([VINDICATOR], [SQUIRE], (s) => {
    s.play(VINDICATOR, at(1, 2)).end();
    assert.equal(s.stats(at(1, 2)), '1/3');
    s.end();
    assert.equal(s.stats(at(1, 2)), '3/5');
  });
});

test('healing a minion that is already past saving does not count', () => {
  const HANK = 10989; // 2/4 Ranged
  const LIGHTCHASER = 15;
  const TROLL = 11043; // 4/5 once its damage is done
  scenario([HANK, LIGHTCHASER, TROLL], [SQUIRE], (s) => {
    s.play(TROLL, at(1, 1)).play(HANK, at(1, 2)).end(2).play(TROLL, at(0, 3)).play(LIGHTCHASER, at(0, 1)).end(2);
    s.attack(at(1, 2), at(1, 1)); // hurt for 1 already, then 4 more, then heals 1: still 0 health
    assert.ok(s.lastEvents().some((e) => e.type === 'HealAction'));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.stats(at(0, 1)), '3/2');
  });
});

// ---- Summoning ----

test('Borean Bear wants Vespyr, Mirkblood Devourer wants neighbours', () => {
  const BEAR = 512; // 1/3, a Vespyr itself
  const DEVOURER = 19047;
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
  const GUARDIAN = 221; // 0/8, +1 attack per summon
  const OCULUS = 19030; // 2/3, +1/+1 per enemy summon
  const SOLUS = 321; // 4/7, +2 attack per Wraithling
  const GLOOMCHASER = 317;
  scenario([GUARDIAN, SOLUS, GLOOMCHASER], [OCULUS], (s) => {
    s.play(GUARDIAN, at(1, 2)).end().play(OCULUS, at(7, 2)).end();
    s.play(SOLUS, at(1, 1)).end(2).play(GLOOMCHASER, at(0, 1));
    assert.deepEqual([s.stats(at(1, 2)), s.stats(at(1, 1)), s.stats(at(7, 2))], ['3/8', '6/7', '5/6']);
  });
});

test('Voice of the Wind answers cards from your hand only', () => {
  const VOICE = 515;
  const WATER_BEAR = 518;
  const GLOOMCHASER = 317; // brings a Wraithling along
  scenario([VOICE, GLOOMCHASER], [SQUIRE], (s) => {
    s.play(VOICE, at(1, 2)).end(2).play(GLOOMCHASER, at(0, 1));
    assert.equal(count(s, WATER_BEAR), 1);
  });
});

test('two Bloodmoon Priestesses share the last tiles between them', () => {
  const PRIESTESS = 310;
  scenario([PRIESTESS, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).move(ME, at(0, 1)).end(2).move(at(0, 1), at(0, 0)).play(PRIESTESS, at(0, 1)).end(2);
    s.play(PRIESTESS, at(1, 0)).end(2).play(PHOENIX_FIRE, at(1, 1));
    s.end(2).play(PHOENIX_FIRE, at(1, 1));
    assert.ok(count(s, WRAITHLING) >= 1);
  });
});

test('a Spell Watch can take the tile the spell was aimed at', () => {
  const FIRESTARTER = 11011; // summons a Spellspark per spell
  const SPELLSPARK = 11012;
  scenario([FIRESTARTER, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(0, 1)).play(SQUIRE, at(0, 3)).end(2).play(SQUIRE, at(1, 1)).play(SQUIRE, at(2, 1)).end(2);
    s.play(FIRESTARTER, at(1, 2)).end(2).play(SQUIRE, at(2, 2)).play(SQUIRE, at(2, 3)).spell(at(1, 3));
    assert.equal(s.unit(at(1, 3))?.id, SPELLSPARK);
    assert.equal(count(s, EGG), 0);
  }, [449, 101]);
});

// ---- Every turn ----

test('end-of-turn summoners plan together, and roll again for what they summon', () => {
  const PANDORA = 10966;
  const CRAWLER = 308;
  const ELDER = 414;
  scenario([PANDORA, CRAWLER, ELDER], [SQUIRE], (s) => {
    s.play(PANDORA, at(1, 2)).play(CRAWLER, at(1, 1)).end(2).play(ELDER, at(1, 3)).end(2);
    for (let i = 0; i < 4; i += 1) s.end(2);
    assert.ok(count(s, CREEP) >= 3);
  });
});

test('Abyssal Crawler never covers your own creep, but does cover enemy creep', () => {
  const CRAWLER = 308;
  scenario([CRAWLER], [CRAWLER], (s) => {
    s.play(CRAWLER, at(0, 1)).end(12);
    const tiles = s.state.board.map((i) => s.state.cards[i]!).filter((c) => c.id === CREEP && c.owner === 0);
    assert.equal(new Set(tiles.map((t) => `${t.x},${t.y}`)).size, tiles.length);
    assert.equal(tiles.length, 5, 'in the corner there are only five places');
  });
});

test('Crawlers side by side do not pick the same tile twice', () => {
  const CRAWLER = 308;
  scenario([CRAWLER], [SQUIRE], (s) => {
    s.play(CRAWLER, at(0, 1)).play(CRAWLER, at(0, 3)).play(CRAWLER, at(1, 2)).end(10);
  });
});

test('an Elder\'s egg hatches into an Elder, and the Elder is reborn as an egg', () => {
  const ELDER = 414;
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
  const BOAR = 121;
  scenario([BOAR, SQUIRE], [ENSLAVE, SQUIRE], (s) => {
    s.play(BOAR, at(1, 2)).end();
    assert.ok(s.unit(at(1, 2)));
    s.end();
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.ok(handOf(s, 0).includes(BOAR));
  });
  scenario([BOAR, SQUIRE], [ENSLAVE, SQUIRE], (s) => {
    for (const x of [6, 4, 2]) s.end().move(at(x + 2, 2), at(x, 2)).end();
    s.play(BOAR, at(1, 2)).end().play(ENSLAVE, at(1, 2));
    s.play(SQUIRE, at(3, 2)).play(SQUIRE, at(3, 1)).end(2); // room in hand
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.ok(handOf(s, 1).includes(BOAR));
  });
});

test('growth lasts until it is dispelled', () => {
  const GRIMROCK = 403;
  scenario([GRIMROCK, SUN_BLOOM], [SQUIRE], (s) => {
    s.play(GRIMROCK, at(1, 2)).end(4);
    assert.equal(s.stats(at(1, 2)), '7/8');
    s.play(SUN_BLOOM, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/4');
  });
});

// ---- Standing in the right place ----

test('Zeal: attack and healing only beside your general', () => {
  const COMMANDER = 13; // 0/8, Zeal: +8 attack
  const MAIDEN = 16; // 3/6, Zeal: heals at the end of your turn
  scenario([COMMANDER, MAIDEN, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(COMMANDER, at(1, 2)).end(2).play(MAIDEN, at(1, 1)).play(TRUE_STRIKE, at(1, 1));
    assert.equal(s.stats(at(1, 2)), '8/8');
    s.end();
    assert.equal(damageTo(s, at(1, 1)), 0);
    s.end().play(TRUE_STRIKE, at(1, 1)).move(ME, at(0, 4));
    assert.equal(s.stats(at(1, 2)), '0/8');
    s.end();
    assert.equal(damageTo(s, at(1, 1)), 2);
  });
});

test('Infiltrate: the enemy half, not the middle column', () => {
  const WOLFRAVEN = 511; // 1/4 Flying, Infiltrate: +3 attack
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
  const VANQUISHER = 19039; // your other Golems have Provoke
  const JUSTICAR = 11034; // your other minions with Provoke move 2 further
  const ELYX = 18; // everyone, your general included, moves 1 further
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

test('Khymera can call an Onyx Bear, which nobody can attack', () => {
  const KHYMERA = 11013;
  const ONYX_BEAR = 113;
  scenario([KHYMERA, CYCLONE_MASK, TRUE_STRIKE], [SQUIRE], (s) => {
    s.play(KHYMERA, at(1, 2)).end(2).play(CYCLONE_MASK, ANY);
    for (let i = 0; i < 4; i += 1) s.play(TRUE_STRIKE, at(1, 2)).end(2);
    const bear = s.state.board.map((i) => s.state.cards[i]!).find((c) => c.id === ONYX_BEAR);
    if (!bear) s.skip();
    assert.ok(!s.targets(ME).includes(`${bear!.x},${bear!.y}`));
  });
});
