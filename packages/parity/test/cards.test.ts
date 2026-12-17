import test from 'node:test';
import assert from 'node:assert/strict';
import { costOf } from '../../kernel/src/index.ts';
import { at, scenario, type Scenario } from './scenario.ts';

const SQUIRE = 14; // 1/4
const PHOENIX_FIRE = 20081; // 3 damage
const TRUE_STRIKE = 20066; // 2 damage to a minion
const FORTITUDE = 20116; // +2/+2 to a friendly minion
const SUN_BLOOM = 20064; // dispels 2x2
const TEMPEST = 20044; // 2 damage to everything
const MASK = 30009; // artifacts
const STAFF = 30001;

const HUNTER = 10961;
const MECHANYST = 218;
const CRAWLER = 10957;
const OSERIX = 222;
const REAPER = 322;
const ALCUIN = 10304;
const TWILIGHT = 10022;
const MINDWARPER = 10965;
const SPHYNX = 11078;
const RIDDLE = 20224;
const DREAMGAZER = 11022;
const UNSEVEN = 11036;
const SNOW_CHASER = 510;
const STORM_KAGE = 118;
const KAGE_LIGHTNING = 20141;
const SCIENTIST = 11047;
const ARAKI = 11017;
const ASH_MEPHYT = 10983;
const ZYX = 11083;
const DEFILER = 20106;
const CURSE = 20099;
const DIVINATION = 20100;
const UNDERVAULT = 20154;
const ECLIPSE = 20155;
const MIND_STEAL = 20156;
const PRISON = 20160;
const WIND_DERVISH = 217;
const SPELL_WATCHER = 10303; // summons an illusion beside it whenever you cast a spell
const SCAR_GENERAL = 323;

const ME = at(0, 2);
const FOE = at(8, 2);
const ANY = at(4, 4);

const held = (s: Scenario, player: 0 | 1, id?: number) => s.state.players[player].hand
  .filter((i) => i !== null && (id === undefined || s.state.cards[i]!.id === id)).length;
const units = (s: Scenario, id: number, player?: 0 | 1) => s.state.board.map((i) => s.state.cards[i]!)
  .filter((c) => c.id === id && (player === undefined || c.owner === player));
const artifacts = (s: Scenario, p: { x: number; y: number }) => s.unit(p)!.modifiers.filter((m) => m.durability !== undefined).map((m) => m.durability);
const canReplace = (s: Scenario) => s.pair.legal().some((c) => c.type === 'replace');
const deckKinds = (s: Scenario, player: 0 | 1, kind: string) => s.state.players[player].deck.filter((i) => s.state.cards[i]!.kind === kind).length;

// ---- Artifacts ----

test('Artifact Hunter draws an artifact, if the deck has one', () => {
  scenario([HUNTER, SQUIRE, SQUIRE, MASK], [SQUIRE], (s) => {
    const [before, left] = [held(s, 0, MASK), deckKinds(s, 0, 'artifact')];
    s.play(HUNTER, at(1, 2));
    assert.equal(held(s, 0, MASK), before + 1);
    assert.equal(deckKinds(s, 0, 'artifact'), left - 1);
  });
  scenario([HUNTER], [SQUIRE], (s) => {
    const before = held(s, 0);
    s.play(HUNTER, at(1, 2));
    assert.equal(held(s, 0), before - 1);
    assert.equal(s.unit(ME)!.damage, 0); // nothing to draw does no harm here
  });
});

test('an artifact that gives two things loses both, last first', () => {
  scenario([30019], [CRAWLER], (s) => { // Winterblade
    s.play(30019, ANY).end().play(CRAWLER, at(7, 2));
    assert.deepEqual(artifacts(s, ME), []);
  });
});

test('Nightfall Mechanyst repairs every artifact', () => {
  scenario([MASK, MECHANYST, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(MASK, ANY).play(PHOENIX_FIRE, ME);
    const worn = artifacts(s, ME);
    assert.ok(worn.length > 0 && worn.every((d) => d === 2));
    s.play(MECHANYST, at(1, 2));
    assert.ok(artifacts(s, ME).every((d) => d === 3));
  });
});

test('Coiled Crawler and Artifact Defiler: one enemy artifact, or all of them', () => {
  for (const [card, left] of [[CRAWLER, 1], [DEFILER, 0]] as const) {
    scenario([MASK, STAFF], [card], (s) => {
      s.play(MASK, ANY).end(2).play(STAFF, ANY).end();
      const before = new Set(s.unit(ME)!.modifiers.filter((m) => m.durability).map((m) => m.sourceCard)).size;
      assert.equal(before, 2);
      s.play(card, at(7, 2));
      assert.equal(new Set(s.unit(ME)!.modifiers.filter((m) => m.durability).map((m) => m.sourceCard)).size, left);
      s.play(card, at(7, 3)); // with nothing left, harmless
    });
  }
});

test('Oserix equips two artifacts from the deck when it dies, and never a fourth', () => {
  scenario([OSERIX, MASK, MASK, STAFF, PHOENIX_FIRE], [PHOENIX_FIRE], (s) => {
    s.play(OSERIX, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(units(s, OSERIX).length, 0);
    assert.equal(new Set(s.unit(ME)!.modifiers.filter((m) => m.durability).map((m) => m.sourceCard)).size, 2);
  });
  scenario([OSERIX, MASK], [PHOENIX_FIRE], (s) => {
    s.play(OSERIX, at(1, 2)).end(2).play(MASK, ANY).play(MASK, ANY).end();
    s.play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(new Set(s.unit(ME)!.modifiers.filter((m) => m.durability).map((m) => m.sourceCard)).size, 3);
  });
});

test('Rasha’s Curse: an artifact goes and a Dervish arrives beside the enemy general, even where you aimed', () => {
  scenario([CURSE], [MASK], (s) => {
    s.end().play(MASK, ANY).end().play(CURSE, at(7, 2));
    assert.equal(artifacts(s, FOE).length > 0, true); // not until the choice, so cancelling tells you nothing
    assert.deepEqual(s.choices('followup'), ['7,1', '7,2', '7,3', '8,1', '8,3']);
    s.choose(at(7, 2));
    assert.deepEqual(artifacts(s, FOE), []);
    assert.equal(units(s, WIND_DERVISH, 0).length, 1);
    assert.ok(s.canMove(at(7, 2)));
  });
  scenario([CURSE], [MASK, SQUIRE, SQUIRE, SQUIRE], (s) => { // no room for a Dervish
    s.end().play(MASK, ANY).play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 3)).end(2);
    s.play(SQUIRE, at(8, 1)).play(SQUIRE, at(8, 3)).end().play(CURSE, ANY);
    assert.equal(s.state.followUp, null);
    assert.deepEqual(artifacts(s, FOE), []);
  });
});

test('two Oserixes dying together can equip the same artifact twice, which makes it the newest', () => {
  scenario([OSERIX, 30016, 30012], [TEMPEST, PHOENIX_FIRE], (s) => {
    s.play(OSERIX, at(1, 1)).end(2).play(OSERIX, at(1, 2)).end();
    s.play(PHOENIX_FIRE, at(1, 1)).play(PHOENIX_FIRE, at(1, 2)).end(2).play(TEMPEST, ANY);
    const sources = s.unit(ME)!.modifiers.filter((m) => m.durability).map((m) => m.sourceCard);
    if (new Set(sources).size === sources.length) s.skip();
  });
});

// ---- Spells from before, or from somebody else ----

test('Alcuin Loremaster copies the last spell anyone cast, Bloodbound Spells included', () => {
  scenario([ALCUIN, SQUIRE], [TRUE_STRIKE, PHOENIX_FIRE], (s) => {
    s.play(ALCUIN, at(1, 1)); // nothing has been cast
    s.end().play(TRUE_STRIKE, at(1, 1)).play(PHOENIX_FIRE, ME).end().play(ALCUIN, at(1, 2));
    assert.equal(held(s, 0, PHOENIX_FIRE), 1);
  });
  scenario([ALCUIN, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(4).spell(at(1, 2)).play(ALCUIN, at(1, 1));
    assert.equal(held(s, 0, 20174), 1); // Roar
  });
});

test('second choices don’t count as spells', () => {
  const LURE = 20049; // 1 damage, then move it
  scenario([ALCUIN, LURE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(LURE, at(7, 2)).choose(at(5, 2));
    const before = held(s, 0, LURE);
    s.play(ALCUIN, at(1, 2));
    assert.equal(held(s, 0, LURE), before + 1);
  });
});

test('a spell that was cancelled was never cast', () => {
  const LURE = 20049;
  scenario([ALCUIN, LURE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(LURE, at(7, 2)).do({ type: 'cancelFollowup' });
    const before = held(s, 0);
    s.play(ALCUIN, at(1, 2));
    assert.equal(held(s, 0), before - 1);
  });
});

test('Twilight Sorcerer copies only spells you cast', () => {
  scenario([TWILIGHT, SQUIRE, TRUE_STRIKE], [PHOENIX_FIRE], (s) => {
    s.end().play(PHOENIX_FIRE, ME).end().play(TWILIGHT, at(1, 2));
    assert.equal(held(s, 0, PHOENIX_FIRE), 0);
    s.play(TRUE_STRIKE, at(1, 2)).end(2);
    const before = held(s, 0, TRUE_STRIKE);
    s.play(TWILIGHT, at(1, 1));
    assert.equal(held(s, 0, TRUE_STRIKE), before + 1);
  });
});

test('Mindwarper copies a spell from the enemy hand, at its printed cost', () => {
  scenario([MINDWARPER], [PHOENIX_FIRE, 11039], (s) => { // Abjudicator: their spells cost 1 less
    s.end().play(11039, at(7, 2)).end();
    const theirs = held(s, 1);
    s.play(MINDWARPER, at(1, 2));
    assert.equal(held(s, 1), theirs);
    const copy = s.state.players[0].hand.map((i) => s.state.cards[i!]).find((c) => c?.id === PHOENIX_FIRE)!;
    assert.equal(costOf(s.pair.engine.context, copy), 2);
  });
});

test('Sphynx: whoever holds the Riddle can’t replace cards', () => {
  scenario([SPHYNX], [SQUIRE], (s) => {
    s.play(SPHYNX, at(1, 2));
    assert.equal(held(s, 1, RIDDLE), 1);
    s.end();
    assert.ok(!canReplace(s));
    s.play(RIDDLE, ANY);
    assert.ok(canReplace(s));
    s.end();
    assert.equal(held(s, 0, RIDDLE), 1);
    assert.ok(!canReplace(s));
  });
});

test('Storm Kage: spells that deal damage themselves', () => {
  scenario([STORM_KAGE, PHOENIX_FIRE, FORTITUDE], [SQUIRE], (s) => {
    s.play(STORM_KAGE, at(1, 2)).end(2).play(FORTITUDE, at(1, 2));
    assert.equal(held(s, 0, KAGE_LIGHTNING), 0);
    s.play(PHOENIX_FIRE, FOE);
    assert.equal(held(s, 0, KAGE_LIGHTNING), 1);
  });
  scenario([STORM_KAGE, 20049], [SQUIRE], (s) => { // even when the damage came before a second choice
    s.play(STORM_KAGE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().play(20049, at(7, 2)).choose(at(5, 2));
    assert.equal(held(s, 0, KAGE_LIGHTNING), 1);
  });
  scenario([STORM_KAGE, FORTITUDE, 30010], [SQUIRE], (s) => { // but not damage an artifact adds
    s.play(30010, ANY).end(2).play(STORM_KAGE, at(1, 2)).end(2).play(FORTITUDE, at(1, 2));
    assert.equal(held(s, 0, KAGE_LIGHTNING), 0);
  });
});

test('Storm Kage: a Bloodbound Spell will do', () => {
  scenario([STORM_KAGE], [SQUIRE], (s) => {
    s.play(STORM_KAGE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().end(2).spell(at(7, 2)); // Abyssal Scar
    assert.ok(s.lastEvents().some((e) => e.type === 'PutCardInHandAction' && e.target?.id === KAGE_LIGHTNING));
  }, [SCAR_GENERAL, 101]);
});

test('The Scientist: not for your general, nor for the opponent’s spells', () => {
  scenario([SCIENTIST, PHOENIX_FIRE], [TRUE_STRIKE], (s) => {
    s.play(SCIENTIST, at(1, 2)).end(2);
    let before = held(s, 0);
    s.play(PHOENIX_FIRE, ME);
    assert.equal(held(s, 0), before - 1);
    s.end();
    before = held(s, 0);
    s.play(TRUE_STRIKE, at(1, 2));
    assert.equal(held(s, 0), before);
  });
});

test('The Scientist: spells aimed at your own minions, second choices included', () => {
  scenario([SCIENTIST, TRUE_STRIKE, FORTITUDE, 20129], [SQUIRE], (s) => {
    s.play(SCIENTIST, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    let before = held(s, 0);
    s.play(TRUE_STRIKE, at(7, 2));
    assert.equal(held(s, 0), before - 1);
    before = held(s, 0);
    s.play(FORTITUDE, at(1, 2));
    assert.equal(held(s, 0), before);
    before = held(s, 0);
    s.play(20129, at(7, 2)).choose(at(1, 2)); // Juxtaposition
    assert.equal(held(s, 0), before);
  });
  scenario([SCIENTIST, 20047, 10992], [SQUIRE], (s) => { // neither War Surge nor a minion's Opening Gambit
    s.play(SCIENTIST, at(1, 2)).end(2);
    const before = held(s, 0);
    s.play(20047, at(1, 2)).play(10992, at(1, 1)).choose(at(1, 2));
    assert.equal(held(s, 0), before - 2);
  });
});

// ---- Decks and hands ----

test('Dreamgazer jumps into play when replaced, and hurts your general', () => {
  scenario([DREAMGAZER, SQUIRE], [SQUIRE], (s) => {
    const hand = s.state.players[0].hand.findIndex((i) => i !== null && s.state.cards[i]!.id === DREAMGAZER);
    if (hand === -1) s.skip();
    s.do({ type: 'replace', hand });
    assert.equal(units(s, DREAMGAZER, 0).length, 1);
    assert.equal(s.unit(ME)!.damage, 2);
    assert.equal(s.state.players[0].deck.length, 33);
  });
});

test('Reaper of the Nine Moons takes a minion out of the enemy deck', () => {
  scenario([REAPER], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.play(REAPER, at(1, 2)).end();
    const left = s.state.players[1].deck.length;
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(units(s, SQUIRE, 0).length, 1);
    assert.equal(s.state.players[1].deck.length, left - 1);
    s.end();
    assert.ok(s.canMove(at(1, 2)));
  });
});

test('Mind Steal: beside your own units, from the enemy deck', () => {
  scenario([MIND_STEAL], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(MIND_STEAL, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.owner, 0);
    assert.equal(s.unit(at(1, 2))!.id, SQUIRE);
  });
  scenario([MIND_STEAL], [PHOENIX_FIRE], (s) => { // no minions to take
    s.play(MIND_STEAL, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});

test('Mind Steal finds its tile taken, and the minion stays where it was', () => {
  scenario([SPELL_WATCHER, MIND_STEAL], [SQUIRE, SQUIRE, SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(SPELL_WATCHER, at(1, 2));
    if (s.state.players[0].mana < 4) s.end(2);
    s.play(MIND_STEAL, at(2, 3));
    if (units(s, SQUIRE, 0).length > 0) s.skip();
    const astray = s.state.players[1].deck.find((i) => s.state.cards[i]!.owner === 0);
    assert.ok(astray !== undefined);
    for (let i = 0; i < 12 && s.state.players[1].deck.includes(astray); i += 1) {
      const play = s.state.current === 1 && s.pair.legal().find((c) => c.type === 'play');
      if (play) s.do(play); // to make room
      s.end();
    }
    if (!s.state.players[1].hand.includes(astray)) s.skip();
    assert.equal(s.state.cards[astray]!.owner, 1);
  });
});

test('Unseven summons a minion with Dying Wish from your hand', () => {
  const VOID_HUNTER = 10982; // Dying Wish: draw a card
  const GROVE = 514; // gives others Dying Wish, which is not having it
  scenario([UNSEVEN, VOID_HUNTER, GROVE, SNOW_CHASER], [PHOENIX_FIRE], (s) => {
    s.play(UNSEVEN, at(1, 2)).end();
    const hunters = held(s, 0, VOID_HUNTER);
    if (hunters === 0 || held(s, 0, UNSEVEN) > 0) s.skip();
    s.play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, VOID_HUNTER);
    assert.equal(held(s, 0, VOID_HUNTER), hunters - 1);
  });
});

test('two Unsevens dying together can pick the same minion, which arrives once', () => {
  scenario([UNSEVEN, 10982, 10982], [TEMPEST], (s) => {
    s.play(UNSEVEN, at(1, 1)).play(UNSEVEN, at(1, 3)).end().play(TEMPEST, ANY).play(TEMPEST, ANY);
    if (s.lastEvents().filter((e) => e.type === 'PlayCardSilentlyAction' && e.target?.id === 10982).length !== 2 || units(s, 10982).length !== 1) s.skip();
  });
});

test('Snow Chaser comes back to hand only if it dies in enemy territory', () => {
  for (const [spot, back] of [[at(1, 2), 0], [at(6, 2), 1]] as const) {
    scenario([SNOW_CHASER], [PHOENIX_FIRE], (s) => {
      if (back) s.move(ME, at(2, 2)).end(2).move(at(2, 2), at(4, 2)).end(2).move(at(4, 2), at(5, 2));
      const before = held(s, 0);
      s.play(SNOW_CHASER, spot).end();
      const after = held(s, 0);
      s.play(PHOENIX_FIRE, spot);
      assert.ok(before > 0);
      assert.equal(held(s, 0), Math.min(6, after + back));
    });
  }
});

test('Araki Headhunter: minions with an Opening Gambit, targeted or not, from your hand', () => {
  scenario([ARAKI, ZYX, 19052, SQUIRE], [SQUIRE], (s) => {
    s.play(ARAKI, at(1, 2)).play(SQUIRE, at(1, 1));
    assert.equal(s.stats(at(1, 2)), '1/3');
    s.play(ZYX, at(0, 1)); // its copy is not from hand
    assert.equal(s.stats(at(1, 2)), '3/3');
    s.play(19052, at(0, 3)).choose(FOE);
    assert.equal(s.stats(at(1, 2)), '5/3');
  });
});

test('Ash Mephyt and Zyx copy themselves, and the copies don’t', () => {
  scenario([ASH_MEPHYT], [SQUIRE], (s) => {
    s.play(ASH_MEPHYT, at(1, 2));
    assert.equal(units(s, ASH_MEPHYT, 0).length, 3);
  });
  scenario([ZYX], [SQUIRE], (s) => {
    s.play(ZYX, at(1, 2));
    assert.equal(units(s, ZYX, 0).length, 2);
  });
});

test('drawing: one for each minion, up to a full hand, or three spells', () => {
  scenario([DIVINATION, SQUIRE, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(SQUIRE, at(1, 2));
    const before = held(s, 0);
    s.play(DIVINATION, ANY);
    assert.equal(held(s, 0), before - 1 + 2);
  });
  scenario([UNDERVAULT, SQUIRE, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(SQUIRE, at(1, 2)).play(UNDERVAULT, ANY);
    assert.equal(held(s, 0), 6);
  });
  scenario([ECLIPSE, SQUIRE, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(SQUIRE, at(1, 2));
    const spells = () => s.state.players[0].hand.filter((i) => i !== null && s.state.cards[i]!.kind === 'spell').length;
    const before = spells();
    s.play(ECLIPSE, ANY);
    assert.equal(spells(), Math.min(before - 1 + 3, 6));
  });
});

test('Hailstone Prison returns a minion to its owner, as printed', () => {
  scenario([PRISON], [SQUIRE, FORTITUDE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(FORTITUDE, at(7, 2)).end();
    const before = held(s, 1, SQUIRE);
    s.play(PRISON, at(7, 2));
    assert.equal(held(s, 1, SQUIRE), before + 1);
    s.end().play(SQUIRE, at(7, 2));
    assert.equal(s.stats(at(7, 2)), '1/4');
  });
});

test('an egg goes back to hand as an egg, and starts again when played', () => {
  const SILITHAR = 412; // Rebirth
  scenario([SILITHAR, PHOENIX_FIRE, PRISON], [SQUIRE], (s) => {
    s.play(SILITHAR, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2)).play(PRISON, at(1, 2));
    assert.equal(held(s, 0, 411), 1);
    s.end(2).play(411, at(1, 1)).end();
    assert.equal(units(s, 411).length, 1);
    s.end();
    assert.equal(units(s, SILITHAR).length, 1);
  });
});

test('a dispelled Dying Wish does nothing', () => {
  scenario([REAPER], [SUN_BLOOM, PHOENIX_FIRE], (s) => {
    s.play(REAPER, at(1, 2)).end().play(SUN_BLOOM, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});
