import test from 'node:test';
import assert from 'node:assert/strict';
import { statsOf } from '../../kernel/src/index.ts';
import { at, scenario, type Scenario } from './scenario.ts';

const SQUIRE = 14; // 1/4
const PHOENIX_FIRE = 20081; // 3 damage
const SPIRAL = 20084; // 8 damage
const TEMPEST = 20044; // 2 damage to everything
const DARK_TRANSFORMATION = 20061; // destroys an enemy minion
const FORTITUDE = 20116; // +2/+2 to a friendly minion
const SUN_BLOOM = 20064; // dispels 2x2
const ELIXIR = 20043; // heals 5
const FRACTAL = 20063;
const DAEMONIC_LURE = 20049; // 1 damage, then moves the target
const BEAM_SHOCK = 20109; // stuns
const ROCK = 11075; // Provoke
const MAIDEN = 16; // Zeal: heals completely at the end of your turn
const SCOUT = 10019; // Airdrop

const ANSWERS = 10986; // Eclipse deals damage it takes to the enemy general
const ZIR = 20;
const EXCELSIOUS = 33;
const SISTER = 124;
const ZENDO = 131;
const SCARAB = 209;
const HOWLER = 210;
const NOSHRAK = 237;
const JUGGERNAUT = 309;
const DARKSPINE = 316;
const VARIAX = 333;
const WISP = 506;
const EMBLA = 538;
const LOCKE = 10987;
const MOEBIUS = 10988;
const ROOK = 10990;
const ZURAEL = 10996;
const GRAILMASTER = 11010;
const PROPHET = 11016;
const BASTION = 11038;
const ELKOWL = 11076;
const NIGHT_WATCHER = 11080;
const WIND_STOPPER = 19010;
const AEGIS = 20120;

const WRAITHLING = 315;
const ME = at(0, 2);
const FOE = at(8, 2);

const general = (s: Scenario, player: 0 | 1) => Object.values(s.state.cards).find((c) => c.general && c.owner === player)!;
const units = (s: Scenario, id: number, player?: 0 | 1) => s.state.board.map((i) => s.state.cards[i]!)
  .filter((c) => c.id === id && (player === undefined || c.owner === player));
const types = (s: Scenario, p: { x: number; y: number }) => s.unit(p)!.modifiers.filter((m) => m.active).map((m) => m.type);


// ---- Zir ----

/** Takes a general down to nothing with Spiral Technique, 8 at a time. */
const killGeneral = (s: Scenario, target: { x: number; y: number }) => {
  for (let i = 0; i < 4 && s.state.status === 'active' && s.unit(target)?.general; i += 1) {
    s.play(SPIRAL, target);
    if (s.state.status === 'active') s.end(2);
  }
};

test('Zir keeps the Bloodbound Spell and what acts on the player, but not the artifacts', () => {
  scenario([ZIR, 10993, 30004, SQUIRE], [SPIRAL], (s) => {
    s.play(30004, ME).end(2).play(ZIR, at(1, 2)).end(2).play(10993, at(1, 3)).end();
    killGeneral(s, ME);
    assert.equal(s.state.status, 'active');
    assert.equal(general(s, 0).id, ZIR);
    assert.ok(types(s, at(1, 2)).includes('PlayerModifierReplaceCardModifier'));
    assert.ok(!general(s, 0).modifiers.some((m) => m.durability !== undefined));
    assert.ok(!types(s, at(1, 2)).includes('ModifierBackupGeneral'));
  });
});

test('a gift that moved to Zir still goes when the minion that gave it does', () => {
  scenario([ZIR, 10993, SQUIRE], [SPIRAL, DARK_TRANSFORMATION], (s) => {
    s.play(ZIR, at(1, 2)).end(2).play(10993, at(1, 3)).end();
    killGeneral(s, ME);
    s.play(DARK_TRANSFORMATION, at(1, 3));
    assert.ok(!types(s, at(1, 2)).includes('PlayerModifierReplaceCardModifier'));
  });
});

test('once Zir falls too, the game is over', () => {
  scenario([ZIR, SQUIRE], [SPIRAL], (s) => {
    s.play(ZIR, at(1, 2)).end();
    killGeneral(s, ME);
    killGeneral(s, at(1, 2));
    assert.equal(s.state.status, 'over');
  });
});

test('Sworn Defender heals when the general that just fell was hurt, though Zir has taken over', () => {
  const DEFENDER = 10955; // heals completely when your general is damaged
  const TRUE_STRIKE = 20066; // 2 damage to a minion
  scenario([ZIR, DEFENDER, TRUE_STRIKE, SPIRAL, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(ZIR, at(1, 2)).end(2).play(DEFENDER, at(1, 3)).end(2);
    for (let i = 0; i < 3; i += 1) s.play(SPIRAL, ME).end(2);
    s.play(TRUE_STRIKE, at(1, 3)).play(PHOENIX_FIRE, ME);
    assert.equal(general(s, 0).id, ZIR);
    assert.equal(s.unit(at(1, 3))!.damage, 0);
  });
});

test('a dispelled Zir is no help', () => {
  scenario([ZIR], [SPIRAL, SUN_BLOOM], (s) => {
    s.play(ZIR, at(1, 2)).end().play(SUN_BLOOM, at(1, 2)).end(2);
    killGeneral(s, ME);
    assert.equal(s.state.status, 'over');
  });
});

test('of two Zirs only the one that isn\'t dispelled can take over', () => {
  scenario([ZIR], [SPIRAL, SUN_BLOOM], (s) => {
    s.play(ZIR, at(1, 1)).end(2).play(ZIR, at(0, 3)).end().play(SUN_BLOOM, at(1, 0)).end(2);
    killGeneral(s, ME);
    assert.deepEqual([general(s, 0).x, general(s, 0).y], [0, 3]);
  });
});

/** Leaves a general on 1 health, then has it attack something that hits back. */
const nearlyKill = (s: Scenario, target: { x: number; y: number }) => {
  for (let i = 0; i < 3; i += 1) s.play(SPIRAL, target).end(i < 2 ? 2 : 1);
};

test('what acts on the player is as old on Zir as it was on the general', () => {
  scenario([ZIR, PROPHET, SQUIRE], [SPIRAL, SCOUT], (s) => {
    s.play(ZIR, at(1, 2)).end();
    nearlyKill(s, ME);
    s.end().play(SCOUT, at(0, 3)).end().play(PROPHET, at(0, 1)).end().attack(at(0, 3), ME);
    assert.equal(general(s, 0).id, ZIR);
    s.end(3);
  });
});

test('Zir carries on a Flash Reincarnation, which still does its damage', () => {
  scenario([ZIR, 20112, SQUIRE], [SPIRAL, SCOUT], (s) => {
    s.play(ZIR, at(1, 2)).end();
    nearlyKill(s, ME);
    s.end().play(SCOUT, at(0, 3)).end().play(20112, ME).attack(ME, at(0, 3)).play(SQUIRE, at(1, 1));
    assert.equal(s.unit(at(1, 1))!.damage, 2);
  });
});

test('an aura that lost track of who it covers, after a cancelled choice, still takes everything back', () => {
  scenario([11033, 10017, 19052, SUN_BLOOM], [SQUIRE], (s) => { // Arrow Whistler: +1 Attack to ranged minions
    s.play(11033, at(0, 1)).play(10017, at(0, 3)).end(2);
    if (s.unit(at(0, 1))!.index > s.unit(at(0, 3))!.index) s.skip(); // it loses track only of cards created later
    s.play(19052, at(1, 2)).do({ type: 'cancelFollowup' }).play(SUN_BLOOM, at(0, 0));
    assert.equal(s.stats(at(0, 3)), '3/2');
  });
});

test('of two Zirs either can take over, and the other waits', () => {
  scenario([ZIR], [SPIRAL], (s) => {
    s.play(ZIR, at(1, 2)).end(2).play(ZIR, at(1, 3)).end();
    killGeneral(s, ME);
    assert.equal(units(s, ZIR, 0).length, 2);
    killGeneral(s, general(s, 0));
    assert.equal(s.state.status, 'active');
    assert.equal(units(s, ZIR, 0).length, 1);
  });
});

test('Tempest can make both players change generals at once', () => {
  scenario([ZIR, SPIRAL, TEMPEST], [ZIR, SPIRAL, TEMPEST], (s) => {
    s.play(ZIR, at(1, 2)).end().play(ZIR, at(7, 2)).end();
    for (let i = 0; i < 3; i += 1) s.play(SPIRAL, FOE).end().play(SPIRAL, ME).end();
    s.play(TEMPEST, FOE);
    assert.equal(s.state.status, 'active');
    assert.deepEqual([general(s, 0).id, general(s, 1).id], [ZIR, ZIR]);
    s.end(2);
  });
});

test('Zir takes over in the middle of a choice, and cancelling undoes it', () => {
  scenario([ZIR, SQUIRE], [SPIRAL, 19052], (s) => {
    s.play(ZIR, at(1, 2)).end();
    for (let i = 0; i < 3; i += 1) s.play(SPIRAL, ME).end(2);
    s.play(19052, at(7, 2)).choose(ME); // Bloodtear Alchemist: 1 damage
    assert.equal(general(s, 0).id, ZIR);
    s.end(3);
  });
});

test('Zeal that starts with a new general once the turn has ended comes too late to heal', () => {
  scenario([ZIR, MAIDEN, 10001, SQUIRE], [SPIRAL, PHOENIX_FIRE], (s) => {
    s.play(10001, at(1, 3)).play(ZIR, at(1, 2)).end().play(SPIRAL, ME).end().move(at(1, 2), at(2, 2)).play(MAIDEN, at(3, 3)).end(3);
    s.spell(at(1, 3)); // Abyssal Scar leaves creep behind
    if (s.tile(at(1, 3))?.id !== 40004) s.skip();
    s.play(PHOENIX_FIRE, at(3, 3)).end(2).play(SPIRAL, ME).end(2).play(SPIRAL, ME).end().move(ME, at(1, 3)).end(2);
    assert.equal(general(s, 0).id, ZIR);
    assert.equal(s.unit(at(3, 3))!.damage, 3);
  }, [1, 323]);
});

// ---- Zendo ----

const acted = (s: Scenario) => s.lastEvents().filter((e) => e.parent === null).map((e) => e.type)
  .filter((t) => t === 'MoveAction' || t === 'AttackAction');

test('Grandmaster Zendo makes the enemy general act by itself, until he is gone', () => {
  scenario([ZENDO, DARK_TRANSFORMATION], [SQUIRE, 20077], (s) => {
    s.play(ZENDO, at(1, 2)).end();
    assert.deepEqual(acted(s), ['MoveAction']);
    assert.equal(s.canMove(general(s, 1)), false);
    s.end();
    assert.deepEqual(acted(s), []); // only at the start of its own turn
    s.end(4);
    assert.ok(general(s, 1).x < 5);
  });
});

test('an uncontrollable general attacks what it is next to, or moves up and attacks', () => {
  scenario([ZENDO, 19033, SQUIRE], [SQUIRE], (s) => { // a flyer to send over
    s.play(19033, at(1, 2)).end(2).move(at(1, 2), at(6, 2)).play(ZENDO, at(1, 2)).end();
    assert.deepEqual(acted(s), ['MoveAction', 'AttackAction']);
    s.end(2);
    if (s.unit(at(6, 2))) assert.deepEqual(acted(s), ['AttackAction']);
  });
});

test('a general that dies as its turn starts does nothing more', () => {
  scenario([ZENDO, SPIRAL], [119, SQUIRE], (s) => { // Hamon Bladeseeker hurts its own general every turn
    s.play(ZENDO, at(1, 2)).end().play(119, at(general(s, 1).x, general(s, 1).y + (general(s, 1).y < 4 ? 1 : -1))).end();
    s.play(SPIRAL, general(s, 1)).end(2).play(SPIRAL, general(s, 1));
    while (s.state.status === 'active') s.end();
    assert.equal(s.lastEvents().at(-1)!.type, 'DieAction');
  });
});

test('nor does one whose turn start ends the game', () => {
  scenario([ZENDO, SQUIRE], [19046, SPIRAL], (s) => { // Dark Nemesis deals 4 to the enemy general every turn
    s.play(ZENDO, at(1, 2)).end().play(19046, { ...general(s, 1), y: general(s, 1).y + (general(s, 1).y < 4 ? 1 : -1) });
    s.end(2).play(SPIRAL, ME).end(2).play(SPIRAL, ME).end(2);
    assert.equal(general(s, 0).removed, true);
    assert.equal(units(s, ZENDO).length, 1);
  });
});

test('a stunned or provoked general stays where it is', () => {
  scenario([ZENDO, BEAM_SHOCK, SQUIRE], [SQUIRE], (s) => {
    s.play(ZENDO, at(1, 2)).end(2).play(BEAM_SHOCK, general(s, 1)).end();
    assert.deepEqual(acted(s), []);
  });
  scenario([ZENDO, 20028, SQUIRE, 10012], [ROCK], (s) => { // Enslave
    s.play(ZENDO, at(1, 2)).end(1);
    const { x, y } = general(s, 1);
    s.play(ROCK, at(x, y === 4 ? 3 : y + 1));
    s.end(5);
  });
});

test('a general with a ranged or a blasting artifact picks targets far away', () => {
  for (const artifact of [30009, 30008]) {
    scenario([ZENDO, SQUIRE, WIND_STOPPER, ROCK], [artifact], (s) => {
      s.play(ZENDO, at(1, 2)).end().play(artifact, FOE).end().play(SQUIRE, at(1, 3)).end(2);
      s.play(WIND_STOPPER, at(0, 3)).end(2).play(ROCK, at(0, 1)).end(4);
    });
  }
});

test('what an uncontrollable general attacks: units with Provoke before others', () => {
  scenario([ZENDO, SQUIRE, 20074, 19033], [SQUIRE], (s) => { // Cosmic Flesh gives Provoke
    s.play(19033, at(1, 2)).end(2).move(at(1, 2), at(6, 2)).end(2).play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 2)).play(SQUIRE, at(7, 3)).end(2);
    if (s.state.board.length < 8) s.skip();
    s.play(20074, at(7, 3)).play(ZENDO, at(1, 2)).end();
    assert.equal(s.unit(at(7, 3))!.damage, 2);
    s.end().play(20074, at(7, 2)).end(3);
  });
});

test('a general held by something it can\'t attack does nothing', () => {
  scenario([ZENDO, 19033, 20074, SQUIRE], [20087], (s) => { // Onyx Bear Seal turns a minion into one that can't be attacked
    s.play(19033, at(1, 2)).end(2).move(at(1, 2), at(7, 2)).end().play(20087, at(7, 2)).end().play(ZENDO, at(1, 2)).end();
    assert.deepEqual(acted(s).filter((t) => t === 'AttackAction'), []);
    if (Math.abs(general(s, 1).x - 7) > 1) s.skip();
    s.end().play(20074, at(7, 2)).end();
    assert.deepEqual(acted(s), []);
    s.end(2);
  });
});

test('a minion that takes over as a general with no Attack moves but can\'t attack', () => {
  scenario([30011, SPIRAL, ZENDO, PHOENIX_FIRE], [ZIR, SQUIRE], (s) => { // Hexblade
    s.play(30011, ME).end().play(ZIR, at(7, 2)).end();
    s.move(ME, at(2, 2)).play(SPIRAL, FOE).end(2).move(at(2, 2), at(4, 2)).play(SPIRAL, FOE).end(2);
    s.move(at(4, 2), at(6, 2)).play(SPIRAL, FOE).end(2);
    s.attack(at(6, 2), at(7, 2)).spell(at(7, 2)).play(ZENDO, at(5, 2)).play(PHOENIX_FIRE, FOE);
    assert.equal(general(s, 1).id, ZIR);
assert.equal(s.stats(at(7, 2)).split('/')[0], '0');
    s.end(2);
  }, [254, 1]);
});

// ---- Nosh-Rak and Variax ----

test('Nosh-Rak doubles damage to the enemy general, and not to anyone else', () => {
  scenario([NOSHRAK, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(NOSHRAK, at(1, 2)).end().play(SQUIRE, at(7, 2)).end().play(PHOENIX_FIRE, FOE);
    assert.equal(s.unit(FOE)!.damage, 6);
    s.end(2).play(PHOENIX_FIRE, at(7, 2));
    assert.equal(s.unit(at(7, 2))!.damage, 3);
    s.end(2).play(NOSHRAK, at(1, 3)).end(2).play(PHOENIX_FIRE, FOE); // twice over
    assert.equal(s.unit(FOE)!.damage, 18);
  });
});

test('Variax changes the Bloodbound Spell to suit the general', () => {
  scenario([VARIAX], [SQUIRE], (s) => {
    s.play(VARIAX, at(1, 2)).end(4).spell(at(4, 4)); // Furious Wraithlings
    assert.ok(units(s, WRAITHLING).length === 2 && units(s, WRAITHLING).every((c) => s.stats(c) === '5/5'));
    s.end(4).spell(at(4, 4));
    assert.ok(units(s, WRAITHLING).length === 4);
  }, [301, 1]);
  scenario([VARIAX, SQUIRE, FORTITUDE], [SQUIRE], (s) => {
    s.play(VARIAX, at(1, 2)).end(4).play(SQUIRE, at(0, 1)).play(FORTITUDE, at(0, 1)).spell(at(0, 1)); // Husks
    assert.equal(units(s, 346).length, 3);
  }, [355, 1]);
});

test('Cassyva\'s creep turns into Fiends, where there is room', () => {
  scenario([VARIAX, PHOENIX_FIRE, SQUIRE], [10001], (s) => {
    s.end().play(10001, at(7, 2)).end(3).spell(at(7, 2)); // Abyssal Scar kills a 1-health flyer
    assert.ok(s.tile(at(7, 2))?.id === 40004);
    s.play(VARIAX, at(1, 2)).end(4);
    if (s.unit(at(7, 2))) s.skip();
    assert.equal(s.choices('spell').includes('0,2'), false);
    s.spell(at(4, 4));
    assert.equal(s.unit(at(7, 2))?.id, 332);
  }, [323, 1]);
});

test('Fiends rise from your own creep only', () => {
  scenario([VARIAX, 10001, SQUIRE], [10001, SQUIRE], (s) => {
    s.play(10001, at(1, 3)).end().play(10001, at(7, 2)).end(3).spell(at(7, 2)).end().spell(at(1, 3));
    if (s.tile(at(7, 2))?.id !== 40004 || s.tile(at(1, 3))?.id !== 40004) s.skip();
    s.end().play(VARIAX, at(1, 2)).end(4).spell(at(4, 4));
    assert.equal(s.unit(at(7, 2))?.id, 332);
    assert.equal(s.unit(at(1, 3)), undefined);
  }, [323, 323]);
});

test('furious Wraithlings: the ones already out join in, once', () => {
  scenario([VARIAX, 310, DARK_TRANSFORMATION], [SQUIRE], (s) => {
    s.end(4).spell(at(4, 4)); // two ordinary ones
    if (s.unit(at(1, 2))) s.skip();
    s.play(VARIAX, at(1, 2)).end(4).spell(at(4, 4));
    assert.deepEqual(units(s, WRAITHLING).map((c) => s.stats(c)), ['5/5', '5/5', '5/5', '5/5']);
    assert.ok(units(s, WRAITHLING).every((c) => c.modifiers.filter((m) => m.type === 'ModifierWraithlingFury').length === 1));
  }, [301, 1]);
});

test('cancelling something else leaves the new Bloodbound Spell in place', () => {
  scenario([VARIAX, 19052], [SQUIRE], (s) => {
    s.play(VARIAX, at(1, 2)).end(2).play(19052, at(0, 1)).do({ type: 'cancelFollowup' }).end(2).spell(at(4, 4));
    assert.equal(units(s, WRAITHLING).length, 2);
  }, [301, 1]);
});

test('Zir keeps the spell that Variax gave', () => {
  scenario([VARIAX, ZIR], [SPIRAL], (s) => {
    s.play(VARIAX, at(1, 2)).end(2).play(ZIR, at(1, 3)).end();
    killGeneral(s, ME);
    s.end();
    s.spell(at(4, 4)).end(4);
    if (s.state.status === 'active') s.spell(at(4, 4));
    assert.ok(units(s, WRAITHLING).length >= 2);
  }, [301, 1]);
});

// ---- Embla and Zurael ----

test('Grandmaster Embla walls in the enemy general, and Frost Bombs go off', () => {
  scenario([EMBLA], [TEMPEST], (s) => {
    s.play(EMBLA, at(1, 2));
    const walls = s.state.board.map((i) => s.state.cards[i]!).filter((c) => [523, 524, 525, 544].includes(c.id));
    assert.equal(walls.length, 5);
    if (walls.filter((c) => c.id === 544).length < 2) s.skip();
    s.end().play(TEMPEST, FOE).end(2);
  });
});

test('Zurael brings back what died in the opponent\'s last turn', () => {
  scenario([ZURAEL, SQUIRE, 503, 10001], [TEMPEST, SQUIRE], (s) => {
    s.play(10001, at(1, 1)).play(503, at(1, 3)).end().play(TEMPEST, FOE).end().play(ZURAEL, at(1, 2));
    assert.equal(units(s, 10001, 0).length, 1);
    s.end(2).play(ZURAEL, at(0, 1)); // nothing died this time
    assert.equal(units(s, 10001, 0).length, 1);
  });
});

test('Zurael lists the dead by cause: what one death leads to comes straight after it', () => {
  scenario([ZURAEL, 10001, SQUIRE], [TEMPEST, EMBLA, 10001], (s) => {
    s.play(SQUIRE, at(1, 2)).end().play(EMBLA, at(7, 2)).end();
    if (units(s, 544).length === 0) s.skip();
    // Tempest wears the Squire down and sets off a Frost Bomb, which finishes it. The flyer dies at once.
    s.play(10001, at(2, 2)).end().play(10001, at(7, 1)).play(TEMPEST, FOE).end();
    assert.deepEqual(s.state.fallen[3]!.map((i) => s.state.cards[i]!.id).filter((id) => id !== 10001).length, 1);
    s.play(ZURAEL, at(1, 2)).end();
  });
});

// ---- Random abilities ----

test('Rook gains a new ability at the end of each of its turns', () => {
  scenario([ROOK], [SQUIRE], (s) => {
    s.play(ROOK, at(1, 2));
    for (let i = 1; i <= 7; i += 1) {
      s.end();
      const own = units(s, ROOK)[0]!.modifiers.filter((m) => m.parent === null).length;
      assert.equal(own, 2 + Math.min(i, 6));
      s.end();
    }
  });
});

test('Rook heals at once when it gains Zeal, and draws once for each board wipe', () => {
  scenario([ROOK, SQUIRE, 10001], [TEMPEST, 10001], (s) => {
    s.play(ROOK, at(1, 2)).end().play(TEMPEST, FOE).end();
    s.end(6).play(10001, at(0, 1)).play(10001, at(0, 3)).end().play(TEMPEST, FOE).end();
  });
});

const COPIES = [[ROOK, 'ModifierRook'], [GRAILMASTER, 'ModifierSpiritScribe'], [ELKOWL, 'ModifierElkowl']] as const;
test('copies of a unit that gains random abilities share what is left', () => {
  for (const [id] of COPIES) {
    scenario([id, FRACTAL, SQUIRE, 19052], [SQUIRE], (s) => {
      s.play(id, at(1, 2)).end(2).play(FRACTAL, at(1, 2)).choose(at(1, 3)).choose(at(1, 1)).end(2);
      s.play(SQUIRE, at(0, 1)).end(2).play(19052, at(0, 3)).do({ type: 'cancelFollowup' }).play(SQUIRE, at(0, 3)).end(4);
      s.play(FRACTAL, at(1, 3)).choose(at(2, 3)).choose(at(2, 2)).end(2).play(SQUIRE, at(2, 1)).end(4);
    });
  }
});

test('copies of copies, and copies made after a cancelled choice, start from the right list', () => {
  for (const id of [ROOK, GRAILMASTER]) {
    scenario([id, FRACTAL, SQUIRE], [SQUIRE], (s) => {
      s.play(id, at(1, 2)).end(2).play(FRACTAL, at(1, 2)).choose(at(1, 3)).choose(at(1, 1)).end(2);
      s.play(SQUIRE, at(0, 1)).end(2).play(FRACTAL, at(1, 3)).choose(at(2, 3)).choose(at(2, 2)).end(2);
      s.play(SQUIRE, at(0, 3)).end(4);
    });
    scenario([id, FRACTAL, SQUIRE, 19052], [SQUIRE], (s) => {
      s.play(id, at(1, 2)).end(2).play(FRACTAL, at(1, 2)).choose(at(1, 3)).choose(at(1, 1)).end(2);
      s.play(SQUIRE, at(0, 1)).end(2).play(19052, at(0, 3)).do({ type: 'cancelFollowup' });
      s.play(FRACTAL, at(1, 2)).choose(at(2, 1)).choose(at(2, 2)).end(2).play(SQUIRE, at(0, 3)).end(4);
    });
  }
});

test('what a copy has gained is still open to the original after a cancelled choice', () => {
  scenario([GRAILMASTER, SQUIRE, 19052], [219, SQUIRE], (s) => { // Mirror Master becomes a copy of it
    s.play(GRAILMASTER, at(1, 2)).end().play(219, at(7, 2)).choose(at(1, 2));
    s.play(SQUIRE, at(7, 1)).play(SQUIRE, at(7, 3)).end().play(19052, at(0, 1)).do({ type: 'cancelFollowup' });
    for (const tile of [at(0, 1), at(0, 3), at(1, 1), at(1, 3), at(2, 2)]) s.play(SQUIRE, tile).end(2);
    assert.equal(units(s, GRAILMASTER, 0)[0]!.modifiers.filter((m) => m.parent === null).length, 7);
  });
});

test('two copies that draw when others die share whether they have drawn', () => {
  scenario([ROOK, FRACTAL, 10001], [TEMPEST, SQUIRE], (s) => {
    s.play(ROOK, at(1, 2)).end(2);
    for (let i = 0; i < 6 && !types(s, at(1, 2)).includes('ModifierDeathWatchDrawToXCards'); i += 1) s.end(2);
    if (!types(s, at(1, 2)).includes('ModifierDeathWatchDrawToXCards')) s.skip();
    s.play(FRACTAL, at(1, 2)).choose(at(1, 3)).choose(at(1, 1)).play(10001, at(0, 1)).play(10001, at(0, 3)).end().play(TEMPEST, FOE).end();
  });
});

test('Grailmaster gains an ability for each minion you summon, five in all', () => {
  scenario([GRAILMASTER, SQUIRE], [SQUIRE], (s) => {
    s.play(GRAILMASTER, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    const tiles = [at(0, 1), at(0, 3), at(1, 1), at(1, 3), at(0, 4), at(0, 0)];
    for (const [i, tile] of tiles.entries()) {
      s.play(SQUIRE, tile);
      assert.equal(units(s, GRAILMASTER)[0]!.modifiers.filter((m) => m.parent === null && m.appliedBy > 0 && m.type !== 'ModifierStrikeback' && m.type !== 'ModifierSpiritScribe').length, Math.min(i + 1, 5));
      s.end(2);
    }
  });
});

test('Elkowl gets two abilities when played, and none when brought back', () => {
  scenario([ELKOWL, ZURAEL], [DARK_TRANSFORMATION], (s) => {
    s.play(ELKOWL, at(1, 2));
    assert.equal(s.unit(at(1, 2))!.modifiers.filter((m) => m.parent === null).length, 4);
    s.end().play(DARK_TRANSFORMATION, at(1, 2)).end().play(ZURAEL, at(0, 1));
    const back = units(s, ELKOWL, 0)[0];
    if (back) assert.equal(back.modifiers.filter((m) => m.parent === null).length, 2);
  });
});

// ---- Spells ----

test('two Prophets: of two of the same protection only one works', () => {
  scenario([PROPHET, PHOENIX_FIRE], [PROPHET, PHOENIX_FIRE], (s) => {
    s.play(PROPHET, at(1, 2)).play(PROPHET, at(1, 3)).end().play(PROPHET, at(7, 2)).play(PHOENIX_FIRE, ME).end().play(PHOENIX_FIRE, FOE).end(2);
  });
  scenario([HOWLER, AEGIS], [PHOENIX_FIRE], (s) => { s.play(HOWLER, at(1, 2)).play(AEGIS, at(1, 2)).end(2); });
});

test('Lightning Sister strengthens your spells, but not what they set off', () => {
  scenario([SISTER, PHOENIX_FIRE, DAEMONIC_LURE, 114], [SQUIRE, PHOENIX_FIRE], (s) => {
    s.play(SISTER, at(1, 2)).play(PHOENIX_FIRE, FOE);
    assert.equal(s.unit(FOE)!.damage, 4);
    s.end().play(SQUIRE, at(7, 2)).play(PHOENIX_FIRE, ME);
    assert.equal(s.unit(ME)!.damage, 3);
    s.end().play(DAEMONIC_LURE, at(7, 2)).choose(at(6, 4));
    assert.equal(s.unit(at(6, 4))!.damage, 2);
    s.play(SISTER, at(1, 3)).end(2).play(PHOENIX_FIRE, FOE);
    assert.equal(s.unit(FOE)!.damage, 9);
  });
});

test('Lightning Sister adds nothing to what your own minions do in answer to a spell', () => {
  scenario([SISTER, ANSWERS, TEMPEST], [SQUIRE], (s) => {
    s.play(SISTER, at(1, 2)).end(2).play(ANSWERS, at(1, 3)).end(2).play(TEMPEST, FOE);
    assert.ok(s.lastEvents().some((e) => e.type === 'DamageAction' && e.source?.id === ANSWERS));
  });
});

test('Prophet of the White Palm stops spell damage to everyone for a turn each', () => {
  scenario([PROPHET, PHOENIX_FIRE, SQUIRE], [PHOENIX_FIRE, 19052], (s) => {
    s.play(PROPHET, at(1, 2)).play(PHOENIX_FIRE, FOE);
    assert.equal(s.unit(FOE)!.damage, 0);
    s.end().play(PHOENIX_FIRE, ME);
    assert.equal(s.unit(ME)!.damage, 0);
    s.play(19052, at(7, 2)).choose(ME); // not a spell
    assert.equal(s.unit(ME)!.damage, 1);
    s.end().play(PHOENIX_FIRE, FOE);
    assert.equal(s.unit(FOE)!.damage, 3);
  });
});

test('Sand Howler can\'t be the target of enemy spells, only caught in wider ones', () => {
  scenario([HOWLER, SQUIRE, PHOENIX_FIRE, FORTITUDE], [PHOENIX_FIRE, TEMPEST, DAEMONIC_LURE, SUN_BLOOM, 20057, SQUIRE, 19052], (s) => {
    s.play(HOWLER, at(1, 2)).play(FORTITUDE, at(1, 2)).end();
    const playable = (id: number) => s.pair.legal().some((c) => c.type === 'play' && c.at.x === 1 && c.at.y === 2
      && s.state.cards[s.state.players[1].hand[c.hand]!]!.id === id);
    const held = new Set(s.state.players[1].hand.filter((i) => i !== null).map((i) => s.state.cards[i]!.id));
    if (![PHOENIX_FIRE, SUN_BLOOM, 20057, SQUIRE].every((id) => held.has(id))) s.skip();
    assert.equal(playable(PHOENIX_FIRE), false);
    assert.equal(playable(SUN_BLOOM), true);
    s.play(SQUIRE, at(7, 2)).play(20057, at(7, 2)); // Ritual Banishing: nothing it could destroy
    assert.deepEqual(s.choices('followup'), []);
    s.do({ type: 'cancelFollowup' }).play(SUN_BLOOM, at(1, 2));
    assert.equal(playable(PHOENIX_FIRE), true);
  });
});

test('Sand Howler shrugs off an aimed Bloodbound Spell too', () => {
  scenario([HOWLER, SQUIRE], [SQUIRE], (s) => {
    s.play(HOWLER, at(1, 2)).play(SQUIRE, at(1, 3)).end(5);
    assert.deepEqual(s.choices('spell'), ['1,3']);
  }, [1, 254]);
});

test('Aegis Barrier gives a minion the same protection, and abilities get past it', () => {
  scenario([AEGIS, SQUIRE], [PHOENIX_FIRE, 19052], (s) => {
    s.play(SQUIRE, at(1, 2)).play(AEGIS, at(1, 2)).end().play(19052, at(7, 2)).choose(at(1, 2));
    assert.equal(s.unit(at(1, 2))!.damage, 1);
    s.end(2);
  });
});

// ---- Healing and shadow creep ----

test('Excelsious counts every time you heal, wherever it is, and catches up when created', () => {
  scenario([EXCELSIOUS, ELIXIR, SQUIRE, 11020], [DARK_TRANSFORMATION, PHOENIX_FIRE, ELIXIR, EXCELSIOUS], (s) => {
    s.play(ELIXIR, ME); // nothing to heal
    s.end().play(PHOENIX_FIRE, ME).end().play(ELIXIR, ME).play(EXCELSIOUS, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '7/7');
    s.end().play(DARK_TRANSFORMATION, at(1, 2)).end(2);
  });
});

test('an Excelsious brought back still counts what came before', () => {
  scenario([EXCELSIOUS, ELIXIR, ZURAEL], [DARK_TRANSFORMATION, PHOENIX_FIRE], (s) => {
    s.end().play(PHOENIX_FIRE, ME).end().play(ELIXIR, ME).play(EXCELSIOUS, at(1, 2)).end().play(DARK_TRANSFORMATION, at(1, 2)).end();
    s.play(ZURAEL, at(0, 1));
    assert.equal(s.stats(units(s, EXCELSIOUS, 0)[0]!), '7/7');
  });
});

test('creep hurts twice as much for each Darkspine Elemental, and feeds Juggernauts', () => {
  scenario([DARKSPINE, JUGGERNAUT, SQUIRE, 19052], [10001, SUN_BLOOM, SQUIRE], (s) => {
    s.end().play(10001, at(7, 2)).end(3).spell(at(7, 2));
    if (s.tile(at(7, 2))?.id !== 40004) s.skip();
    s.play(JUGGERNAUT, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '4/4');
    s.end().move(FOE, at(7, 2)).end().play(DARKSPINE, at(1, 3)).play(DARKSPINE, at(0, 3)).end();
    assert.equal(s.unit(at(7, 2))!.damage, 4);
    s.end().play(19052, at(0, 1)).do({ type: 'cancelFollowup' }).end();
    s.play(SUN_BLOOM, at(6, 1)).end();
    assert.equal(s.stats(at(1, 2)), '3/3');
  }, [323, 1]);
});

test('two creep tiles, one lost: a Juggernaut shrinks by one, and dies if that was all it had', () => {
  scenario([JUGGERNAUT, 20072, SQUIRE, PHOENIX_FIRE], [10001, SUN_BLOOM, PHOENIX_FIRE], (s) => {
    s.end().play(10001, at(7, 2)).end(3).spell(at(7, 2)).play(JUGGERNAUT, at(1, 2)).end().play(10001, at(7, 3)).end(3).spell(at(7, 3));
    assert.equal(s.stats(at(1, 2)), '5/5');
    s.end().play(PHOENIX_FIRE, at(1, 2)).end(2).play(SUN_BLOOM, at(6, 3));
    assert.equal(s.stats(at(1, 2)), '4/1');
    s.play(SUN_BLOOM, at(6, 1));
    assert.equal(s.unit(at(1, 2)), undefined);
  }, [323, 1]);
});

// ---- One of a kind ----

test('Night Watcher keeps minions from using Rush, on both sides', () => {
  scenario([NIGHT_WATCHER, 10012], [10012], (s) => { // Saberspine Tiger
    s.play(10012, at(1, 1));
    assert.equal(s.canMove(at(1, 1)), true);
    s.end(2).play(NIGHT_WATCHER, at(1, 2)).play(10012, at(1, 3));
    assert.equal(s.canMove(at(1, 3)), false);
    s.end().play(10012, at(7, 2));
    assert.equal(s.canMove(at(7, 2)), false);
  });
});

test('Night Watcher doesn\'t mind a stolen minion being ready at once', () => {
  scenario([NIGHT_WATCHER, 20028, SQUIRE], [10012], (s) => { // Enslave
    s.play(NIGHT_WATCHER, at(1, 2)).end().play(10012, at(7, 2)).end(2);
    s.move(at(7, 2), at(5, 2)).end().move(ME, at(2, 2)).end(2).move(at(2, 2), at(4, 2)).play(20028, at(5, 2));
    assert.equal(s.canMove(at(5, 2)), true);
  });
});

test('Wind Stopper draws the fire of ranged units', () => {
  scenario([WIND_STOPPER, SQUIRE, ROCK], [10017, SQUIRE], (s) => { // Fire Spitter
    s.play(WIND_STOPPER, at(1, 2)).play(SQUIRE, at(1, 3)).end().play(10017, at(7, 2)).play(SQUIRE, at(7, 3)).end(2);
    assert.deepEqual(s.targets(at(7, 2)), ['1,2']);
    assert.equal(s.canMove(at(7, 2)), true);
  });
});

test('a ranged unit that is provoked as well can attack either', () => {
  scenario([WIND_STOPPER, SQUIRE, 10977, 11012], [10017, SQUIRE, SUN_BLOOM], (s) => {
    s.end().play(10017, at(7, 2)).end().play(WIND_STOPPER, at(1, 2)).end().move(at(7, 2), at(5, 2)).end();
    s.play(10977, at(2, 2)).end(2).move(at(2, 2), at(4, 2)).end(); // Dilotas' Tombstone: Provoke
    assert.deepEqual(s.targets(at(5, 2)), ['1,2', '4,2']);
    assert.equal(s.canMove(at(5, 2)), false);
  });
});

test('Wind Stopper holds a general with Cyclone Mask too', () => {
  scenario([WIND_STOPPER, SQUIRE], [30009], (s) => {
    s.play(WIND_STOPPER, at(1, 2)).play(SQUIRE, at(1, 3)).end().play(30009, FOE);
    assert.deepEqual(s.targets(FOE), ['1,2']);
  });
});

test('Starfire Scarab blasts, and what it hits can strike back', () => {
  scenario([SCARAB, 30008], [SQUIRE], (s) => {
    s.play(SCARAB, at(1, 2)).end().play(SQUIRE, at(7, 2)).end();
    assert.ok(s.targets(at(1, 2)).includes('8,2'));
    s.attack(at(1, 2), at(7, 2));
    assert.equal(s.unit(FOE)!.damage, 4);
    s.end().play(SQUIRE, at(7, 2)).end().move(at(1, 2), at(3, 2)).end().move(at(7, 2), at(5, 2)).end().move(at(3, 2), at(4, 2));
    const { damage } = s.unit(at(4, 2))!;
    s.attack(at(4, 2), FOE); // the Squire in between is next to it
    assert.equal(s.unit(at(4, 2))!.damage, damage + 1);
  });
});

test('Crystal Wisp gives a mana crystal, up to the limit', () => {
  scenario([WISP], [PHOENIX_FIRE], (s) => {
    s.play(WISP, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).end(2);
  });
});

test('Lady Locke strengthens everything else you summon this turn', () => {
  scenario([LOCKE, SQUIRE], [SQUIRE], (s) => {
    s.play(LOCKE, at(1, 2));
    assert.equal(s.stats(at(1, 2)), '2/3');
    s.play(SQUIRE, at(1, 3));
    assert.equal(s.stats(at(1, 3)), '2/5');
    assert.ok(types(s, at(1, 3)).includes('ModifierProvoke'));
    s.end(2).play(SQUIRE, at(1, 1));
    assert.equal(s.stats(at(1, 1)), '1/4');
  });
});

test('Moebius swaps its Attack and Health, without the bonuses others give it', () => {
  scenario([MOEBIUS, 10984, FORTITUDE, SQUIRE], [PHOENIX_FIRE], (s) => {
    s.play(MOEBIUS, at(1, 2)).end().play(PHOENIX_FIRE, at(1, 2)).end();
    assert.equal(s.stats(at(1, 2)), '5/3');
    s.play(10984, at(0, 1)).end(2); // everyone else has +1 Attack
    assert.equal(s.stats(at(1, 2)), '4/5');
    s.play(FORTITUDE, at(1, 2)).end(2);
    assert.equal(s.stats(at(1, 2)), '8/5');
  });
});

test('what arrives as the turn ends doesn\'t act until the next turn ends', () => {
  scenario([322, 415, SQUIRE], [BASTION, SQUIRE], (s) => { // Spirit Harvester hurts everything as your turn ends
    s.play(322, at(1, 2)).end(2).play(415, at(1, 3)).end(5); // Reaper of the Nine Moons steals a minion as it dies
    if (units(s, BASTION, 0).length === 0) s.skip();
    const { hp } = statsOf(s.pair.engine.context, units(s, 415)[0]!);
    s.end(2);
    assert.equal(statsOf(s.pair.engine.context, units(s, 415)[0]!).hp, hp + 1);
  });
});

test('Bastion gives the others health every turn and never moves', () => {
  scenario([BASTION, SQUIRE], [SQUIRE], (s) => {
    s.play(BASTION, at(1, 2)).play(SQUIRE, at(1, 3)).end(2);
    assert.deepEqual([s.stats(at(1, 2)), s.stats(at(1, 3)), s.canMove(at(1, 2))], ['0/5', '1/5', false]);
  });
});
