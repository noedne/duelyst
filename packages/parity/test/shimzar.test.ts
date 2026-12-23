import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { costOf } from '../../kernel/src/index.ts';
import { runScript, type Script } from '../src/compare.ts';
import { at, everySeed, scenario, type Scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const ME = at(0, 2);

const where = (s: Scenario, id: number) => {
  const [unit] = s.units(id, 0);
  assert.ok(unit, 'not on the board');
  return at(unit.x, unit.y);
};
/** A free tile next to this one where the current player may play this card. */
const besides = (s: Scenario, id: number, p: { x: number; y: number }) => {
  for (const [dx, dy] of [[0, -1], [0, 1], [-1, 0], [1, 0], [-1, -1], [1, 1], [1, -1], [-1, 1]] as const) {
    const tile = at(p.x + dx, p.y + dy);
    if (s.isLegal(id, tile)) return tile;
  }
  return s.skip();
};

/** Passes turns until the current player holds all these cards, or gives up on this seed. */
const waitFor = (s: Scenario, ...ids: number[]) => {
  const holding = () => ids.every((id) => s.copiesInHand(s.state.current, id) > 0);
  for (let round = 0; round < 4 && !holding(); round += 1) s.end(2);
  if (!holding()) s.skip();
};

// ---- Battle Pets ----

test('Sol makes a Battle Pet act at once, as well as at the start of the turn', () => {
  scenario([CARD.Amu, CARD.Sol], [SQUIRE], (s) => {
    s.play(CARD.Amu, at(1, 2)).end(2);
    const before = where(s, CARD.Amu);
    assert.notDeepEqual(before, at(1, 2));
    s.play(CARD.Sol, besides(s, CARD.Sol, ME)).choose(before);
    assert.notDeepEqual(where(s, CARD.Amu), before);
  });
});

test('a Battle Pet called by Sol stays put if the choice is cancelled', () => {
  scenario([CARD.Amu, CARD.Sol], [SQUIRE], (s) => {
    s.play(CARD.Amu, at(1, 2)).end(2);
    const before = where(s, CARD.Amu);
    s.play(CARD.Sol, besides(s, CARD.Sol, ME)).do({ type: 'cancelFollowup' });
    assert.deepEqual(where(s, CARD.Amu), before);
  });
});

// A unit with no health left stays on the board only at odd moments, such as once the game is over,
// which is hard to arrange in a script. So this one replays the game that found it, from the corpus.
test('once the game is over, a Battle Pet passes over a unit with no health left', () => {
  const saved = JSON.parse(readFileSync(new URL('../corpus/battle-pet-ignores-unit-with-no-health.json', import.meta.url), 'utf8')) as Script;
  assert.equal(runScript(saved).mismatch, null);
});

test('once the game is over, the first Battle Pet with nowhere to go stops the rest', () => {
  const saved = JSON.parse(readFileSync(new URL('../corpus/battle-pets-stop-after-game-over.json', import.meta.url), 'utf8')) as Script;
  assert.equal(runScript(saved).mismatch, null);
});

test('Pax leaves two Iron Dervishes around where it died', () => {
  scenario([CARD.Pax], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Pax, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.units(CARD.IronDervish, 0).length, 2);
  });
});

// ---- Random Battle Pets ----

/** What Golden Mantella, Fog and Rawr pick from, in the original's card cache. */
const PET_TOKENS = [CARD.Fog, CARD.Ubo, CARD.Sai, CARD.Rok, CARD.Dex, CARD.Oni];
const petTokensInHand = (s: Scenario) => PET_TOKENS.reduce((sum, id) => sum + s.copiesInHand(0, id), 0);
const petTokensOnBoard = (s: Scenario) => PET_TOKENS.reduce((sum, id) => sum + s.units(id, 0).length, 0);

test('Golden Mantella puts a random Battle Pet token in your hand', () => {
  scenario([CARD.GoldenMantella], [SQUIRE], (s) => {
    s.play(CARD.GoldenMantella, at(1, 2));
    assert.equal(petTokensInHand(s), 1);
  });
});

test('Fog puts a random Battle Pet token in your hand when it dies', () => {
  scenario([CARD.Fog], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Fog, at(1, 2)).end();
    const before = petTokensInHand(s);
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(petTokensInHand(s), before + 1);
  });
});

// Khymera does the same as Rawr from another list. The original plans their summons together,
// so Khymera uses up random numbers when only Rawr is damaged.
test('Rawr summons a random Battle Pet token when damaged, planning with Khymera', () => {
  scenario([CARD.Rawr, CARD.Khymera], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Khymera, at(1, 3)).end(2).play(CARD.Rawr, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(petTokensOnBoard(s), 1);
  });
});

test('Rok never moves', () => {
  scenario([CARD.Rok], [SQUIRE], (s) => {
    s.play(CARD.Rok, at(1, 2)).end(2);
    assert.equal(s.canMove(at(1, 2)), false);
  });
});

// ---- Opening Gambits ----

test('Ki Beholder stops an enemy minion moving in its next turn only', () => {
  scenario([CARD.KiBeholder], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    s.play(CARD.KiBeholder, at(1, 2)).choose(at(7, 2)).end();
    assert.equal(s.canMove(at(7, 2)), false);
    s.end(2);
    assert.equal(s.canMove(at(7, 2)), true);
  });
});

test('Wild Inceptor hatches an egg at once', () => {
  scenario([CARD.Rex, PHOENIX_FIRE, CARD.WildInceptor], [SQUIRE], (s) => {
    s.play(CARD.Rex, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))?.id, CARD.ChrysalisEgg);
    s.play(CARD.WildInceptor, besides(s, CARD.WildInceptor, ME)).choose(at(1, 2));
    assert.equal(s.unit(at(1, 2))?.id, CARD.Rex);
  });
});

test('Blood Baronette doubles a Wraithling', () => {
  scenario([CARD.Gloomchaser, CARD.BloodBaronette], [SQUIRE], (s) => {
    s.play(CARD.Gloomchaser, at(1, 2));
    const wraithling = where(s, CARD.Wraithling);
    s.play(CARD.BloodBaronette, besides(s, CARD.BloodBaronette, wraithling)).choose(wraithling);
    assert.equal(s.stats(wraithling), '2/2');
  });
});

test('Blood Baronette leaves out a stat that is 0', () => {
  scenario([CARD.Gloomchaser, CARD.Blindscorch, CARD.BloodBaronette], [SQUIRE], (s) => {
    s.play(CARD.Gloomchaser, at(1, 2));
    const wraithling = where(s, CARD.Wraithling);
    s.play(CARD.Blindscorch, wraithling);
    s.play(CARD.BloodBaronette, besides(s, CARD.BloodBaronette, wraithling)).choose(wraithling);
    assert.equal(s.stats(wraithling), '0/2');
  });
});

test('after Arcane Devourer the next minion costs 1, whatever it cost before', () => {
  scenario([CARD.ArcaneDevourer, CARD.Gnasher], [SQUIRE], (s) => {
    s.play(CARD.ArcaneDevourer, at(1, 2)).play(CARD.Gnasher, at(1, 3));
    assert.equal(s.state.players[0].mana, 1);
  });
});

test('Araki Headhunter takes no notice of Blood Baronette, whose second choice is no Opening Gambit', () => {
  scenario([CARD.ArakiHeadhunter, CARD.BloodBaronette], [SQUIRE], (s) => {
    s.play(CARD.ArakiHeadhunter, at(1, 2));
    const before = s.stats(at(1, 2));
    s.play(CARD.BloodBaronette, at(1, 3));
    assert.equal(s.stats(at(1, 2)), before);
  });
});

test('Wind Slicer makes Structures in your hand cheaper, and nothing else', () => {
  scenario([CARD.WindSlicer, CARD.Bastion, SQUIRE], [SQUIRE], (s) => {
    s.skipUnlessHolding(CARD.Bastion, SQUIRE);
    const costs = () => s.state.players[0].hand.flatMap((i) => (i === null ? [] : [`${s.state.cards[i]!.id}:${costOf(s.pair.engine.context, s.state.cards[i]!)}`]));
    const before = costs();
    s.play(CARD.WindSlicer, at(1, 2));
    const after = costs();
    const bastion = (list: string[]) => list.find((c) => c.startsWith(`${CARD.Bastion}:`));
    const squire = (list: string[]) => list.find((c) => c.startsWith(`${SQUIRE}:`));
    assert.notEqual(bastion(after), bastion(before));
    assert.equal(squire(after), squire(before));
  });
});

// ---- Minions that watch ----

test('a Battle Pet tamed by Zukong waits for orders', () => {
  scenario([CARD.Amu, CARD.Zukong], [SQUIRE], (s) => {
    s.play(CARD.Amu, at(1, 2)).play(CARD.Zukong, at(1, 3)).end(2);
    assert.deepEqual(where(s, CARD.Amu), at(1, 2));
  });
});

test('Bur turns into another Battle Pet when it survives damage', () => {
  scenario([CARD.Bur, CARD.TrueStrike], [SQUIRE], (s) => {
    s.play(CARD.Bur, at(1, 2)).play(CARD.TrueStrike, at(1, 2));
    assert.notEqual(s.unit(at(1, 2))?.id, CARD.Bur);
  });
});

test('Hydrax draws a card when a friendly Battle Pet dies', () => {
  scenario([CARD.Hydrax, CARD.Pax, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Hydrax, at(1, 3)).play(CARD.Pax, at(1, 2));
    const before = s.handSize(0);
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.handSize(0), before);
  });
});

test('Inquisitor Kron summons a prisoner when you replace a card', () => {
  scenario([CARD.InquisitorKron], [SQUIRE], (s) => {
    s.play(CARD.InquisitorKron, at(1, 2)).do({ type: 'replace', hand: s.state.players[0].hand.findIndex((i) => i !== null) });
    const prisoners = [CARD.DispiritedPrisoner, CARD.BrokenCaptive, CARD.RuinedSlave, CARD.DrudgingServant, CARD.ToilingVassal];
    assert.equal(prisoners.reduce((sum, id) => sum + s.units(id, 0).length, 0), 1);
  });
});

test('under Moloki Huntress, minions grow at the start of either turn', () => {
  scenario([CARD.MolokiHuntress], [SQUIRE], (s) => {
    s.play(CARD.MolokiHuntress, at(1, 2)).end();
    assert.equal(s.stats(at(1, 2)), '2/3');
  });
});

test('Dreadnought makes an egg stronger', () => {
  scenario([CARD.Dreadnought, CARD.Rex, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Dreadnought, at(1, 3)).end(2).play(CARD.Rex, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))?.id, CARD.ChrysalisEgg);
    assert.equal(s.stats(at(1, 2)), '2/3');
  });
});

test('Dreadnought leaves alone the egg it leaves behind itself', () => {
  scenario([CARD.Dreadnought, CARD.TrueStrike, PHOENIX_FIRE, CARD.Tempest], [SQUIRE], (s) => {
    s.play(CARD.Dreadnought, at(1, 2)).end(2);
    s.play(CARD.TrueStrike, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).play(CARD.Tempest, at(4, 2));
    assert.equal(s.unit(at(1, 2))?.id, CARD.ChrysalisEgg);
    assert.equal(s.stats(at(1, 2)), '0/1');
  });
});

// ---- Costs ----

// A Mandrake that comes back to hand is a new card, which counts every minion played before it.
test('Mandrake sent back to hand still counts the minions played before', () => {
  scenario([SQUIRE, CARD.Mandrake, CARD.HailstonePrison], [SQUIRE], (s) => {
    s.end();
    for (const tile of [at(7, 1), at(7, 2), at(7, 3), at(8, 1), at(8, 3)]) s.play(SQUIRE, tile);
    s.end().play(CARD.Mandrake, besides(s, CARD.Mandrake, ME));
    s.play(CARD.HailstonePrison, where(s, CARD.Mandrake));
    const mandrake = s.state.players[0].hand.map((i) => (i === null ? undefined : s.state.cards[i]!)).find((card) => card?.id === CARD.Mandrake)!;
    assert.ok(costOf(s.pair.engine.context, mandrake) < 12);
  });
});

test('Mandrake costs 1 less for each minion played so far, by either player', () => {
  scenario([SQUIRE, CARD.Mandrake], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    s.skipUnlessHolding(CARD.Mandrake);
    const hand = s.state.players[0].hand.flatMap((i) => (i === null ? [] : [s.state.cards[i]!]));
    const mandrake = hand.find((card) => card.id === CARD.Mandrake)!;
    assert.equal(costOf(s.pair.engine.context, mandrake), 10);
  });
});

// Zirix's Iron Shroud summons an Iron Dervish, and all three wishes can go on it.
test('Pantheran costs nothing once you have cast all three of Scion\'s Wishes, even back in hand', () => {
  const wishes = [CARD.ScionsFirstWish, CARD.ScionsSecondWish, CARD.ScionsThirdWish];
  scenario([...wishes, CARD.Pantheran, CARD.HailstonePrison], [SQUIRE], (s) => {
    s.end(4);
    waitFor(s, ...wishes, CARD.Pantheran, CARD.HailstonePrison);
    s.spell(ME);
    for (const wish of wishes) s.play(wish, where(s, CARD.IronDervish));
    const mana = s.state.players[0].mana;
    s.play(CARD.Pantheran, besides(s, CARD.Pantheran, ME));
    assert.equal(s.state.players[0].mana, mana);
    // Back in hand it is a new card, which looks back at the wishes already cast.
    s.play(CARD.HailstonePrison, where(s, CARD.Pantheran));
    const pantheran = s.state.players[0].hand.map((i) => (i === null ? undefined : s.state.cards[i]!)).find((card) => card?.id === CARD.Pantheran)!;
    assert.equal(costOf(s.pair.engine.context, pantheran), 0);
  }, [CARD.ZirixStarstrider, CARD.KaleosXaan]);
});

test('Solarius takes back the draws it gave when it leaves its general\'s side', () => {
  const saved = JSON.parse(readFileSync(new URL('../corpus/solarius-draw-from-aura.json', import.meta.url), 'utf8')) as Script;
  assert.equal(runScript(saved).mismatch, null);
});

test('Soboro destroys only neutral minions it damages', () => {
  scenario([CARD.Soboro], [SQUIRE], (s) => {
    s.play(CARD.Soboro, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    s.move(at(1, 2), at(3, 2)).end().move(at(7, 2), at(5, 2)).end();
    s.move(at(3, 2), at(4, 2)).attack(at(4, 2), at(5, 2));
    assert.equal(s.unit(at(5, 2))?.id, SQUIRE);
  });
});

test('Night Fiend hurts enemies next to your shadow creep, as well as on it', () => {
  scenario([CARD.Ooz, CARD.TrueStrike, CARD.NightFiend], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 1)).end();
    s.play(CARD.Ooz, at(1, 2)).play(CARD.TrueStrike, at(1, 2));
    s.play(CARD.NightFiend, besides(s, CARD.NightFiend, ME));
    assert.equal(s.damageTo(at(7, 1)), 2);
    assert.equal(s.damageTo(at(8, 2)), 2);
  });
});

// ---- Artifacts ----
// The opponent's general wears the artifact and walks up to kill a Squire that has stepped forward.

const THEM = at(8, 2);
/** Readies the opponent: their general wears these and stands two tiles from our Squire at (3, 2). */
const walkUp = (s: Scenario, ...artifacts: number[]) => {
  s.play(SQUIRE, at(1, 2)).end();
  s.move(THEM, at(6, 2)).end();
  s.move(at(1, 2), at(3, 2)).end();
  for (const id of artifacts) s.play(id, at(6, 2));
  s.move(at(6, 2), at(4, 2));
};

test('White Asp leaves Blazing Spines where its wearer kills a minion', () => {
  scenario([SQUIRE], [CARD.WhiteAsp], (s) => {
    walkUp(s, CARD.WhiteAsp);
    s.attack(at(4, 2), at(3, 2));
    assert.equal(s.unit(at(3, 2))?.id, CARD.BlazingSpinesUnit);
    assert.equal(s.unit(at(3, 2))?.owner, 1);
  });
});

test('Spinecleaver leaves a Bloodfire Totem for the owner of the minion its wearer kills', () => {
  scenario([SQUIRE], [CARD.Spinecleaver, CARD.SunstoneBracers], (s) => {
    walkUp(s, CARD.Spinecleaver, CARD.SunstoneBracers, CARD.SunstoneBracers);
    s.attack(at(4, 2), at(3, 2));
    assert.equal(s.unit(at(3, 2))?.id, CARD.BloodfireTotem);
    assert.equal(s.unit(at(3, 2))?.owner, 0);
    s.end();
    assert.equal(s.unit(ME)!.damage, 1);
  });
});

test('Dawn\'s Eye mends artifacts at the end of its wearer\'s turn', () => {
  scenario([SQUIRE], [CARD.DawnsEye], (s) => {
    walkUp(s, CARD.DawnsEye);
    s.attack(at(4, 2), at(3, 2));
    const durability = () => s.unit(at(4, 2))!.modifiers.flatMap((m) => (m.durability === undefined ? [] : [m.durability]));
    assert.deepEqual(durability(), [2, 2]); // one for each of its abilities
    s.end();
    assert.deepEqual(durability(), [3, 3]);
  });
});

test('Morin-Khur hatches its wearer\'s eggs when it deals damage', () => {
  scenario([SQUIRE], [CARD.MorinKhur, CARD.Rex, CARD.TrueStrike], (s) => {
    s.play(SQUIRE, at(1, 2)).end();
    s.move(THEM, at(6, 2)).end();
    s.move(at(1, 2), at(3, 2)).end();
    s.play(CARD.Rex, at(7, 2)).play(CARD.TrueStrike, at(7, 2)).play(CARD.MorinKhur, at(6, 2));
    assert.equal(s.unit(at(7, 2))?.id, CARD.ChrysalisEgg);
    s.move(at(6, 2), at(4, 2)).attack(at(4, 2), at(3, 2));
    assert.equal(s.unit(at(7, 2))?.id, CARD.Rex);
  });
});

// ---- Lyonar spells ----

/** Hurts our Squire at (1, 2) and heals it again. */
const hurtAndHeal = (s: Scenario) => s.play(SQUIRE, at(1, 2)).play(CARD.TrueStrike, at(1, 2)).play(CARD.SundropElixir, at(1, 2));

test('Lucent Beam does 4 damage once something has been healed this turn', () => {
  scenario([SQUIRE, CARD.TrueStrike, CARD.SundropElixir, CARD.LucentBeam], [SQUIRE], (s) => {
    hurtAndHeal(s).play(CARD.LucentBeam, THEM);
    assert.equal(s.damageTo(THEM), 4);
  });
});

// The original keeps how much a heal did only in memory, which it loses when it rebuilds itself.
test('Lucent Beam forgets earlier heals once a choice is cancelled', () => {
  scenario([SQUIRE, CARD.TrueStrike, CARD.SundropElixir, CARD.LucentBeam, CARD.BlazingSpines], [SQUIRE], (s) => {
    hurtAndHeal(s).play(CARD.BlazingSpines, at(2, 2)).do({ type: 'cancelFollowup' });
    s.play(CARD.LucentBeam, THEM);
    assert.equal(s.damageTo(THEM), 2);
  });
});

test('Sky Burial can\'t reach a minion next to a general', () => {
  scenario([SQUIRE, CARD.SkyBurial], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2));
    s.skipUnlessHolding(CARD.SkyBurial);
    assert.equal(s.isLegal(CARD.SkyBurial, at(1, 2)), false);
  });
});

test('Afterblaze draws a card when it lands on a minion with Zeal', () => {
  scenario([CARD.WindbladeAdept, CARD.Afterblaze], [SQUIRE], (s) => {
    s.play(CARD.WindbladeAdept, at(1, 2));
    const before = s.handSize(0);
    s.play(CARD.Afterblaze, at(1, 2));
    assert.equal(s.handSize(0), before);
  });
});

test('Fighting Spirit puts a Battle Pet in your hand', () => {
  scenario([CARD.FightingSpirit], [SQUIRE], (s) => {
    const before = s.handSize(0);
    s.play(CARD.FightingSpirit, ME);
    assert.equal(s.handSize(0), before);
  });
});

test('Sky Phalanx summons three Silverguard Knights beside your general', () => {
  scenario([CARD.SkyPhalanx], [SQUIRE], (s) => {
    s.play(CARD.SkyPhalanx, at(1, 2)).choose(at(1, 1)).choose(at(1, 3));
    assert.equal(s.units(CARD.SilverguardKnight, 0).length, 3);
  });
});

// ---- Songhai spells ----

test('Crimson Coil makes your Battle Pets act at once', () => {
  scenario([CARD.Amu, CARD.CrimsonCoil], [SQUIRE], (s) => {
    s.play(CARD.Amu, at(1, 2)).end(2);
    const before = where(s, CARD.Amu);
    s.play(CARD.CrimsonCoil, before);
    assert.notDeepEqual(where(s, CARD.Amu), before);
  });
});

test('Crimson Coil readies a Battle Pet that Zukong has tamed', () => {
  scenario([CARD.Amu, CARD.Zukong, CARD.CrimsonCoil], [SQUIRE], (s) => {
    s.play(CARD.Zukong, at(1, 3)).play(CARD.Amu, at(1, 2));
    assert.equal(s.canMove(at(1, 2)), false);
    s.play(CARD.CrimsonCoil, at(1, 2));
    assert.equal(s.canMove(at(1, 2)), true);
  });
});

test('Shadow Waltz makes minions with Backstab in your hand stronger and cheaper', () => {
  scenario([CARD.ShadowWaltz, CARD.KaidoAssassin, SQUIRE], [SQUIRE], (s) => {
    s.skipUnlessHolding(CARD.KaidoAssassin, SQUIRE);
    const cost = (id: number) => costOf(s.pair.engine.context, s.state.players[0].hand.map((i) => (i === null ? undefined : s.state.cards[i]!)).find((card) => card?.id === id)!);
    const before = [cost(CARD.KaidoAssassin), cost(SQUIRE)];
    s.play(CARD.ShadowWaltz, ME);
    assert.deepEqual([cost(CARD.KaidoAssassin), cost(SQUIRE)], [before[0]! - 1, before[1]]);
  });
});

test('Pandamonium turns every minion into a Panddo until the end of the turn', () => {
  scenario([SQUIRE, CARD.Pandamonium], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    s.play(SQUIRE, at(1, 2)).play(CARD.Pandamonium, ME);
    assert.deepEqual([s.unit(at(1, 2))?.id, s.unit(at(7, 2))?.id, s.unit(ME)?.id], [CARD.Panddo, CARD.Panddo, CARD.ArgeonHighmayne]);
    s.end();
    assert.deepEqual([s.unit(at(1, 2))?.id, s.unit(at(7, 2))?.id], [SQUIRE, SQUIRE]);
  });
});

test('Mirror Meld copies a minion that costs 2 or less, and no other', () => {
  scenario([SQUIRE, CARD.Zukong, CARD.MirrorMeld], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.Zukong, at(1, 3));
    s.skipUnlessHolding(CARD.MirrorMeld);
    assert.equal(s.isLegal(CARD.MirrorMeld, at(1, 3)), false);
    s.play(CARD.MirrorMeld, at(1, 2));
    assert.equal(s.units(SQUIRE, 0).length, 2);
  });
});

test('Koan of Horns turns the minions in your hand and deck into Gore Horns', () => {
  scenario([CARD.KoanOfHorns, SQUIRE], [SQUIRE], (s) => {
    s.skipUnlessHolding(SQUIRE);
    s.play(CARD.KoanOfHorns, ME);
    const held = s.state.players[0].hand.flatMap((i) => (i === null ? [] : [s.state.cards[i]!]));
    assert.equal(held.some((card) => card.id === SQUIRE), false);
    assert.ok(held.some((card) => card.id === CARD.GoreHorn));
    assert.equal(s.state.players[0].deck.some((i) => s.state.cards[i]!.id === SQUIRE), false);
  });
});

// ---- Vetruvian spells ----

test('Astral Flood puts three Battle Pets in your hand', () => {
  scenario([SQUIRE, CARD.AstralFlood], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2));
    const before = s.handSize(0);
    s.play(CARD.AstralFlood, ME);
    assert.equal(s.handSize(0), before + 2);
  });
});

test('Whisper of the Sands summons a Wind Dervish beside each of your Obelysks', () => {
  scenario([CARD.EtherealObelysk, CARD.WindstormObelysk, CARD.WhisperOfTheSands], [SQUIRE], (s) => {
    s.play(CARD.EtherealObelysk, at(1, 1)).play(CARD.WindstormObelysk, at(1, 3)).play(CARD.WhisperOfTheSands, ME);
    assert.equal(s.units(CARD.WindDervish, 0).length, 2);
  });
});

// Every tile beside the first Obelysk is beside the second too, so the second must leave it one.
// Plans only change when an Obelysk has no tile of its own, and even then two can want the same tile.
test('Whisper of the Sands plans the tiles around Obelysks that share them', () => {
  everySeed(20, [CARD.EtherealObelysk, CARD.WindstormObelysk, CARD.WhisperOfTheSands], [SQUIRE], (s) => {
    s.play(CARD.EtherealObelysk, at(0, 1)).play(CARD.WindstormObelysk, at(1, 1)).play(CARD.WhisperOfTheSands, ME);
    assert.ok(s.units(CARD.WindDervish, 0).length > 0);
  });
});

test('Whisper of the Sands ignores the opponent\'s Obelysks', () => {
  scenario([CARD.WhisperOfTheSands], [CARD.WindstormObelysk], (s) => {
    s.end().play(CARD.WindstormObelysk, at(7, 2)).end();
    s.play(CARD.WhisperOfTheSands, ME);
    assert.equal(s.units(CARD.WindDervish).length, 0);
  });
});

test('Psychic Conduit takes a weak enemy minion until the end of the turn, ready to act', () => {
  scenario([CARD.PsychicConduit], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    assert.equal(s.isLegal(CARD.PsychicConduit, at(8, 2)), false);
    s.play(CARD.PsychicConduit, at(7, 2));
    assert.equal(s.unit(at(7, 2))?.owner, 0);
    assert.equal(s.canMove(at(7, 2)), true);
    s.end();
    assert.equal(s.unit(at(7, 2))?.owner, 1);
  });
});

test('Psychic Conduit gives the minion back even if it is dispelled', () => {
  scenario([CARD.PsychicConduit, CARD.EphemeralShroud], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    s.skipUnlessHolding(CARD.EphemeralShroud);
    s.play(CARD.PsychicConduit, at(7, 2)).play(CARD.EphemeralShroud, besides(s, CARD.EphemeralShroud, at(7, 2))).choose(at(7, 2)).end();
    assert.equal(s.unit(at(7, 2))?.owner, 1);
  });
});

test('Psychic Conduit can\'t take a minion with 3 attack', () => {
  scenario([CARD.PsychicConduit], [CARD.Lightchaser], (s) => {
    s.end().play(CARD.Lightchaser, at(7, 2)).end();
    s.skipUnlessHolding(CARD.PsychicConduit);
    assert.equal(s.isLegal(CARD.PsychicConduit, at(7, 2)), false);
  });
});

test('Corpse Combustion brings back your minions with Dying Wish that died this turn', () => {
  scenario([CARD.Jaxi, PHOENIX_FIRE, CARD.CorpseCombustion], [SQUIRE], (s) => {
    s.play(CARD.Jaxi, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.units(CARD.Jaxi, 0).length, 0);
    s.play(CARD.CorpseCombustion, ME);
    assert.equal(s.units(CARD.Jaxi, 0).length, 1);
  });
});

test('Corpse Combustion brings back a minion once for each Dying Wish it was printed with', () => {
  scenario([CARD.MaliciousWisp, PHOENIX_FIRE, CARD.CorpseCombustion], [SQUIRE], (s) => {
    s.play(CARD.MaliciousWisp, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.units(CARD.MaliciousWisp, 0).length, 0);
    s.play(CARD.CorpseCombustion, ME);
    assert.equal(s.units(CARD.MaliciousWisp, 0).length, 2);
  });
});

test('Corpse Combustion brings back what died in the opponent\'s turn', () => {
  scenario([CARD.Jaxi, CARD.CorpseCombustion], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Jaxi, at(1, 2)).play(CARD.Jaxi, at(1, 3)).end();
    s.play(PHOENIX_FIRE, at(1, 3)).end();
    s.play(CARD.CorpseCombustion, ME);
    assert.equal(s.units(CARD.Jaxi, 0).length, 2);
  });
});

test('Corpse Combustion leaves minions without Dying Wish', () => {
  scenario([CARD.Lightchaser, PHOENIX_FIRE, CARD.CorpseCombustion], [SQUIRE], (s) => {
    s.play(CARD.Lightchaser, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).play(CARD.CorpseCombustion, ME);
    assert.equal(s.units(CARD.Lightchaser).length, 0);
  });
});

test('Corpse Combustion leaves the opponent\'s minions', () => {
  scenario([PHOENIX_FIRE, CARD.CorpseCombustion], [CARD.Jaxi], (s) => {
    s.end().play(CARD.Jaxi, at(7, 2)).end();
    s.play(PHOENIX_FIRE, at(7, 2)).play(CARD.CorpseCombustion, ME);
    assert.equal(s.units(CARD.Jaxi).length, 0);
  });
});

test('Corpse Combustion takes this turn\'s dead before the opponent\'s', () => {
  everySeed(20, [CARD.Jaxi, CARD.Pax, PHOENIX_FIRE, CARD.CorpseCombustion], [PHOENIX_FIRE], (s) => {
    s.skipUnlessHolding(CARD.Jaxi, CARD.Pax);
    s.play(CARD.Jaxi, at(1, 2)).play(CARD.Pax, at(1, 3)).end();
    s.play(PHOENIX_FIRE, at(1, 2)).end();
    s.play(PHOENIX_FIRE, where(s, CARD.Pax)).play(CARD.CorpseCombustion, ME);
    assert.deepEqual([s.units(CARD.Jaxi, 0).length, s.units(CARD.Pax, 0).length], [1, 1]);
  });
});

test('Corpse Combustion forgets what died in your last turn', () => {
  scenario([CARD.Jaxi, PHOENIX_FIRE, CARD.CorpseCombustion], [SQUIRE], (s) => {
    s.play(CARD.Jaxi, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).end(2);
    s.play(CARD.CorpseCombustion, ME);
    assert.equal(s.units(CARD.Jaxi, 0).length, 0);
  });
});

test('Circle of Desiccation destroys every minion but Structures', () => {
  scenario([CARD.WindstormObelysk, SQUIRE, CARD.CircleOfDesiccation], [SQUIRE], (s) => {
    s.play(CARD.WindstormObelysk, at(1, 1)).play(SQUIRE, at(1, 2)).end();
    s.play(SQUIRE, at(7, 2)).end();
    s.play(CARD.CircleOfDesiccation, ME);
    assert.deepEqual([s.units(SQUIRE).length, s.units(CARD.WindstormObelysk).length], [0, 1]);
  });
});

// ---- Abyssian spells ----

test('Lurking Fear makes minions with Dying Wish in your hand and deck cheaper', () => {
  scenario([CARD.LurkingFear, CARD.Jaxi, SQUIRE], [SQUIRE], (s) => {
    s.skipUnlessHolding(CARD.Jaxi, SQUIRE);
    const { context } = s.pair.engine;
    const costs = (where: (number | null)[]) => where.flatMap((i) => (i === null ? [] : [s.state.cards[i]!]))
      .filter((card) => card.id !== CARD.LurkingFear).map((card) => `${card.id}:${costOf(context, card)}`);
    const before = [costs(s.state.players[0].hand), costs(s.state.players[0].deck)];
    s.play(CARD.LurkingFear, ME);
    const cheaper = (list: string[]) => list.map((entry) => (entry.startsWith(`${CARD.Jaxi}:`) ? `${CARD.Jaxi}:1` : entry));
    assert.deepEqual([costs(s.state.players[0].hand), costs(s.state.players[0].deck)], before.map(cheaper));
  });
});

test('Inkhorn Gaze gives you a Battle Pet when the minion dies', () => {
  everySeed(10, [CARD.InkhornGaze], [CARD.Jaxi], (s) => {
    s.end().play(CARD.Jaxi, at(7, 2)).end();
    const before = s.handSize(0);
    s.play(CARD.InkhornGaze, at(7, 2));
    assert.equal(s.handSize(0), before);
  });
});

test('Inkhorn Gaze gives nothing once the turn is over', () => {
  scenario([CARD.InkhornGaze, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    s.skipUnlessHolding(PHOENIX_FIRE);
    s.play(CARD.InkhornGaze, at(7, 2)).end(2);
    const before = s.handSize(0);
    s.play(PHOENIX_FIRE, at(7, 2));
    assert.equal(s.handSize(0), before - 1);
  });
});

test('Sphere of Darkness leaves your shadow creep under an enemy minion and draws a card', () => {
  scenario([CARD.SphereOfDarkness], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    const before = s.handSize(0);
    s.play(CARD.SphereOfDarkness, at(7, 2));
    assert.deepEqual([s.tile(at(7, 2))?.owner, s.handSize(0)], [0, before]);
  });
});

test('Echoing Shriek turns every minion that costs 2 or less into a Wraithling, for good', () => {
  scenario([CARD.Lightchaser, CARD.RadiantDragoon, CARD.EchoingShriek], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    s.play(CARD.Lightchaser, at(1, 2)).play(CARD.RadiantDragoon, at(1, 3)).play(CARD.EchoingShriek, ME);
    assert.deepEqual([at(1, 2), at(1, 3), at(7, 2), ME].map((p) => s.unit(p)?.id), [315, CARD.RadiantDragoon, 315, CARD.ArgeonHighmayne]);
    s.end(2);
    assert.equal(s.unit(at(1, 2))?.id, 315);
  });
});

test('Void Steal takes 3 attack from an enemy minion and gives it to your minions around it', () => {
  scenario([CARD.WindShrike, CARD.VoidSteal], [SQUIRE], (s) => {
    s.play(CARD.WindShrike, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    s.move(at(1, 2), at(6, 2)).play(CARD.VoidSteal, at(7, 2));
    assert.deepEqual([s.stats(at(6, 2)), s.stats(at(7, 2))], ['7/3', '0/4']);
  });
});

test('Void Steal gives no attack to your general', () => {
  scenario([CARD.VoidSteal], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    s.move(ME, at(2, 2)).end().move(at(7, 2), at(5, 2)).end();
    waitFor(s, CARD.VoidSteal);
    s.move(at(2, 2), at(4, 2)).play(CARD.VoidSteal, at(5, 2));
    assert.equal(s.stats(at(4, 2)), '2/25');
  });
});

test('Obliterate ignores the opponent\'s shadow creep, and still strikes for nothing', () => {
  scenario([CARD.Obliterate], [CARD.ShadowNova], (s) => {
    s.end().play(CARD.ShadowNova, at(6, 1)).end();
    s.play(CARD.Obliterate, ME);
    assert.deepEqual([s.damageTo(at(8, 2)), s.tile(at(6, 1))?.owner], [0, 1]);
  });
});

test('Obliterate uses up your shadow creep to damage every enemy', () => {
  scenario([CARD.ShadowNova, CARD.Obliterate], [SQUIRE], (s) => {
    s.play(CARD.ShadowNova, at(3, 1)).end().play(SQUIRE, at(7, 2)).end();
    s.skipUnlessHolding(CARD.Obliterate);
    s.play(CARD.Obliterate, ME);
    assert.deepEqual([s.damageTo(at(8, 2)), s.unit(at(7, 2)), s.tile(at(3, 1))], [4, undefined, undefined]);
  });
});

// ---- Magmar spells ----

test('Razor Skin gives your minions 1 attack and you a Battle Pet', () => {
  everySeed(10, [SQUIRE, CARD.RazorSkin], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2));
    const before = s.handSize(0);
    s.play(CARD.RazorSkin, ME);
    assert.deepEqual([s.stats(at(1, 2)), s.handSize(0)], ['2/4', before]);
  });
});

test('Lava Lance deals 2 damage, or 4 while you have an Egg', () => {
  scenario([SQUIRE, CARD.EggMorph, CARD.LavaLance], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).end();
    s.skipUnlessHolding(CARD.LavaLance, SQUIRE, CARD.EggMorph);
    s.play(CARD.LavaLance, at(7, 2));
    assert.equal(s.damageTo(at(7, 2)), 2);
    s.skipUnlessHolding(CARD.LavaLance);
    s.play(SQUIRE, at(1, 2)).play(CARD.EggMorph, at(1, 2)).play(CARD.LavaLance, at(7, 3));
    assert.equal(s.unit(at(7, 3)), undefined); // a 1/4
  });
});

test('Nature\'s Confluence summons the same Battle Pet on each free tile of a square', () => {
  everySeed(10, [CARD.NaturesConfluence], [SQUIRE], (s) => {
    s.play(CARD.NaturesConfluence, at(0, 1));
    const pets = [at(1, 1), at(0, 1), at(1, 2)].map((p) => s.unit(p)?.id);
    assert.deepEqual([pets[0] !== undefined, new Set(pets).size, s.unit(ME)?.id], [true, 1, CARD.ArgeonHighmayne]);
  });
});

test('Thumping Wave gives 5 attack, then turns the minion into a Kin at the end of the turn, dispelled or not', () => {
  scenario([SQUIRE, CARD.ThumpingWave, CARD.EphemeralShroud], [SQUIRE], (s) => {
    s.skipUnlessHolding(SQUIRE, CARD.ThumpingWave, CARD.EphemeralShroud);
    s.play(SQUIRE, at(1, 2)).play(CARD.ThumpingWave, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '6/4');
    s.play(CARD.EphemeralShroud, at(1, 3)).choose(at(1, 2)).end();
    assert.deepEqual([s.unit(at(1, 2))?.id, s.unit(at(1, 2))?.owner], [427, 0]);
  });
});

test('Flaming Stampede deals 8 damage to everyone but Eggs', () => {
  scenario([SQUIRE, CARD.FlamingStampede], [SQUIRE, CARD.EggMorph], (s) => {
    s.play(SQUIRE, at(1, 2)).end();
    s.skipUnlessHolding(SQUIRE, CARD.EggMorph);
    s.play(SQUIRE, at(7, 2)).play(CARD.EggMorph, at(7, 2)).end();
    s.play(CARD.FlamingStampede, ME);
    assert.deepEqual([s.damageTo(ME), s.damageTo(at(8, 2)), s.unit(at(7, 2))?.id, s.unit(at(1, 2))], [8, 8, 411, undefined]);
  });
});

test('Thumping Wave and a temporary transform both work on one minion', () => {
  scenario([SQUIRE, CARD.Pandamonium, CARD.ThumpingWave], [SQUIRE], (s) => {
    s.skipUnlessHolding(SQUIRE, CARD.Pandamonium, CARD.ThumpingWave);
    s.play(SQUIRE, at(1, 2)).play(CARD.Pandamonium, ME).play(CARD.ThumpingWave, at(1, 2));
    assert.equal(s.unit(at(1, 2))?.modifiers.filter((m) => m.type === 'ModifierRemoveAndReplaceEntity' && m.active).length, 2);
    s.end();
  });
});

test('an Egg made from a minion forgets Thumping Wave', () => {
  scenario([SQUIRE, CARD.ThumpingWave, CARD.EggMorph], [SQUIRE], (s) => {
    s.skipUnlessHolding(SQUIRE, CARD.ThumpingWave, CARD.EggMorph);
    s.play(SQUIRE, at(1, 2)).play(CARD.ThumpingWave, at(1, 2)).play(CARD.EggMorph, at(1, 2)).end(2);
    assert.equal(s.unit(at(1, 2))?.id, SQUIRE);
    s.end();
    assert.equal(s.unit(at(1, 2))?.id, SQUIRE);
  });
});

test('Lava Lance ignores the opponent\'s Eggs', () => {
  scenario([CARD.LavaLance], [SQUIRE, CARD.EggMorph], (s) => {
    s.end();
    s.skipUnlessHolding(SQUIRE, CARD.EggMorph);
    s.play(SQUIRE, at(7, 2)).play(CARD.EggMorph, at(7, 2)).play(SQUIRE, at(7, 3)).end();
    s.play(CARD.LavaLance, at(7, 3));
    assert.equal(s.damageTo(at(7, 3)), 2);
  });
});

// ---- Vanar spells ----

test('Wailing Overdrive reaches only your minions on the opponent\'s half', () => {
  scenario([CARD.WindShrike, CARD.WailingOverdrive], [SQUIRE], (s) => {
    s.skipUnlessHolding(CARD.WindShrike);
    s.play(CARD.WindShrike, at(1, 2)).end(2);
    s.skipUnlessHolding(CARD.WindShrike);
    s.play(CARD.WindShrike, at(1, 3)).move(at(1, 2), at(4, 2)).end(2);
    waitFor(s, CARD.WailingOverdrive);
    s.move(at(1, 3), at(5, 3));
    assert.equal(s.isLegal(CARD.WailingOverdrive, at(4, 2)), false);
    s.play(CARD.WailingOverdrive, at(5, 3));
    assert.equal(s.stats(at(5, 3)), '9/8');
  });
});

test('Lightning Blitz sends your minions to the opponent\'s half with +1/+1', () => {
  everySeed(10, [SQUIRE, CARD.LightningBlitz], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.LightningBlitz, ME);
    const [squire] = s.units(SQUIRE, 0);
    assert.ok(squire && squire.x >= 5);
    assert.equal(s.stats(squire), '2/5');
    assert.equal(s.damageTo(ME), 0);
  });
});

test('Wailing Overdrive and Lightning Blitz know the second player\'s halves', () => {
  scenario([SQUIRE], [CARD.WindShrike, CARD.WailingOverdrive, CARD.LightningBlitz], (s) => {
    s.end();
    s.skipUnlessHolding(CARD.WindShrike);
    s.play(CARD.WindShrike, at(7, 2)).end(2).move(at(7, 2), at(4, 2));
    waitFor(s, CARD.WailingOverdrive, CARD.LightningBlitz);
    assert.equal(s.isLegal(CARD.WailingOverdrive, at(4, 2)), false);
    s.play(CARD.LightningBlitz, at(8, 2));
    const [shrike] = s.units(CARD.WindShrike, 1);
    assert.ok(shrike && shrike.x <= 3);
  });
});

test('Winter\'s Wake lets your walls move, with +4/+4', () => {
  scenario([CARD.BlazingSpines, SQUIRE, CARD.WintersWake], [SQUIRE], (s) => {
    s.skipUnlessHolding(CARD.BlazingSpines, SQUIRE);
    s.play(CARD.BlazingSpines, at(1, 2)).choose(at(1, 3)).play(SQUIRE, at(1, 1)).end(2);
    waitFor(s, CARD.WintersWake);
    assert.equal(s.canMove(at(1, 2)), false);
    s.play(CARD.WintersWake, ME);
    assert.deepEqual([s.stats(at(1, 2)), s.canMove(at(1, 2)), s.stats(at(1, 1))], ['7/7', true, '1/4']);
  });
});
