// Amounts, and who and what a card reaches, for cards of every set. No script or recorded game noticed when one
// of these was wrong: `npm run mutate:random` found them.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, scenario, type Scenario } from './scenario.ts';
import type { Position } from '../../kernel/src/index.ts';
import { CARD } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4, no abilities
const SEER = CARD.SapphireSeer; // 2/2 Forcefield
const GRIMROCK = CARD.Grimrock; // 3/4, grows
const WRAITHLING = CARD.Wraithling; // costs nothing
const CREEP = CARD.Modifiersshadowcreepname;
const ZIR = CARD.GrandmasterZir;
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage to anything
const SPIRAL = CARD.SpiralTechnique; // 8 damage to anything
const SUN_BLOOM = CARD.SunBloom; // dispels 2x2

const ME = at(0, 2);
const FOE = at(8, 2);
const ANY = at(5, 4); // for spells and artifacts aimed at nothing

const has = (s: Scenario, p: Position, type: string) => s.unit(p)!.modifiers.some((m) => m.type === type && m.active);

// ---- Amounts ----

test('attack for one turn: 2 from Primus Fist, 2 from Soulshatter Pact', () => {
  scenario([CARD.PrimusFist, SQUIRE, CARD.SoulshatterPact], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.PrimusFist, at(1, 1)).choose(at(1, 2));
    assert.equal(s.stats(at(1, 2)), '3/4');
    s.end();
    assert.equal(s.stats(at(1, 2)), '1/4');
    s.end().play(CARD.SoulshatterPact, ANY);
    assert.equal(s.stats(at(1, 2)), '3/4');
    s.end();
    assert.equal(s.stats(at(1, 2)), '1/4');
  });
});

test('Backstab: 4 from Mask of Shadows, 2 from Obscuring Blow', () => {
  const behind = (id: number, damage: number) => scenario([id], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).end().move(FOE, at(6, 2)).end().move(at(2, 2), at(3, 1)).end().move(at(6, 2), at(4, 2)).end();
    s.move(at(3, 1), at(4, 1)).end(2).move(at(4, 1), at(5, 2)).play(id, at(5, 2)).attack(at(5, 2), at(4, 2));
    assert.equal(s.damageTo(at(4, 2)), damage);
  });
  behind(CARD.MaskOfShadows, 2 + 1 + 4);
  behind(CARD.ObscuringBlow, 2 + 2);
});

test('Mizuchi, once it shows itself, has Backstab for 2', () => {
  scenario([CARD.Mizuchi], [SQUIRE], (s) => {
    s.march().play(CARD.Mizuchi, at(5, 2)).end().move(FOE, at(7, 2)).attack(at(7, 2), at(6, 2)).end();
    const before = s.damageTo(at(7, 2)); // from being struck back
    const attack = Number(s.stats(at(5, 2)).split('/')[0]);
    s.move(at(5, 2), FOE).attack(FOE, at(7, 2));
    assert.equal(s.damageTo(at(7, 2)) - before, attack + 2);
  });
});

test('Auroara grows for a minion with 2 attack, but not one with 3', () => {
  scenario([CARD.Auroara, SEER, GRIMROCK], [SQUIRE], (s) => {
    s.play(CARD.Auroara, at(1, 2));
    const attack = () => Number(s.stats(at(1, 2)).split('/')[0]);
    const before = attack();
    s.end(2).play(GRIMROCK, at(1, 1));
    assert.equal(attack(), before);
    s.play(SEER, at(1, 3));
    assert.equal(attack(), before + 2);
  });
});

test('Magesworn stops spells that cost 2, but not 3', () => {
  scenario([CARD.Magesworn, PHOENIX_FIRE, CARD.AstralPhasing], [SQUIRE], (s) => {
    s.play(CARD.Magesworn, at(1, 2)).end(2).skipUnlessHolding(PHOENIX_FIRE, CARD.AstralPhasing);
    assert.ok(!s.isLegal(PHOENIX_FIRE, FOE));
    assert.ok(s.isLegal(CARD.AstralPhasing, at(1, 2)));
  });
});

test('healing: 3 from Void Pulse, 4 from Holy Immolation, 5 from Aphotic Drain, 3 from Scintilla', () => {
  scenario([CARD.VoidPulse, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end(2).play(CARD.VoidPulse, ANY);
    assert.deepEqual([ME, FOE].map((p) => s.damageTo(p)), [3, 2]);
  });
  scenario([CARD.SecondSun, CARD.HolyImmolation, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.SecondSun, at(1, 2)).end(2).play(PHOENIX_FIRE, at(1, 2)).play(PHOENIX_FIRE, at(1, 2)).end(2).play(CARD.HolyImmolation, at(1, 2));
    assert.equal(s.damageTo(at(1, 2)), 2);
  });
  scenario([CARD.AphoticDrain, PHOENIX_FIRE, WRAITHLING], [SQUIRE], (s) => {
    s.play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end(2).play(WRAITHLING, at(1, 2)).play(CARD.AphoticDrain, at(1, 2));
    assert.equal(s.damageTo(ME), 1);
  });
  scenario([CARD.Scintilla, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Scintilla, at(1, 2)).end(2).play(PHOENIX_FIRE, ME).play(PHOENIX_FIRE, ME).end(2).spell(at(1, 2));
    assert.equal(s.damageTo(ME), 3);
  });
});

test('Gnasher deals 3 around it as it dies', () => {
  scenario([CARD.Gnasher, SPIRAL], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 1)]).play(CARD.Gnasher, at(7, 2)).end(2).play(SPIRAL, at(7, 2));
    assert.deepEqual([at(7, 1), FOE].map((p) => s.damageTo(p)), [3, 3]);
  });
});

test('Nether Summoning brings back two minions, however many died', () => {
  const LARK = CARD.Dragonlark; // tokens such as Wraithlings are not brought back
  scenario([CARD.NetherSummoning, LARK], [CARD.Tempest], (s) => {
    s.play(LARK, at(1, 1)).play(LARK, at(1, 2)).play(LARK, at(1, 3)).end().play(CARD.Tempest, ANY).end();
    assert.equal(s.units(LARK).length, 0);
    s.play(CARD.NetherSummoning, ANY);
    assert.equal(s.units(LARK, 0).length, 2);
  });
});

test('Yielding Depths draws two cards for exactly three shadow creep', () => {
  scenario([CARD.AbyssalCrawler, CARD.YieldingDepths], [SQUIRE], (s) => {
    s.play(CARD.AbyssalCrawler, at(1, 2)).end(6);
    assert.equal(s.units(CREEP).length, 3);
    s.play(CARD.YieldingDepths, ANY);
    assert.equal(s.lastEvents().filter((e) => e.type === 'DrawCardAction').length, 2);
  });
});

test('Ghost Azalea gives 1 attack for each shadow creep', () => {
  scenario([CARD.ShadowNova, CARD.GhostAzalea], [SQUIRE], (s) => {
    s.play(CARD.GhostAzalea, ME).end(2).play(CARD.ShadowNova, at(4, 2));
    assert.equal(s.units(CREEP).length, 4);
    assert.equal(s.stats(ME).split('/')[0], '6');
  });
});

test('Scarzig, Feather Knight gives your other minions 1/1 when it attacks', () => {
  scenario([CARD.ScarzigFeatherKnight, SQUIRE], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 1)]).play(CARD.ScarzigFeatherKnight, at(7, 2)).play(SQUIRE, at(5, 2)).end(2).attack(at(7, 2), at(7, 1));
    assert.equal(s.stats(at(5, 2)), '2/5');
  });
});

test('Manakite Drifter gives 2 mana once built, at once if something hurries it', () => {
  scenario([CARD.ManakiteDrifter, CARD.Timekeeper, SQUIRE], [SQUIRE], (s) => {
    s.play(CARD.ManakiteDrifter, at(1, 2)).end(2).play(SQUIRE, at(1, 3)).play(CARD.Timekeeper, at(1, 1));
    const gifts = s.unit(ME)!.modifiers.filter((m) => m.type === 'PlayerModifierManaModifier').map((m) => m.bonusMana);
    assert.deepEqual(gifts, [2]);
  });
});

test('a part from Dusk Rigger is one part of five', () => {
  const PART = CARD.MECHAZ0RProgression;
  scenario([PART], [SQUIRE], (s) => {
    s.play(PART, ANY).play(PART, ANY).play(PART, ANY);
    assert.deepEqual(s.choices('followup'), []);
  });
});

/** Burns an opponent's whole deck while they play all they hold, so that they have no cards at all, or only these. */
function emptyHanded(mine: number[], theirs: number[], script: (s: Scenario) => void): void {
  const MNEMOVORE = CARD.Mnemovore; // three cards burned from their deck for each minion you summon
  scenario([MNEMOVORE, ...mine, WRAITHLING, WRAITHLING], [WRAITHLING, ...theirs], (s) => {
    s.play(MNEMOVORE, at(1, 2));
    const free = (rows: number[], columns: number[]) => columns.flatMap((x) => rows.map((y) => at(x, y))).filter((p) => !s.unit(p));
    const summonAll = (player: 0 | 1, rows: number[], columns: number[]) => {
      for (const to of free(rows, columns)) {
        if (s.copiesInHand(player, WRAITHLING) === 0) return;
        if (s.isLegal(WRAITHLING, to)) s.play(WRAITHLING, to);
      }
    };
    const left = () => s.copiesInHand(1, WRAITHLING) + s.state.players[1].deck.length;
    for (let turn = 0; turn < 12 && left() > 0; turn += 1) {
      summonAll(0, [0, 1, 2, 3, 4], [1, 0, 2, 3]);
      s.end();
      summonAll(1, [2, 1, 3, 0, 4], [7, 8, 6, 5]);
      s.end();
    }
    if (left() > 0) s.skip();
    script(s);
  });
}

test('Upper Hand does not even deal 0 damage to an opponent with no cards, but Dark Seed does', () => {
  const hit = (s: Scenario) => s.lastEvents().some((e) => e.type === 'DamageAction');
  emptyHanded([CARD.UpperHand], [], (s) => assert.ok(!hit(s.play(CARD.UpperHand, s.units(WRAITHLING, 1)[0]!))));
  emptyHanded([CARD.DarkSeed], [], (s) => assert.ok(hit(s.play(CARD.DarkSeed, ANY))));
});

test('an empty deck hurts even a general that Indominus protects', () => {
  emptyHanded([], [CARD.Indominus], (s) => {
    s.end().skipUnlessHolding(CARD.Indominus);
    const to = [at(6, 2), at(6, 1), at(6, 3), at(5, 2), at(5, 1), at(8, 0), at(8, 4)].find((p) => s.isLegal(CARD.Indominus, p)) ?? s.skip();
    s.play(CARD.Indominus, to);
    const before = s.damageTo(FOE);
    s.end();
    assert.ok(s.damageTo(FOE) > before);
  });
});

test('Theobule leaves your hand alone when your deck is empty', () => {
  emptyHanded([], [CARD.Theobule, SQUIRE], (s) => {
    s.end().skipUnlessHolding(CARD.Theobule, SQUIRE);
    const to = [at(6, 2), at(6, 1), at(6, 3), at(5, 2), at(5, 1), at(8, 0), at(8, 4)].find((p) => s.isLegal(CARD.Theobule, p)) ?? s.skip();
    s.play(CARD.Theobule, to);
    assert.ok(!s.lastEvents().some((e) => e.type === 'ReplaceCardFromHandAction'));
  });
});

// ---- Out of reach of a dispel ----

test('what these spells leave on a unit cannot be dispelled', () => {
  const lasting = (id: number, whose: 'theirs' | 'yours' | 'general', ...types: string[]) => {
    scenario([id, SUN_BLOOM, SQUIRE], [SQUIRE], (s) => {
      const target = { theirs: at(7, 2), yours: at(1, 2), general: ME }[whose];
      if (whose === 'yours') s.play(SQUIRE, target);
      s.end().play(SQUIRE, at(7, 2)).end().play(id, target).play(SUN_BLOOM, target);
      for (const type of types) assert.ok(has(s, target, type), `${type} from ${id}`);
    });
  };
  lasting(CARD.AbyssalScar20181, 'theirs', 'ModifierShadowScar');
  lasting(CARD.GraspOfAgony, 'theirs', 'ModifierDyingWishDamageNearbyAllies');
  lasting(CARD.InkhornGaze, 'theirs', 'ModifierInkhornGaze');
  lasting(CARD.ManaDeathgrip, 'theirs', 'ModifierDyingWishBonusManaCrystal');
  lasting(CARD.Deathmark, 'theirs', 'ModifierWhenAttackedDestroyThis');
  lasting(CARD.Wither, 'theirs', 'ModifierStartOpponentsTurnWatchRemoveEntity');
  lasting(CARD.MarkOfSolitude, 'theirs', 'Modifier');
  lasting(CARD.Enfeeble, 'theirs', 'Modifier');
  lasting(CARD.AssassinationProtocol, 'yours', 'ModifierCannotAttackGeneral', 'ModifierCannotDamageGenerals');
  lasting(CARD.PsionicStrike, 'general', 'ModifierDoubleDamageToMinions');
});

test('nor can what Iris Barrier gives for the turn', () => {
  scenario([CARD.IrisBarrier, SUN_BLOOM, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.IrisBarrier, ME).end(2).play(SUN_BLOOM, ME).play(PHOENIX_FIRE, ME);
    assert.equal(s.damageTo(ME), 0);
  });
});

// ---- Generals ----

test('Icy can stun a general', () => {
  scenario([CARD.Icy], [SQUIRE], (s) => {
    s.march([SQUIRE, at(7, 1)]).play(CARD.Icy, at(7, 2));
    assert.deepEqual(s.choices('followup'), ['7,1', '8,2']);
  });
});

test('Primal Flourish does nothing for a general', () => {
  scenario([CARD.EndureTheBeastlands], [SQUIRE], (s) => {
    s.play(CARD.EndureTheBeastlands, at(1, 2)).move(ME, at(1, 2));
    assert.ok(s.tile(at(1, 2)));
    assert.ok(!has(s, at(1, 2), 'ModifierGrowPermanent'));
  });
});

/** Leaves the enemy general at 8,2 with 1 health, your general beside it at 7,2, and Zir at 7,1 to take over. `before` is played first. */
function lastBlow(mine: number[], script: (s: Scenario) => void, before: (s: Scenario) => void = () => {}): void {
  scenario([SPIRAL, ...mine], [ZIR, SQUIRE], (s) => {
    s.march([ZIR, at(7, 1)]);
    before(s);
    s.end(2);
    for (let i = 0; i < 3; i += 1) s.play(SPIRAL, FOE).end(2);
    s.move(at(6, 2), at(7, 2));
    script(s);
    assert.equal(s.state.status, 'active');
    assert.ok(s.unit(at(7, 1))!.general);
  });
}

test('killing a general counts for these, as the game goes on if Zir takes over', () => {
  const blow = (s: Scenario) => s.attack(at(7, 2), FOE);
  lastBlow([CARD.OblivionSickle], (s) => {
    blow(s.play(CARD.OblivionSickle, at(7, 2)));
    assert.equal(s.tile(FOE)?.id, CARD.Modifiersexhumingsandname);
  });
  lastBlow([CARD.RageReactor], (s) => {
    blow(s.play(CARD.RageReactor, at(7, 2)));
    assert.equal(s.units(CARD.ChrysalisEgg, 0).length, 1);
  });
  lastBlow([CARD.ResonanceScythe, CARD.BeamShock], (s) => {
    blow(s.play(CARD.BeamShock, FOE).play(CARD.ResonanceScythe, at(7, 2)));
    assert.ok(s.targets(at(7, 2)).includes('7,1'));
  });
  lastBlow([CARD.SpectralBlade, PHOENIX_FIRE], (s) => {
    blow(s.play(PHOENIX_FIRE, at(7, 2)).play(CARD.SpectralBlade, at(7, 2)));
    assert.equal(s.damageTo(at(7, 2)), 3 + 2 - 2); // from the fire and from being struck back
  });
  lastBlow([CARD.DECEPTIB0T, CARD.HelmOfMECHAZ0R], (s) => {
    s.attack(at(7, 3), FOE);
    assert.equal(s.units(CARD.HelmOfMECHAZ0R, 0).length, 1);
  }, (s) => s.play(CARD.DECEPTIB0T, at(7, 3)));
  lastBlow([CARD.SleetDasher], (s) => {
    s.attack(at(7, 2), at(7, 1)); // so that only the Dasher is near
    s.attack(at(7, 3), FOE);
    assert.ok(s.canMove(at(7, 3)));
  }, (s) => s.play(CARD.SleetDasher, at(7, 3)));
});

test('killing a general does not count for White Asp', () => {
  lastBlow([CARD.WhiteAsp], (s) => {
    s.play(CARD.WhiteAsp, at(7, 2)).attack(at(7, 2), FOE);
    assert.equal(s.unit(FOE), undefined);
  });
});
