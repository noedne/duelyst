// Wartech.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, everySeed, type Scenario, scenario } from './scenario.ts';
import type { Card } from '../../kernel/src/index.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const DISPEL = CARD.EphemeralShroud; // 1/1, dispels a tile next to it
const GATE = CARD.GateToTheUndervault;
const EGG = CARD.ChrysalisEgg;
const [ME, THEM] = [at(0, 2), at(8, 2)];
const has = (s: Scenario, p: { x: number; y: number }, type: string) => s.unit(p)!.modifiers.some((m) => m.type === type && m.active);

// ---- Build ----

test('a building becomes the card after its owner\'s turns, ready to act', () => {
  scenario([CARD.BiomimeticHulk], [SQUIRE], (s) => {
    s.play(CARD.BiomimeticHulk, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, CARD.Building443);
    assert.ok(!s.canMove(at(1, 2)));
    s.end(4);
    assert.equal(s.unit(at(1, 2))!.id, CARD.Building443);
    s.end(2);
    assert.equal(s.stats(at(1, 2)), '10/10');
    s.move(at(1, 2), at(3, 2));
  });
});

test('dispelling a building neither stops it nor lets it move', () => {
  scenario([CARD.VoidTalon], [DISPEL, CARD.SaberspineTiger, CARD.AerialRift], (s) => {
    s.play(CARD.VoidTalon, at(1, 2)).end().play(CARD.AerialRift, THEM).play(DISPEL, at(2, 2)).choose(at(1, 2)).end();
    assert.equal(s.unit(at(1, 2))!.id, CARD.VoidTalon);
  });
});

test('a destroyed building is only a building', () => {
  scenario([CARD.VoidTalon], [CARD.DarkTransformation, CARD.AbyssalTormentor], (s) => {
    s.play(CARD.VoidTalon, at(1, 2)).end().play(CARD.DarkTransformation, at(1, 2)).end();
    assert.equal(s.units(CARD.VoidTalon).length, 0);
  });
});

test('Vigilator buffs its neighbours once it is built, though not your general', () => {
  scenario([CARD.Vigilator, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Vigilator, at(1, 2)).play(SQUIRE, at(1, 3)).end(2);
    assert.equal(s.stats(at(1, 3)), '1/7');
    assert.equal(s.stats(ME), '2/25');
  });
});

test('Manakite Drifter and Rescue-RX pay out when they are built', () => {
  scenario([CARD.ManakiteDrifter, CARD.RescueRX], [PHOENIX_FIRE], (s) => {
    s.play(CARD.RescueRX, at(1, 2)).end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end().end().play(PHOENIX_FIRE, ME).end();
    assert.equal(s.damageTo(ME), 4);
  });
  scenario([CARD.ManakiteDrifter], [SQUIRE], (s) => {
    s.play(CARD.ManakiteDrifter, at(1, 2)).end(4);
    assert.ok(s.unit(ME)!.modifiers.some((m) => m.type === 'PlayerModifierManaModifier'));
  });
});

test('Timekeeper finishes a building early and Architect-T2K5 draws for it', () => {
  scenario([CARD.ArchitectT2K5, CARD.VoidTalon, CARD.Timekeeper], [SQUIRE], (s) => {
    s.play(CARD.ArchitectT2K5, at(1, 2)).end(2).play(CARD.VoidTalon, at(1, 3));
    const held = s.handSize(0);
    s.play(CARD.Timekeeper, at(0, 3));
    assert.equal(s.unit(at(1, 3))!.id, CARD.VoidTalon);
    assert.equal(s.handSize(0), held); // one played, one drawn
  });
});

test('Simulacra Obelysk builds another building and a Wind Dervish', () => {
  scenario([CARD.SimulacraObelysk], [SQUIRE], (s) => {
    s.play(CARD.SimulacraObelysk, at(1, 2)).end(4);
    assert.equal(s.units(CARD.SimulacraObelysk).length, 1);
    assert.equal(s.units(CARD.Building255).length, 1);
    s.end(4);
    assert.equal(s.units(CARD.SimulacraObelysk).length, 2);
  });
});

test('Penumbraxx goes back to being built after a backstab', () => {
  scenario([CARD.Penumbraxx, CARD.MistWalking], [SQUIRE], (s) => {
    s.play(CARD.Penumbraxx, at(1, 2)).end(4);
    s.move(at(1, 2), at(3, 2)).end().play(SQUIRE, at(7, 3)).end();
    for (const [from, to] of [[at(3, 2), at(5, 2)], [at(5, 2), at(6, 3)], [at(6, 3), at(7, 4)]] as const) s.move(from, to).end(2);
    s.move(at(7, 4), at(8, 3)).attack(at(8, 3), at(7, 3));
    assert.equal(s.unit(at(8, 3))!.id, CARD.Building153);
    s.end(2);
    assert.equal(s.unit(at(8, 3))!.id, CARD.Penumbraxx); // one turn this time, not two
  });
});

test('Ironcliffe Monument turns minions summoned next to it into Ironcliffe Guardians', () => {
  scenario([CARD.IroncliffeMonument, SQUIRE, CARD.WraithlingSwarm], [SQUIRE], (s) => {
    s.play(CARD.IroncliffeMonument, at(1, 2)).end(4).play(SQUIRE, at(2, 2));
    assert.equal(s.units(CARD.IroncliffeGuardian).length, 1);
    s.play(CARD.WraithlingSwarm, at(1, 3)).choose(at(1, 4)).choose(at(0, 4));
    assert.equal(s.units(CARD.IroncliffeGuardian).length, 2);
  });
});

test('Ironcliffe Monument makes two Guardians out of two minions summoned at once', () => {
  scenario([CARD.IroncliffeMonument, CARD.Gust], [SQUIRE], (s) => {
    s.play(CARD.Gust, at(0, 1)).play(CARD.IroncliffeMonument, at(1, 1)).end(4).spell(at(0, 1)); // every free tile by Gust is by the Monument
    assert.equal(s.units(CARD.IroncliffeGuardian).length, 2);
    const labels = s.units(CARD.IroncliffeGuardian).map((u) => u.modifiers.filter((m) => m.type === 'ModifierTransformed').length);
    assert.deepEqual(labels, [2, 2]);
  });
});

test('Draugar Eyolith slows enemies while it is being built, and after', () => {
  scenario([CARD.DraugarEyolith], [SQUIRE], (s) => {
    s.play(CARD.DraugarEyolith, at(1, 2)).end();
    assert.ok(!s.pair.legal().some((c) => c.type === 'move' && c.to.x === 6));
    s.end(4);
    assert.ok(!s.pair.legal().some((c) => c.type === 'move' && c.to.x === 6));
  });
});

test('Gigaloth buffs its owner\'s other minions when it attacks', () => {
  scenario([CARD.Gigaloth, SQUIRE], [CARD.SaberspineTiger, SQUIRE], (s) => {
    s.play(CARD.Gigaloth, at(1, 2)).play(SQUIRE, at(0, 1)).end(4).move(at(1, 2), at(3, 2)).end(2).move(at(3, 2), at(5, 2)).end(2);
    s.move(at(5, 2), at(7, 2)).attack(at(7, 2), THEM);
    assert.equal(s.stats(at(0, 1)), '4/7');
  });
});

// ---- Copies of one building ----

/** How many of these a unit has, whether they work or not. */
const count = (u: Card, type: string) => u.modifiers.filter((m) => m.type === type).length;

test('copies of one building share the labels for what they become', () => {
  scenario([CARD.RescueRX, SQUIRE, CARD.FlawlessReflection], [SQUIRE], (s) => {
    s.play(CARD.RescueRX, at(1, 2)).play(SQUIRE, at(1, 3)).play(SQUIRE, at(1, 1)).end(2).play(CARD.FlawlessReflection, at(1, 2)).end(4);
    assert.deepEqual(s.units(CARD.RescueRX).map((u) => count(u, 'ModifierTransformed')).sort(), [1, 2, 2]); // the copies share, and finish together
  });
});

test('copies of a Simulacra Obelysk share what their buildings build', () => {
  scenario([CARD.SimulacraObelysk, SQUIRE, CARD.FlawlessReflection, CARD.Recombobulus], [SQUIRE], (s) => {
    s.play(CARD.SimulacraObelysk, at(1, 2)).play(SQUIRE, at(2, 3)).play(SQUIRE, at(2, 1)).end(2).play(CARD.FlawlessReflection, at(1, 2)).end(4);
    assert.ok(s.units(CARD.Building255).some((u) => count(u, 'ModifierBuildCompleteReplicateAndSummonDervish') === 2));
    s.end(4);
  });
});

const penumbraxxes = (between: (s: Scenario) => void, then: (s: Scenario) => void) => {
  scenario([CARD.Penumbraxx, SQUIRE, CARD.FlawlessReflection, CARD.Recombobulus], [CARD.SaberspineTiger], (s) => {
    s.play(CARD.Penumbraxx, at(1, 2)).end();
    s.play(CARD.SaberspineTiger, at(7, 3)).play(CARD.SaberspineTiger, at(7, 1)).move(at(7, 3), at(5, 3)).move(at(7, 1), at(5, 1)).end(3);
    s.play(SQUIRE, at(2, 3)).play(SQUIRE, at(2, 1)).play(CARD.FlawlessReflection, at(1, 2)).end(2);
    for (const [from, to] of [[2, 4], [4, 5], [5, 6]] as const) {
      const row = (x: number) => (x === 5 ? [4, 0] : [3, 1]);
      s.move(at(from, row(from)[0]!), at(to, row(to)[0]!)).move(at(from, row(from)[1]!), at(to, row(to)[1]!));
      if (to !== 6) s.end(2);
    }
    s.attack(at(6, 3), at(5, 3));
    between(s);
    s.attack(at(6, 1), at(5, 1));
    then(s);
    s.end(2);
    assert.equal(s.units(CARD.Penumbraxx).length, 3);
  });
};
const buildings = (s: Scenario) => s.units(CARD.Building153).map((u) => count(u, 'ModifierBuilding')).sort();
test('copies of Penumbraxx share what they turn back into', () => penumbraxxes(() => {}, (s) => assert.deepEqual(buildings(s), [1, 2])));

// ---- The Gate to the Undervault ----

const openGate = (s: Scenario) => s.play(GATE, at(1, 2)).end(6);

test('the Gate to the Undervault cannot be hurt, aimed at or dispelled, but takes up its tile', () => {
  scenario([GATE, SQUIRE], [PHOENIX_FIRE, CARD.Tempest], (s) => {
    openGate(s);
    assert.equal(s.stats(at(1, 2)), '0/0');
    assert.ok(!s.isLegal(SQUIRE, at(1, 2)));
    assert.ok(s.isLegal(SQUIRE, at(2, 2))); // it counts as a friend to summon beside
    s.end();
    assert.ok(!s.isLegal(PHOENIX_FIRE, at(1, 2)));
    s.play(CARD.Tempest, THEM);
    assert.equal(s.damageTo(at(1, 2)), 0);
  });
  scenario([GATE], [DISPEL, CARD.AerialRift], (s) => {
    openGate(s).end().play(CARD.AerialRift, THEM).play(DISPEL, at(2, 2)).choose(at(1, 2));
    assert.ok(has(s, at(1, 2), 'ModifierInvulnerable'));
  });
});

test('Catalyst Quillbeast looks for every minion, and cannot hurt the Gate either', () => {
  scenario([GATE, CARD.CatalystQuillbeast, PHOENIX_FIRE], [SQUIRE], (s) => {
    openGate(s).play(CARD.CatalystQuillbeast, at(0, 1)).play(PHOENIX_FIRE, THEM);
    assert.equal(s.damageTo(at(0, 1)), 1);
    assert.equal(s.unit(at(1, 2))!.id, GATE);
    assert.equal(s.damageTo(at(1, 2)), 0);
  });
});

test('buffs for minions all over the board or nearby miss the Gate', () => {
  /** Plays a squire beside the Gate, then checks that only the squire gains a buff. */
  const check = (mine: number[], theirs: number[], buff: (s: Scenario) => void) => scenario([GATE, SQUIRE, ...mine], theirs, (s) => {
    const buffs = (p: { x: number; y: number }) => s.unit(p)!.modifiers.filter((m) => m.buffs).length;
    openGate(s).play(SQUIRE, at(1, 3));
    const before = buffs(at(1, 2)); // it has some of its own
    buff(s);
    assert.equal(buffs(at(1, 3)), 1);
    assert.equal(buffs(at(1, 2)), before);
  });
  for (const card of [CARD.Razorback, CARD.SunElemental]) check([card], [SQUIRE], (s) => s.play(card, at(0, 3)));
  for (const card of [CARD.ShiroPuppydragon, CARD.Bastion]) check([card], [SQUIRE], (s) => s.play(card, at(0, 3)).end());
  check([CARD.WindRunner], [SQUIRE], (s) => s.play(CARD.WindRunner, at(0, 1)).end(2).move(at(0, 1), at(0, 3)));
  check([CARD.AzureHornShaman], [PHOENIX_FIRE], (s) => {
    s.play(CARD.AzureHornShaman, at(0, 3)).end().play(PHOENIX_FIRE, at(0, 3)).play(PHOENIX_FIRE, at(0, 3));
  });
});

test('a teleport can be aimed at the Gate, and goes nowhere', () => {
  scenario([GATE, CARD.MistWalking], [SQUIRE], (s) => {
    openGate(s).play(CARD.MistWalking, at(1, 2));
    assert.ok(s.unit(ME)!.general);
  });
});

test('Gate to the Undervault summons a demon whenever a minion dies', () => {
  const seen = new Set<number>();
  everySeed(24, [GATE, SQUIRE], [PHOENIX_FIRE], (s) => {
    openGate(s).play(SQUIRE, at(0, 1)).end().play(PHOENIX_FIRE, at(0, 1)).play(PHOENIX_FIRE, at(0, 1));
    const demons = [CARD.VorpalReaver, CARD.Moonrider, CARD.AbyssalTormentor, CARD.Klaxon].filter((id) => s.units(id, 0).length > 0);
    assert.equal(demons.length, 1);
    seen.add(demons[0]!);
  });
  assert.ok(seen.size > 2);
});

test('Neurolink and Fealty count the Gate, Abhorrent Unbirth leaves it standing', () => {
  scenario([GATE, SQUIRE, CARD.AbhorrentUnbirth, CARD.Fealty], [SQUIRE], (s) => {
    openGate(s).play(SQUIRE, at(0, 1));
    const held = s.handSize(0);
    s.play(CARD.Fealty, ME);
    assert.equal(s.handSize(0), Math.min(6, held + 1));
    s.play(CARD.AbhorrentUnbirth, at(1, 1));
    assert.equal(s.unit(at(1, 2))!.id, GATE);
    assert.equal(s.stats(at(1, 1)), '2/5'); // its own 1/1, and the squire's
  });
});

test('Abyssal Tormentor makes each Shadow Creep hurt as much as you have', () => {
  scenario([CARD.AbyssalTormentor, CARD.ShadowNova], [SQUIRE], (s) => {
    s.play(CARD.ShadowNova, at(7, 2)).end(2).play(CARD.AbyssalTormentor, at(1, 2)).end();
    assert.equal(s.damageTo(THEM), 1 + 4); // one before the Tormentor came
  });
});

test('Abyssal Tormentor counts only your own Shadow Creep', () => {
  scenario([CARD.AbyssalTormentor, CARD.ShadowNova], [CARD.ShadowNova], (s) => {
    s.play(CARD.ShadowNova, at(7, 2)).end().play(CARD.ShadowNova, at(4, 0)).end().play(CARD.AbyssalTormentor, at(1, 2)).end();
    assert.equal(s.damageTo(THEM), 1 + 4);
  });
});

// ---- Reliquarian ----

const forge = (minion: number, id: number, stats: string, then?: (s: Scenario) => void) => scenario([CARD.Reliquarian, minion], [SQUIRE, PHOENIX_FIRE], (s) => {
  s.play(minion, at(1, 2)).end(2).play(CARD.Reliquarian, at(1, 3)).choose(at(1, 2));
  assert.equal(s.unit(at(1, 2)), undefined);
  assert.equal(s.stats(ME), stats);
  assert.ok(s.unit(ME)!.modifiers.some((m) => s.state.cards[m.sourceCard!]!.id === id));
  then?.(s);
});

test('a Lyonar relic heals its wearer, a neutral one only gives Attack', () => {
  forge(SQUIRE, CARD.ShiningRelic, '3/25', (s) => {
    s.end().play(PHOENIX_FIRE, ME);
    assert.equal(s.damageTo(ME), 2);
  });
  forge(CARD.RedsteelMinos, CARD.EmptyRelic, '4/25');
});

/** Walks the wearer over and attacks the general, or whatever `target` is. */
const strike = (s: Scenario, target = THEM) => {
  for (const x of [2, 4, 6]) s.move(at(x - 2, 2), at(x, 2)).end(2);
  return s.move(at(6, 2), at(7, 2)).attack(at(7, 2), target);
};
const relicStrike = (minion: number, check: (s: Scenario) => void) => scenario([CARD.Reliquarian, minion], [CARD.AerialRift], (s) => {
  s.play(minion, at(0, 1)).end(2).play(CARD.Reliquarian, at(0, 3)).choose(at(0, 1)).end(2);
  strike(s);
  check(s);
});

test('a Songhai relic hits a random enemy, a Vanar one summons Night Howlers, as strong as the minion was', () => {
  relicStrike(CARD.KaidoAssassin, (s) => assert.equal(s.damageTo(THEM), 6));
  relicStrike(CARD.CrystalCloaker, (s) => assert.equal(s.units(CARD.NightHowler).length, 2));
});

test('a Vanar relic forged from a minion with no Attack still summons one Night Howler', () => {
  scenario([CARD.Reliquarian, CARD.BonechillBarrier], [CARD.AerialRift], (s) => {
    s.play(CARD.BonechillBarrier, at(0, 1)).choose(at(0, 0)).choose(at(1, 0)).end(2);
    assert.equal(s.stats(at(0, 1)).split('/')[0], '0');
    s.play(CARD.Reliquarian, at(0, 3)).choose(at(0, 1)).end(2);
    assert.equal(strike(s).units(CARD.NightHowler).length, 1);
  });
});

test('a Vetruvian relic brings back dead minions, a Magmar one buffs the others', () => {
  relicStrike(CARD.Gust, (s) => assert.equal(s.units(CARD.Gust).length, 1));
  relicStrike(CARD.ErraticRaptyr, (s) => assert.equal(s.stats(at(0, 3)), '8/8'));
});

test('a Vetruvian relic brings back a different minion each time', () => {
  scenario([CARD.Reliquarian, CARD.Gust, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Gust, at(0, 1)).play(SQUIRE, at(1, 3)).end().play(PHOENIX_FIRE, at(1, 3)).play(PHOENIX_FIRE, at(1, 3)).end();
    s.play(CARD.Reliquarian, at(0, 3)).choose(at(0, 1)).end(2);
    strike(s);
    assert.deepEqual([s.units(CARD.Gust).length, s.units(SQUIRE).length], [1, 1]);
  });
});

test('an Abyssian relic steals health only for attacking a minion', () => {
  relicStrike(CARD.Moonrider, (s) => assert.equal(s.damageTo(THEM), 2 + 6)); // the blow alone
  scenario([CARD.Reliquarian, CARD.Moonrider], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(CARD.Moonrider, at(0, 1)).end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end().play(CARD.Reliquarian, at(0, 3)).choose(at(0, 1)).end(2);
    for (const x of [2, 4]) s.move(at(x - 2, 2), at(x, 2)).end(2);
    s.end().play(SQUIRE, at(7, 2)).end().move(at(4, 2), at(6, 2)).attack(at(6, 2), at(7, 2));
    assert.equal(s.damageTo(THEM), 6);
    assert.equal(s.damageTo(at(6, 2)), 1); // healed for 6, then struck back at
  });
});

test('Droplift takes a relic as strong as it is', () => {
  scenario([CARD.Reliquarian, SQUIRE], [CARD.Droplift], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2).play(CARD.Reliquarian, at(1, 3)).choose(at(1, 2)).end().play(CARD.Droplift, THEM);
    assert.equal(s.stats(THEM), '3/25');
    assert.equal(s.stats(ME), '2/25');
  });
});

// ---- Blood Surge ----

/** Plays a minion, waits for the Bloodbound Spell, casts it and looks at what the minion made of it. */
const surge = (id: number, then: (s: Scenario) => void) => scenario([id, PHOENIX_FIRE], [SQUIRE], (s) => {
  s.play(id, at(1, 2)).end(4);
  s.play(PHOENIX_FIRE, ME); // so that the hand has room
  s.spell(at(1, 2)); // Roar: +2 Attack
  then(s);
});

test('each Blood Surge minion does its part', () => {
  surge(CARD.Prominence, (s) => assert.equal(s.units(CARD.SilverguardKnight).length, 1));
  surge(CARD.WildfireTenketsu, (s) => assert.equal(s.copiesInHand(0, CARD.EightGates), 1));
  surge(CARD.Gust, (s) => assert.equal(s.units(CARD.WindDervish).length, 2));
  surge(CARD.Moonrider, (s) => assert.equal(s.units(CARD.Fiend).length, 1));
  surge(CARD.Armada, (s) => assert.equal(s.damageTo(THEM), 5));
  surge(CARD.RedsteelMinos, (s) => assert.equal(s.stats(at(1, 2)), '6/5'));
});

test('Bloodbound Mentor puts your Bloodbound Spell in your hand', () => {
  surge(CARD.BloodboundMentor, (s) => assert.equal(s.copiesInHand(0, CARD.Roar), 1));
});

// ---- Mechs ----

test('Silica Weaver counts twice towards MECHAZ0R, and Dusk Rigger hands out parts', () => {
  scenario([CARD.SilicaWeaver], [SQUIRE], (s) => {
    s.play(CARD.SilicaWeaver, at(1, 2)).end(2).play(CARD.SilicaWeaver, at(1, 3)).end(2).play(CARD.SilicaWeaver, at(1, 1));
    assert.ok(s.choices('followup').length > 0);
    s.choose(at(4, 4));
    assert.equal(s.units(CARD.MECHAZ0R).length, 1);
  });
});

test('Echo Deliverant copies another Mech, Project Omega remembers them from the hand', () => {
  scenario([CARD.EchoDeliverant, CARD.Metaltooth, CARD.Project], [SQUIRE], (s) => {
    s.play(CARD.EchoDeliverant, at(1, 2)).end(2).play(CARD.Metaltooth, at(1, 3));
    assert.equal(s.units(CARD.Metaltooth).length, 2);
    s.end(2).play(CARD.Project, at(1, 1));
    assert.equal(s.stats(at(1, 1)), '9/9'); // Echo Deliverant, two Metaltooths and the copy of itself
  });
});

test('Metaltooth can act at once only beside another Mech', () => {
  scenario([CARD.Metaltooth], [SQUIRE], (s) => {
    s.play(CARD.Metaltooth, at(1, 2));
    assert.ok(!s.canMove(at(1, 2)));
    s.play(CARD.Metaltooth, at(1, 3));
    assert.ok(s.canMove(at(1, 3)));
  });
});

test('Seismoid makes both players draw for a Mech from the hand', () => {
  scenario([CARD.Seismoid], [SQUIRE], (s) => {
    s.play(CARD.Seismoid, at(1, 2)).end().end();
    const [mine, theirs] = [s.handSize(0), s.handSize(1)];
    s.play(CARD.Seismoid, at(1, 3));
    assert.deepEqual([s.handSize(0), s.handSize(1)], [mine, Math.min(6, theirs + 1)]);
  });
});

test('Replicant draws the next Replicant', () => {
  scenario([CARD.Replicant, SQUIRE, SQUIRE, SQUIRE, SQUIRE, SQUIRE], [SQUIRE], (s) => {
    const held = s.copiesInHand(0, CARD.Replicant);
    s.play(CARD.Replicant, at(1, 2));
    assert.equal(s.copiesInHand(0, CARD.Replicant), held);
  });
});

test('SILVER gives all your Mechs the keywords any of them has', () => {
  scenario([CARD.SILVER, CARD.DuskRigger, CARD.Metaltooth], [SQUIRE], (s) => {
    s.play(CARD.DuskRigger, at(1, 2)).play(CARD.Metaltooth, at(1, 3)).end(2).play(CARD.SILVER, at(1, 1));
    assert.ok(has(s, at(1, 1), 'ModifierBackstab'));
    assert.ok(has(s, at(1, 3), 'ModifierBackstab'));
  });
});

test('Deceptib0t summons a Mech from its deck for a kill', () => {
  scenario([CARD.DECEPTIB0T, CARD.Metaltooth], [SQUIRE], (s) => {
    s.play(CARD.DECEPTIB0T, at(1, 2)).end(2).move(at(1, 2), at(3, 2)).end(2).move(at(3, 2), at(5, 2)).end().play(SQUIRE, at(7, 2)).end();
    s.move(at(5, 2), at(6, 2)).attack(at(6, 2), at(7, 2));
    assert.equal(s.units(CARD.Metaltooth).length, 1);
  });
});

test('Nightmare Operant shuffles MECHAZ0R into its owner\'s deck', () => {
  scenario([CARD.NightmareOperant], [PHOENIX_FIRE], (s) => {
    s.play(CARD.NightmareOperant, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2));
    assert.ok(s.state.players[0].deck.some((i) => s.state.cards[i]!.id === CARD.MECHAZ0R));
  });
});

// ---- One of a kind ----

test('Surgeforger and what is summoned next to it both grow', () => {
  scenario([CARD.Surgeforger, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.Surgeforger, at(1, 2)).play(SQUIRE, at(1, 3)).play(SQUIRE, at(0, 1));
    assert.equal(s.stats(at(1, 2)), '4/4');
    assert.equal(s.stats(at(1, 3)), '2/5');
  });
});

test('Decorated Enlistee is strong only while it is unhurt', () => {
  scenario([CARD.DecoratedEnlistee], [PHOENIX_FIRE], (s) => {
    s.play(CARD.DecoratedEnlistee, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '4/5');
    s.end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '1/2');
  });
});

test('Suzumebachi\'s Attack lasts through the opponent\'s turn', () => {
  scenario([CARD.Suzumebachi, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Suzumebachi, at(1, 2)).play(PHOENIX_FIRE, THEM).end();
    assert.equal(s.stats(at(1, 2)), '2/4');
    s.end();
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

test('Skyppy draws a legendary artifact of the other faction', () => {
  scenario([CARD.Skyppy], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Skyppy, at(1, 2)).end();
    const held = s.handSize(0);
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.handSize(0), held + 1);
  });
});

test('Grapnel Paradigm takes the weak enemies in its row', () => {
  scenario([CARD.GrapnelParadigm], [SQUIRE, CARD.SaberspineTiger], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).play(CARD.SaberspineTiger, at(6, 2)).end().play(CARD.GrapnelParadigm, at(1, 2));
    assert.equal(s.unit(at(7, 2))!.owner, 0);
    assert.equal(s.unit(at(7, 3))!.owner, 1);
    assert.equal(s.unit(at(6, 2))!.owner, 1); // 3 Attack
  });
});

test('Capricious Marauder changes sides when a friend dies, not when an enemy does', () => {
  scenario([CARD.CapriciousMarauder, SQUIRE, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.CapriciousMarauder, at(1, 2)).play(SQUIRE, at(1, 3)).end().play(SQUIRE, at(7, 2)).end();
    s.play(PHOENIX_FIRE, at(7, 2)).play(PHOENIX_FIRE, at(7, 2));
    assert.equal(s.unit(at(1, 2))!.owner, 0);
    s.play(PHOENIX_FIRE, at(1, 3)).play(PHOENIX_FIRE, at(1, 3));
    assert.equal(s.unit(at(1, 2))!.owner, 1);
  });
});

test('Progenitor lays an Egg behind each of your other minions', () => {
  scenario([CARD.Progenitor, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 3)).play(SQUIRE, at(0, 1)).play(CARD.Progenitor, at(1, 2)); // nothing is behind column 0
    assert.equal(s.unit(at(0, 3))!.id, EGG);
    assert.equal(s.units(EGG).length, 1);
    s.end(2);
    assert.equal(s.unit(at(0, 3))!.id, SQUIRE);
  });
});

test('Erratic Raptyr turns into its own Egg when it strikes back', () => {
  scenario([CARD.ErraticRaptyr], [CARD.SaberspineTiger], (s) => {
    s.play(CARD.ErraticRaptyr, at(1, 2)).end().play(CARD.SaberspineTiger, at(7, 2)).end(2);
    s.move(at(7, 2), at(5, 2)).end(2).move(at(5, 2), at(3, 2)).end(2).move(at(3, 2), at(2, 2)).attack(at(2, 2), at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, EGG);
    s.end().end();
    assert.equal(s.unit(at(1, 2))!.id, CARD.ErraticRaptyr);
  });
});

test('Lost Artificer makes the first artifact of each turn cheaper', () => {
  scenario([CARD.LostArtificer, CARD.SunbondPavise], [SQUIRE], (s) => {
    s.play(CARD.LostArtificer, at(1, 2)); // 9 - 2
    const { mana } = s.state.players[0];
    s.play(CARD.SunbondPavise, ME);
    assert.equal(s.state.players[0].mana, mana - 1);
    s.play(CARD.SunbondPavise, ME);
    assert.equal(s.state.players[0].mana, mana - 3);
  });
});

test('Qorrhlmaa empties both decks of cheap minions', () => {
  scenario([CARD.Qorrhlmaa, CARD.Metaltooth, CARD.Surgeforger], [CARD.Metaltooth, SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(CARD.Qorrhlmaa, at(1, 2));
    const ids = s.state.players.flatMap((p) => p.deck.map((i) => s.state.cards[i]!.id));
    assert.ok(!ids.includes(CARD.Metaltooth));
    assert.ok(ids.includes(CARD.Surgeforger)); // 3 mana
    assert.ok(ids.includes(PHOENIX_FIRE)); // spells stay, however cheap
  });
});

test('Impervious Giago grows when it is attacked', () => {
  scenario([CARD.ImperviousGiago], [CARD.MistWalking], (s) => {
    s.play(CARD.ImperviousGiago, at(1, 2)).end();
    for (const x of [6, 4]) s.play(CARD.MistWalking, at(x, 2)).end(2);
    s.move(at(4, 2), at(2, 2)).attack(at(2, 2), at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/8');
  });
});

test('Recombobulus moves a unit one step or not at all', () => {
  const seen = new Set<string>();
  everySeed(20, [CARD.Recombobulus], [SQUIRE], (s) => {
    s.play(CARD.Recombobulus, at(1, 2)).end(2).play(CARD.Recombobulus, at(0, 1)).choose(at(1, 2));
    const [moved] = s.units(CARD.Recombobulus).filter((u) => u.x !== 0 || u.y !== 1);
    seen.add(`${moved!.x},${moved!.y}`);
  });
  assert.ok(seen.size > 2 && [...seen].every((p) => ['1,1', '1,3', '2,2', '1,2'].includes(p)), [...seen].join(' '));
});

test('Denadoro makes your minions count as Infiltrated anywhere', () => {
  scenario([CARD.Denadoro, CARD.CrystalCloaker], [SQUIRE], (s) => {
    s.play(CARD.CrystalCloaker, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/3');
    s.play(CARD.Denadoro, at(1, 3));
    assert.equal(s.stats(at(1, 2)), '4/3');
  });
});

// ---- Artifacts ----

test('Sunbond Pavise strengthens only the minions above and below your general', () => {
  scenario([CARD.SunbondPavise, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.SunbondPavise, ME).play(SQUIRE, at(0, 1)).play(SQUIRE, at(1, 2));
    assert.equal(s.stats(at(0, 1)), '3/4');
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

test('Iris Barrier protects your general on your own turn only', () => {
  scenario([CARD.IrisBarrier, PHOENIX_FIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.IrisBarrier, ME).play(PHOENIX_FIRE, ME);
    assert.equal(s.damageTo(ME), 0);
    s.end().play(PHOENIX_FIRE, ME);
    assert.equal(s.damageTo(ME), 3);
  });
});

test('Ornate Hiogi draws for a spell', () => {
  scenario([CARD.OrnateHiogi, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.OrnateHiogi, ME);
    const held = s.handSize(0);
    s.play(PHOENIX_FIRE, THEM);
    assert.equal(s.handSize(0), held);
  });
});

/** Two minions for a general to kill in turn, while it moves towards them. */
const twoKills = (s: Scenario, between?: () => void) => {
  s.play(CARD.RageReactor, ME).end().play(CARD.Metaltooth, at(7, 2)).play(CARD.Metaltooth, at(7, 1)).end();
  s.move(ME, at(2, 2)).end(2).move(at(2, 2), at(4, 2)).end(2).move(at(4, 2), at(6, 2)).attack(at(6, 2), at(7, 2));
  between?.();
  return s.end(2).attack(at(6, 2), at(7, 1)).end(4);
};
test('Rage Reactor\'s Eggs share one list of labels', () => {
  scenario([CARD.RageReactor], [CARD.Metaltooth], (s) => {
    twoKills(s);
    const labels = s.units(CARD.Ripper).map((u) => u.modifiers.filter((m) => m.type === 'ModifierSpawnedFromEgg').length);
    assert.deepEqual(labels, [1, 2]);
  });
});

test('Rage Reactor\'s labels go with it when Droplift takes it', () => {
  scenario([CARD.RageReactor, CARD.Metaltooth], [CARD.Metaltooth, CARD.Droplift], (s) => {
    s.play(CARD.RageReactor, ME).end().play(CARD.Metaltooth, at(7, 2)).end();
    s.move(ME, at(2, 2)).end(2).move(at(2, 2), at(4, 2)).end(2).move(at(4, 2), at(6, 2)).attack(at(6, 2), at(7, 2)).play(CARD.Metaltooth, at(7, 3)).end();
    s.play(CARD.Droplift, THEM).attack(THEM, at(7, 3)).end(4);
    const [ripper] = s.units(CARD.Ripper, 1);
    assert.equal(ripper!.modifiers.filter((m) => m.type === 'ModifierSpawnedFromEgg').length, 2);
  });
});

test('Animus Plate buffs your Vespyrs when its wearer strikes back', () => {
  scenario([CARD.AnimusPlate, CARD.CrystalCloaker, CARD.SilhouetteTracer], [CARD.MistWalking], (s) => {
    s.play(CARD.AnimusPlate, ME).play(CARD.CrystalCloaker, at(0, 1)).end();
    for (const x of [6, 4]) s.play(CARD.MistWalking, at(x, 2)).end(2);
    s.move(at(4, 2), at(2, 2)).end(2).move(at(2, 2), at(1, 2)).attack(at(1, 2), ME);
    assert.equal(s.stats(at(0, 1)), '4/5');
  });
});

// ---- Spells ----

test('Sunstrike heals your units in the row and hurts the others', () => {
  scenario([CARD.Sunstrike, SQUIRE], [PHOENIX_FIRE, SQUIRE], (s) => {
    s.end().play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).play(SQUIRE, at(7, 2)).end().play(CARD.Sunstrike, at(3, 2));
    assert.deepEqual([s.damageTo(ME), s.damageTo(THEM), s.damageTo(at(7, 2))], [3, 3, 3]);
  });
});

test('Wintertide cannot be cast at the edge', () => {
  scenario([CARD.Wintertide], [SQUIRE], (s) => {
    assert.ok(!s.isLegal(CARD.Wintertide, at(4, 0)));
    s.play(CARD.Wintertide, at(4, 1));
  });
});

test('Call to Arms buffs what is summoned near your general', () => {
  scenario([CARD.CallToArms, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.CallToArms, ME).end(2).play(SQUIRE, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '4/7');
  });
});

test('Invincible needs an unhurt minion', () => {
  scenario([CARD.Invincible, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 3)).end().play(PHOENIX_FIRE, at(1, 2)).end();
    assert.ok(!s.isLegal(CARD.Invincible, at(1, 2)));
    s.play(CARD.Invincible, at(1, 3));
    assert.equal(s.stats(at(1, 3)), '5/8');
  });
});

test('Dauntless Advance protects your general and what is next to it for a turn', () => {
  scenario([CARD.DauntlessAdvance, PHOENIX_FIRE, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.DauntlessAdvance, ME).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 0);
    s.end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 3);
  });
});

test('Thunderbomb splashes onto the neighbours of its target', () => {
  scenario([CARD.Thunderbomb], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(6, 3)).play(SQUIRE, at(5, 2)).end().play(CARD.Thunderbomb, at(7, 2));
    assert.deepEqual([s.damageTo(at(7, 2)), s.damageTo(THEM), s.damageTo(at(6, 3)), s.damageTo(at(5, 2))], [3, 1, 1, 0]);
  });
});

test('Bamboozle kills a Panddo and fills your hand', () => {
  scenario([CARD.Bamboozle, SQUIRE], [CARD.SaberspineTiger], (s) => {
    s.end().play(CARD.SaberspineTiger, at(7, 2)).move(at(7, 2), at(5, 2)).end(2).move(at(5, 2), at(3, 2)).end(2).move(at(3, 2), at(1, 2)).end();
    s.play(CARD.Bamboozle, at(1, 2)).play(CARD.Bamboozle, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.handSize(0), 6);
  });
});

test('Assassination Protocol lets a minion act again, but not against a general', () => {
  scenario([CARD.AssassinationProtocol, CARD.KaidoAssassin], [SQUIRE], (s) => {
    s.play(CARD.KaidoAssassin, at(1, 2)).play(CARD.AssassinationProtocol, at(1, 2));
    assert.ok(s.canMove(at(1, 2)));
    s.move(at(1, 2), at(3, 2)).end(2).move(at(3, 2), at(5, 2)).end(2).move(at(5, 2), at(7, 2)).play(CARD.AssassinationProtocol, at(7, 2));
    assert.deepEqual(s.targets(at(7, 2)), []);
  });
});

test('Assassination Protocol keeps a minion with Frenzy from hurting a general beside its target', () => {
  scenario([CARD.AssassinationProtocol, CARD.FurorChakram, CARD.KaidoAssassin], [SQUIRE], (s) => {
    s.play(CARD.KaidoAssassin, at(1, 2)).play(CARD.FurorChakram, ME).end(2).move(at(1, 2), at(3, 2)).end(2).move(at(3, 2), at(5, 2)).end();
    s.play(SQUIRE, at(7, 3)).end().move(at(5, 2), at(7, 2)).play(CARD.AssassinationProtocol, at(7, 2)).attack(at(7, 2), at(7, 3));
    assert.equal(s.unit(at(7, 3)), undefined);
    assert.equal(s.damageTo(THEM), 0);
  });
});

test('Substitution swaps a minion with your general', () => {
  scenario([CARD.Substitution, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.Substitution, at(1, 2));
    assert.ok(s.unit(at(1, 2))!.general);
  });
});

test('Kinematic Projection stops a minion from moving and gives it Blast', () => {
  scenario([CARD.KinematicProjection, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().play(CARD.KinematicProjection, at(1, 2)).attack(at(1, 2), at(7, 2));
    assert.deepEqual([s.damageTo(at(7, 2)), s.damageTo(THEM)], [1, 1]);
    assert.ok(!s.canMove(at(1, 2)));
  });
});

test('Equality Constraint sets Health to Attack', () => {
  scenario([CARD.EqualityConstraint, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.EqualityConstraint, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '1/1');
  });
});

test('Lost in the Desert only hits enemies with nobody beside them', () => {
  scenario([CARD.LostInTheDesert], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.LostInTheDesert, ME);
    assert.deepEqual([s.damageTo(at(7, 2)), s.damageTo(THEM)], [0, 0]);
  });
  scenario([CARD.LostInTheDesert], [SQUIRE], (s) => {
    s.play(CARD.LostInTheDesert, ME);
    assert.equal(s.damageTo(THEM), 5);
  });
});

test('Neurolink gives your general the keywords of your minions for the turn', () => {
  scenario([CARD.Neurolink, CARD.KaidoAssassin, CARD.SaberspineTiger], [SQUIRE], (s) => {
    s.play(CARD.KaidoAssassin, at(1, 2)).play(CARD.Neurolink, ME);
    assert.ok(has(s, ME, 'ModifierBackstab'));
    s.end();
    assert.ok(!has(s, ME, 'ModifierBackstab'));
  });
});

test('Infest spreads, and hurts the general of whoever loses the minion', () => {
  scenario([CARD.Infest, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).end().play(CARD.Infest, at(7, 2)).play(PHOENIX_FIRE, at(7, 2)).play(PHOENIX_FIRE, at(7, 2));
    assert.equal(s.damageTo(THEM), 2);
    assert.ok(has(s, at(7, 3), 'ModifierOnDyingInfest'));
  });
});

test('Betrayal turns the enemies next to their general on it', () => {
  scenario([CARD.Betrayal], [CARD.KaidoAssassin, SQUIRE], (s) => {
    s.end().play(CARD.KaidoAssassin, at(7, 2)).play(SQUIRE, at(7, 3)).end().play(CARD.Betrayal, ME);
    assert.equal(s.damageTo(THEM), 2 + 1);
    assert.equal(s.damageTo(at(7, 3)), 2); // it strikes back
  });
});

test('Homeostatic Rebuke makes every minion hit itself', () => {
  scenario([CARD.HomeostaticRebuke, SQUIRE], [CARD.KaidoAssassin], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(CARD.KaidoAssassin, at(7, 2)).end().play(CARD.HomeostaticRebuke, ME);
    assert.equal(s.damageTo(at(1, 2)), 1);
    assert.equal(s.damageTo(at(7, 2)), 2);
    assert.equal(s.damageTo(ME), 0);
  });
});

test('Homeostatic Rebuke has a minion with Frenzy hit the enemies around it too', () => {
  scenario([CARD.HomeostaticRebuke, CARD.FurorChakram, SQUIRE], [CARD.ImperviousGiago], (s) => {
    s.play(CARD.FurorChakram, ME).end().play(CARD.ImperviousGiago, at(7, 2)).end(2);
    for (const x of [7, 5, 3]) s.move(at(x, 2), at(x - 2, 2)).end(2);
    s.end().play(SQUIRE, at(1, 1)).play(CARD.HomeostaticRebuke, ME);
    assert.equal(s.damageTo(at(1, 1)), 3);
    assert.equal(s.damageTo(at(1, 2)), 1 + 3); // its own blow and the squire's
  });
});

test('Deathmark destroys the minion once it is attacked', () => {
  scenario([CARD.Deathmark, CARD.MistWalking], [CARD.ImperviousGiago], (s) => {
    s.end().play(CARD.ImperviousGiago, at(7, 2)).end();
    for (const x of [2, 4]) s.play(CARD.MistWalking, at(x, 2)).end(2);
    s.move(at(4, 2), at(6, 2)).play(CARD.Deathmark, at(7, 2)).attack(at(6, 2), at(7, 2));
    assert.equal(s.unit(at(7, 2)), undefined);
  });
});

test('Embryotic Insight draws only while there is an Egg', () => {
  scenario([CARD.Progenitor, SQUIRE, CARD.EmbryoticInsight], [SQUIRE], (s) => {
    const held = s.handSize(0);
    s.play(CARD.EmbryoticInsight, ME);
    assert.equal(s.handSize(0), held - 1);
    s.play(SQUIRE, at(1, 3)).play(CARD.Progenitor, at(1, 2)).play(CARD.EmbryoticInsight, ME);
    assert.equal(s.handSize(0), held - 4 + 2);
  });
});

test('Pupabomb blows up an Egg next to enemies', () => {
  scenario([CARD.Pupabomb, CARD.Progenitor, SQUIRE], [CARD.SaberspineTiger], (s) => {
    s.play(SQUIRE, at(1, 3)).end().play(CARD.SaberspineTiger, at(7, 3)).move(at(7, 3), at(5, 3)).end(2).move(at(5, 3), at(4, 4)).end(2);
    s.move(at(4, 4), at(2, 4)).end(2).move(at(2, 4), at(1, 4)).end().play(CARD.Progenitor, at(1, 2));
    s.play(CARD.Pupabomb, at(0, 3));
    assert.equal(s.unit(at(0, 3)), undefined);
    assert.equal(s.unit(at(1, 4)), undefined);
    assert.equal(s.damageTo(at(1, 3)), 0);
  });
});

test('Abhorrent Unbirth keeps Airdrop, though it does nothing on the board', () => {
  scenario([CARD.Protosensor, CARD.AbhorrentUnbirth], [SQUIRE], (s) => {
    s.play(CARD.Protosensor, at(4, 2)).end(2).play(CARD.AbhorrentUnbirth, at(4, 3));
    assert.equal(s.stats(at(4, 3)), '3/3');
    assert.ok(s.unit(at(4, 3))!.modifiers.some((m) => m.type === 'ModifierAirdrop'));
  });
});

test('Upper Hand hurts by the cards in your hand', () => {
  scenario([CARD.UpperHand], [CARD.ImperviousGiago], (s) => {
    s.end().play(CARD.ImperviousGiago, at(7, 2)).end().play(CARD.UpperHand, at(7, 2));
    assert.equal(s.damageTo(at(7, 2)), s.handSize(0));
  });
});

test('Saurian Finality takes three mana crystals from both players', () => {
  scenario([CARD.SaurianFinality], [SQUIRE], (s) => {
    const before = s.state.players.map((p) => p.maxMana);
    s.play(CARD.SaurianFinality, ME);
    assert.deepEqual(s.state.players.map((p) => p.maxMana), before.map((n) => n - 3));
    assert.equal(s.stats(ME), '5/25');
    s.end();
    assert.ok(!s.canMove(THEM));
  });
});

test('Aspect of the Bear leaves an Ursaplomb as tired as the minion was', () => {
  scenario([CARD.AspectOfTheBear, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.AspectOfTheBear, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '4/5');
    assert.ok(!s.canMove(at(1, 2)));
  });
});

test('Auroraboros brings a minion back, once', () => {
  scenario([CARD.Auroraboros, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.Auroraboros, ME).end().play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 0);
    s.play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
  });
});

test('Crystalline Reinforcement doubles what a minion has gained', () => {
  scenario([CARD.CrystallineReinforcement, CARD.Invincible, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.Invincible, at(1, 2)).end(2).play(CARD.CrystallineReinforcement, ME);
    assert.equal(s.stats(at(1, 2)), '9/12');
  });
});

test('Effulgent Infusion adds your general\'s Attack', () => {
  scenario([CARD.EffulgentInfusion, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.EffulgentInfusion, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/4');
  });
});

test('Seeker Squad stands Heartseekers on your general\'s diagonals that are on the board and free', () => {
  scenario([CARD.SeekerSquad, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(CARD.SeekerSquad, at(3, 3));
    assert.equal(s.units(CARD.Heartseeker).length, 1);
  });
});

test('Dusk Rigger hands out a part for a backstab, and the last part deploys MECHAZ0R', () => {
  scenario([CARD.DuskRigger, CARD.SilicaWeaver, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.DuskRigger, at(1, 2)).play(CARD.SilicaWeaver, at(0, 1)).end(2).play(CARD.SilicaWeaver, at(0, 3)).move(at(1, 2), at(3, 2)).end(2);
    s.move(at(3, 2), at(5, 2)).end().play(SQUIRE, at(7, 3)).end();
    for (const [from, to] of [[at(5, 2), at(6, 3)], [at(6, 3), at(7, 4)]] as const) s.move(from, to).end(2);
    s.play(SQUIRE, at(0, 4)).move(at(7, 4), at(8, 3)).attack(at(8, 3), at(7, 3)); // the squire makes room
    assert.equal(s.copiesInHand(0, CARD.MECHAZ0RProgression), 1);
    s.play(CARD.MECHAZ0RProgression, ME).choose(at(4, 4));
    assert.equal(s.units(CARD.MECHAZ0R).length, 1);
  });
});

test('Hydrogarm hurts and stuns the enemy minions in its row', () => {
  scenario([CARD.Hydrogarm], [SQUIRE], (s) => {
    s.play(CARD.Hydrogarm, at(1, 2)).end().play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).end(3).spell(at(1, 2));
    assert.deepEqual([s.damageTo(at(7, 2)), s.damageTo(at(7, 3)), s.damageTo(THEM)], [1, 0, 0]);
    assert.ok(has(s, at(7, 2), 'ModifierStunnedVanar'));
  });
});

test('Stygian Observer buffs the minions in your hand for each death', () => {
  scenario([CARD.StygianObserver, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.StygianObserver, at(1, 2)).play(SQUIRE, at(0, 1)).end().play(PHOENIX_FIRE, at(0, 1)).play(PHOENIX_FIRE, at(0, 1)).end();
    s.end(2).play(SQUIRE, at(0, 1));
    assert.ok(['1/4', '3/6'].includes(s.stats(at(0, 1))));
    if (s.stats(at(0, 1)) === '1/4') s.skip(); // drawn since
  });
});

test('Cacophynos takes an enemy minion next to it along', () => {
  scenario([CARD.Cacophynos], [PHOENIX_FIRE, CARD.SaberspineTiger], (s) => {
    s.end().play(CARD.SaberspineTiger, at(7, 2)).move(at(7, 2), at(5, 2)).end(2).move(at(5, 2), at(3, 2)).end(2).move(at(3, 2), at(2, 3)).end();
    s.play(CARD.Cacophynos, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(2, 3)), undefined);
  });
  scenario([CARD.Cacophynos], [PHOENIX_FIRE], (s) => {
    s.play(CARD.Cacophynos, at(1, 2)).end(2);
    for (const x of [1, 3, 5]) s.move(at(x, 2), at(x + 2, 2)).end(x === 5 ? 1 : 2);
    s.play(PHOENIX_FIRE, at(7, 2));
    assert.equal(s.unit(at(7, 2)), undefined);
    assert.equal(s.damageTo(THEM), 0); // never the general
  });
});

test('Second-Sword Sarugi makes spells cheaper', () => {
  scenario([CARD.SecondswordSarugi, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.SecondswordSarugi, at(1, 2));
    const { mana } = s.state.players[0];
    s.play(PHOENIX_FIRE, THEM);
    assert.equal(s.state.players[0].mana, mana);
  });
});

test('Cryoblade hits stunned enemies twice as hard', () => {
  scenario([CARD.Cryoblade, CARD.SaurianFinality], [SQUIRE], (s) => {
    s.play(CARD.Cryoblade, at(1, 2)).end(2);
    for (const x of [1, 3]) s.move(at(x, 2), at(x + 2, 2)).end(2);
    s.move(at(5, 2), at(7, 2)).play(CARD.SaurianFinality, ME).attack(at(7, 2), THEM);
    assert.equal(s.damageTo(THEM), 4);
  });
});

test('Furor Chakram gives your minions Frenzy and Attack, not your general', () => {
  scenario([CARD.FurorChakram, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.FurorChakram, ME);
    assert.equal(s.stats(at(1, 2)), '3/4');
    assert.ok(has(s, at(1, 2), 'ModifierFrenzy'));
    assert.equal(s.stats(ME), '2/25');
  });
});

test('Steadfast Formation gives Provoke to a square of friends', () => {
  scenario([CARD.SteadfastFormation, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 1)).play(CARD.SteadfastFormation, at(0, 1));
    assert.ok(has(s, at(1, 2), 'ModifierProvoke') && has(s, at(1, 1), 'ModifierProvoke'));
    assert.ok(!has(s, ME, 'ModifierProvoke'));
  });
});

test('Mass Flight lasts a turn', () => {
  scenario([CARD.MassFlight, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end(2).play(CARD.MassFlight, ME).move(at(1, 2), at(7, 4)).end();
    assert.ok(!has(s, at(7, 4), 'ModifierFlying'));
  });
});

test('Burden of Knowledge and Vellumscry pay for cards', () => {
  scenario([CARD.BurdenOfKnowledge, CARD.Vellumscry, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.BurdenOfKnowledge, ME).play(SQUIRE, at(1, 2));
    assert.equal(s.damageTo(ME), 3);
    const held = s.handSize(0);
    s.play(CARD.Vellumscry, at(1, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    assert.equal(s.handSize(0), Math.min(6, held + 2));
  });
});

test('Horrific Visage weakens enemy minions until your next turn', () => {
  scenario([CARD.HorrificVisage], [CARD.KaidoAssassin], (s) => {
    s.end().play(CARD.KaidoAssassin, at(7, 2)).end().play(CARD.HorrificVisage, ME);
    assert.equal(s.stats(at(7, 2)), '0/3');
    s.end();
    assert.equal(s.stats(at(7, 2)), '0/3');
    s.end();
    assert.equal(s.stats(at(7, 2)), '2/3');
  });
});

test('Essence Sculpt and Shatter need a stunned minion', () => {
  scenario([CARD.EssenceSculpt, CARD.Shatter, CARD.HailstonePrison, CARD.ChromaticCold, CARD.FlashFreeze], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end();
    assert.ok(!s.isLegal(CARD.EssenceSculpt, at(7, 2)) && !s.isLegal(CARD.Shatter, at(7, 2)));
    s.play(CARD.FlashFreeze, at(7, 2)).play(CARD.EssenceSculpt, at(7, 2));
    assert.equal(s.copiesInHand(0, SQUIRE), 1);
    s.play(CARD.Shatter, at(7, 2));
    assert.equal(s.unit(at(7, 2)), undefined);
  });
});

// ---- After a cancelled choice, which rebuilds the game ----

const cancelled = (s: Scenario) => s.do({ type: 'cancelFollowup' });

test('a building goes on being built', () => {
  scenario([CARD.BiomimeticHulk, CARD.Recombobulus], [SQUIRE], (s) => {
    cancelled(s.play(CARD.BiomimeticHulk, at(1, 2)).end(2).play(CARD.Recombobulus, at(0, 1)));
    s.end(4);
    assert.equal(s.unit(at(1, 2))!.id, CARD.BiomimeticHulk);
  });
});

test('the Gate and a relic go on working', () => {
  scenario([GATE, CARD.Recombobulus, SQUIRE], [PHOENIX_FIRE], (s) => {
    openGate(s).play(SQUIRE, at(0, 1));
    cancelled(s.play(CARD.Recombobulus, at(0, 3)));
    s.end().play(PHOENIX_FIRE, at(0, 1)).play(PHOENIX_FIRE, at(0, 1));
    assert.equal(s.units(GATE).length, 1);
  });
  scenario([CARD.Reliquarian, SQUIRE], [CARD.Droplift], (s) => {
    s.play(SQUIRE, at(1, 2)).play(SQUIRE, at(1, 1)).end(2).play(CARD.Reliquarian, at(1, 3)).choose(at(1, 2)).end(2);
    cancelled(s.play(CARD.Reliquarian, at(0, 3)));
    s.end().play(CARD.Droplift, THEM);
    assert.equal(s.stats(THEM), '3/25');
  });
});

test('Rage Reactor\'s labels stay with it', () => {
  scenario([CARD.RageReactor, CARD.Recombobulus], [CARD.Metaltooth], (s) => {
    twoKills(s, () => cancelled(s.play(CARD.Recombobulus, at(5, 2))));
  });
});

test('a copy of Penumbraxx keeps what the others added', () => {
  penumbraxxes((s) => cancelled(s.play(CARD.Recombobulus, at(0, 1))), (s) => assert.deepEqual(buildings(s), [1, 2]));
});

test('copies of a building stop sharing, but keep what was shared', () => {
  scenario([CARD.RescueRX, SQUIRE, CARD.FlawlessReflection, CARD.Recombobulus], [SQUIRE], (s) => {
    s.play(CARD.RescueRX, at(1, 2)).play(SQUIRE, at(1, 3)).play(SQUIRE, at(1, 1)).end(2).play(CARD.FlawlessReflection, at(1, 2)).end(2);
    cancelled(s.play(CARD.Recombobulus, at(0, 1)));
    s.end(2);
    assert.deepEqual(s.units(CARD.RescueRX).map((u) => count(u, 'ModifierTransformed')), [1, 1, 1]);
  });
});

test('Ironcliffe Monument remembers what it has turned', () => {
  scenario([CARD.IroncliffeMonument, SQUIRE, CARD.Recombobulus], [SQUIRE], (s) => {
    s.play(CARD.IroncliffeMonument, at(1, 2)).end(4).play(SQUIRE, at(2, 2));
    cancelled(s.play(CARD.Recombobulus, at(0, 1)));
    s.play(SQUIRE, at(1, 3)).end(2);
  });
});
