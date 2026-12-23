// Coreshatter's spells, apart from Intensify.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, everySeed, type Scenario, scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const KATASTROPHOSAURUS = 457;
const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const TIGER = CARD.SaberspineTiger; // 3/1 with Rush
const ROCK = CARD.HealingMystic; // 2/3
const [ME, THEM] = [at(0, 2), at(8, 2)];
const inDeck = (s: Scenario, player: 0 | 1, id: number) => s.state.players[player].deck.filter((i) => s.state.cards[i]!.id === id).length;

// ---- Lyonar ----

test('Divine Liturgy and Lifestream', () => {
  scenario([CARD.DivineLiturgy, SQUIRE, CARD.Lifestream], [PHOENIX_FIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).end().play(CARD.Lifestream, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 0);
    s.play(CARD.DivineLiturgy, ME);
    assert.equal(s.stats(at(1, 2)), '5/4');
    assert.equal(s.stats(ME), '2/25');
  });
});

test('Marching Orders helps those beside your general in its row, and those with Zeal more', () => {
  scenario([CARD.MarchingOrders, CARD.WindbladeAdept, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.WindbladeAdept, at(1, 2)).play(SQUIRE, at(1, 1)).play(CARD.MarchingOrders, THEM);
    assert.equal(s.stats(at(1, 1)), '1/4');
    s.end();
    assert.ok(!s.isLegal(PHOENIX_FIRE, at(1, 2)));
    s.end().move(ME, at(2, 2)).play(SQUIRE, at(3, 2)).play(CARD.MarchingOrders, THEM);
    assert.equal(s.stats(at(3, 2)), '3/6');
  });
});

test('Lionize needs a minion straight behind your general', () => {
  scenario([CARD.Lionize, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).move(ME, at(1, 1));
    assert.ok(!s.isLegal(CARD.Lionize, at(1, 2)));
    s.play(SQUIRE, at(0, 1)).play(CARD.Lionize, at(0, 1)).end(2).move(at(0, 1), at(0, 3)).move(at(0, 3), at(1, 4));
  });
});

test('Amaranthine Vow brings back minions printed with Provoke', () => {
  everySeed(5, [CARD.AmaranthineVow, CARD.WindcliffeProtector, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.WindcliffeProtector, at(1, 2)).play(SQUIRE, at(1, 1)).end().play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 1));
    s.end(2).play(PHOENIX_FIRE, at(1, 1)).end().play(CARD.AmaranthineVow, THEM);
    assert.equal(s.units(CARD.WindcliffeProtector).length, 1);
    assert.equal(s.units(SQUIRE).length, 0);
  });
});

// ---- Songhai ----

test('Meditate hides five of your last spell in the deck, never itself', () => {
  scenario([CARD.Meditate, PHOENIX_FIRE], [CARD.TrueStrike, SQUIRE], (s) => {
    s.play(CARD.Meditate, ME);
    const before = inDeck(s, 0, PHOENIX_FIRE);
    s.play(PHOENIX_FIRE, THEM).play(CARD.Meditate, ME).play(CARD.Meditate, ME);
    assert.equal(inDeck(s, 0, PHOENIX_FIRE), before + 10);
  });
});

test('Second Self keeps buffs but not damage', () => {
  scenario([CARD.SecondSelf, SQUIRE, CARD.DivineBond], [PHOENIX_FIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.DivineBond, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).end().play(CARD.SecondSelf, at(1, 2));
    const strong = s.state.players[0].hand.findIndex((i) => i !== null && s.state.cards[i]!.id === SQUIRE && s.state.cards[i]!.modifiers.some((m) => m.buffs));
    s.do({ type: 'play', hand: strong, at: at(1, 1) });
    assert.equal(s.stats(at(1, 1)), '5/4');
  });
});

test('Pandatentiary surrounds the enemy general until your next turn', () => {
  scenario([CARD.Pandatentiary], [SQUIRE], (s) => {
    s.play(CARD.Pandatentiary, at(4, 2));
    assert.equal(s.units(CARD.Panddo, 0).length, 5);
    s.end();
    assert.equal(s.units(CARD.Panddo, 0).length, 5);
    s.end();
    assert.equal(s.units(CARD.Panddo).length, 0);
  });
});

test('Phoenix Barrage', () => {
  scenario([CARD.PhoenixBarrage], [SQUIRE], (s) => {
    s.play(CARD.PhoenixBarrage, THEM).play(PHOENIX_FIRE, THEM);
    assert.equal(s.damageTo(THEM), 6);
  });
});

test('Second Self copies what a card was made with after what it has gained', () => {
  scenario([CARD.Pandatentiary, CARD.SecondSelf, CARD.DivineBond], [SQUIRE], (s) => {
    s.play(CARD.Pandatentiary, at(4, 2)).play(CARD.DivineBond, at(7, 2)).play(CARD.SecondSelf, at(7, 2));
    assert.ok(s.copiesInHand(0, CARD.Panddo) === 1);
  });
});

test('spells for a general miss one that nothing can touch, but still act', () => {
  const casts = [
    [CARD.BoneSwarm, THEM], [CARD.DarkSeed, THEM], [CARD.EntropicGaze, THEM], [CARD.ArtifactDefiler, THEM], [CARD.RashasCurse, THEM],
    [CARD.EarthSphere, ME], [CARD.ChanneledBreath, ME], [CARD.TrinityOath, ME], [CARD.ChromaticCold, ME], [CARD.PrimalBallast, ME],
    [CARD.CircleOfLife, at(7, 1)], [CARD.Decimate, THEM],
  ] as const;
  for (const [spell, to] of casts) {
    scenario([CARD.Indominus, spell], [CARD.Indominus, SQUIRE], (s) => {
      s.play(CARD.Indominus, at(1, 2)).end().play(CARD.Indominus, at(7, 2)).play(SQUIRE, at(7, 1)).end(3).play(spell, to);
      assert.equal(s.damageTo(ME), 0);
      assert.equal(s.damageTo(THEM), 0);
      assert.ok(s.unit(at(7, 2)));
    });
  }
});

test("Rasha's Curse with no room for a Dervish can't find the artifacts of a protected general", () => {
  scenario([CARD.RashasCurse], [CARD.Indominus, SQUIRE, CARD.SunstoneBracers], (s) => {
    s.end().play(CARD.SunstoneBracers, THEM).play(CARD.Indominus, at(7, 2)).end(2);
    s.play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 3)).end(2).play(SQUIRE, at(8, 1)).play(SQUIRE, at(8, 3)).end().play(CARD.RashasCurse, THEM);
    assert.ok(s.unit(THEM)!.modifiers.some((m) => m.durability));
  });
});

test('Murasame reaches a general that nothing can touch', () => {
  scenario([CARD.Indominus, CARD.Murasame], [SQUIRE], (s) => {
    s.play(CARD.Indominus, at(1, 2)).end(2).play(CARD.Murasame, at(4, 2));
    assert.ok(s.unit(ME)!.modifiers.some((m) => m.extraDraws));
  });
});

// ---- Vetruvian ----

test('Wither waits for the opponent of its target to begin a turn', () => {
  scenario([CARD.Wither], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.Wither, at(7, 2)).end();
    assert.ok(s.unit(at(7, 2)));
    s.end();
    assert.equal(s.unit(at(7, 2)), undefined);
  });
});

test('Circle of Fabrication calls one of each obelysk', () => {
  everySeed(4, [CARD.CircleOfFabrication, CARD.SoulburnObelysk, CARD.TrygonObelysk, CARD.SimulacraObelysk], [SQUIRE], (s) => {
    s.play(CARD.CircleOfFabrication, ME);
    assert.deepEqual([CARD.SoulburnObelysk, CARD.TrygonObelysk, CARD.SimulacraObelysk].map((id) => s.units(id).length), [1, 1, 1]);
  });
});

test('Synaptic Arbitrage gives one away for the weaker ones around it', () => {
  scenario([CARD.SynapticArbitrage, TIGER], [SQUIRE, TIGER], (s) => {
    s.play(TIGER, at(1, 2)).move(at(1, 2), at(3, 2)).end().move(THEM, at(6, 2)).play(SQUIRE, at(5, 2)).play(SQUIRE, at(5, 1)).end();
    s.move(at(3, 2), at(4, 1)).play(CARD.SynapticArbitrage, at(4, 1));
    assert.equal(s.unit(at(4, 1))!.owner, 1);
    assert.deepEqual([at(5, 2), at(5, 1), at(6, 2)].map((p) => s.unit(p)!.owner), [0, 0, 1]);
  });
});

test('Metalmeld remakes an artifact that has broken, not one still worn', () => {
  scenario([CARD.Metalmeld, CARD.StaffOfYKir, CARD.PlanarFoundry], [PHOENIX_FIRE], (s) => {
    s.play(CARD.StaffOfYKir, ME).play(CARD.Metalmeld, THEM);
    assert.equal(s.stats(ME), '4/25');
    s.end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end();
    assert.equal(s.stats(ME), '2/16');
    s.play(CARD.PlanarFoundry, ME).play(CARD.Metalmeld, THEM);
    assert.equal(s.stats(ME), '4/16');
  });
});

// ---- Abyssian ----

test('Yielding Depths and Munch count Shadow Creep', () => {
  scenario([CARD.ShadowNova, CARD.YieldingDepths, CARD.Munch], [PHOENIX_FIRE, SQUIRE], (s) => {
    const deck = s.state.players[0].deck.length;
    s.play(CARD.YieldingDepths, ME);
    assert.equal(s.state.players[0].deck.length, deck);
    s.play(CARD.ShadowNova, at(3, 2)).end().play(SQUIRE, at(7, 2)).play(PHOENIX_FIRE, ME).end();
    s.play(CARD.Munch, at(7, 2));
    assert.equal(s.unit(at(7, 2)), undefined);
    assert.equal(s.damageTo(ME), 0);
  });
  scenario([CARD.ShadowNova, CARD.YieldingDepths], [SQUIRE], (s) => {
    s.play(CARD.ShadowNova, at(3, 2)).end(2);
    const deck = s.state.players[0].deck.length;
    s.play(CARD.YieldingDepths, ME);
    assert.equal(s.state.players[0].deck.length, deck - 2);
  });
});

test('Unfathomable Rite fills your hand from the opponent\'s deck', () => {
  scenario([CARD.UnfathomableRite, SQUIRE], [ROCK], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.UnfathomableRite, ME);
    assert.equal(s.handSize(0), 6);
    assert.ok(s.copiesInHand(0, ROCK) >= 2);
    s.end(2).play(ROCK, at(1, 1));
  });
});

test('a stolen minion strikes back twice until its old owner\'s deck changes, or a new card of theirs turns up', () => {
  scenario([CARD.UnfathomableRite], [SQUIRE], (s) => {
    s.play(CARD.UnfathomableRite, ME).play(SQUIRE, at(1, 2)).attack(ME, at(1, 2));
    assert.equal(s.damageTo(ME), 2);
  });
  scenario([CARD.UnfathomableRite], [SQUIRE, CARD.Chirpuka], (s) => {
    s.end().play(CARD.Chirpuka, at(7, 2)).end().play(CARD.UnfathomableRite, ME);
    s.skipUnlessHolding(SQUIRE);
    s.play(SQUIRE, at(1, 2)).attack(ME, at(1, 2)); // Chirpuka drops a new card in front of it
    assert.equal(s.damageTo(ME), 1);
  });
});

test('a stolen structure loses its abilities as its building takes its place', () => {
  scenario([CARD.UnfathomableRite], [CARD.SimulacraObelysk], (s) => {
    s.play(CARD.UnfathomableRite, ME).play(CARD.SimulacraObelysk, at(1, 2));
    const played = Object.values(s.state.cards).filter((c) => c.id === CARD.SimulacraObelysk && c.removed);
    assert.deepEqual(played.map((c) => c.modifiers.length), [0]);
  });
});

test('Demonic Conversion takes a minion and its buff survives being built', () => {
  scenario([CARD.DemonicConversion], [CARD.SimulacraObelysk], (s) => {
    s.play(CARD.DemonicConversion, ME).play(CARD.SimulacraObelysk, at(1, 2)).end(4);
    assert.equal(s.stats(at(1, 2)), '0/8');
  });
  scenario([CARD.DemonicConversion], [ROCK], (s) => {
    const deck = s.state.players[1].deck.length;
    s.play(CARD.DemonicConversion, ME).play(ROCK, at(1, 2)).choose(ME);
    assert.equal(s.stats(at(1, 2)), '3/4');
    assert.equal(s.state.players[1].deck.length, deck - 1);
  });
});

test('Unleash the Evil copies the opponent\'s last minion, ready to act', () => {
  scenario([CARD.UnleashTheEvil, SQUIRE], [ROCK, SQUIRE], (s) => {
    s.play(CARD.UnleashTheEvil, at(1, 2)); // nothing yet
    assert.equal(s.unit(at(1, 2)), undefined);
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.UnleashTheEvil, at(1, 2)).move(at(1, 2), at(6, 2));
  });
});

test('Unleash the Evil on a structure copies what it will build while it stands', () => {
  scenario([CARD.UnleashTheEvil], [CARD.SimulacraObelysk], (s) => {
    s.end().play(CARD.SimulacraObelysk, at(7, 2)).end().play(CARD.UnleashTheEvil, at(1, 2)).end(4);
    assert.ok(s.units(CARD.SimulacraObelysk, 0).length > 0);
  });
});

// ---- Magmar ----

test('Deep Impact, Gargantuan Growth and Bellow', () => {
  scenario([CARD.DeepImpact, CARD.GargantuanGrowth, SQUIRE, CARD.Bellow], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.GargantuanGrowth, at(1, 2)).play(CARD.DeepImpact, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '1/1');
    s.end().move(THEM, at(6, 2)).play(SQUIRE, at(5, 2)).end();
    assert.equal(s.stats(at(1, 2)), '9/9');
    s.move(at(1, 2), at(3, 2)).end(2).move(at(3, 2), at(4, 2)).play(CARD.Bellow, at(4, 2));
    assert.equal(s.stats(at(4, 2)), '20/17');
    s.end();
    assert.ok(!s.canMove(at(5, 2)));
  });
});

test('Mitotic Induction lays an egg of your last minion', () => {
  scenario([CARD.MitoticInduction, SQUIRE], [ROCK], (s) => {
    s.play(CARD.MitoticInduction, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    s.play(SQUIRE, at(1, 1)).play(CARD.MitoticInduction, at(1, 2)).end();
    s.play(ROCK, at(7, 2)).do({ type: 'cancelFollowup' }).end();
    assert.equal(s.unit(at(1, 2))!.id, SQUIRE);
  });
});

test('Extinction Event turns your eggs into Katastrophosauruses that can act', () => {
  scenario([SQUIRE], [CARD.MitoticInduction, SQUIRE, CARD.ExtinctionEvent], (s) => {
    s.end().play(SQUIRE, at(7, 1)).end(2).play(CARD.MitoticInduction, at(6, 1)).play(CARD.ExtinctionEvent, at(6, 1));
    assert.ok(s.units(KATASTROPHOSAURUS).length === 1 && s.canMove(at(6, 1)));
  });
});

// ---- Vanar ----

test('Ice Age walls off the edge of the board', () => {
  scenario([CARD.IceAge, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.IceAge, at(4, 2));
    assert.equal(s.units(524).length, 22);
  });
});

test('Cryonic Potential is for minions that can act no more', () => {
  scenario([CARD.CryonicPotential, SQUIRE], [TIGER], (s) => {
    s.play(SQUIRE, at(1, 2));
    s.play(CARD.CryonicPotential, at(1, 2)); // just arrived
    assert.equal(s.stats(at(1, 2)), '7/10');
    s.end(2);
    assert.ok(!s.isLegal(CARD.CryonicPotential, at(1, 2)));
  });
});

test('Endless Hunt never runs out', () => {
  scenario([CARD.EndlessHunt], [SQUIRE], (s) => {
    const held = s.handSize(0);
    s.play(CARD.EndlessHunt, at(1, 2));
    assert.equal(s.handSize(0), held);
    assert.equal(s.unit(at(1, 2))!.id, 535);
  });
});

test('Permafrost spreads to a neighbour of each stunned minion, even a general', () => {
  everySeed(6, [CARD.Permafrost], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.Permafrost, at(7, 2));
    const stunned = (p: { x: number; y: number }) => s.unit(p)!.modifiers.some((m) => m.type === 'ModifierStunnedVanar');
    assert.ok(stunned(THEM) && stunned(at(7, 2)));
    s.play(CARD.Permafrost, at(7, 2)).end().play(SQUIRE, at(7, 1)).play(SQUIRE, at(6, 2)).end().play(CARD.Permafrost, at(7, 2));
    assert.equal([THEM, at(7, 1), at(6, 2)].filter(stunned).length, 1);
  });
});
