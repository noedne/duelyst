import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario, type Scenario } from './scenario.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // a 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const SUN_BLOOM = CARD.SunBloom; // dispels 2x2
const DOMINATE_WILL = CARD.DominateWill; // steals a minion next to your general
const TRUE_STRIKE = CARD.TrueStrike; // 2 damage to a minion

const MECHAZ0R = CARD.MECHAZ0R;
const HELM = CARD.HelmOfMECHAZ0R; // 1 mana
const WINGS = CARD.WingsOfMECHAZ0R;
const CHASSIS = CARD.ChassisOfMECHAZ0R;
const REXX = CARD.AlterRexx;

const WIND_DERVISH = CARD.WindDervish; // 2/2 Rush, gone at the end of the turn
const IRON_DERVISH = CARD.IronDervish; // an ordinary 2/2
const ETHEREAL = CARD.EtherealObelysk; // 0/6
const FIREBLAZE = CARD.FireblazeObelysk; // Dervishes +1 Attack
const WINDSTORM = CARD.WindstormObelysk; // Dervishes +1 Health
const DUNECASTER = CARD.Dunecaster;
const ORB_WEAVER = CARD.OrbWeaver;
const THIRD_WISH = CARD.ScionsThirdWish;
const STARS_FURY = CARD.StarsFury;

const ME = at(0, 2);
const FOE = at(8, 2);

const ids = (s: Scenario, player: 0 | 1) => s.state.board.map((i) => s.state.cards[i]!)
  .filter((c) => c.kind === 'unit' && !c.general && c.owner === player).map((c) => c.id);
const dervishes = (s: Scenario, player: 0 | 1) => s.state.board.map((i) => s.state.cards[i]!)
  .filter((c) => c.id === WIND_DERVISH && c.owner === player);
const inHand = (s: Scenario, player: 0 | 1, id: number) => s.state.players[player].hand
  .filter((i) => i !== null && s.state.cards[i]!.id === id).length;
const count = (s: Scenario, p: { x: number; y: number }, type: string) => s.unit(p)!.modifiers.filter((m) => m.type === type).length;
const waiting = (s: Scenario) => s.state.followUp !== null;
const meet = (s: Scenario) => s.move(ME, at(2, 2)).end().move(FOE, at(6, 2)).end().move(at(2, 2), at(4, 2));
const BETWEEN = at(5, 2);

// ---- MECHAZ0R ----

const SPOTS = [at(0, 1), at(0, 3), at(1, 1), at(1, 2), at(1, 3)];

test('the fifth part summons MECHAZ0R on any free tile, and then the count starts again', () => {
  scenario([HELM], [HELM], (s) => {
    for (const spot of SPOTS.slice(0, 4)) {
      s.play(HELM, spot);
      assert.ok(!waiting(s));
    }
    s.end().play(HELM, at(7, 2)); // the opponent's parts are counted separately
    assert.ok(!waiting(s));
    s.end().play(HELM, SPOTS[4]!);
    assert.ok(waiting(s));
    assert.ok(s.choices('followup').includes('7,3'));
    assert.ok(!s.choices('followup').includes('7,2'));
    s.choose(at(4, 0)); // a mana tile will do
    assert.equal(s.unit(at(4, 0))!.id, MECHAZ0R);
    assert.equal(count(s, ME, 'PlayerModifierMechazorSummoned'), 1);
    s.end(2).play(HELM, at(0, 4));
    assert.ok(!waiting(s));
  });
});

test('a second MECHAZ0R takes five more parts', () => {
  scenario([HELM], [SQUIRE], (s) => {
    const spots = [...SPOTS, at(0, 0), at(0, 4), at(1, 0), at(1, 4), at(2, 2)];
    let built = 0;
    spots.forEach((spot, i) => {
      if (!s.state.players[0].hand.some((c) => c !== null)) s.end(2);
      s.play(HELM, spot);
      assert.equal(waiting(s), i === 4 || i === 9);
      if (waiting(s)) {
        s.choose(at(4 + built, 0));
        built += 1;
      }
    });
    assert.equal(ids(s, 0).filter((id) => id === MECHAZ0R).length, 2);
  });
});

test('cancelling takes the fifth part back, progress included', () => {
  scenario([HELM], [SQUIRE], (s) => {
    for (const spot of SPOTS) s.play(HELM, spot);
    s.do({ type: 'cancelFollowup' });
    assert.equal(count(s, ME, 'PlayerModifierMechazorBuildProgress'), 4);
    assert.equal(s.unit(SPOTS[4]!), undefined);
    s.play(HELM, at(0, 0)).choose(at(8, 4));
    assert.equal(s.unit(at(8, 4))!.id, MECHAZ0R);
  });
});

test('progress survives whatever happens to the parts, or to the general', () => {
  scenario([HELM], [PHOENIX_FIRE, SUN_BLOOM], (s) => {
    for (const spot of SPOTS.slice(0, 4)) s.play(HELM, spot);
    s.end().play(SUN_BLOOM, at(0, 2)).play(PHOENIX_FIRE, at(0, 1)).end();
    s.play(HELM, at(0, 0));
    assert.ok(waiting(s));
  });
});

test('a general can’t be made to forget a MECHAZ0R it has built', () => {
  scenario([HELM], [SUN_BLOOM], (s) => {
    for (const spot of SPOTS) s.play(HELM, spot);
    s.choose(at(4, 0)).end().play(SUN_BLOOM, at(0, 2)).end();
    s.play(HELM, at(0, 0));
    assert.ok(!waiting(s));
  });
});

test('the parts are minions with keywords of their own', () => {
  scenario([WINGS, CHASSIS], [PHOENIX_FIRE], (s) => {
    s.play(WINGS, at(5, 4)).play(CHASSIS, at(1, 2)).end();
    s.play(PHOENIX_FIRE, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/4');
    assert.equal(count(s, ME, 'PlayerModifierMechazorBuildProgress'), 2);
  });
});

test('Alter Rexx: another MECHAZ0R in hand each time, even from hand', () => {
  scenario([HELM, HELM, HELM, REXX], [SQUIRE], (s) => {
    s.play(REXX, at(1, 2));
    let i = 0;
    for (const spot of [...SPOTS.slice(0, 3), at(1, 3), at(0, 0)]) {
      if (s.state.players[0].mana < 1 || !inHand(s, 0, HELM)) s.end(2);
      s.play(HELM, spot);
      i += 1;
      assert.equal(waiting(s), i === 5);
    }
    s.choose(at(4, 1));
    assert.equal(inHand(s, 0, MECHAZ0R), 1);
    s.end(2).play(MECHAZ0R, at(5, 4)); // costs 4, and uses up no parts
    assert.equal(inHand(s, 0, MECHAZ0R), 1);
    assert.equal(count(s, ME, 'PlayerModifierMechazorSummoned'), 1);
  });
});

test('Alter Rexx ignores the opponent’s MECHAZ0R', () => {
  scenario([HELM], [REXX], (s) => {
    for (const spot of SPOTS.slice(0, 4)) s.play(HELM, spot);
    s.end().play(REXX, at(7, 2)).end();
    s.play(HELM, SPOTS[4]!).choose(at(4, 0));
    assert.equal(inHand(s, 0, MECHAZ0R) + inHand(s, 1, MECHAZ0R), 0);
  });
});

// ---- Obelysks and Dervishes ----

test('an obelysk summons a Dervish that can act at once and is gone when the turn ends', () => {
  scenario([ETHEREAL], [SQUIRE], (s) => {
    s.play(ETHEREAL, at(1, 2));
    assert.ok(!s.canMove(at(1, 2)));
    s.end();
    assert.equal(dervishes(s, 0).length, 0); // not at the start of the opponent's turn
    s.end();
    const [dervish] = dervishes(s, 0);
    assert.ok(dervish && s.canMove(dervish));
    assert.ok(!s.canMove(at(1, 2)));
    assert.deepEqual(s.targets(at(1, 2)), []);
    s.end();
    assert.equal(dervishes(s, 0).length, 0);
    assert.ok(s.lastEvents().some((e) => e.type === 'RemoveAction'));
    assert.ok(!s.lastEvents().some((e) => e.type === 'DieAction')); // leaving is not dying
  });
});

test('obelysks strengthen every Dervish you have, and dispelling one stops all it does but not its stillness', () => {
  scenario([FIREBLAZE, WINDSTORM, IRON_DERVISH], [SUN_BLOOM], (s) => {
    s.play(FIREBLAZE, at(0, 1)).play(WINDSTORM, at(0, 3)).play(IRON_DERVISH, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/3');
    s.end().play(SUN_BLOOM, at(0, 0)).end();
    assert.equal(s.stats(at(1, 2)), '2/3');
    assert.equal(dervishes(s, 0).length, 1);
    assert.equal(s.stats(dervishes(s, 0)[0]!), '2/3');
    assert.ok(!s.canMove(at(0, 1)));
  });
});

test('nothing gives an obelysk Attack', () => {
  const ROAR = { x: 1, y: 2 }; // the Bloodbound Spell: +2 Attack next to your general
  scenario([ETHEREAL, CARD.FirstSwordOfAkrane], [SQUIRE], (s) => {
    s.play(ETHEREAL, at(1, 2)).play(CARD.FirstSwordOfAkrane, at(1, 1)).end(4).spell(ROAR); // and First Sword of Akrane
    assert.equal(s.stats(at(1, 2)), '0/6');
  });
});

test('a stolen obelysk works for the thief', () => {
  scenario([ETHEREAL], [DOMINATE_WILL], (s) => {
    meet(s).play(ETHEREAL, BETWEEN).end().play(DOMINATE_WILL, BETWEEN).end();
    assert.equal(dervishes(s, 0).length, 0);
    s.end();
    assert.equal(dervishes(s, 1).length, 1);
  });
});

test('Dunecaster: a Wind Dervish stays for good', () => {
  scenario([ETHEREAL, DUNECASTER], [SQUIRE], (s) => {
    s.play(ETHEREAL, at(1, 2)).end(2);
    const [dervish] = dervishes(s, 0);
    const spot = [at(0, 1), at(0, 3)].find((p) => !s.unit(p))!;
    s.play(DUNECASTER, spot);
    assert.deepEqual(s.choices('followup'), [`${dervish!.x},${dervish!.y}`]);
    s.choose(at(dervish!.x, dervish!.y));
    assert.equal(s.stats(dervish!), '4/4');
    s.end(2);
    assert.equal(s.stats(dervish!), '4/4');
    assert.equal(dervishes(s, 0).length, 2);
  });
});

test('Dunecaster needs another Dervish, and any kind will do', () => {
  scenario([DUNECASTER, IRON_DERVISH, SQUIRE], [IRON_DERVISH], (s) => {
    s.play(SQUIRE, at(1, 3)).play(DUNECASTER, at(1, 2));
    assert.ok(!waiting(s));
    s.play(IRON_DERVISH, at(1, 1)).play(DUNECASTER, at(0, 1));
    assert.deepEqual(s.choices('followup'), ['1,1', '1,2']); // itself a Dervish
    s.choose(at(1, 1));
    assert.equal(s.stats(at(1, 1)), '4/4');
  });
});

test('a dispelled Dervish still leaves', () => {
  scenario([ETHEREAL, SUN_BLOOM], [SQUIRE], (s) => {
    s.play(ETHEREAL, at(1, 2)).end(2);
    const [dervish] = dervishes(s, 0);
    if (dervish!.x > 7 || dervish!.y > 3) s.skip();
    s.play(SUN_BLOOM, at(dervish!.x, dervish!.y));
    assert.ok(!s.canMove(dervish!)); // without Rush it has to wait, which it can't
    s.end();
    assert.equal(dervishes(s, 0).length, 0);
  });
});

test('Orb Weaver summons another, which makes no copy of its own', () => {
  scenario([ORB_WEAVER], [SQUIRE], (s) => {
    s.play(ORB_WEAVER, at(1, 2));
    assert.ok(s.choices('followup').includes('2,3'));
    assert.ok(!s.choices('followup').includes('3,2'));
    s.choose(at(2, 3));
    assert.deepEqual(ids(s, 0), [ORB_WEAVER, ORB_WEAVER]);
    assert.ok(!waiting(s));
    assert.equal(s.stats(at(2, 3)), '2/2');
  });
});

test('a copy counts as summoned, for either player’s cards that watch for that', () => {
  scenario([ORB_WEAVER, CARD.PortalGuardian], [CARD.CrimsonOculus], (s) => {
    const guardian = at(0, 1);
    const oculus = at(7, 2);
    s.play(CARD.PortalGuardian, guardian).end().play(CARD.CrimsonOculus, oculus).end();
    const atk = () => [guardian, oculus].map((p) => Number(s.stats(p).split('/')[0]));
    const [mine, theirs] = atk();
    s.play(ORB_WEAVER, at(1, 2)).choose(at(2, 3));
    assert.ok(s.lastEvents().some((e) => e.type === 'CloneEntityAction'));
    assert.deepEqual(atk(), [mine! + 2, theirs! + 2]); // once for the Orb Weaver, once for its copy
  });
});

test('Star’s Fury: a Dervish before every enemy whose front is free', () => {
  scenario([STARS_FURY, SQUIRE], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 3)).play(SQUIRE, at(7, 2)).end();
    s.play(STARS_FURY, at(4, 4));
    // The general's front is taken by a Squire.
    assert.deepEqual(dervishes(s, 0).map(({ x, y }) => `${x},${y}`).sort(), ['6,2', '6,3']);
    assert.ok(s.canMove(at(6, 2)));
  });
  scenario([SQUIRE], [STARS_FURY], (s) => { // from the other side
    s.play(SQUIRE, at(1, 3)).end().play(STARS_FURY, at(4, 4));
    assert.deepEqual(dervishes(s, 1).map(({ x, y }) => `${x},${y}`).sort(), ['1,2', '2,3']);
    const hand = s.state.players[1].hand.findIndex((i) => i !== null);
    assert.ok(!s.pair.legal().some((c) => c.type === 'play' && c.hand === hand && c.at.x === 1 && c.at.y === 2));
  });
});

test('Star’s Fury: nothing appears before an enemy at the very edge', () => {
  scenario([STARS_FURY], [WINGS], (s) => {
    s.end().play(WINGS, at(0, 4)).end().play(STARS_FURY, at(4, 4));
    assert.deepEqual(dervishes(s, 0).map(({ x, y }) => `${x},${y}`), ['7,2']);
  });
});

test('Scion’s Third Wish is for Dervishes', () => {
  scenario([THIRD_WISH, IRON_DERVISH, SQUIRE], [TRUE_STRIKE], (s) => {
    s.play(SQUIRE, at(1, 1)).play(IRON_DERVISH, at(1, 2));
    const aims = s.pair.legal().filter((c) => c.type === 'play' && s.state.cards[s.state.players[0].hand[c.hand]!]!.id === THIRD_WISH);
    assert.equal(new Set(aims.map((c) => JSON.stringify('at' in c && c.at))).size, 1);
    s.play(THIRD_WISH, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '5/5');
  });
});
