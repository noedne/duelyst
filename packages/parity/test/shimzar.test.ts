import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { costOf } from '../../kernel/src/index.ts';
import { runScript, type Script } from '../src/compare.ts';
import { at, scenario, type Scenario } from './scenario.ts';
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
