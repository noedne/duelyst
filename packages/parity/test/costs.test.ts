import test from 'node:test';
import assert from 'node:assert/strict';
import { costOf } from '../../kernel/src/index.ts';
import { at, scenario, type Scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

// Printed costs are given for the cards these scripts look at.
const SQUIRE = CARD.SilverguardSquire; // 1: a 1/4
const DRAKE = CARD.WhyteDrake; // 4: Flying
const GOLEM = CARD.BloodshardGolem; // 3: Bloodshard Golem, 4/3
const TRUE_STRIKE = CARD.TrueStrike; // 1
const PHOENIX_FIRE = CARD.PhoenixFire; // 2
const SUN_BLOOM = CARD.SunBloom; // 2: dispels 2x2
const DOMINATE_WILL = CARD.DominateWill; // 7
const DARK_TRANSFORMATION = CARD.DarkTransformation; // 5
const ALCHEMIST = CARD.BloodtearAlchemist; // Opening Gambit: 1 damage to any enemy
const SEER = CARD.SapphireSeer; // 2/2 Forcefield
const MASK = CARD.CycloneMask; // an artifact

const MANAFORGER = CARD.Manaforger;
const METALLURGIST = CARD.GolemMetallurgist;
const SPELLBINDER = CARD.ArchonSpellbinder;
const KESHRAI = CARD.KeshraiFanblade;
const KUJATA = CARD.Kujata;
const SKYWING = CARD.Skywing;
const ABJUDICATOR = CARD.Abjudicator;
const CRUSADER = CARD.AstralCrusader; // 7
const CHAKKRAM = CARD.Chakkram; // 5
const TAURA = CARD.BloodTaura;
const VORTEX = CARD.ManaVortex;
const FLASH = CARD.FlashReincarnation;
const SAND_SISTER = CARD.SandSisterSaon;
const SPELLJAMMER = CARD.Spelljammer;
const AETHERMASTER = CARD.Aethermaster;
const GROVE_LION = CARD.GroveLion;
const KRAIGON = CARD.GrandmasterKraigon;

const ME = at(0, 2);
const FOE = at(8, 2);
const ANY = at(5, 4);

const card = (s: Scenario, i: number) => s.state.cards[i]!;
/** What a card in a player's hand costs. Copies that differ are all listed, cheapest first. */
const cost = (s: Scenario, player: 0 | 1, id: number): string => {
  const held = s.state.players[player].hand.filter((i) => i !== null && card(s, i).id === id);
  if (!held.length) s.skip();
  return [...new Set(held.map((i) => costOf(s.pair.engine.context, card(s, i!))))].sort((a, b) => a - b).join();
};
const spellCost = (s: Scenario, player: 0 | 1) => costOf(s.pair.engine.context, card(s, s.state.players[player].spell!));
const slot = (s: Scenario, id: number) => {
  const i = s.state.players[s.state.current].hand.findIndex((c) => c !== null && card(s, c).id === id);
  return i === -1 ? s.skip() : i;
};
/** Walks the generals to (4,2) and (6,2), so that (5,2) is next to both. */
const meet = (s: Scenario) => s.move(ME, at(2, 2)).end().move(FOE, at(6, 2)).end().move(at(2, 2), at(4, 2));
const BETWEEN = at(5, 2);

// ---- While a minion is in play ----

test('Manaforger: your first spell each turn costs 1 less, and minions do not use it up', () => {
  scenario([MANAFORGER, PHOENIX_FIRE, SQUIRE], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(MANAFORGER, at(1, 1));
    assert.equal(cost(s, 0, PHOENIX_FIRE), '1');
    assert.equal(cost(s, 1, PHOENIX_FIRE), '2');
    assert.equal(spellCost(s, 0), 1); // Bloodbound Spells don't count
    s.play(SQUIRE, at(1, 2));
    assert.equal(cost(s, 0, PHOENIX_FIRE), '1');
    const { mana } = s.state.players[0];
    s.play(PHOENIX_FIRE, FOE);
    assert.equal(s.state.players[0].mana, mana - 1);
    if (s.handSize(0)) assert.equal(cost(s, 0, PHOENIX_FIRE), '2');
    s.end();
    assert.equal(cost(s, 0, PHOENIX_FIRE), '1'); // back as soon as the turn ends
  });
});

test('two Manaforgers are both used by one spell, and dispelling one takes its half away', () => {
  scenario([MANAFORGER, PHOENIX_FIRE, SUN_BLOOM], [SUN_BLOOM, SQUIRE], (s) => {
    s.play(MANAFORGER, at(1, 1)).play(MANAFORGER, at(1, 3));
    assert.equal(cost(s, 0, PHOENIX_FIRE), '0');
    s.end().play(SUN_BLOOM, at(1, 0));
    assert.equal(cost(s, 0, PHOENIX_FIRE), '1');
    s.end();
    s.play(PHOENIX_FIRE, FOE);
    assert.equal(cost(s, 0, SUN_BLOOM), '2');
  });
});

test('a cost never goes below zero', () => {
  scenario([MANAFORGER, TRUE_STRIKE, VORTEX], [SQUIRE], (s) => {
    s.play(MANAFORGER, at(1, 1)).play(MANAFORGER, at(1, 3));
    assert.equal(cost(s, 0, TRUE_STRIKE), '0');
  });
});

test('a stolen Manaforger helps its new owner, even if it has been used this turn', () => {
  for (const used of [false, true]) {
    scenario([MANAFORGER, PHOENIX_FIRE], [DOMINATE_WILL, PHOENIX_FIRE], (s) => {
      meet(s).play(MANAFORGER, BETWEEN).end();
      if (used) s.end().play(PHOENIX_FIRE, at(4, 2)).end();
      s.play(DOMINATE_WILL, BETWEEN);
      assert.equal(cost(s, 0, PHOENIX_FIRE), '2');
      assert.equal(cost(s, 1, PHOENIX_FIRE), '1');
      const { mana } = s.state.players[1];
      s.play(PHOENIX_FIRE, at(4, 2));
      assert.equal(s.state.players[1].mana, mana - 1);
      s.end();
      assert.equal(cost(s, 1, PHOENIX_FIRE), '1');
    });
  }
});

test('Golem Metallurgist: your first Golem each turn, not your first minion', () => {
  scenario([METALLURGIST, GOLEM, SQUIRE], [SQUIRE], (s) => {
    s.play(METALLURGIST, at(1, 1));
    assert.equal(cost(s, 0, GOLEM), '2');
    assert.equal(cost(s, 0, SQUIRE), '1');
    s.play(SQUIRE, at(1, 2));
    assert.equal(cost(s, 0, GOLEM), '2');
    s.play(GOLEM, at(1, 3)).end();
    s.end();
    assert.equal(cost(s, 0, GOLEM), '2');
  });
});

test('Archon Spellbinder: enemy spells cost 1 more, except the Bloodbound one', () => {
  scenario([SPELLBINDER], [PHOENIX_FIRE, DOMINATE_WILL, SQUIRE], (s) => {
    meet(s).play(SPELLBINDER, BETWEEN);
    assert.equal(cost(s, 1, PHOENIX_FIRE), '3');
    assert.equal(cost(s, 1, SQUIRE), '1');
    assert.equal(spellCost(s, 1), 1);
    s.end();
    const { mana } = s.state.players[1];
    s.play(DOMINATE_WILL, BETWEEN);
    assert.equal(s.state.players[1].mana, mana - 8);
    assert.equal(cost(s, 1, PHOENIX_FIRE), '2');
  });
});

test('Kujata: your minions cost 1 less and arrive with 1 damage, unless summoned by something else', () => {
  const GLOOMCHASER = CARD.Gloomchaser;
  scenario([KUJATA, GLOOMCHASER, SQUIRE], [SQUIRE], (s) => {
    s.play(KUJATA, at(1, 1));
    assert.equal(s.damageTo(at(1, 1)), 0);
    assert.equal(cost(s, 0, SQUIRE), '0');
    assert.equal(cost(s, 1, SQUIRE), '1');
    s.play(SQUIRE, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 1);
    s.play(GLOOMCHASER, at(0, 1));
    assert.equal(s.state.board.filter((i) => card(s, i).id === CARD.Wraithling).length, 1); // the 1/1 Wraithling lives
    s.end().play(SQUIRE, at(7, 2));
    assert.equal(s.damageTo(at(7, 2)), 0);
  });
});

test('Skywing: Flying minions in your hand', () => {
  scenario([SKYWING, DRAKE, SQUIRE], [SUN_BLOOM, DRAKE], (s) => {
    s.play(SKYWING, at(1, 1));
    assert.equal(cost(s, 0, DRAKE), '3');
    assert.equal(cost(s, 0, SQUIRE), '1');
    assert.equal(cost(s, 1, DRAKE), '4');
    s.play(DRAKE, at(1, 2)).end(2);
    s.end().play(SUN_BLOOM, at(1, 1));
    assert.equal(cost(s, 0, DRAKE), '4');
  });
});

// ---- For a while ----

test('Keshrai Fanblade: every enemy spell costs 2 more next turn, then no longer', () => {
  scenario([KESHRAI], [PHOENIX_FIRE, SUN_BLOOM], (s) => {
    s.end(4).play(KESHRAI, at(1, 1));
    assert.equal(cost(s, 1, PHOENIX_FIRE), '4');
    assert.equal(spellCost(s, 1), 3);
    s.end().play(SUN_BLOOM, at(1, 1)); // dispelling her doesn't help
    assert.equal(cost(s, 1, PHOENIX_FIRE), '4');
    s.end();
    assert.equal(cost(s, 1, PHOENIX_FIRE), '2');
  });
});

test('a fresh Bloodbound Spell is covered too', () => {
  scenario([KESHRAI], [SQUIRE], (s) => {
    s.end(4).play(KESHRAI, at(1, 1)).end();
    s.spell(at(7, 2)); // Shadowspawn-like: any legal tile will do
    assert.equal(spellCost(s, 1), 3);
  }, [CARD.ArgeonHighmayne, CARD.ZirixStarstrider]);
});

test('Mana Vortex: one spell, Bloodbound or not, this turn only', () => {
  scenario([VORTEX, PHOENIX_FIRE, SQUIRE], [SQUIRE], (s) => {
    s.play(VORTEX, ANY);
    assert.equal(cost(s, 0, PHOENIX_FIRE), '1');
    assert.equal(spellCost(s, 0), 0);
    s.play(PHOENIX_FIRE, FOE);
    assert.equal(spellCost(s, 0), 1);
    s.end();
    assert.equal(spellCost(s, 0), 1);
  });
  scenario([VORTEX, PHOENIX_FIRE, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(4).play(VORTEX, ANY).spell(at(1, 2)); // Roar
    assert.equal(cost(s, 0, PHOENIX_FIRE), '2');
  });
  scenario([VORTEX, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(VORTEX, ANY).end();
    assert.equal(cost(s, 0, PHOENIX_FIRE), '2');
  });
});

test('Flash Reincarnation: the minion is hurt, after its Opening Gambit', () => {
  scenario([FLASH, ALCHEMIST, SEER, GOLEM], [SQUIRE], (s) => {
    s.play(FLASH, ANY);
    assert.equal(cost(s, 0, GOLEM), '1');
    s.play(GOLEM, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 2);
    assert.equal(cost(s, 0, SEER), '3');
  });
  scenario([FLASH, SEER], [SQUIRE], (s) => {
    s.play(FLASH, ANY).play(SEER, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 0); // its Forcefield is already up
  });
  scenario([FLASH, SQUIRE], [SQUIRE], (s) => {
    s.play(FLASH, ANY).play(FLASH, ANY).play(SQUIRE, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 2); // the second used up the first
  });
});

test('Flash Reincarnation is wasted on the next card, whatever it is', () => {
  for (const other of [PHOENIX_FIRE, MASK]) {
    scenario([FLASH, GOLEM, other], [SQUIRE], (s) => {
      s.play(FLASH, ANY);
      assert.equal(cost(s, 0, other), other === MASK ? '3' : '2');
      s.play(other, FOE);
      assert.equal(s.damageTo(FOE), other === MASK ? 0 : 3);
      assert.equal(cost(s, 0, GOLEM), '3');
    });
  }
});

// ---- Cards that keep their own price ----

test('Abjudicator: spells in hand stay cheaper until played', () => {
  scenario([ABJUDICATOR, PHOENIX_FIRE], [SUN_BLOOM], (s) => {
    s.play(ABJUDICATOR, at(1, 1));
    assert.equal(cost(s, 0, PHOENIX_FIRE), '1');
    s.play(ABJUDICATOR, at(1, 2));
    assert.equal(cost(s, 0, PHOENIX_FIRE), '0');
    s.end().play(SUN_BLOOM, at(1, 1)).end();
    assert.match(cost(s, 0, PHOENIX_FIRE), /^0/); // later draws cost 2
    const hand = slot(s, PHOENIX_FIRE);
    const index = s.state.players[0].hand[hand]!;
    const before = costOf(s.pair.engine.context, card(s, index));
    s.do({ type: 'replace', hand });
    assert.equal(costOf(s.pair.engine.context, card(s, index)), before); // in the deck too
  });
});

test('Astral Crusader grows each time it is replaced', () => {
  scenario([CRUSADER], [SQUIRE], (s) => {
    s.do({ type: 'replace', hand: 0 });
    const replaced = s.state.players[0].deck.map((i) => card(s, i)).filter((c) => c.modifiers.some((m) => m.buffs?.manaCost));
    assert.equal(replaced.length, 1);
    assert.equal(costOf(s.pair.engine.context, replaced[0]!), 4);
    for (let i = 0; i < 12 && !cost(s, 0, CRUSADER).startsWith('4'); i += 1) s.end();
    if (!cost(s, 0, CRUSADER).startsWith('4')) s.skip();
    const hand = s.state.players[0].hand.findIndex((i) => i !== null && costOf(s.pair.engine.context, card(s, i)) === 4);
    if (s.state.current !== 0) s.end();
    s.do({ type: 'play', hand, at: at(1, 2) });
    assert.equal(s.stats(at(1, 2)), '10/9');
  });
});

test('Chakkram: 2 less, once, after your general is hurt on the other turn', () => {
  scenario([CHAKKRAM, PHOENIX_FIRE], [PHOENIX_FIRE], (s) => {
    s.play(PHOENIX_FIRE, ME);
    assert.equal(cost(s, 0, CHAKKRAM), '5'); // your own turn doesn't count
    s.end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME);
    assert.equal(cost(s, 0, CHAKKRAM), '3');
    s.end();
    assert.match(cost(s, 0, CHAKKRAM), /^3/);
    s.end();
    assert.equal(cost(s, 0, CHAKKRAM), '5');
    s.play(PHOENIX_FIRE, ME);
    assert.match(cost(s, 0, CHAKKRAM), /^3/);
  });
});

test('Blood Taura costs what your general has left, and nothing changes that', () => {
  scenario([TAURA, KUJATA], [PHOENIX_FIRE], (s) => {
    assert.equal(cost(s, 0, TAURA), '25');
    s.play(KUJATA, at(1, 1));
    assert.equal(cost(s, 0, TAURA), '25');
    s.end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME);
    assert.equal(cost(s, 0, TAURA), '19');
    for (let i = 0; i < 8 && cost(s, 0, TAURA) !== '7'; i += 1) {
      while (s.state.players[1].mana >= 2 && cost(s, 0, TAURA) !== '7') s.play(PHOENIX_FIRE, ME);
      s.end(2);
    }
    assert.equal(cost(s, 0, TAURA), '7');
    if (s.state.current !== 0) s.end();
    s.play(TAURA, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 1);
  });
});

// ---- Helping or hindering players ----

test('Sand Sister and Grove Lion help your general for as long as they are in play', () => {
  scenario([SAND_SISTER, GROVE_LION, SQUIRE], [DOMINATE_WILL, PHOENIX_FIRE, SUN_BLOOM], (s) => {
    const mine = at(4, 2);
    meet(s).play(SAND_SISTER, BETWEEN);
    assert.equal(s.stats(mine), '3/25');
    s.end().play(DOMINATE_WILL, BETWEEN);
    assert.equal(s.stats(mine), '2/25');
    assert.equal(s.stats(at(6, 2)), '3/25');
    s.end().play(GROVE_LION, at(3, 1)).end().play(PHOENIX_FIRE, mine);
    assert.equal(s.damageTo(mine), 0);
    s.play(PHOENIX_FIRE, mine);
    assert.equal(s.damageTo(mine), 3);
  });
  scenario([GROVE_LION], [SUN_BLOOM, PHOENIX_FIRE], (s) => {
    s.play(GROVE_LION, at(1, 1)).end().play(SUN_BLOOM, at(1, 0)).play(PHOENIX_FIRE, ME);
    assert.equal(s.damageTo(ME), 3);
  });
  scenario([SAND_SISTER], [SUN_BLOOM], (s) => { // dispelling the general is no use; it comes from Sand Sister
    s.play(SAND_SISTER, at(1, 1)).end().play(SUN_BLOOM, at(0, 2));
    assert.equal(s.stats(ME), '3/25');
    s.play(SUN_BLOOM, at(1, 0));
    assert.equal(s.stats(ME), '2/25');
  });
});

test('a stolen aura on generals changes sides by itself', () => {
  const ELYX = CARD.ElyxStormblade; // +1 speed for your whole side
  scenario([ELYX], [DOMINATE_WILL], (s) => {
    meet(s).play(ELYX, BETWEEN).end().play(DOMINATE_WILL, BETWEEN);
    const faster = [at(4, 2), at(6, 2)].map((p) => s.unit(p)!.modifiers.filter((m) => m.buffs?.speed).length);
    assert.deepEqual(faster, [0, 1]);
  });
});

test('Spelljammer: everyone draws one more', () => {
  scenario([SPELLJAMMER, PHOENIX_FIRE, SQUIRE], [DOMINATE_WILL, TRUE_STRIKE], (s) => {
    s.play(SQUIRE, at(1, 2)).move(ME, at(2, 2));
    s.end().move(FOE, at(6, 2)).end().move(at(2, 2), at(4, 2)).play(SPELLJAMMER, BETWEEN);
    s.play(PHOENIX_FIRE, at(6, 2)).play(PHOENIX_FIRE, at(6, 2));
    const [mine, theirs] = [s.handSize(0), s.handSize(1)];
    s.end();
    assert.equal(s.handSize(0), Math.min(6, mine + 2));
    s.play(DOMINATE_WILL, BETWEEN).play(TRUE_STRIKE, at(1, 2)); // stolen, it still serves both
    assert.equal(s.handSize(1), theirs - 2);
    s.end();
    assert.equal(s.handSize(1), theirs);
  });
});

test('Aethermaster: one more replace a turn, until it is gone', () => {
  scenario([AETHERMASTER, SQUIRE], [PHOENIX_FIRE], (s) => {
    const replaces = () => s.pair.legal().some((c) => c.type === 'replace');
    s.do({ type: 'replace', hand: 0 });
    assert.ok(!replaces());
    s.play(AETHERMASTER, at(1, 1));
    assert.ok(replaces());
    s.do({ type: 'replace', hand: s.state.players[0].hand.findIndex((i) => i !== null) });
    assert.ok(!replaces());
    s.end().play(PHOENIX_FIRE, at(1, 1)).end().do({ type: 'replace', hand: s.state.players[0].hand.findIndex((i) => i !== null) });
    assert.ok(!replaces());
  });
});

test('Grandmaster Kraigon: your general keeps what it grew, but not the growing', () => {
  scenario([KRAIGON], [SUN_BLOOM, SQUIRE, DARK_TRANSFORMATION], (s) => {
    s.play(KRAIGON, at(1, 1)).end(2);
    assert.equal(s.stats(ME), '9/32');
    assert.equal(s.stats(at(1, 1)), '14/14');
    s.end().play(DARK_TRANSFORMATION, at(1, 1)).end(2);
    assert.equal(s.stats(ME), '9/32');
  });
});

test('dispelling Kraigon takes everything back', () => {
  scenario([KRAIGON], [SUN_BLOOM], (s) => {
    s.play(KRAIGON, at(1, 1)).end().play(SUN_BLOOM, at(1, 0)).end();
    assert.equal(s.stats(ME), '2/25');
    assert.deepEqual(s.unit(ME)!.modifiers.map((m) => m.type), ['PlayerModifierBattlePetManager', 'ModifierStrikeback']);
  });
});

test('cancelling a choice puts costs back', () => {
  const MYSTIC = CARD.HealingMystic; // 2: heals anything for 2
  scenario([TAURA, MYSTIC, KUJATA], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(KUJATA, at(1, 1)).end().play(SQUIRE, at(7, 2)).play(PHOENIX_FIRE, ME).end().play(MYSTIC, at(1, 2));
    s.do({ type: 'cancelFollowup' });
    assert.equal(cost(s, 0, TAURA), '22');
    assert.equal(cost(s, 0, MYSTIC), '1');
    s.play(MYSTIC, at(1, 2)).choose(ME);
    assert.equal(s.damageTo(at(1, 2)), 1);
  });
});

// ---- Spells that came along ----

test('Scion’s Second Wish stops damage from generals; Deathstrike Seal kills what it hurts', () => {
  scenario([SQUIRE, CARD.ScionsSecondWish, CARD.DeathstrikeSeal], [SQUIRE, GOLEM], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().move(at(1, 2), at(3, 2)).end().move(at(7, 2), at(5, 2)).end();
    s.move(at(3, 2), at(4, 2)).play(CARD.ScionsSecondWish, at(4, 2)).play(CARD.DeathstrikeSeal, at(4, 2));
    assert.equal(s.stats(at(4, 2)), '3/6');
    s.attack(at(4, 2), at(5, 2));
    assert.equal(s.unit(at(5, 2)), undefined);
    s.end().move(FOE, at(6, 2)).end().move(at(4, 2), at(5, 2)).attack(at(5, 2), at(6, 2));
    assert.deepEqual([s.damageTo(at(5, 2)), s.damageTo(at(6, 2))], [1, 3]); // generals are safe from the Seal
  });
});
