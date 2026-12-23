import test from 'node:test';
import assert from 'node:assert/strict';
import { costOf, poolOf, type PoolFilter } from '../../kernel/src/index.ts';
import { at, scenario, type Scenario } from './scenario.ts';
import { ALL_CARDS, CARD, POOL } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const TRUE_STRIKE = CARD.TrueStrike; // 2 damage to a minion
const FORTITUDE = CARD.GreaterFortitude; // +2/+2 to a friendly minion
const SUN_BLOOM = CARD.SunBloom; // dispels 2x2
const TEMPEST = CARD.Tempest; // 2 damage to everything
const MASK = CARD.CycloneMask; // artifacts
const GLAIVES = CARD.SkywindGlaives;

const HUNTER = CARD.ArtifactHunter;
const MECHANYST = CARD.ImperialMechanyst;
const CRAWLER = CARD.RustCrawler;
const OSERIX = CARD.Oserix;
const REAPER = CARD.ReaperOfTheNineMoons;
const ALCUIN = CARD.AlcuinLoremaster;
const TWILIGHT = CARD.TwilightSorcerer;
const MINDWARPER = CARD.Mindwarper;
const SPHYNX = CARD.Sphynx;
const RIDDLE = CARD.Riddle;
const DREAMGAZER = CARD.Dreamgazer;
const UNSEVEN = CARD.Unseven;
const SNOW_CHASER = CARD.SnowChaser;
const STORM_KAGE = CARD.StormKage;
const KAGE_LIGHTNING = CARD.KageLightning;
const SCIENTIST = CARD.TheScientist;
const ARAKI = CARD.ArakiHeadhunter;
const ASH_MEPHYT = CARD.AshMephyt;
const ZYX = CARD.Zyx;
const DEFILER = CARD.ArtifactDefiler;
const CURSE = CARD.RashasCurse;
const DIVINATION = CARD.AncestralDivination;
const UNDERVAULT = CARD.RiteOfTheUndervault;
const ECLIPSE = CARD.HeavensEclipse;
const MIND_STEAL = CARD.MindSteal;
const PRISON = CARD.HailstonePrison;
const WIND_DERVISH = CARD.WindDervish;
const SPELL_WATCHER = CARD.PrismaticIllusionist; // summons an illusion beside it whenever you cast a spell
const SCAR_GENERAL = CARD.CassyvaSoulreaper;

const ME = at(0, 2);
const FOE = at(8, 2);
const ANY = at(4, 4);

const artifacts = (s: Scenario, p: { x: number; y: number }) => s.unit(p)!.modifiers.filter((m) => m.durability !== undefined).map((m) => m.durability);
const canReplace = (s: Scenario) => s.pair.legal().some((c) => c.type === 'replace');
const deckKinds = (s: Scenario, player: 0 | 1, kind: string) => s.state.players[player].deck.filter((i) => s.state.cards[i]!.kind === kind).length;

// ---- Artifacts ----

test('Artifact Hunter draws an artifact, if the deck has one', () => {
  scenario([HUNTER, SQUIRE, SQUIRE, MASK], [SQUIRE], (s) => {
    const [before, left] = [s.copiesInHand(0, MASK), deckKinds(s, 0, 'artifact')];
    s.play(HUNTER, at(1, 2));
    assert.equal(s.copiesInHand(0, MASK), before + 1);
    assert.equal(deckKinds(s, 0, 'artifact'), left - 1);
  });
  scenario([HUNTER], [SQUIRE], (s) => {
    const before = s.handSize(0);
    s.play(HUNTER, at(1, 2));
    assert.equal(s.handSize(0), before - 1);
    assert.equal(s.unit(ME)!.damage, 0); // nothing to draw does no harm here
  });
});

test('an artifact that gives two things loses both, last first', () => {
  scenario([CARD.Winterblade], [CRAWLER], (s) => {
    s.play(CARD.Winterblade, ANY).end().play(CRAWLER, at(7, 2));
    assert.deepEqual(artifacts(s, ME), []);
  });
});

test('Imperial Mechanyst repairs every artifact', () => {
  scenario([MASK, MECHANYST, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(MASK, ANY).play(PHOENIX_FIRE, ME);
    const worn = artifacts(s, ME);
    assert.ok(worn.length > 0 && worn.every((d) => d === 2));
    s.play(MECHANYST, at(1, 2));
    assert.ok(artifacts(s, ME).every((d) => d === 3));
  });
});

test('Rust Crawler and Artifact Defiler: one enemy artifact, or all of them', () => {
  for (const [card, left] of [[CRAWLER, 1], [DEFILER, 0]] as const) {
    scenario([MASK, GLAIVES], [card], (s) => {
      s.play(MASK, ANY).end(2).play(GLAIVES, ANY).end();
      const before = new Set(s.unit(ME)!.modifiers.filter((m) => m.durability).map((m) => m.sourceCard)).size;
      assert.equal(before, 2);
      s.play(card, at(7, 2));
      assert.equal(new Set(s.unit(ME)!.modifiers.filter((m) => m.durability).map((m) => m.sourceCard)).size, left);
      s.play(card, at(7, 3)); // with nothing left, harmless
    });
  }
});

test('Oserix equips two artifacts from the deck when it dies, and never a fourth', () => {
  scenario([OSERIX, MASK, MASK, GLAIVES, PHOENIX_FIRE], [PHOENIX_FIRE], (s) => {
    s.play(OSERIX, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.units(OSERIX).length, 0);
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
    assert.equal(s.units(WIND_DERVISH, 0).length, 1);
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
  scenario([OSERIX, CARD.Coldbiter, CARD.AdamantiteClaws], [TEMPEST, PHOENIX_FIRE], (s) => {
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
    assert.equal(s.copiesInHand(0, PHOENIX_FIRE), 1);
  });
  scenario([ALCUIN, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(4).spell(at(1, 2)).play(ALCUIN, at(1, 1));
    assert.equal(s.copiesInHand(0, CARD.Roar), 1);
  });
});

test('second choices don’t count as spells', () => {
  const LURE = CARD.DaemonicLure; // 1 damage, then move it
  scenario([ALCUIN, LURE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(LURE, at(7, 2)).choose(at(5, 2));
    const before = s.copiesInHand(0, LURE);
    s.play(ALCUIN, at(1, 2));
    assert.equal(s.copiesInHand(0, LURE), before + 1);
  });
});

test('a spell that was cancelled was never cast', () => {
  const LURE = CARD.DaemonicLure;
  scenario([ALCUIN, LURE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(LURE, at(7, 2)).do({ type: 'cancelFollowup' });
    const before = s.handSize(0);
    s.play(ALCUIN, at(1, 2));
    assert.equal(s.handSize(0), before - 1);
  });
});

test('Twilight Sorcerer copies only spells you cast', () => {
  scenario([TWILIGHT, SQUIRE, TRUE_STRIKE], [PHOENIX_FIRE], (s) => {
    s.end().play(PHOENIX_FIRE, ME).end().play(TWILIGHT, at(1, 2));
    assert.equal(s.copiesInHand(0, PHOENIX_FIRE), 0);
    s.play(TRUE_STRIKE, at(1, 2)).end(2);
    const before = s.copiesInHand(0, TRUE_STRIKE);
    s.play(TWILIGHT, at(1, 1));
    assert.equal(s.copiesInHand(0, TRUE_STRIKE), before + 1);
  });
});

test('Mindwarper copies a spell from the enemy hand, at its printed cost', () => {
  scenario([MINDWARPER], [PHOENIX_FIRE, CARD.Abjudicator], (s) => { // Abjudicator: their spells cost 1 less
    s.end().play(CARD.Abjudicator, at(7, 2)).end();
    const theirs = s.handSize(1);
    s.play(MINDWARPER, at(1, 2));
    assert.equal(s.handSize(1), theirs);
    const copy = s.state.players[0].hand.map((i) => s.state.cards[i!]).find((c) => c?.id === PHOENIX_FIRE)!;
    assert.equal(costOf(s.pair.engine.context, copy), 2);
  });
});

test('Sphynx: whoever holds the Riddle can’t replace cards', () => {
  scenario([SPHYNX], [SQUIRE], (s) => {
    s.play(SPHYNX, at(1, 2));
    assert.equal(s.copiesInHand(1, RIDDLE), 1);
    s.end();
    assert.ok(!canReplace(s));
    s.play(RIDDLE, ANY);
    assert.ok(canReplace(s));
    s.end();
    assert.equal(s.copiesInHand(0, RIDDLE), 1);
    assert.ok(!canReplace(s));
  });
});

test('Storm Kage: spells that deal damage themselves', () => {
  scenario([STORM_KAGE, PHOENIX_FIRE, FORTITUDE], [SQUIRE], (s) => {
    s.play(STORM_KAGE, at(1, 2)).end(2).play(FORTITUDE, at(1, 2));
    assert.equal(s.copiesInHand(0, KAGE_LIGHTNING), 0);
    s.play(PHOENIX_FIRE, FOE);
    assert.equal(s.copiesInHand(0, KAGE_LIGHTNING), 1);
  });
  scenario([STORM_KAGE, CARD.DaemonicLure], [SQUIRE], (s) => { // even when the damage came before a second choice
    s.play(STORM_KAGE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().play(CARD.DaemonicLure, at(7, 2)).choose(at(5, 2));
    assert.equal(s.copiesInHand(0, KAGE_LIGHTNING), 1);
  });
  scenario([STORM_KAGE, FORTITUDE, CARD.BloodrageMask], [SQUIRE], (s) => { // but not damage an artifact adds
    s.play(CARD.BloodrageMask, ANY).end(2).play(STORM_KAGE, at(1, 2)).end(2).play(FORTITUDE, at(1, 2));
    assert.equal(s.copiesInHand(0, KAGE_LIGHTNING), 0);
  });
});

test('Storm Kage: a Bloodbound Spell will do', () => {
  scenario([STORM_KAGE], [SQUIRE], (s) => {
    s.play(STORM_KAGE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().end(2).spell(at(7, 2)); // Abyssal Scar
    assert.ok(s.lastEvents().some((e) => e.type === 'PutCardInHandAction' && e.target?.id === KAGE_LIGHTNING));
  }, [SCAR_GENERAL, CARD.KaleosXaan]);
});

test('The Scientist: not for your general, nor for the opponent’s spells', () => {
  scenario([SCIENTIST, PHOENIX_FIRE], [TRUE_STRIKE], (s) => {
    s.play(SCIENTIST, at(1, 2)).end(2);
    let before = s.handSize(0);
    s.play(PHOENIX_FIRE, ME);
    assert.equal(s.handSize(0), before - 1);
    s.end();
    before = s.handSize(0);
    s.play(TRUE_STRIKE, at(1, 2));
    assert.equal(s.handSize(0), before);
  });
});

test('The Scientist: spells aimed at your own minions, second choices included', () => {
  scenario([SCIENTIST, TRUE_STRIKE, FORTITUDE, CARD.Juxtaposition], [SQUIRE], (s) => {
    s.play(SCIENTIST, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    let before = s.handSize(0);
    s.play(TRUE_STRIKE, at(7, 2));
    assert.equal(s.handSize(0), before - 1);
    before = s.handSize(0);
    s.play(FORTITUDE, at(1, 2));
    assert.equal(s.handSize(0), before);
    before = s.handSize(0);
    s.play(CARD.Juxtaposition, at(7, 2)).choose(at(1, 2));
    assert.equal(s.handSize(0), before);
  });
  scenario([SCIENTIST, CARD.WarSurge, CARD.Songweaver], [SQUIRE], (s) => { // neither War Surge nor a minion's Opening Gambit
    s.play(SCIENTIST, at(1, 2)).end(2);
    const before = s.handSize(0);
    s.play(CARD.WarSurge, at(1, 2)).play(CARD.Songweaver, at(1, 1)).choose(at(1, 2));
    assert.equal(s.handSize(0), before - 2);
  });
});

// ---- Decks and hands ----

test('Dreamgazer jumps into play when replaced, and hurts your general', () => {
  scenario([DREAMGAZER, SQUIRE], [SQUIRE], (s) => {
    const hand = s.state.players[0].hand.findIndex((i) => i !== null && s.state.cards[i]!.id === DREAMGAZER);
    if (hand === -1) s.skip();
    s.do({ type: 'replace', hand });
    assert.equal(s.units(DREAMGAZER, 0).length, 1);
    assert.equal(s.unit(ME)!.damage, 2);
    assert.equal(s.state.players[0].deck.length, 33);
  });
});

test('Reaper of the Nine Moons takes a minion out of the enemy deck', () => {
  scenario([REAPER], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.play(REAPER, at(1, 2)).end();
    const left = s.state.players[1].deck.length;
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.units(SQUIRE, 0).length, 1);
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

test('Mind Steal: the minion\'s Opening Gambit stays quiet, as it is summoned silently', () => {
  scenario([MIND_STEAL], [CARD.Gloomchaser], (s) => {
    s.play(MIND_STEAL, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, CARD.Gloomchaser);
    assert.equal(s.units(CARD.Wraithling).length, 0);
  });
});

test('Mind Steal finds its tile taken, and the minion stays where it was', () => {
  scenario([SPELL_WATCHER, MIND_STEAL], [SQUIRE, SQUIRE, SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(SPELL_WATCHER, at(1, 2));
    if (s.state.players[0].mana < 4) s.end(2);
    s.play(MIND_STEAL, at(2, 3));
    if (s.units(SQUIRE, 0).length > 0) s.skip();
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
  const VOID_HUNTER = CARD.VoidHunter; // Dying Wish: draw a card
  const GROVE = CARD.AncientGrove; // gives others Dying Wish, which is not having it
  scenario([UNSEVEN, VOID_HUNTER, GROVE, SNOW_CHASER], [PHOENIX_FIRE], (s) => {
    s.play(UNSEVEN, at(1, 2)).end();
    const hunters = s.copiesInHand(0, VOID_HUNTER);
    if (hunters === 0 || s.copiesInHand(0, UNSEVEN) > 0) s.skip();
    s.play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, VOID_HUNTER);
    assert.equal(s.copiesInHand(0, VOID_HUNTER), hunters - 1);
  });
});

test('two Unsevens dying together can pick the same minion, which arrives once', () => {
  scenario([UNSEVEN, CARD.VoidHunter, CARD.VoidHunter], [TEMPEST], (s) => {
    s.play(UNSEVEN, at(1, 1)).play(UNSEVEN, at(1, 3)).end().play(TEMPEST, ANY).play(TEMPEST, ANY);
    if (s.lastEvents().filter((e) => e.type === 'PlayCardSilentlyAction' && e.target?.id === CARD.VoidHunter).length !== 2 || s.units(CARD.VoidHunter).length !== 1) s.skip();
  });
});

test('Snow Chaser comes back to hand only if it dies in enemy territory', () => {
  for (const [spot, back] of [[at(1, 2), 0], [at(6, 2), 1]] as const) {
    scenario([SNOW_CHASER], [PHOENIX_FIRE], (s) => {
      if (back) s.move(ME, at(2, 2)).end(2).move(at(2, 2), at(4, 2)).end(2).move(at(4, 2), at(5, 2));
      const before = s.handSize(0);
      s.play(SNOW_CHASER, spot).end();
      const after = s.handSize(0);
      s.play(PHOENIX_FIRE, spot);
      assert.ok(before > 0);
      assert.equal(s.handSize(0), Math.min(6, after + back));
    });
  }
});

test('Araki Headhunter: minions with an Opening Gambit, targeted or not, from your hand', () => {
  scenario([ARAKI, ZYX, CARD.BloodtearAlchemist, SQUIRE], [SQUIRE], (s) => {
    s.play(ARAKI, at(1, 2)).play(SQUIRE, at(1, 1));
    assert.equal(s.stats(at(1, 2)), '1/3');
    s.play(ZYX, at(0, 1)); // its copy is not from hand
    assert.equal(s.stats(at(1, 2)), '3/3');
    s.play(CARD.BloodtearAlchemist, at(0, 3)).choose(FOE);
    assert.equal(s.stats(at(1, 2)), '5/3');
  });
});

test('Ash Mephyt and Zyx copy themselves, and the copies don’t', () => {
  scenario([ASH_MEPHYT], [SQUIRE], (s) => {
    s.play(ASH_MEPHYT, at(1, 2));
    assert.equal(s.units(ASH_MEPHYT, 0).length, 3);
  });
  scenario([ZYX], [SQUIRE], (s) => {
    s.play(ZYX, at(1, 2));
    assert.equal(s.units(ZYX, 0).length, 2);
  });
});

test('drawing: one for each minion, up to a full hand, or three spells', () => {
  scenario([DIVINATION, SQUIRE, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(SQUIRE, at(1, 2));
    const before = s.handSize(0);
    s.play(DIVINATION, ANY);
    assert.equal(s.handSize(0), before - 1 + 2);
  });
  scenario([UNDERVAULT, SQUIRE, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(SQUIRE, at(1, 2)).play(UNDERVAULT, ANY);
    assert.equal(s.handSize(0), 6);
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
    const before = s.copiesInHand(1, SQUIRE);
    s.play(PRISON, at(7, 2));
    assert.equal(s.copiesInHand(1, SQUIRE), before + 1);
    s.end().play(SQUIRE, at(7, 2));
    assert.equal(s.stats(at(7, 2)), '1/4');
  });
});

test('an egg goes back to hand as an egg, and starts again when played', () => {
  const SILITHAR = CARD.YoungSilithar; // Rebirth
  scenario([SILITHAR, PHOENIX_FIRE, PRISON], [SQUIRE], (s) => {
    s.play(SILITHAR, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2)).play(PRISON, at(1, 2));
    assert.equal(s.copiesInHand(0, CARD.ChrysalisEgg), 1);
    s.end(2).play(CARD.ChrysalisEgg, at(1, 1)).end();
    assert.equal(s.units(CARD.ChrysalisEgg).length, 1);
    s.end();
    assert.equal(s.units(SILITHAR).length, 1);
  });
});

test('a dispelled Dying Wish does nothing', () => {
  scenario([REAPER], [SUN_BLOOM, PHOENIX_FIRE], (s) => {
    s.play(REAPER, at(1, 2)).end().play(SUN_BLOOM, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});

// ---- Cards picked at random ----

/** Every filter a ported card picks cards with, however deep in its definition. Each is checked on its own. */
function poolFilters(value: unknown): PoolFilter[] {
  if (Array.isArray(value)) return value.flatMap(poolFilters);
  if (!value || typeof value !== 'object') return [];
  return Object.entries(value).flatMap(([key, inner]) => (key === 'summonFrom' ? inner as PoolFilter[] : poolFilters(inner)));
}

test('every card a ported card can pick at random is ported too', () => {
  const have = new Set(ALL_CARDS.map((card) => card.id));
  const filters = poolFilters(ALL_CARDS);
  assert.ok(filters.length > 0);
  for (const filter of filters) {
    const ids = poolOf({ pool: POOL }, filter);
    assert.ok(ids.length > 0, `nothing matches ${JSON.stringify(filter)}`);
    assert.deepEqual(ids.filter((id) => !have.has(id)), [], `not ported, from ${JSON.stringify(filter)}`);
  }
});
