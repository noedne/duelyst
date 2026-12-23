// Bloodborn and Ancient Bonds.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, everySeed, type Scenario, scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const ME = at(0, 2);
const THEM = at(8, 2);

// ---- Spells that also reach a general ----

test('Draining Wave hits your own general as well as the minion', () => {
  scenario([CARD.DrainingWave, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.DrainingWave, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.damageTo(ME), 4);
  });
});

test('Cobra Strike hits the enemy general as well as the minion', () => {
  scenario([CARD.CobraStrike], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.CobraStrike, at(7, 2));
    assert.equal(s.damageTo(at(7, 2)), 3);
    assert.equal(s.damageTo(THEM), 3);
  });
});

test('Ethereal Blades gives your general +2 Attack for the turn too', () => {
  scenario([CARD.EtherealBlades, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.EtherealBlades, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/4');
    assert.equal(s.stats(ME), '4/25');
    s.end(2);
    assert.equal(s.stats(ME), '2/25');
  });
});

test('Aphotic Drain destroys your minion and heals your general', () => {
  scenario([CARD.TectonicSpikes, SQUIRE, CARD.AphoticDrain], [SQUIRE], (s) => {
    s.play(CARD.TectonicSpikes, at(4, 2));
    assert.equal(s.damageTo(ME), 3);
    assert.equal(s.damageTo(THEM), 3);
    s.play(SQUIRE, at(1, 2)).play(CARD.AphoticDrain, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.damageTo(ME), 0);
  });
});

test('Entropic Gaze damages the enemy general and both players draw', () => {
  scenario([CARD.EntropicGaze], [SQUIRE], (s) => {
    const hands = [s.handSize(0), s.handSize(1)];
    s.play(CARD.EntropicGaze, at(4, 2));
    assert.equal(s.damageTo(THEM), 2);
    assert.deepEqual([s.handSize(0), s.handSize(1)], [hands[0]!, hands[1]! + 1]); // one played, one drawn
  });
});

test('Concealing Shroud keeps your general from harm through the opponent\'s turn', () => {
  scenario([CARD.ConcealingShroud], [PHOENIX_FIRE], (s) => {
    s.play(CARD.ConcealingShroud, at(4, 2)).end().play(PHOENIX_FIRE, ME);
    assert.equal(s.damageTo(ME), 0);
    s.end().end().play(PHOENIX_FIRE, ME);
    assert.equal(s.damageTo(ME), 3);
  });
});

test('Obscuring Blow can give your general Backstab', () => {
  scenario([CARD.ObscuringBlow], [SQUIRE], (s) => {
    s.play(CARD.ObscuringBlow, ME);
    assert.ok(s.unit(ME)!.modifiers.some((m) => m.type === 'ModifierBackstab'));
  });
});

// ---- Spells on minions ----

test('Necrotic Sphere turns the minions next to your general into Wraithlings, before a Rebirth can take the tile', () => {
  scenario([CARD.NecroticSphere, SQUIRE, CARD.Rex], [SQUIRE], (s) => {
    s.play(CARD.Rex, at(1, 2)).play(SQUIRE, at(1, 1)).play(SQUIRE, at(2, 2)).play(CARD.NecroticSphere, at(4, 2));
    assert.equal(s.unit(at(1, 1))?.id, CARD.Wraithling);
    assert.equal(s.unit(at(1, 2))?.id, CARD.Wraithling);
    assert.equal(s.units(CARD.ChrysalisEgg).length, 0);
    assert.equal(s.unit(at(2, 2))?.id, SQUIRE);
  });
});

test('Azure Horn Shaman\'s Dying Wish passes over the Wraithling Necrotic Sphere leaves on its tile', () => {
  scenario([CARD.NecroticSphere, SQUIRE, CARD.AzureHornShaman], [SQUIRE], (s) => {
    s.play(CARD.AzureHornShaman, at(1, 2)).play(SQUIRE, at(2, 2)).play(CARD.NecroticSphere, at(4, 2));
    assert.equal(s.stats(at(1, 2)), '1/1');
    assert.equal(s.stats(at(2, 2)), '1/8');
  });
});

test('Punish can only aim at a damaged minion', () => {
  scenario([CARD.Punish, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2));
    assert.ok(!s.isLegal(CARD.Punish, at(1, 2)));
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.ok(s.isLegal(CARD.Punish, at(1, 2)));
    s.play(CARD.Punish, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});

test('Enfeeble makes every minion 1/1, healing it', () => {
  scenario([CARD.Enfeeble, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).play(CARD.Enfeeble, at(4, 2));
    assert.equal(s.stats(at(1, 2)), '1/1');
    assert.equal(s.damageTo(at(1, 2)), 0);
    assert.equal(s.stats(ME), '2/25');
  });
});

test('Mana Deathgrip gives the caster a mana crystal if the minion dies', () => {
  scenario([CARD.ManaDeathgrip, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(PHOENIX_FIRE, at(7, 2)).play(CARD.ManaDeathgrip, at(7, 2));
    assert.equal(s.unit(at(7, 2)), undefined);
    assert.ok(s.lastEvents().some((e) => e.type === 'BonusManaCoreAction'));
  });
});

// ---- Spells with a twist ----

test('Life Coil adds the health a minion has left, and keeps it through a cancelled choice', () => {
  scenario([CARD.LifeCoil, SQUIRE, PHOENIX_FIRE, CARD.BloodtearAlchemist], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).play(CARD.LifeCoil, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '1/2');
    s.play(CARD.BloodtearAlchemist, at(1, 1)).do({ type: 'cancelFollowup' });
    assert.equal(s.stats(at(1, 2)), '1/2');
    s.play(CARD.LifeCoil, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

test('Stone to Spears lets an obelysk move and attack until the turn ends', () => {
  scenario([CARD.StoneToSpears, CARD.EtherealObelysk], [SQUIRE], (s) => {
    s.play(CARD.EtherealObelysk, at(1, 2)).end(2);
    assert.ok(!s.canMove(at(1, 2)));
    s.play(CARD.StoneToSpears, at(1, 2));
    assert.ok(s.canMove(at(1, 2)));
    assert.equal(s.stats(at(1, 2)).split('/')[0], '3');
    s.end(2);
    assert.ok(!s.canMove(at(1, 2)));
    assert.equal(s.stats(at(1, 2)).split('/')[0], '0');
  });
});

test('Blood Echoes brings your minions back on random tiles as the turn ends', () => {
  scenario([CARD.BloodEchoes, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 1)).play(CARD.BloodEchoes, at(4, 2));
    assert.equal(s.units(SQUIRE, 0).length, 0);
    s.end();
    assert.equal(s.units(SQUIRE, 0).length, 2);
  });
});

test('Joseki swaps a random card of each deck into the other player\'s hand, for them to play', () => {
  scenario([CARD.Joseki], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Joseki, at(4, 2));
    assert.equal(s.copiesInHand(0, PHOENIX_FIRE), 1);
    assert.equal(s.copiesInHand(1, CARD.Joseki) > 0, true);
    s.play(PHOENIX_FIRE, THEM);
    assert.equal(s.damageTo(THEM), 3);
  });
});

test('an obelysk that Joseki moves to your hand keeps its abilities working on the way', () => {
  scenario([CARD.Joseki], [CARD.EtherealObelysk], (s) => {
    s.play(CARD.Joseki, at(4, 2));
    assert.equal(s.copiesInHand(0, CARD.EtherealObelysk), 1);
  });
});

// ---- Copies of your general ----

test('Valknu\'s Seal hatches into a copy of your general, with the health it has left', () => {
  scenario([CARD.ValknusSeal, CARD.TectonicSpikes, CARD.BloodtearAlchemist], [SQUIRE], (s) => {
    s.play(CARD.TectonicSpikes, at(4, 2)).play(CARD.ValknusSeal, at(1, 2)).end(2);
    assert.equal(s.unit(at(1, 2))?.id, CARD.SpiritOfValknu);
    assert.equal(s.stats(at(1, 2)), '2/22');
    s.play(CARD.BloodtearAlchemist, at(1, 1)).do({ type: 'cancelFollowup' });
    assert.equal(s.stats(at(1, 2)), '2/22');
  });
});

test('Spirit of Valknu copies your general\'s artifact, which can\'t break but can be dispelled', () => {
  scenario([CARD.ValknusSeal, CARD.SunstoneBracers, CARD.EphemeralShroud], [SQUIRE], (s) => {
    s.play(CARD.SunstoneBracers, ME).play(CARD.ValknusSeal, at(1, 2)).end(2);
    assert.equal(s.stats(at(1, 2)).split('/')[0], '3');
    assert.ok(s.unit(at(1, 2))!.modifiers.every((m) => m.durability === undefined));
    s.play(CARD.EphemeralShroud, at(1, 1)).choose(at(1, 2));
    assert.equal(s.stats(at(1, 2)).split('/')[0], '2');
  });
});

// ---- Blood Surge: when you cast your Bloodbound Spell ----
// Argeon's is Roar, on a friendly minion near him, ready on the third turn.

test('Whiplash damages the enemy general when you cast your Bloodbound Spell, not another spell', () => {
  scenario([CARD.Whiplash, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Whiplash, at(1, 2)).play(PHOENIX_FIRE, THEM);
    assert.equal(s.damageTo(THEM), 3);
    s.end(4).spell(at(1, 2));
    assert.equal(s.damageTo(THEM), 5);
  });
});

test('Scintilla heals your general and Meltdown hits the only enemy, the general', () => {
  scenario([CARD.TectonicSpikes, CARD.Scintilla, CARD.Meltdown], [SQUIRE], (s) => {
    s.play(CARD.TectonicSpikes, at(4, 2)).play(CARD.Scintilla, at(1, 2)).end(2).play(CARD.Meltdown, at(1, 1));
    s.end(2).spell(at(1, 2));
    assert.equal(s.damageTo(ME), 0);
    assert.equal(s.damageTo(THEM), 9);
  });
});

test('Thraex gives itself and the other friendly minions +1 Attack', () => {
  scenario([CARD.Thraex, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Thraex, at(1, 2)).play(SQUIRE, at(1, 1)).end().play(SQUIRE, at(7, 2)).end().end(2).spell(at(1, 1));
    assert.equal(s.stats(at(1, 1)), '4/4'); // Roar's +2 too
    assert.equal(s.stats(at(1, 2)), '3/4');
    assert.equal(s.stats(at(7, 2)), '1/4');
  });
});

test('Furiosa gives your Wraithlings +1/+1 and nothing else', () => {
  scenario([CARD.Furiosa, CARD.WraithlingSwarm], [SQUIRE], (s) => {
    s.play(CARD.Furiosa, at(1, 2)).play(CARD.WraithlingSwarm, at(2, 2)).choose(at(2, 1)).choose(at(3, 1));
    s.end(4).spell(at(1, 2));
    assert.deepEqual(s.units(CARD.Wraithling, 0).map((u) => s.stats(u)), ['2/2', '2/2', '2/2']);
    assert.equal(s.stats(at(1, 2)), '3/2'); // 1/2 and Roar's +2
  });
});

test('Drogon doubles your general\'s Attack and Zephyr gives it Frenzy, for the turn', () => {
  scenario([CARD.Drogon, CARD.Zephyr], [SQUIRE], (s) => {
    s.play(CARD.Drogon, at(1, 2)).play(CARD.Zephyr, at(1, 1)).end(4).spell(at(1, 2));
    assert.equal(s.stats(ME), '4/25');
    assert.ok(s.unit(ME)!.modifiers.some((m) => m.type === 'ModifierFrenzy'));
    s.end(2);
    assert.equal(s.stats(ME), '2/25');
  });
});

test('Twilight Fox puts the enemy general behind yours', () => {
  scenario([CARD.TwilightFox], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).play(CARD.TwilightFox, at(3, 2)).end(4).spell(at(3, 2));
    assert.equal(s.unit(at(1, 2))?.id, CARD.KaleosXaan);
  });
});

test('Myriad summons one of Vanar\'s walls next to itself', () => {
  scenario([CARD.Myriad], [SQUIRE], (s) => {
    s.play(CARD.Myriad, at(1, 2)).end(4).spell(at(1, 2));
    // The last is Frost Bomb in the original's code.
    const walls = [CARD.BlazingSpinesUnit, CARD.BonechillBarrierUnit, CARD.GravityWellUnit, CARD.LuminousChargeUnit];
    assert.equal(walls.flatMap((id) => s.units(id, 0)).length, 1);
  });
});

test('Thraex buffs the wall Myriad has only queued to summon', () => {
  scenario([CARD.Myriad, CARD.Thraex], [SQUIRE], (s) => {
    s.play(CARD.Myriad, at(1, 2)).play(CARD.Thraex, at(1, 1)).end(4).spell(at(1, 2));
    const walls = [CARD.BlazingSpinesUnit, CARD.BonechillBarrierUnit, CARD.GravityWellUnit, CARD.LuminousChargeUnit];
    const [wall] = walls.flatMap((id) => s.units(id, 0));
    assert.ok(wall!.modifiers.some((m) => m.buffs?.atk === 1));
  });
});

// ---- The Bloodbound Spell changed, refreshed or made cheaper ----

const spellNow = (s: Scenario, player: 0 | 1 = 0) => s.state.cards[s.state.players[player].spell!]!.id;
const mana = (s: Scenario) => s.state.players[0].mana;

test('Sunbreaker\'s Tempest outranks Geomancer\'s Phoenix Fire, until Sunbreaker is dispelled', () => {
  scenario([CARD.Geomancer, CARD.Sunbreaker, CARD.EphemeralShroud], [SQUIRE], (s) => {
    s.play(CARD.Geomancer, at(1, 2));
    assert.equal(spellNow(s), CARD.PhoenixFire20248);
    s.play(CARD.Sunbreaker, at(1, 1));
    assert.equal(spellNow(s), CARD.Tempest20247);
    s.end(2).play(CARD.EphemeralShroud, at(2, 1)).choose(at(1, 1));
    assert.equal(spellNow(s), CARD.PhoenixFire20248);
  });
});

test('When Grandmaster Zir takes over, two Sunbreakers\' Tempest moves to Zir', () => {
  // Each change of hands makes the spell again. The original asks Zir, the general by then.
  scenario([PHOENIX_FIRE], [CARD.Sunbreaker, CARD.Sunbreaker, CARD.GrandmasterZir], (s) => {
    const fire = (times: number) => { for (let i = 0; i < times; i++) s.play(PHOENIX_FIRE, THEM); };
    fire(4); // 12
    s.end().play(CARD.Sunbreaker, at(7, 1)).play(CARD.Sunbreaker, at(7, 3)).end();
    fire(2); // 18
    s.end().play(CARD.GrandmasterZir, at(8, 1)).end();
    fire(1); // 21
    s.end(2);
    fire(1); // 24
    s.end(2);
    fire(1);
    assert.equal(s.unit(THEM), undefined);
    assert.ok(s.unit(at(8, 1))!.general);
    assert.equal(spellNow(s, 1), CARD.Tempest20247);
  });
});

test('Cryptographer readies your Bloodbound Spell again', () => {
  scenario([CARD.Geomancer, CARD.Cryptographer], [SQUIRE], (s) => {
    s.play(CARD.Geomancer, at(1, 2)).end(4).spell(THEM).play(CARD.Cryptographer, at(1, 1)).spell(THEM);
    assert.equal(s.damageTo(THEM), 6);
  });
});

test('Sanguinar makes your Bloodbound Spell free, and Ghost Seraphim takes 5 off one spell a turn', () => {
  scenario([CARD.Sanguinar, CARD.GhostSeraphim, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Sanguinar, at(1, 2)).end(4);
    const before = mana(s);
    s.spell(at(1, 2));
    assert.equal(mana(s), before);
    s.end(2).play(CARD.GhostSeraphim, at(1, 1)).end(2);
    const start = mana(s);
    s.play(PHOENIX_FIRE, THEM);
    assert.equal(mana(s), start);
    s.play(PHOENIX_FIRE, THEM);
    assert.equal(mana(s), start - 2);
  });
});

test('Incinera lets your general move 2 more', () => {
  scenario([CARD.Incinera], [SQUIRE], (s) => {
    s.play(CARD.Incinera, at(1, 1)).end(2).move(ME, at(4, 2));
    assert.equal(s.unit(at(4, 2))?.id, CARD.ArgeonHighmayne);
  });
});

// ---- Bond, and Ghoulie, who belongs to every tribe ----

test('Warblade bonds with Ghoulie and gives your other minions +1/+1', () => {
  scenario([CARD.Ghoulie, CARD.Warblade, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Ghoulie, at(1, 1)).play(SQUIRE, at(1, 3)).play(CARD.Warblade, at(1, 2));
    assert.equal(s.stats(at(1, 1)), '4/5');
    assert.equal(s.stats(at(1, 3)), '2/5');
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

test('Warblade alone, with no other Golem, does nothing', () => {
  scenario([CARD.Warblade, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 3)).play(CARD.Warblade, at(1, 2));
    assert.equal(s.stats(at(1, 3)), '1/4');
  });
});

test('Nightshroud counts Ghoulie as an Arcanyst, and Ragebinder heals your general', () => {
  scenario([CARD.TectonicSpikes, CARD.Ghoulie, CARD.Nightshroud, CARD.Ragebinder], [SQUIRE], (s) => {
    s.play(CARD.TectonicSpikes, at(4, 2)).play(CARD.Ghoulie, at(1, 1)).end(2).play(CARD.Nightshroud, at(1, 2)).play(CARD.Ragebinder, at(1, 3));
    assert.equal(s.damageTo(ME), 0); // 3, healed 1 and then 3
    assert.equal(s.damageTo(THEM), 3 + 1);
  });
});

test('Trinity Wing gives its three Lessons', () => {
  scenario([CARD.Ghoulie, CARD.TrinityWing], [SQUIRE], (s) => {
    s.play(CARD.Ghoulie, at(1, 1)).play(CARD.TrinityWing, at(1, 2));
    for (const id of [CARD.LessonOfPower, CARD.LessonOfCourage, CARD.LessonOfWisdom]) assert.equal(s.copiesInHand(0, id), 1);
  });
});

test('Dreamshaper draws two', () => {
  scenario([CARD.Ghoulie, CARD.Dreamshaper], [SQUIRE], (s) => {
    s.play(CARD.Ghoulie, at(1, 1));
    const before = s.handSize(0);
    s.play(CARD.Dreamshaper, at(1, 2));
    assert.equal(s.handSize(0), before - 1 + 2);
  });
});

test('Kindred Hunter summons a Night Howler beside itself, without planning with an earlier one', () => {
  everySeed(6, [CARD.Ghoulie, CARD.KindredHunter, CARD.KindredHunter], [SQUIRE], (s) => {
    s.play(CARD.Ghoulie, at(1, 1)).play(CARD.KindredHunter, at(2, 2)).end(2);
    s.play(CARD.KindredHunter, [at(1, 3), at(0, 3), at(0, 1)].find((p) => !s.unit(p))!);
    assert.equal(s.units(CARD.NightHowler, 0).length, 2);
  });
});

test('nor with one played before it that was dealt after it', () => {
  // Only cards dealt later would be planned with, so the last one held has to be played first.
  everySeed(20, [CARD.Ghoulie, CARD.KindredHunter, CARD.KindredHunter], [SQUIRE], (s) => {
    const hunters = s.state.players[0].hand.flatMap((i, hand) => (i !== null && s.state.cards[i]!.id === CARD.KindredHunter ? [{ i, hand }] : []))
      .sort((a, b) => a.i - b.i);
    if (hunters.length < 2) s.skip();
    s.play(CARD.Ghoulie, at(1, 1)).do({ type: 'play', hand: hunters.at(-1)!.hand, at: at(2, 2) }).end(2);
    s.do({ type: 'play', hand: hunters[0]!.hand, at: [at(1, 3), at(0, 3), at(0, 1)].find((p) => !s.unit(p))! });
    assert.equal(s.units(CARD.NightHowler, 0).length, 2);
  });
});

test('Boulder Breacher stops every enemy striking back this turn', () => {
  scenario([CARD.Ghoulie, CARD.BoulderBreacher], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.Ghoulie, at(1, 1)).play(CARD.BoulderBreacher, at(1, 2));
    for (const p of [at(7, 2), THEM]) assert.ok(s.unit(p)!.modifiers.some((m) => m.type === 'ModifierCannotStrikeback'));
    s.end(2);
    assert.ok(!s.unit(THEM)!.modifiers.some((m) => m.type === 'ModifierCannotStrikeback'));
  });
});

test('Ghoulie is a Golem to Golem Vanquisher, until it is dispelled', () => {
  scenario([CARD.GolemVanquisher, CARD.Ghoulie, CARD.EphemeralShroud], [SQUIRE], (s) => {
    s.play(CARD.GolemVanquisher, at(1, 2)).play(CARD.Ghoulie, at(1, 1));
    assert.ok(s.unit(at(1, 1))!.modifiers.some((m) => m.type === 'ModifierProvoke' && m.active));
    s.play(CARD.EphemeralShroud, at(2, 1)).choose(at(1, 1));
    assert.ok(!s.unit(at(1, 1))!.modifiers.some((m) => m.type === 'ModifierProvoke'));
  });
});

test('A copy of Trinity Wing gives the Lessons again, even after a cancelled choice', () => {
  for (const cancel of [false, true]) {
    scenario([CARD.Ghoulie, CARD.MirageMaster], [CARD.Ghoulie, CARD.TrinityWing], (s) => {
      s.end().play(CARD.Ghoulie, at(7, 1)).play(CARD.TrinityWing, at(7, 2)).end();
      if (cancel) s.play(CARD.MirageMaster, at(1, 2)).do({ type: 'cancelFollowup' });
      s.play(CARD.Ghoulie, at(1, 1)).play(CARD.MirageMaster, at(1, 2)).choose(at(7, 2));
      assert.equal(s.copiesInHand(0, CARD.LessonOfPower), 1);
    });
  }
});

test('Ghoulie is a Dervish to Scion\'s Third Wish, a Vespyr to Borean Bear and a Battle Pet to Calculator', () => {
  scenario([CARD.Ghoulie, CARD.ScionsThirdWish, CARD.BoreanBear, CARD.Calculator], [SQUIRE], (s) => {
    s.play(CARD.BoreanBear, at(1, 2)).play(CARD.Ghoulie, at(1, 1));
    assert.equal(s.stats(at(1, 2)), '2/3');
    s.skipUnlessHolding(CARD.ScionsThirdWish);
    assert.ok(s.isLegal(CARD.ScionsThirdWish, at(1, 1)));
    s.end(2);
    const ghoulies = s.copiesInHand(0, CARD.Ghoulie);
    s.play(CARD.Calculator, at(1, 3));
    assert.equal(s.stats(at(1, 3)), `${1 + 3 * ghoulies}/${1 + 4 * ghoulies}`);
  });
});

test('A copy of Nightshroud carrying Lionheart Blessing draws for the damage its Bond deals', () => {
  scenario([CARD.Ghoulie, CARD.MirageMaster], [CARD.Ghoulie, CARD.Nightshroud, CARD.LionheartBlessing], (s) => {
    s.end().play(CARD.Ghoulie, at(7, 1)).play(CARD.Nightshroud, at(7, 2)).play(CARD.LionheartBlessing, at(7, 2)).end();
    s.play(CARD.Ghoulie, at(1, 1));
    const before = s.handSize(0);
    s.play(CARD.MirageMaster, at(1, 2)).choose(at(7, 2));
    assert.equal(s.unit(at(1, 2))?.id, CARD.Nightshroud);
    assert.equal(s.handSize(0), before - 1 + 1);
  });
});

// ---- Tribes, damage, kills and spells ----

test('Sol Pontiff gives your Golems +2 Attack only while beside your general', () => {
  scenario([CARD.SolPontiff, CARD.Ghoulie, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.SolPontiff, at(1, 2)).play(CARD.Ghoulie, at(1, 3)).play(SQUIRE, at(1, 1));
    assert.equal(s.stats(at(1, 2)), '3/4');
    assert.equal(s.stats(at(1, 3)), '5/4');
    assert.equal(s.stats(at(1, 1)), '1/4');
    s.end(2).move(at(1, 2), at(3, 2));
    assert.equal(s.stats(at(3, 2)), '1/4');
    assert.equal(s.stats(at(1, 3)), '3/4');
  });
});

test('Feralu gives +1/+1 to your other minions that have a tribe, Ghoulie included', () => {
  scenario([CARD.Feralu, CARD.Ghoulie, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Feralu, at(1, 2)).play(CARD.Ghoulie, at(1, 3));
    assert.equal(s.stats(at(1, 2)), '4/3');
    assert.equal(s.stats(at(1, 3)), '4/5');
    s.end(2).play(SQUIRE, at(1, 1));
    assert.equal(s.stats(at(1, 1)), '1/4');
  });
});

test('Kindling gives itself and your Arcanysts +1 Attack for each spell, and Circulus makes an Illusion', () => {
  scenario([CARD.Kindling, CARD.Circulus, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Kindling, at(1, 2)).play(CARD.Circulus, at(1, 1));
    const illusions = s.copiesInHand(0, CARD.Illusion);
    s.play(PHOENIX_FIRE, THEM);
    assert.equal(s.stats(at(1, 2)), '4/5');
    assert.equal(s.stats(at(1, 1)), '2/1');
    assert.equal(s.copiesInHand(0, CARD.Illusion), illusions + 1);
  });
});

test('Rancour gains as much Attack as your general takes damage', () => {
  scenario([CARD.Rancour, CARD.Tempest], [SQUIRE], (s) => {
    s.play(CARD.Rancour, at(1, 2)).play(CARD.Tempest, ME);
    assert.equal(s.stats(at(1, 2)), '3/1');
  });
});

test('Sleet Dasher can act again after it kills an enemy', () => {
  scenario([CARD.SleetDasher, PHOENIX_FIRE], [CARD.Ghoulie], (s) => {
    s.end().play(CARD.Ghoulie, at(7, 2)).end().play(CARD.SleetDasher, at(1, 2));
    s.end(2).move(at(1, 2), at(3, 2)).end(2).move(at(3, 2), at(5, 2)).end(2).move(at(5, 2), at(6, 2)).play(PHOENIX_FIRE, at(7, 2)).attack(at(6, 2), at(7, 2));
    assert.equal(s.unit(at(7, 2)), undefined);
    assert.equal(s.unit(at(6, 2))!.exhausted, false);
  });
});

test('Nocturne makes a Wraithling with each Shadow Creep and creep under each Wraithling, even two of it', () => {
  scenario([CARD.Nocturne, CARD.Nocturne, CARD.ShadowNova], [SQUIRE], (s) => {
    s.end(2).play(CARD.Nocturne, at(1, 2)).play(CARD.Nocturne, at(1, 1)).play(CARD.ShadowNova, at(4, 0));
    assert.equal(s.units(CARD.Wraithling, 0).length, 4);
  });
});

test('Nocturne ignores Shadow Creep the opponent makes', () => {
  scenario([CARD.Nocturne], [CARD.ShadowNova], (s) => {
    s.play(CARD.Nocturne, at(1, 2)).end().play(CARD.ShadowNova, at(1, 0));
    assert.ok(s.tile(at(1, 0)));
    assert.equal(s.units(CARD.Wraithling).length, 0);
  });
});

// ---- Golems, and more Opening Gambits ----

test('Juggernaut lays an Egg holding a random Golem beside itself for each point of damage it takes', () => {
  scenario([CARD.Juggernaut, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Juggernaut, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2));
    const eggs = s.units(CARD.ChrysalisEgg, 0);
    assert.equal(eggs.length, 3);
    assert.ok(eggs.every((egg) => egg.modifiers.some((m) => m.type === 'ModifierEgg')));
  });
});

test('Wind Striker equips your general with Staff of Y\'Kir', () => {
  scenario([CARD.WindStriker], [SQUIRE], (s) => {
    s.play(CARD.WindStriker, at(1, 2));
    assert.ok(s.unit(ME)!.modifiers.some((m) => m.durability !== undefined));
  });
});

test('Sirocco summons a Skyrock Golem for each other Golem you have played from your hand, Ghoulie included', () => {
  scenario([CARD.Ghoulie, CARD.SolPontiff, CARD.Sirocco, SQUIRE], [CARD.GolemVanquisher], (s) => {
    s.play(CARD.Ghoulie, at(1, 2)).play(CARD.SolPontiff, at(1, 1)).play(SQUIRE, at(0, 1)).end().play(CARD.GolemVanquisher, at(7, 2)).end().play(CARD.Sirocco, at(1, 3));
    assert.equal(s.units(CARD.SkyrockGolem, 0).length, 2);
  });
});

test('Lavaslasher fights an enemy minion beside it', () => {
  scenario([CARD.Lavaslasher], [CARD.IroncliffeGuardian], (s) => {
    s.end().play(CARD.IroncliffeGuardian, at(2, 2)).end().play(CARD.Lavaslasher, at(1, 2)).choose(at(2, 2));
    assert.equal(s.damageTo(at(2, 2)), 4);
    assert.equal(s.damageTo(at(1, 2)), 3);
  });
});

test('EMP dispels every other unit and takes away every artifact, but leaves the mana springs', () => {
  scenario([CARD.WindStriker, CARD.EMP], [CARD.IroncliffeGuardian], (s) => {
    s.end().play(CARD.IroncliffeGuardian, at(2, 2)).end().play(CARD.WindStriker, at(1, 2)).end(2).play(CARD.EMP, at(1, 1));
    assert.ok(!s.unit(ME)!.modifiers.some((m) => m.durability !== undefined));
    assert.ok(!s.unit(at(2, 2))!.modifiers.some((m) => m.type === 'ModifierProvoke' && m.active));
    assert.ok(!s.unit(at(1, 2))!.modifiers.some((m) => m.type === 'ModifierFlying' && m.active));
    assert.ok(s.tile(at(4, 0))!.modifiers.some((m) => m.type === 'ModifierCollectableBonusMana'));
  });
});

test('Celebrant\'s Mana Spring belongs to nobody', () => {
  scenario([CARD.Celebrant], [SQUIRE], (s) => {
    s.play(CARD.Celebrant, at(1, 2)).choose(at(2, 2));
    assert.equal(s.tile(at(2, 2))!.owner, null);
  });
});

test('Horror Burster turns one of your minions into a Horror when it dies', () => {
  scenario([CARD.HorrorBurster, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.HorrorBurster, at(1, 2)).play(SQUIRE, at(1, 1)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 1))?.id, CARD.Horror);
  });
});

test('Death Knell brings back your dead Arcanysts beside it', () => {
  scenario([CARD.Circulus, PHOENIX_FIRE, CARD.DeathKnell], [SQUIRE], (s) => {
    s.play(CARD.Circulus, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).end(2).play(CARD.DeathKnell, at(1, 1));
    assert.equal(s.units(CARD.Circulus, 0).length, 1);
  });
});

test('Death Knell brings back those that died in one turn in the order they died', () => {
  const { Kindling, OwlbeastSage } = CARD;
  scenario([Kindling, OwlbeastSage, PHOENIX_FIRE, CARD.DeathKnell], [SQUIRE], (s) => {
    s.play(Kindling, at(1, 2)).play(OwlbeastSage, at(1, 3)).end(2);
    s.play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 3)).end(2).play(CARD.DeathKnell, at(1, 1));
    const back = s.state.board.map((i) => s.state.cards[i]!.id).filter((id) => id === Kindling || id === OwlbeastSage);
    assert.deepEqual(back, [Kindling, OwlbeastSage]);
  });
});

test('Loreweaver copies each spell you draw', () => {
  everySeed(6, [CARD.Loreweaver, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.skipUnlessHolding(CARD.Loreweaver);
    s.play(CARD.Loreweaver, at(1, 2));
    const [cards, spells] = [s.handSize(0), s.copiesInHand(0, PHOENIX_FIRE)];
    s.end();
    const drawn = s.handSize(0) - cards;
    assert.equal(s.copiesInHand(0, PHOENIX_FIRE) - spells, drawn === 2 ? 2 : 0);
  });
});

test('Loreweaver leaves the spells the opponent draws alone', () => {
  scenario([CARD.Loreweaver, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Loreweaver, at(1, 2)).end(2);
    assert.equal(s.copiesInHand(0, PHOENIX_FIRE), 0);
  });
});

test('Inner Focus readies a unit Kindling buffs past 3 Attack as it is cast', () => {
  scenario([CARD.Kindling, CARD.InnerFocus], [SQUIRE], (s) => {
    s.play(CARD.Kindling, at(1, 2)).play(CARD.InnerFocus, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '4/5');
    assert.equal(s.unit(at(1, 2))!.exhausted, false);
  });
});

// ---- Artifacts ----

test('Gold Vitriol hurts an enemy whenever you heal', () => {
  scenario([CARD.GoldVitriol, PHOENIX_FIRE, CARD.HealingMystic], [SQUIRE], (s) => {
    s.play(CARD.GoldVitriol, ME).play(PHOENIX_FIRE, ME).play(CARD.HealingMystic, at(1, 2)).choose(ME);
    assert.equal(s.damageTo(THEM), 2);
  });
});

test('Godhammer makes your minions grow, but not your general', () => {
  scenario([CARD.Godhammer, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Godhammer, ME).play(SQUIRE, at(1, 2)).end(2);
    assert.equal(s.stats(at(1, 2)), '2/5');
    assert.equal(s.stats(ME), '2/25'); // the aura includes its own card, but leaves out generals
  });
});

test('Thunderclap summons a copy of what your general kills', () => {
  scenario([CARD.Thunderclap, PHOENIX_FIRE], [CARD.IroncliffeGuardian, SQUIRE], (s) => {
    s.end().play(CARD.IroncliffeGuardian, at(2, 1)).play(SQUIRE, at(1, 1)).end();
    s.play(CARD.Thunderclap, ME).play(PHOENIX_FIRE, at(1, 1)).attack(ME, at(1, 1));
    assert.equal(s.units(SQUIRE, 0).length, 1);
  });
});

test('Bangle of Blinding Strike lets your general move twice', () => {
  scenario([CARD.BangleOfBlindingStrike], [SQUIRE], (s) => {
    s.play(CARD.BangleOfBlindingStrike, ME).move(ME, at(1, 2)).move(at(1, 2), at(3, 2));
    assert.equal(s.unit(at(3, 2))?.general, true);
  });
});

// The stun lands before the gauntlet looks, but after the strikeback was decided.
test('Iceshatter Gauntlet kills a minion Winterblade stuns in the same attack, which still strikes back', () => {
  scenario([CARD.Winterblade, CARD.IceshatterGauntlet], [CARD.IroncliffeGuardian], (s) => {
    s.end().play(CARD.IroncliffeGuardian, at(1, 2)).end();
    s.play(CARD.Winterblade, ME).play(CARD.IceshatterGauntlet, ME).attack(ME, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.damageTo(ME), 3);
  });
});

test('Iceshatter Gauntlet kills a minion that was already stunned, and it can\'t strike back', () => {
  scenario([CARD.BangleOfBlindingStrike, CARD.Winterblade, CARD.IceshatterGauntlet], [CARD.IroncliffeGuardian], (s) => {
    s.end().play(CARD.IroncliffeGuardian, at(1, 2)).end();
    s.play(CARD.BangleOfBlindingStrike, ME).play(CARD.Winterblade, ME).attack(ME, at(1, 2));
    s.play(CARD.IceshatterGauntlet, ME).attack(ME, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.damageTo(ME), 3);
  });
});

test('Thunderclap\'s copy of an egg hatches into the same thing', () => {
  scenario([CARD.Thunderclap, PHOENIX_FIRE], [CARD.IroncliffeGuardian, CARD.YoungSilithar], (s) => {
    s.end().play(CARD.IroncliffeGuardian, at(2, 1)).play(CARD.YoungSilithar, at(1, 1)).end();
    s.play(CARD.Thunderclap, ME).play(PHOENIX_FIRE, at(1, 1)).attack(ME, at(1, 1));
    const [copy] = s.units(CARD.ChrysalisEgg, 0);
    assert.equal(copy?.modifiers.find((m) => m.type === 'ModifierEgg')?.summon, CARD.YoungSilithar);
  });
});

test('Iceshatter Gauntlet leaves a stunned general alone', () => {
  scenario([CARD.IceshatterGauntlet, CARD.BeamShock], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).end(2).move(at(2, 2), at(4, 2)).end(2).move(at(4, 2), at(6, 2)).end(2).move(at(6, 2), at(7, 2));
    s.play(CARD.IceshatterGauntlet, at(7, 2)).play(CARD.BeamShock, THEM).attack(at(7, 2), THEM);
    assert.equal(s.damageTo(THEM), 2);
  });
});

const releaserWithDeadSquire = (s: Scenario) => {
  s.play(CARD.TheReleaser, ME).play(SQUIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).play(CARD.Tempest, at(4, 2));
  assert.equal(s.unit(at(1, 2)), undefined);
};

test('The Releaser brings back a dead minion when an EMP takes it away', () => {
  scenario([CARD.TheReleaser, SQUIRE, PHOENIX_FIRE, CARD.Tempest], [CARD.EMP], (s) => {
    releaserWithDeadSquire(s);
    s.end().play(CARD.EMP, at(7, 2));
    assert.equal(s.units(SQUIRE, 0).length, 1);
  });
});

const wearsReleaser = (s: Scenario) => s.unit(ME)!.modifiers.some((m) => m.type === 'ModifierOnRemoveSpawnRandomDeadEntity');

test('The Releaser uses up random draws when a choice is cancelled, and stays', () => {
  everySeed(10, [CARD.TheReleaser, SQUIRE, PHOENIX_FIRE, CARD.Tempest, CARD.HealingMystic], [SQUIRE], (s) => {
    releaserWithDeadSquire(s);
    s.play(CARD.HealingMystic, at(1, 2)).do({ type: 'cancelFollowup' });
    assert.ok(wearsReleaser(s));
    s.end(2);
  });
});

test('The Releaser uses up random draws when the turn ends during a choice', () => {
  everySeed(10, [CARD.TheReleaser, SQUIRE, PHOENIX_FIRE, CARD.Tempest, CARD.HealingMystic], [SQUIRE], (s) => {
    releaserWithDeadSquire(s);
    s.play(CARD.HealingMystic, at(1, 2)).end();
    assert.ok(wearsReleaser(s));
    s.end();
  });
});

test('The Releaser uses up a random draw when the game ends', () => {
  scenario([CARD.TheReleaser, PHOENIX_FIRE, PHOENIX_FIRE, CARD.SpiralTechnique], [SQUIRE], (s) => {
    s.play(CARD.TheReleaser, ME).play(PHOENIX_FIRE, THEM).play(PHOENIX_FIRE, THEM).play(PHOENIX_FIRE, THEM).end(2);
    s.play(CARD.SpiralTechnique, THEM).end(2).play(CARD.SpiralTechnique, THEM);
    assert.equal(s.state.status, 'over');
  });
});

// The current player's cards are thrown away first, and a unit thrown away no longer takes up a tile.
test('The Releaser counts a tile as free if the unit on it was thrown away first', () => {
  scenario([CARD.IroncliffeGuardian, CARD.HealingMystic], [CARD.TheReleaser, SQUIRE], (s) => {
    s.play(CARD.IroncliffeGuardian, at(7, 2)).end().play(CARD.TheReleaser, THEM).end();
    s.play(CARD.HealingMystic, at(1, 2)).do({ type: 'cancelFollowup' });
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});

test('The Releaser counts a tile as taken if the unit on it is thrown away later', () => {
  scenario([CARD.IroncliffeGuardian, SQUIRE], [CARD.TheReleaser, CARD.HealingMystic], (s) => {
    s.play(CARD.IroncliffeGuardian, at(7, 2)).end();
    s.play(CARD.TheReleaser, THEM).play(CARD.HealingMystic, at(8, 1)).do({ type: 'cancelFollowup' });
    assert.equal(s.unit(at(8, 1)), undefined);
  });
});

// The creep hurts their general as my turn ends, breaking the artifact while their Squire, dead
// this turn, is counted twice.
test('The Releaser counts the dead of a turn that is ending twice', () => {
  scenario([CARD.ShadowNova, PHOENIX_FIRE], [CARD.TheReleaser, SQUIRE, PHOENIX_FIRE], (s) => {
    s.end().play(CARD.TheReleaser, THEM).play(SQUIRE, at(7, 2)).play(PHOENIX_FIRE, THEM).play(PHOENIX_FIRE, THEM).end();
    s.play(CARD.ShadowNova, at(7, 1)).play(PHOENIX_FIRE, at(7, 2)).play(PHOENIX_FIRE, at(7, 2)).end();
    assert.equal(s.units(SQUIRE, 1).length, 1);
  });
});
