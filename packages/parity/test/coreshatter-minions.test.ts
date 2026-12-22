// Coreshatter's minions and artifacts, apart from Intensify.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, everySeed, type Scenario, scenario } from './scenario.ts';
import type { Card } from '../../kernel/src/index.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const DISPEL = CARD.EphemeralShroud; // 1/1, dispels a tile next to it
const TIGER = CARD.SaberspineTiger; // 3/1 with Rush
const [ME, THEM] = [at(0, 2), at(8, 2)];

// ---- Lyonar ----

test('Gryphon Fledgling flies only beside your general', () => {
  scenario([CARD.GryphonFledgling, DISPEL], [SQUIRE], (s) => {
    s.play(CARD.GryphonFledgling, at(1, 2)).play(DISPEL, at(1, 3)).do({ type: 'cancelFollowup' }).end(2);
    s.move(at(1, 2), at(6, 2)).end(2);
    assert.ok(!s.pair.legal().some((c) => c.type === 'move' && c.from.x === 6 && c.to.x === 2));
  });
});

test('Windcliffe Protector turns into an Alarmist when one dies, and an Alarmist finds a Protector', () => {
  everySeed(6, [CARD.WindcliffeAlarmist, CARD.WindcliffeProtector], [PHOENIX_FIRE, CARD.Tempest], (s) => {
    const deck = s.state.players[0].deck.length;
    s.play(CARD.WindcliffeAlarmist, at(1, 2)).do({ type: 'cancelFollowup' });
    s.play(CARD.WindcliffeAlarmist, at(1, 2)).choose(at(0, 1)); // beside any friend will do
    assert.equal(s.units(CARD.WindcliffeProtector).length, 1);
    assert.equal(s.state.players[0].deck.length, deck - 1);
    s.end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(0, 1))!.id, CARD.WindcliffeAlarmist);
  });
});

test('an Alarmist with no Protector in the deck offers no choice', () => {
  scenario([CARD.WindcliffeAlarmist], [SQUIRE], (s) => {
    s.play(CARD.WindcliffeAlarmist, at(1, 2));
    assert.deepEqual(s.choices('followup'), []);
  });
});

test('nothing can touch your general while Indominus is there', () => {
  scenario([CARD.Indominus, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Indominus, at(1, 2)).end();
    assert.ok(!s.isLegal(PHOENIX_FIRE, ME));
    s.play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.ok(s.isLegal(PHOENIX_FIRE, ME));
  });
});

test('War Exorcist heals hurt minions and burns enemies around them, generals too', () => {
  scenario([CARD.WarExorcist, SQUIRE], [PHOENIX_FIRE, TIGER], (s) => {
    s.play(CARD.WarExorcist, at(1, 2)).play(SQUIRE, at(1, 1)).end();
    s.move(THEM, at(6, 2)).play(PHOENIX_FIRE, at(1, 1)).end();
    assert.equal(s.damageTo(at(1, 1)), 0);
    s.move(at(1, 1), at(3, 1)).end().move(at(6, 2), at(4, 2)).play(TIGER, at(4, 1)).play(PHOENIX_FIRE, at(3, 1)).end();
    assert.equal(s.damageTo(at(3, 1)), 0);
    assert.equal(s.damageTo(at(4, 2)), 4);
    assert.equal(s.unit(at(4, 1)), undefined);
  });
});

// ---- Songhai ----

test('Bakezori draws however it is moved', () => {
  scenario([CARD.Bakezori], [CARD.RepulsorBeast], (s) => {
    s.play(CARD.Bakezori, at(1, 2)).end().move(THEM, at(6, 2)).end();
    const deck = s.state.players[0].deck.length;
    s.move(at(1, 2), at(3, 2));
    assert.equal(s.state.players[0].deck.length, deck - 1);
    s.end().move(at(6, 2), at(4, 2)).play(CARD.RepulsorBeast, at(4, 1)).choose(at(3, 2)).choose(at(5, 3));
    assert.equal(s.state.players[0].deck.length, deck - 3);
  });
});

test('Kaido Expert calls a cheap minion with Backstab out of the deck', () => {
  everySeed(5, [CARD.KaidoExpert, CARD.KaidoAssassin, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.KaidoExpert, at(1, 2)).end().move(THEM, at(6, 2)).end().move(at(1, 2), at(2, 1)).end().move(at(6, 2), at(4, 2)).end();
    s.move(at(2, 1), at(4, 1)).end(2).move(at(4, 1), at(5, 2)).attack(at(5, 2), at(4, 2));
    assert.equal(s.damageTo(at(4, 2)), 3);
    assert.equal(s.units(CARD.KaidoAssassin).length, 1);
  });
});

test('Massacre Artist leaves everyone exposed until the end of the turn', () => {
  scenario([CARD.MassacreArtist, CARD.KaidoAssassin, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.MassacreArtist, at(1, 2)).play(CARD.KaidoAssassin, at(1, 3)).end().move(THEM, at(6, 2)).end();
    s.move(at(1, 2), at(2, 1)).play(SQUIRE, at(1, 2)).end().move(at(6, 2), at(4, 2)).end();
    s.move(at(2, 1), at(4, 1)).move(at(1, 3), at(3, 3)).end().play(SQUIRE, at(4, 3)).end();
    s.move(at(4, 1), at(5, 2)).attack(at(5, 2), at(4, 2));
    assert.equal(s.damageTo(at(4, 2)), 4);
    s.attack(at(3, 3), at(4, 2)); // from the front
    assert.equal(s.damageTo(at(4, 2)), 7);
    assert.equal(s.damageTo(at(3, 3)), 0);
    s.end(2).attack(at(3, 3), at(4, 2));
    assert.equal(s.damageTo(at(4, 2)), 9);
  });
});

test('Xenkai Cannoneer readies other ranged minions', () => {
  scenario([CARD.XenkaiCannoneer, CARD.PrimordialGazer, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.XenkaiCannoneer, at(1, 2)).end(2).play(CARD.XenkaiCannoneer, at(1, 1)).play(SQUIRE, at(1, 3));
    assert.ok(s.canMove(at(1, 1)));
    assert.ok(!s.canMove(at(1, 3)));
  });
});

// ---- Vetruvian ----

test('Orbrider takes back a friend beside it', () => {
  scenario([CARD.Orbrider, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.Orbrider, at(1, 3)).choose(at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});

test('no Bloodbound Spells for the opponent of Fifth Canopic', () => {
  scenario([CARD.FifthCanopic], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end(4);
    assert.ok(s.choices('spell').length > 0);
    s.end().play(CARD.FifthCanopic, at(1, 2)).end();
    assert.deepEqual(s.choices('spell'), []);
    s.end();
    assert.ok(s.choices('spell').length > 0);
  });
});

test('Khanuum-ka comes back in place of a Dervish', () => {
  scenario([CARD.Khanuumka, CARD.SandHowler], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Khanuumka, at(1, 2)).play(CARD.SandHowler, at(1, 3)).end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.units(CARD.Khanuumka).length, 1);
    s.play(PHOENIX_FIRE, s.units(CARD.Khanuumka)[0]!);
  });
});

test('Swarmking Scarab fills its line of attack with scarabs', () => {
  scenario([CARD.SwarmkingScarab], [SQUIRE], (s) => {
    s.play(CARD.SwarmkingScarab, at(1, 2)).end().play(SQUIRE, at(7, 1)).end().attack(at(1, 2), THEM);
    assert.equal(s.units(262).length, 6);
  });
});

test('Atom Klinger gains Attack equal to the cost of what you equip', () => {
  scenario([CARD.AtomKlinger, CARD.StaffOfYKir, CARD.PlanarFoundry], [SQUIRE], (s) => {
    s.play(CARD.AtomKlinger, at(1, 2)).play(CARD.StaffOfYKir, ME);
    assert.equal(s.stats(at(1, 2)), '3/5');
    s.end().end().play(CARD.StaffOfYKir, ME);
    assert.equal(s.stats(at(1, 2)), '5/5');
  });
});

// ---- Abyssian ----

test('Hexclaw curses the enemy general for the rest of the game', () => {
  scenario([CARD.Hexclaw], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Hexclaw, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).end(2);
    assert.equal(s.damageTo(THEM), 1);
    s.end(2);
    assert.equal(s.damageTo(THEM), 2);
  });
});

test('Carrion Collector makes cards with Dying Wish cheaper, in hand and deck', () => {
  scenario([CARD.CarrionCollector, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.CarrionCollector, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2));
    const { hand, deck } = s.state.players[0];
    for (const list of [hand.filter((i) => i !== null), deck]) {
      const cheaper = list.map((i) => s.state.cards[i]!).filter((c) => c.modifiers.some((m) => m.type === 'ModifierManaCostChange'));
      assert.ok(cheaper.length > 0 && cheaper.every((c) => c.id === CARD.CarrionCollector));
    }
  });
});

test('any attack on an exposed unit counts as a Backstab', () => {
  scenario([CARD.MassacreArtist, CARD.ScrollBandit, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.MassacreArtist, at(1, 1)).play(CARD.ScrollBandit, at(1, 2)).end().move(THEM, at(6, 2)).end();
    s.play(SQUIRE, at(1, 3)).move(at(1, 1), at(3, 1)).move(at(1, 2), at(3, 2)).end().move(at(6, 2), at(5, 2)).end();
    s.move(at(1, 3), at(3, 3)).move(at(3, 1), at(5, 1)).move(at(3, 2), at(4, 2)).end(2);
    s.move(at(5, 1), at(6, 2)).attack(at(6, 2), at(5, 2)); // leaves everyone exposed
    const deck = s.state.players[1].deck.length;
    s.attack(at(4, 2), at(5, 2)); // from the front, and it still takes a spell
    assert.equal(s.state.players[1].deck.length, deck - 1);
    s.move(at(3, 3), at(5, 3)).attack(at(5, 3), at(5, 2));
    assert.equal(s.damageTo(at(5, 3)), 0);
  });
});

test('Chittering Tiller pulls the enemy general towards you, unless something is in the way', () => {
  scenario([CARD.ChitteringTiller], [SQUIRE], (s) => {
    s.play(CARD.ChitteringTiller, at(1, 2));
    assert.ok(s.unit(at(7, 2))!.general);
    s.end().play(SQUIRE, at(6, 2)).end().play(CARD.ChitteringTiller, at(1, 1));
    assert.ok(s.unit(at(7, 2))!.general);
  });
  scenario([SQUIRE], [CARD.ChitteringTiller], (s) => {
    s.end().play(CARD.ChitteringTiller, at(7, 2));
    assert.ok(s.unit(at(1, 2))!.general);
  });
  scenario([CARD.ChitteringTiller], [SQUIRE], (s) => { // off the edge of the board
    s.end().move(THEM, at(7, 3)).end(2).move(at(7, 3), at(5, 3)).end(2).move(at(5, 3), at(3, 3)).end(2).move(at(3, 3), at(1, 3)).end(2);
    s.move(at(1, 3), at(0, 3)).end().play(CARD.ChitteringTiller, at(1, 2));
    assert.ok(s.unit(at(0, 3))!.general);
  });
});

test('Gibbet takes the place of the minion it attacks', () => {
  scenario([CARD.Gibbet], [SQUIRE, CARD.Tempest], (s) => {
    s.play(CARD.Gibbet, at(1, 2)).end().move(THEM, at(6, 2)).play(SQUIRE, at(5, 2)).end().move(at(1, 2), at(3, 2)).end(2);
    s.move(at(3, 2), at(4, 2)).attack(at(4, 2), at(5, 2));
    assert.equal(s.unit(at(5, 2))!.id, CARD.Gibbet);
    s.end(2).attack(at(5, 2), at(6, 2));
    assert.ok(s.unit(at(6, 2))!.general);
  });
});

// ---- Magmar ----

test('Mortar-maw hits those around its target as well', () => {
  scenario([CARD.Mortarmaw], [SQUIRE], (s) => {
    s.play(CARD.Mortarmaw, at(1, 2)).end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 1)).end().attack(at(1, 2), at(7, 2));
    assert.equal(s.unit(at(7, 1)), undefined);
    assert.equal(s.damageTo(THEM), 4);
  });
});

test('Beastclad Hunter shrugs off weaker minions, not generals or spells', () => {
  scenario([CARD.BeastcladHunter], [TIGER, PHOENIX_FIRE, SQUIRE], (s) => {
    s.play(CARD.BeastcladHunter, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().move(at(1, 2), at(3, 2)).end();
    s.move(at(7, 2), at(5, 2)).move(THEM, at(6, 2)).end(2).move(at(5, 2), at(4, 2)).attack(at(4, 2), at(3, 2));
    assert.equal(s.damageTo(at(3, 2)), 0);
    s.play(PHOENIX_FIRE, at(3, 2));
    assert.equal(s.damageTo(at(3, 2)), 3);
  });
});

test('Oropsisaur makes hurt minions with Grow grow', () => {
  scenario([CARD.Oropsisaur, CARD.EarthWalker, CARD.Krater], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Oropsisaur, at(1, 2)).play(CARD.EarthWalker, at(1, 1)).end(2);
    const before = s.stats(at(1, 1));
    s.play(CARD.Krater, at(0, 1));
    assert.notEqual(s.stats(at(1, 1)), before);
    assert.equal(s.damageTo(THEM), 1);
  });
});

test('Haruspex lets the opponent draw when it is hurt', () => {
  scenario([CARD.Haruspex], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Haruspex, at(1, 2)).end();
    const held = s.handSize(1);
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.handSize(1), held);
  });
});

// ---- Vanar ----

test('Cloudcaller lends another Bloodbound Spell until the end of the turn', () => {
  scenario([CARD.Cloudcaller, DISPEL], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end(3);
    s.play(CARD.Cloudcaller, at(1, 2)).play(DISPEL, at(1, 3)).do({ type: 'cancelFollowup' });
    assert.deepEqual(s.choices('spell'), ['7,2']);
    s.spell(at(7, 2));
    assert.equal(s.unit(at(7, 2)), undefined);
    s.end();
    const { spell } = s.state.players[0];
    assert.ok(spell === null || s.state.cards[spell]!.id !== CARD.LesserWaterball);
    s.end();
  });
});

test('two Cloudcallers in a turn still give the first spell back', () => {
  scenario([SQUIRE], [CARD.Cloudcaller], (s) => {
    const spell = () => s.state.cards[s.state.players[1].spell!]!.id;
    s.end();
    const mine = spell();
    s.play(CARD.Cloudcaller, at(7, 2)).play(CARD.Cloudcaller, at(7, 1));
    assert.notEqual(spell(), mine);
    s.end(2);
    assert.equal(spell(), mine);
  });
});

test('Malicious Wisp costs the opponent a mana crystal, and its owner one when it dies', () => {
  scenario([CARD.MaliciousWisp], [PHOENIX_FIRE], (s) => {
    const crystals = () => s.state.players.map(({ maxMana }) => maxMana);
    s.play(CARD.MaliciousWisp, at(1, 2));
    assert.deepEqual(crystals(), [9, 9]);
    s.end().play(PHOENIX_FIRE, at(1, 2));
    assert.deepEqual(crystals(), [8, 9]);
    s.end(2);
  });
});

test('Meltwater Moose arrives stunned', () => {
  scenario([CARD.MeltwaterMoose], [SQUIRE], (s) => {
    s.play(CARD.MeltwaterMoose, at(1, 2)).end(2);
    assert.ok(!s.canMove(at(1, 2)));
    s.end(2);
    assert.ok(s.canMove(at(1, 2)));
  });
});

test('Disciple of Yggdra changes when an enemy is stunned, and heals after that', () => {
  scenario([CARD.DiscipleOfYggdra, CARD.Permafrost, DISPEL], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(CARD.DiscipleOfYggdra, at(1, 2)).play(CARD.DiscipleOfYggdra, at(1, 1)).end().play(SQUIRE, at(7, 2)).end();
    s.play(DISPEL, at(0, 1)).do({ type: 'cancelFollowup' }).play(CARD.Permafrost, at(7, 2));
    assert.equal(s.units(CARD.YggdrasVoracity).length, 2);
    s.end().play(PHOENIX_FIRE, at(1, 2)).end();
    assert.equal(s.damageTo(at(1, 2)), 3);
    s.play(CARD.Permafrost, at(7, 2));
    assert.equal(s.damageTo(at(1, 2)), 0);
  });
});

// ---- Neutral ----

test('Mirrorrim, Aer Pridebeak and Fizzling Mystic', () => {
  scenario([CARD.Mirrorrim, CARD.AerPridebeak, SQUIRE, CARD.FizzlingMystic], [PHOENIX_FIRE], (s) => {
    const deck = s.state.players[0].deck.length;
    s.play(SQUIRE, at(1, 2)).play(CARD.Mirrorrim, at(1, 3)).choose(at(1, 2));
    assert.equal(s.state.players[0].deck.length, deck + 3);
    s.play(CARD.AerPridebeak, at(1, 1)).end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME);
    assert.equal(s.damageTo(ME), 5); // healed before the second hits
    s.end().play(CARD.FizzlingMystic, at(0, 1)).choose(THEM);
    assert.equal(s.damageTo(THEM), 2);
  });
});

test('Alcuin Fugitive returns the last spell you cast this turn', () => {
  scenario([CARD.AlcuinFugitive, PHOENIX_FIRE, CARD.TrueStrike], [PHOENIX_FIRE], (s) => {
    s.play(CARD.AlcuinFugitive, at(1, 2)).play(PHOENIX_FIRE, THEM);
    const held = s.copiesInHand(0, PHOENIX_FIRE);
    s.end();
    assert.ok(s.copiesInHand(0, PHOENIX_FIRE) > held);
    s.play(PHOENIX_FIRE, THEM).end().end(); // not the opponent's, and not last turn's
  });
});

test('Alcuin Fugitive returns a Bloodbound Spell too', () => {
  scenario([CARD.AlcuinFugitive, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.AlcuinFugitive, at(1, 2)).play(SQUIRE, at(1, 1)).end(4).spell(at(1, 1)).end();
    assert.equal(s.copiesInHand(0, CARD.Roar), 1);
  });
});

test('Sellsoul, Prongbok and Hsuku', () => {
  everySeed(6, [CARD.Sellsoul, CARD.Prongbok, CARD.Hsuku], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.play(CARD.Sellsoul, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.damageTo(ME), 4);
    s.play(SQUIRE, at(7, 2)).end().play(CARD.Prongbok, at(1, 1)).play(CARD.Hsuku, at(1, 3)).end();
    const strength = (x: number, y: number) => s.stats(at(x, y)).split('/').map(Number).reduce((a, b) => a + b);
    assert.equal(strength(1, 1), 9); // 2/5 and two more
    s.end();
    assert.ok(strength(7, 2) > 5);
  });
});

test('Araras Prophet hides Brilliant Plumes in the deck as you replace cards', () => {
  scenario([CARD.ArarasProphet, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.ArarasProphet, at(1, 2)).do(s.pair.legal().find((c) => c.type === 'replace')!);
    assert.ok(s.state.players[0].deck.some((i) => s.state.cards[i]!.id === CARD.BrilliantPlume));
  });
});

test('Chirpuka drops a unit in front of each enemy minion', () => {
  scenario([CARD.Chirpuka], [SQUIRE], (s) => {
    s.play(CARD.Chirpuka, at(1, 2)).end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 1));
    assert.equal(s.unit(at(6, 2))!.owner, 0);
    assert.equal(s.unit(at(6, 1))!.owner, 0);
  });
  scenario([CARD.Chirpuka], [SQUIRE], (s) => { // the tile is taken
    s.play(CARD.Chirpuka, at(1, 2)).end().play(SQUIRE, at(7, 1));
    const before = s.state.board.length;
    s.play(SQUIRE, at(8, 1));
    assert.equal(s.state.board.length, before + 1);
  });
});

test('Mnemovore burns three cards for each minion summoned, and an empty deck does no harm', () => {
  scenario([CARD.Mnemovore, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Mnemovore, at(1, 2)).end(2);
    let deck = s.state.players[1].deck.length;
    for (let turn = 0; turn < 14 && deck > 0; turn += 1) {
      const free = [at(0, 1), at(0, 3), at(1, 1), at(1, 3), at(2, 1), at(2, 2), at(2, 3), at(3, 2), at(0, 0), at(1, 0), at(2, 0), at(0, 4), at(1, 4), at(2, 4)].find((p) => !s.unit(p))!;
      s.play(SQUIRE, free);
      assert.equal(s.state.players[1].deck.length, Math.max(0, deck - 3));
      s.end(2);
      deck = s.state.players[1].deck.length;
    }
  });
});

test('Scarzig grows up everywhere once one has killed and lived', () => {
  scenario([CARD.Scarzig], [CARD.WraithlingSwarm], (s) => {
    s.play(CARD.Scarzig, at(1, 2)).play(CARD.Scarzig, at(1, 1)).end();
    s.move(THEM, at(6, 2)).play(CARD.WraithlingSwarm, at(5, 2)).choose(at(5, 1)).choose(at(6, 1)).end();
    s.move(at(1, 2), at(3, 2)).end(2).move(at(3, 2), at(4, 2)).attack(at(4, 2), at(5, 2));
    assert.equal(s.units(CARD.ScarzigFeatherKnight).length, 2);
    const { hand, deck } = s.state.players[0];
    assert.ok([...hand, ...deck].every((i) => i === null || s.state.cards[i]!.id === CARD.ScarzigFeatherKnight));
  });
});

test('Scarzig grows up on the opponent\'s turn too', () => {
  scenario([CARD.Scarzig], [SQUIRE, CARD.WraithlingSwarm], (s) => {
    s.play(CARD.Scarzig, at(1, 2)).end().move(THEM, at(6, 2)).end().move(at(1, 2), at(3, 2)).end();
    s.play(CARD.WraithlingSwarm, at(5, 2)).choose(at(5, 1)).choose(at(6, 1)).end(2);
    s.move(at(5, 2), at(4, 2)).attack(at(4, 2), at(3, 2));
    assert.equal(s.units(CARD.ScarzigFeatherKnight).length, 1);
  });
});

// ---- Artifacts ----

test('Wraithcrown, Zoetic Charm and Horned Mask help some minions', () => {
  scenario([CARD.Wraithcrown, CARD.WraithlingSwarm], [SQUIRE], (s) => {
    s.play(CARD.Wraithcrown, ME).play(CARD.WraithlingSwarm, at(1, 2)).choose(at(1, 1)).choose(at(0, 1));
    assert.equal(s.stats(at(1, 2)), '3/3');
  });
  scenario([CARD.ZoeticCharm, CARD.EggMorph, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.ZoeticCharm, ME).play(SQUIRE, at(1, 2)).play(CARD.EggMorph, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2));
    assert.ok(s.unit(at(1, 2)));
  });
  scenario([CARD.HornedMask, CARD.KaidoAssassin], [SQUIRE], (s) => {
    s.play(CARD.HornedMask, ME).play(CARD.KaidoAssassin, at(1, 2)).end().move(THEM, at(6, 2)).end().move(at(1, 2), at(3, 2)).end();
    s.move(at(6, 2), at(4, 2)).end().attack(at(3, 2), at(4, 2));
    assert.equal(s.stats(at(3, 2)), '3/2');
  });
});

test('Radiant Standard summons from the deck as your general attacks', () => {
  everySeed(6, [CARD.RadiantStandard, CARD.Prongbok, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.RadiantStandard, ME).move(ME, at(2, 2)).end().move(THEM, at(6, 2)).end().move(at(2, 2), at(4, 2)).end().move(at(6, 2), at(5, 2)).end();
    s.attack(at(4, 2), at(5, 2));
    assert.equal(s.units(CARD.Prongbok).length, 1);
  });
});

/** Attacks with two Radiant Standards until both pick the only copy of a card, then hands it over. */
function pickedTwice(id: number, then: (s: Scenario, unit: Card) => void): void {
  const deck = [CARD.RadiantStandard, CARD.RadiantStandard, ...Array(10).fill(SQUIRE), id, CARD.RadiantStandard];
  let seen = 0;
  everySeed(12, deck, [PHOENIX_FIRE, TIGER], (s) => {
    s.play(CARD.RadiantStandard, ME).move(ME, at(2, 2)).end().move(THEM, at(6, 2)).end().play(CARD.RadiantStandard, at(2, 2)).move(at(2, 2), at(4, 2));
    s.end().move(at(6, 2), at(5, 2)).end().attack(at(4, 2), at(5, 2));
    const [only, second] = s.units(id);
    if (!only || second) return;
    seen += 1;
    assert.ok(only.misfiled);
    then(s, only);
  });
  assert.ok(seen > 0);
}

test('two Radiant Standards that pick the same minion leave it without its abilities', () => {
  pickedTwice(CARD.Sellsoul, (s, only) => {
    s.end().play(PHOENIX_FIRE, only).play(PHOENIX_FIRE, only).end(2);
    assert.equal(s.units(CARD.Sellsoul).length, 0);
  });
});

test('a Battle Pet that two Radiant Standards picked does as it is told, and never tires', () => {
  pickedTwice(CARD.Ion, (s, ion) => assert.ok(ion.exhausted && s.canMove(ion)));
});

test('Obdurator repairs every artifact by one', () => {
  scenario([CARD.Obdurator, CARD.SunstoneBracers], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Obdurator, ME).play(CARD.SunstoneBracers, ME).end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end();
    assert.ok(s.unit(ME)!.modifiers.filter((m) => m.durability !== undefined).every((m) => m.durability === 2));
    s.end(4);
    assert.ok(s.unit(ME)!.modifiers.filter((m) => m.durability !== undefined).every((m) => m.durability === 3));
  });
});

test('Resonance Scythe lets your general attack again after killing something stunned', () => {
  scenario([CARD.ResonanceScythe, CARD.Permafrost], [TIGER], (s) => {
    s.play(CARD.ResonanceScythe, ME).end().play(TIGER, at(7, 2)).move(at(7, 2), at(5, 2)).end();
    s.move(ME, at(2, 2)).end().move(at(5, 2), at(3, 2)).end().play(CARD.Permafrost, at(3, 2)).attack(at(2, 2), at(3, 2));
    assert.ok(s.canMove(at(2, 2)));
  });
});
