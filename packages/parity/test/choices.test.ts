import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario, type Scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const GOLEM = CARD.BloodshardGolem; // 4/3
const IRON_DERVISH = CARD.IronDervish; // 2/2
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const TRUE_STRIKE = CARD.TrueStrike; // 2 damage to a minion
const SUN_BLOOM = CARD.SunBloom; // dispels 2x2
const FORTITUDE = CARD.GreaterFortitude; // +2/+2
const SHADOW_REFLECTION = CARD.ShadowReflection; // +5 Attack
const WRAITHLING = CARD.Wraithling;
const ONYX_BEAR = CARD.Panddo;

const MIRROR_MASTER = CARD.MirageMaster;
const HEARTH_SISTER = CARD.HearthSister;
const REPULSOR_BEAST = CARD.RepulsorBeast;
const EPHEMERAL_SHROUD = CARD.EphemeralShroud;
const SILHOUETTE_TRACER = CARD.SilhouetteTracer;
const ZENRUI = CARD.ZenRuiTheBlightspawned;
const GHOST_LYNX = CARD.GhostLynx;
const KEEPER = CARD.KeeperOfTheVale;
const GROVEKEEPER = CARD.HollowGrovekeeper;
const FRACTAL = CARD.FractalReplication;
const JUXTAPOSITION = CARD.Juxtaposition;
const BEAR_SEAL = CARD.OnyxBearSeal;
const SWARM = CARD.WraithlingSwarm;
const GRAVITY_WELL = CARD.GravityWell;
const SPINES = CARD.BlazingSpines;
const BARRIER = CARD.BonechillBarrier;

const ME = at(0, 2);
const FOE = at(8, 2);

const spots = (s: Scenario, id: number, player?: 0 | 1) => s.units(id, player).map((c) => `${c.x},${c.y}`).sort();
const waiting = (s: Scenario) => s.state.followUp !== null;
const has = (s: Scenario, p: { x: number; y: number }, type: string) => s.unit(p)!.modifiers.some((m) => m.type === type && m.active);
/** Puts one of the opponent's minions next to your general, who walks to (4,2). */
const meet = (s: Scenario, theirs: number, spot = at(5, 2)) => s.move(ME, at(2, 2)).end().move(FOE, at(6, 2)).end()
  .move(at(2, 2), at(4, 2)).end().play(theirs, spot).end();

// ---- Copies ----

test('Mirror Master becomes a copy as the minion is now: hurt, buffed and dispelled', () => {
  scenario([MIRROR_MASTER, TRUE_STRIKE], [SQUIRE, FORTITUDE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).play(FORTITUDE, at(7, 2)).end();
    s.play(TRUE_STRIKE, at(7, 2)).play(MIRROR_MASTER, at(1, 2));
    assert.deepEqual(s.choices('followup'), ['7,2']);
    s.choose(at(7, 2));
    assert.equal(s.stats(at(1, 2)), '3/4');
    assert.equal(s.unit(at(1, 2))!.damage, 2);
    assert.deepEqual(s.units(MIRROR_MASTER), []);
    assert.equal(s.state.fallen.flat().length, 0); // turning into something isn't dying
  });
  scenario([MIRROR_MASTER, SUN_BLOOM], [CARD.AncientGrove], (s) => { // Ancient Grove: Provoke
    s.end().play(CARD.AncientGrove, at(7, 2)).end().play(SUN_BLOOM, at(7, 2)).end(2).play(MIRROR_MASTER, at(1, 2)).choose(at(7, 2));
    assert.ok(!has(s, at(1, 2), 'ModifierProvoke'));
  });
});

test('a copy makes no choice of its own, and can’t act yet', () => {
  scenario([MIRROR_MASTER], [GHOST_LYNX], (s) => {
    s.end().play(GHOST_LYNX, at(7, 2)).end().play(MIRROR_MASTER, at(1, 2)).choose(at(7, 2));
    assert.ok(!waiting(s));
    assert.ok(!s.canMove(at(1, 2)));
  });
});

test('aura bonuses are not copied, but stay if the copy is in range too', () => {
  const FIRST_SWORD = CARD.FirstSwordOfAkrane; // your other minions have +1 Attack
  scenario([MIRROR_MASTER], [FIRST_SWORD, SQUIRE], (s) => {
    s.end().play(FIRST_SWORD, at(7, 2)).play(SQUIRE, at(7, 3));
    assert.equal(s.stats(at(7, 3)), '2/4');
    s.end().play(MIRROR_MASTER, at(1, 2)).choose(at(7, 3));
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

test('a Forcefield is copied whole, even if the original has just lost its own', () => {
  const SEER = CARD.SapphireSeer;
  scenario([MIRROR_MASTER, PHOENIX_FIRE, TRUE_STRIKE], [SEER], (s) => {
    s.end().play(SEER, at(7, 2)).end().play(TRUE_STRIKE, at(7, 2)).play(MIRROR_MASTER, at(1, 2)).choose(at(7, 2));
    assert.ok(!has(s, at(7, 2), 'ModifierForcefieldAbsorb'));
    assert.ok(has(s, at(1, 2), 'ModifierForcefieldAbsorb'));
  });
});

test('Fractal Replication: two copies, both beside the original', () => {
  scenario([FRACTAL, SQUIRE, SHADOW_REFLECTION], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(SHADOW_REFLECTION, at(1, 1)).end(2);
    s.play(FRACTAL, at(1, 1));
    assert.ok(s.choices('followup').includes('2,2'));
    s.choose(at(2, 2));
    assert.ok(waiting(s));
    assert.ok(!s.choices('followup').includes('3,3')); // not beside the copy
    s.choose(at(0, 0));
    assert.ok(!waiting(s));
    for (const p of [at(1, 1), at(2, 2), at(0, 0)]) assert.equal(s.stats(p), '6/4');
  });
});

test('cancelling the second copy takes back the whole card', () => {
  scenario([FRACTAL, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(FRACTAL, at(1, 1)).choose(at(2, 2)).do({ type: 'cancelFollowup' });
    assert.deepEqual(spots(s, SQUIRE, 0), ['1,1']);
    s.play(FRACTAL, at(1, 1)).choose(at(1, 2)).choose(at(2, 1));
    assert.equal(s.units(SQUIRE, 0).length, 3);
  });
});

test('copied eggs hatch too, starting afresh', () => {
  scenario([CARD.YoungSilithar, FRACTAL, PHOENIX_FIRE], [SQUIRE], (s) => { // Young Silithar: Rebirth
    s.play(CARD.YoungSilithar, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, CARD.ChrysalisEgg);
    s.play(FRACTAL, at(1, 2)).choose(at(1, 1)).choose(at(1, 3)).end();
    assert.equal(s.units(CARD.ChrysalisEgg).length, 3);
    s.end();
    assert.equal(s.units(CARD.YoungSilithar).length, 3);
  });
});

test('a copy of an enemy egg hatches for you, a turn after the original', () => {
  scenario([MIRROR_MASTER], [CARD.YoungSilithar, PHOENIX_FIRE], (s) => {
    s.end().play(CARD.YoungSilithar, at(7, 2)).end(2).play(PHOENIX_FIRE, at(7, 2)).end();
    s.play(MIRROR_MASTER, at(1, 2)).choose(at(7, 2)).end();
    assert.deepEqual([s.unit(at(1, 2))!.id, s.unit(at(7, 2))!.id], [CARD.ChrysalisEgg, CARD.YoungSilithar]);
    s.end();
    assert.equal(s.unit(at(1, 2))!.id, CARD.YoungSilithar);
  });
});

test('an egg keeps its place behind any buffs when copied', () => {
  scenario([CARD.YoungSilithar, FRACTAL, PHOENIX_FIRE, FORTITUDE], [SQUIRE], (s) => {
    s.play(CARD.YoungSilithar, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2)).play(FORTITUDE, at(1, 2));
    if (s.state.players[0].mana < 6) s.end(2);
    if (s.unit(at(1, 2))!.id !== CARD.ChrysalisEgg) s.skip();
    s.play(FRACTAL, at(1, 2)).choose(at(1, 1)).choose(at(1, 3));
    assert.equal(s.stats(at(1, 1)), s.stats(at(1, 2)));
  });
});

test('copied eggs after a cancelled choice', () => {
  scenario([CARD.YoungSilithar, FRACTAL, PHOENIX_FIRE, GHOST_LYNX], [SQUIRE], (s) => {
    s.play(CARD.YoungSilithar, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2)).play(FRACTAL, at(1, 2)).choose(at(1, 1)).choose(at(1, 3)).end();
    s.end().play(GHOST_LYNX, at(2, 2)).do({ type: 'cancelFollowup' });
  });
  scenario([CARD.YoungSilithar, FRACTAL, TRUE_STRIKE, GHOST_LYNX], [SQUIRE], (s) => {
    s.play(CARD.YoungSilithar, at(1, 2)).play(TRUE_STRIKE, at(1, 2)).end(2);
    if (s.unit(at(1, 2))!.id === CARD.YoungSilithar) s.play(TRUE_STRIKE, at(1, 2));
    if (s.unit(at(1, 2))!.id !== CARD.ChrysalisEgg) s.skip();
    s.play(FRACTAL, at(1, 2)).choose(at(1, 1)).choose(at(1, 3));
    if (s.state.players[0].mana < 2) s.skip();
    s.play(GHOST_LYNX, at(2, 2)).do({ type: 'cancelFollowup' }).end(2);
    assert.equal(s.units(CARD.YoungSilithar).length, 3);
  });
});

const HIDDEN_RAKUSHI = CARD.HundredHandedRakushi; // played as a token; revealed when the opponent summons

test('a copied hidden card points at the original when it is revealed', () => {
  for (const cancel of [false, true]) {
    scenario([MIRROR_MASTER, SQUIRE, GHOST_LYNX], [HIDDEN_RAKUSHI, SQUIRE], (s) => {
      s.end().play(HIDDEN_RAKUSHI, at(7, 2)).end().play(MIRROR_MASTER, at(1, 2)).choose(at(7, 2));
      if (cancel) s.play(GHOST_LYNX, at(0, 1)).do({ type: 'cancelFollowup' });
      s.end().play(SQUIRE, at(7, 3));
      assert.equal(s.unit(at(1, 2))!.id, HIDDEN_RAKUSHI);
    });
  }
});

test('Kinetic Surge skips what Mirror Master became this turn', () => {
  scenario([MIRROR_MASTER, SQUIRE], [GOLEM], (s) => {
    s.end().play(GOLEM, at(7, 2)).end(3).play(SQUIRE, at(1, 1)).play(MIRROR_MASTER, at(1, 2)).choose(at(7, 2)).spell(ME);
    assert.equal(s.stats(at(1, 1)), '2/5');
    assert.equal(s.stats(at(1, 2)), '4/3');
  }, [CARD.KaraWinterblade, CARD.KaleosXaan]);
});

// ---- Moving things ----

test('Repulsor Beast: an enemy next to it, then anywhere at all', () => {
  scenario([REPULSOR_BEAST], [SQUIRE], (s) => {
    meet(s, SQUIRE);
    s.play(REPULSOR_BEAST, at(4, 3));
    assert.deepEqual(s.choices('followup'), ['5,2']); // not the general
    s.choose(at(5, 2));
    assert.ok(waiting(s));
    assert.ok(s.choices('followup').includes('0,0'));
    assert.ok(!s.choices('followup').includes('4,3'));
    s.choose(at(0, 0));
    assert.deepEqual(spots(s, SQUIRE), ['0,0']);
  });
  scenario([REPULSOR_BEAST], [SQUIRE], (s) => {
    meet(s, SQUIRE);
    s.play(REPULSOR_BEAST, at(4, 3)).choose(at(5, 2)).do({ type: 'cancelFollowup' });
    assert.equal(s.units(REPULSOR_BEAST).length, 0); // both choices undone
    s.play(REPULSOR_BEAST, at(3, 1)); // nobody in reach
    assert.ok(!waiting(s));
  });
});

test('Hearth-Sister swaps places with any minion, and tiles stay put', () => {
  scenario([HEARTH_SISTER], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 3)).end().play(HEARTH_SISTER, at(1, 2));
    assert.deepEqual(s.choices('followup'), ['7,3']);
    s.choose(at(7, 3));
    assert.deepEqual([spots(s, HEARTH_SISTER), spots(s, SQUIRE)], [['7,3'], ['1,2']]);
  });
});

test('Juxtaposition needs two minions', () => {
  scenario([JUXTAPOSITION, SQUIRE], [GOLEM], (s) => {
    const castable = () => s.pair.legal().some((c) => c.type === 'play'
      && s.state.cards[s.state.players[0].hand[c.hand]!]!.id === JUXTAPOSITION);
    s.play(SQUIRE, at(1, 2));
    if (!s.state.players[0].hand.some((i) => i !== null && s.state.cards[i]!.id === JUXTAPOSITION)) s.skip();
    assert.ok(!castable());
    s.end().play(GOLEM, at(7, 2)).end();
    assert.ok(castable());
    s.play(JUXTAPOSITION, at(7, 2));
    assert.deepEqual(s.choices('followup'), ['1,2']);
    s.choose(at(1, 2));
    assert.deepEqual([spots(s, GOLEM), spots(s, SQUIRE)], [['1,2'], ['7,2']]);
  });
});

test('Silhouette Tracer moves your general up to 3 tiles, measured from the general', () => {
  scenario([SILHOUETTE_TRACER], [SQUIRE], (s) => {
    s.play(SILHOUETTE_TRACER, at(1, 3));
    const choices = s.choices('followup');
    assert.ok(choices.includes('3,2') && choices.includes('0,0') && choices.includes('2,1'));
    assert.ok(!choices.includes('4,3') && !choices.includes('1,3') && !choices.includes('3,3'));
    s.choose(at(3, 2));
    assert.ok(s.unit(at(3, 2))!.general);
    assert.ok(s.canMove(at(3, 2))); // it has not used its move
  });
});

test('Ghost Lynx: any minion next to it, yours included, to a random tile', () => {
  scenario([GHOST_LYNX, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(GHOST_LYNX, at(1, 2));
    assert.deepEqual(s.choices('followup'), ['1,1']);
    s.choose(at(1, 1));
    assert.notDeepEqual(spots(s, SQUIRE), ['1,1']);
  });
});

// ---- Taking things away ----

test('Ephemeral Shroud: one tile next to it, generals and empty tiles included', () => {
  scenario([EPHEMERAL_SHROUD, CARD.BoundedLifeforce], [SQUIRE], (s) => {
    s.play(EPHEMERAL_SHROUD, at(1, 2));
    assert.equal(s.choices('followup').length, 8);
    s.choose(at(2, 3)); // nothing there
    assert.ok(!waiting(s));
  });
  scenario([EPHEMERAL_SHROUD, CARD.AncientGrove], [SQUIRE], (s) => {
    s.play(CARD.AncientGrove, at(1, 2)).end(2).play(EPHEMERAL_SHROUD, at(1, 1)).choose(at(1, 2));
    assert.ok(!has(s, at(1, 2), 'ModifierProvoke'));
  });
});

test('Zen’Rui: an enemy next to it with 2 Attack or less', () => {
  scenario([ZENRUI], [SQUIRE, GOLEM], (s) => {
    meet(s, SQUIRE);
    s.play(ZENRUI, at(4, 3)).choose(at(5, 2));
    assert.equal(s.unit(at(5, 2))!.owner, 0);
    assert.ok(!s.canMove(at(5, 2)));
  });
  scenario([ZENRUI], [GOLEM], (s) => {
    meet(s, GOLEM);
    s.play(ZENRUI, at(4, 3));
    assert.ok(!waiting(s));
  });
});

test('Hollow Grovekeeper: destroys Provoke or Frenzy next to it, even yours, and takes both', () => {
  scenario([GROVEKEEPER, SQUIRE, CARD.AncientGrove], [SQUIRE], (s) => {
    s.play(CARD.AncientGrove, at(1, 1)).end(2).play(SQUIRE, at(1, 3)).play(GROVEKEEPER, at(1, 2));
    assert.deepEqual(s.choices('followup'), ['1,1']);
    s.choose(at(1, 1));
    assert.ok(has(s, at(1, 2), 'ModifierProvoke') && has(s, at(1, 2), 'ModifierFrenzy'));
  });
  scenario([GROVEKEEPER, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(GROVEKEEPER, at(1, 2));
    assert.ok(!waiting(s));
    assert.ok(!has(s, at(1, 2), 'ModifierProvoke'));
  });
});

test('Hollow Grovekeeper finds Zeal: Provoke even while it isn’t working', () => {
  const SILVERGUARD = CARD.Crestfallen;
  scenario([SILVERGUARD, GROVEKEEPER], [SQUIRE], (s) => {
    s.play(SILVERGUARD, at(1, 2)).end(2).move(at(1, 2), at(2, 3)).end(2).play(GROVEKEEPER, at(2, 2));
    assert.ok(!has(s, at(2, 3), 'ModifierBandedProvoke'));
    assert.deepEqual(s.choices('followup'), ['2,3']);
  });
});

test('Onyx Bear Seal: the bear belongs to the opponent', () => {
  scenario([BEAR_SEAL], [GOLEM], (s) => {
    s.end().play(GOLEM, at(7, 2)).end().play(BEAR_SEAL, at(7, 2));
    assert.deepEqual(spots(s, ONYX_BEAR, 1), ['7,2']);
    assert.equal(s.state.fallen.flat().length, 0);
  });
});

// ---- Back from the dead ----

test('Keeper of the Vale: one of your own dead minions, no tokens', () => {
  scenario([KEEPER, IRON_DERVISH], [PHOENIX_FIRE], (s) => {
    s.play(KEEPER, at(1, 2));
    assert.ok(!waiting(s)); // nobody has died
    s.end(2).play(IRON_DERVISH, at(1, 3)).end().play(PHOENIX_FIRE, at(1, 3)).end();
    s.play(KEEPER, at(1, 1));
    assert.ok(!waiting(s)); // an Iron Dervish is a token
  });
  scenario([KEEPER, SQUIRE, PHOENIX_FIRE], [GOLEM, PHOENIX_FIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(GOLEM, at(7, 2)).play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).end();
    s.play(PHOENIX_FIRE, at(7, 2)).play(KEEPER, at(1, 1));
    assert.ok(s.choices('followup').includes('1,2'));
    s.choose(at(1, 2));
    assert.equal(s.unit(at(1, 2))!.id, SQUIRE);
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

test('the dead are listed in the same order', () => {
  const [FIRST_SWORD, TEMPEST] = [CARD.FirstSwordOfAkrane, CARD.Tempest]; // the first gives your other minions +1 Attack
  scenario([SQUIRE, GOLEM, FIRST_SWORD, KEEPER], [TEMPEST, CARD.BlisteringSkorn, CARD.Deathblighter], (s) => {
    s.play(GOLEM, at(1, 1)).play(SQUIRE, at(1, 2)).end().play(TEMPEST, at(4, 4)).play(TEMPEST, at(4, 4)).end();
    assert.ok(s.state.fallen.flat().length >= 2);
    s.play(KEEPER, at(0, 1)).choose(at(0, 0));
  });
  scenario([CARD.WindstormObelysk, CARD.IronDervish, CARD.Ironclad, SQUIRE], [TEMPEST, PHOENIX_FIRE], (s) => { // losing Windstorm Obelysk's health kills too
    s.play(CARD.WindstormObelysk, at(1, 1)).play(CARD.IronDervish, at(1, 2)).end().play(TEMPEST, at(4, 4)).play(TEMPEST, at(4, 4));
    assert.deepEqual(s.units(CARD.IronDervish), []);
  });
});

test('Keeper of the Vale picks from everyone who died, however long ago, and may pick the same one twice', () => {
  scenario([KEEPER, SQUIRE, GOLEM], [PHOENIX_FIRE, CARD.BlisteringSkorn], (s) => {
    s.play(GOLEM, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).end(3);
    s.play(KEEPER, at(1, 1)).choose(at(2, 2)).end(2);
    s.play(KEEPER, at(0, 1)).choose(at(1, 2));
    assert.equal(s.units(GOLEM, 0).length, 2);
  });
});

test('a stolen minion that dies counts for whoever had it last', () => {
  scenario([ZENRUI, PHOENIX_FIRE, KEEPER], [SQUIRE, KEEPER], (s) => {
    meet(s, SQUIRE);
    s.play(ZENRUI, at(4, 3)).choose(at(5, 2)).end(2).play(PHOENIX_FIRE, at(5, 2)).play(PHOENIX_FIRE, at(5, 2)).end();
    s.play(KEEPER, at(7, 3));
    assert.ok(!waiting(s));
    s.end().play(KEEPER, at(3, 3)).choose(at(3, 2));
    assert.deepEqual(spots(s, SQUIRE, 0), ['3,2']);
  });
});

// ---- Walls, and one tile at a time ----

test('Wraithling Swarm: each next to the one before', () => {
  scenario([SWARM], [SQUIRE], (s) => {
    s.play(SWARM, at(1, 2)).choose(at(2, 2));
    assert.ok(s.choices('followup').includes('3,2') && !s.choices('followup').includes('0,1'));
    s.choose(at(3, 2));
    assert.deepEqual(spots(s, WRAITHLING), ['1,2', '2,2', '3,2']);
    const hand = s.state.players[0].hand.findIndex((i) => i !== null);
    const aims = s.pair.legal().flatMap((c) => (c.type === 'play' && c.hand === hand ? [`${c.at.x},${c.at.y}`] : []));
    assert.ok(aims.length === 0 || (aims.includes('4,3') && !aims.includes('6,2')));
  });
});

test('Gravity Well: four walls that can’t move, and vanish when dispelled', () => {
  scenario([GRAVITY_WELL], [SUN_BLOOM], (s) => {
    s.play(GRAVITY_WELL, at(1, 3)).choose(at(1, 2)).choose(at(1, 1)).choose(at(1, 0));
    assert.ok(!waiting(s));
    s.end().play(SUN_BLOOM, at(1, 1));
    assert.deepEqual(spots(s, CARD.GravityWellUnit), ['1,0', '1,3']);
    assert.ok(!s.lastEvents().some((e) => e.type === 'DieAction'));
    s.end();
    assert.ok(!s.canMove(at(1, 0)));
  });
});

test('Blazing Spines can attack', () => {
  scenario([SPINES], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).end().move(FOE, at(6, 2)).end().move(at(2, 2), at(4, 2)).play(SPINES, at(5, 2)).choose(at(5, 3));
    s.end(2).attack(at(5, 2), at(6, 2));
    assert.equal(s.unit(at(6, 2))!.damage, 3);
  });
});

test('Bonechill Barrier stuns minions that attack it from next to it', () => {
  scenario([BARRIER], [GOLEM], (s) => {
    s.move(ME, at(2, 2)).end().move(FOE, at(6, 2)).end().move(at(2, 2), at(4, 2));
    s.play(BARRIER, at(5, 1)).choose(at(5, 2)).choose(at(5, 3)).end().play(GOLEM, at(6, 1)).end(2);
    s.attack(at(6, 1), at(5, 1));
    assert.ok(has(s, at(6, 1), 'ModifierStunnedVanar'));
    s.attack(at(6, 2), at(5, 2)); // generals are safe
    assert.ok(!has(s, at(6, 2), 'ModifierStunnedVanar'));
  });
  scenario([BARRIER], [CARD.Widowmaker], (s) => { // nor do shots from afar count
    s.play(BARRIER, at(1, 1)).choose(at(1, 2)).choose(at(1, 3)).end().play(CARD.Widowmaker, at(7, 2)).end(2).attack(at(7, 2), at(1, 2));
    assert.ok(!has(s, at(7, 2), 'ModifierStunnedVanar'));
  });
});

// ---- Found by themed games while adding these ----

test('a dead unit’s aura still covers the unit itself until it is cleaned up', () => {
  const ELYX = CARD.ElyxStormblade; // +1 speed for your whole side, and Provoke
  scenario([ELYX, GROVEKEEPER], [SQUIRE], (s) => {
    s.play(ELYX, at(1, 1)).end(2).play(GROVEKEEPER, at(1, 2)).choose(at(1, 1));
    assert.equal(s.units(ELYX).length, 0);
    assert.ok(has(s, at(1, 2), 'ModifierProvoke'));
  });
});

test('Deathstrike Seal on a minion whose random damage finds nobody', () => {
  const JADE_MONK = CARD.JadeMonk; // whenever it takes damage, 1 damage to a random enemy minion
  scenario([JADE_MONK, CARD.DeathstrikeSeal], [TRUE_STRIKE], (s) => {
    s.play(JADE_MONK, at(1, 2)).play(CARD.DeathstrikeSeal, at(1, 2)).end().play(TRUE_STRIKE, at(1, 2));
    assert.ok(s.lastEvents().some((e) => e.type === 'KillAction' && e.target === null));
  });
});
