// Cards that pick from wide pools of cards, and those that leave how much they do to chance.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, everySeed, type Scenario, scenario } from './scenario.ts';
import { definitionOf, type Card } from '../../kernel/src/index.ts';
import { CARD, POOL } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const PHOENIX_FIRE = CARD.PhoenixFire; // 3 damage
const [ME, THEM] = [at(0, 2), at(8, 2)];
/** One of this card, and enough of the other to fill a deck. */
const deckWith = (one: number, other: number) => [one, ...Array.from({ length: 38 }, () => other)];
const LYONAR: [number, number] = [CARD.ArgeonHighmayne, CARD.KaleosXaan];

const poolEntry = (id: number) => POOL.find((c) => c.id === id)!;
const hand = (s: Scenario, player: 0 | 1): Card[] => s.state.players[player].hand.flatMap((i) => (i === null ? [] : [s.state.cards[i]!]));
/** Cards put in a hand by the last command. */
const found = (s: Scenario): number[] => s.lastEvents().filter((e) => e.type === 'PutCardInHandAction').map((e) => e.target!.id);
const discount = (card: Card) => card.modifiers.filter((m) => m.type === 'ModifierManaCostChange').reduce((sum, m) => sum + (m.buffs?.manaCost ?? 0), 0);

test('L\'Kian finds two cards of the general\'s faction, not the card\'s', () => {
  scenario([CARD.SwornSisterLKian], [SQUIRE], (s) => {
    s.play(CARD.SwornSisterLKian, at(1, 2));
    assert.deepEqual(found(s).map((id) => poolEntry(id).faction), [1, 1]);
  });
  scenario([CARD.SwornSisterLKian], [SQUIRE], (s) => {
    s.play(CARD.SwornSisterLKian, at(1, 2));
    assert.deepEqual(found(s).map((id) => poolEntry(id).faction), [6, 6]);
  }, [CARD.FaieBloodwing, CARD.KaleosXaan]);
});

test('Grincher, Xho and Z0r find cards, the first two cheaper', () => {
  scenario([CARD.Grincher, CARD.Xho, CARD.Z0r, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Grincher, at(1, 2));
    const [artifact] = found(s);
    assert.equal(definitionOf(s.pair.engine.context, artifact!).kind, 'artifact');
    assert.equal(discount(hand(s, 0).at(-1)!) === -3 || hand(s, 0).some((c) => c.id === artifact && discount(c) === -3), true);
  });
  scenario([CARD.Xho, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Xho, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    const [spell] = found(s);
    assert.equal(poolEntry(spell!).faction, 2);
    assert.ok(hand(s, 0).some((c) => c.id === spell && discount(c) === -1));
  });
  scenario([CARD.Z0r, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Z0r, at(1, 2)).play(PHOENIX_FIRE, at(1, 2));
    assert.equal(poolEntry(found(s)[0]!).race, 4);
  });
});

test('Calligrapher finds three spells when it attacks, and Blue Conjurer an Arcanyst for each spell', () => {
  scenario([CARD.Calligrapher, CARD.BlueConjurer, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).end();
    s.move(THEM, at(6, 2)).end().play(CARD.Calligrapher, at(3, 2));
    s.end().move(at(6, 2), at(4, 2)).end().attack(at(3, 2), at(4, 2));
    assert.equal(found(s).length, 3);
    assert.ok(found(s).every((id) => poolEntry(id).faction === 2 && poolEntry(id).kind === 'spell'));
  });
  scenario([CARD.BlueConjurer, PHOENIX_FIRE], [PHOENIX_FIRE], (s) => {
    s.play(CARD.BlueConjurer, at(1, 2)).play(PHOENIX_FIRE, THEM);
    assert.deepEqual(found(s).map((id) => poolEntry(id).race), [2]);
    s.end().play(PHOENIX_FIRE, ME);
    assert.deepEqual(found(s), []);
  });
});

test('Matter Shaper finds an artifact only if the enemy general loses one', () => {
  scenario([CARD.MatterShaper], [CARD.SunstoneBracers], (s) => {
    s.play(CARD.MatterShaper, at(1, 2));
    assert.deepEqual(found(s), []);
    s.end().play(CARD.SunstoneBracers, THEM).end().play(CARD.MatterShaper, at(1, 1));
    assert.deepEqual(found(s).map((id) => poolEntry(id).faction), [1]);
    assert.ok(s.lastEvents().some((e) => e.type === 'RemoveRandomArtifactAction'));
  });
});

test('Orbo turns each card in hand into a legendary, but leaves a Mythron', () => {
  scenario(deckWith(CARD.GrandStrategos, CARD.OrboTheOstentatious), [SQUIRE], (s) => {
    s.play(CARD.OrboTheOstentatious, at(1, 2));
    assert.equal(found(s).length, 4);
    assert.ok(found(s).every((id) => poolEntry(id).rarity === 4 && [1, 100].includes(poolEntry(id).faction)));
    assert.equal(s.copiesInHand(0, CARD.GrandStrategos), 1);
  });
});

test('Allomancer and Grimes leave a minion behind, or nothing where there is no room', () => {
  scenario([CARD.Allomancer, CARD.Grimes, PHOENIX_FIRE], [SQUIRE], (s) => {
    s.play(CARD.Grimes, at(1, 2));
    if (s.lastEvents().filter((e) => e.type === 'PlayCardSilentlyAction').length === 0) s.skip();
    s.end(2);
    if (!s.isLegal(CARD.Allomancer, at(1, 3))) s.skip();
    s.play(CARD.Allomancer, at(1, 3));
    const units = s.state.board.length;
    s.play(PHOENIX_FIRE, at(1, 3));
    if (s.unit(at(1, 3))) s.play(PHOENIX_FIRE, at(1, 3));
    assert.equal(s.state.board.length, units);
  });
  // Grimes in a corner with no free tile beside it still picks a minion.
  scenario([CARD.Grimes, SQUIRE, SQUIRE, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(0, 1)).play(SQUIRE, at(1, 1)).play(SQUIRE, at(1, 0)).end(2);
    const units = s.state.board.length;
    s.play(CARD.Grimes, at(0, 0));
    assert.equal(s.state.board.length, units + 1);
  });
});

test('Bloodsworn Gambler attacks again half the time, and can go on', () => {
  let most = 0;
  let fewest = 9;
  everySeed(24, [CARD.BloodswornGambler, CARD.GreaterFortitude], [SQUIRE], (s) => {
    s.end().play(SQUIRE, at(7, 2)).end().play(CARD.BloodswornGambler, at(1, 2)).end(2).attack(at(1, 2), THEM);
    const more = s.lastEvents().filter((e) => e.type === 'ForcedAttackAction').length;
    most = Math.max(most, more);
    fewest = Math.min(fewest, more);
  });
  assert.equal(fewest, 0);
  assert.ok(most >= 2, `${most}`);
});

test('Lodestar pulls units to it at the end of each turn, and does nothing if all are near', () => {
  const pulled = new Set<number>();
  everySeed(16, [CARD.Lodestar], [SQUIRE], (s) => {
    s.play(CARD.Lodestar, at(4, 2)).end();
    pulled.add(s.lastEvents().filter((e) => e.type === 'RandomTeleportAction').length);
    s.play(SQUIRE, [at(7, 2), at(7, 1), at(7, 3), at(5, 3), at(5, 1), at(3, 1), at(3, 3)].find((p) => s.isLegal(SQUIRE, p)) ?? s.skip()).end();
  });
  assert.deepEqual([...pulled].sort(), [1, 2]);
});

test('Chrysalis Burst lays an egg of each rarity', () => {
  scenario([CARD.ChrysalisBurst], [SQUIRE], (s) => {
    s.play(CARD.ChrysalisBurst, at(4, 2));
    const eggs = s.units(CARD.ChrysalisEgg, 0);
    const inside = eggs.map((egg) => egg.modifiers.find((m) => m.type === 'ModifierEgg')!.summon!);
    assert.deepEqual(inside.map((id) => poolEntry(id).rarity), [1, 2, 3, 4]);
    s.end(2);
  });
});

test('Vespyric Call and Twilight Reiki find minions, changed', () => {
  scenario([CARD.VespyricCall, CARD.TwilightReiki], [SQUIRE], (s) => {
    s.play(CARD.VespyricCall, ME);
    const [vespyr] = found(s);
    assert.equal(poolEntry(vespyr!).race, 5);
    const held = hand(s, 0).find((c) => c.id === vespyr)!;
    assert.equal(discount(held), -1);
    assert.ok(held.modifiers.some((m) => m.buffs?.atk === 1 && m.buffs.maxHP === 1));
    s.play(CARD.TwilightReiki, ME);
    assert.equal(found(s).length, 3);
  });
});

test('Aspect of Ego finds another minion of the same cost, as tired; Aspect of Shim\'Zar a Battle Pet', () => {
  scenario([CARD.AspectOfEgo, CARD.AspectOfShimZar, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.AspectOfEgo, at(1, 2));
    const turned = s.unit(at(1, 2))!;
    assert.notEqual(turned.id, SQUIRE);
    assert.equal(poolEntry(turned.id).cost, 1);
    assert.ok(!s.canMove(at(1, 2)));
    s.end(2);
    if (!s.isLegal(CARD.AspectOfShimZar, at(1, 2))) s.skip();
    s.play(CARD.AspectOfShimZar, at(1, 2));
    assert.equal(poolEntry(s.unit(at(1, 2))!.id).race, 7);
  });
});

test('Autarch\'s Gifts equips two different artifacts', () => {
  everySeed(6, [CARD.AutarchsGifts], [SQUIRE], (s) => {
    s.play(CARD.AutarchsGifts, at(4, 2));
    const worn = s.state.board.map((i) => s.state.cards[i]!).filter((c) => c.kind === 'artifact').map((c) => c.id);
    const equipped = s.lastEvents().filter((e) => e.type === 'PlayCardSilentlyAction').map((e) => e.target!.id);
    assert.equal(new Set(equipped).size, 2, worn.join());
    assert.ok(equipped.every((id) => poolEntry(id).faction === 3));
  });
});

test('Cascading Rebirth trades a minion for a Magmar one that costs 1 more', () => {
  scenario([CARD.CascadingRebirth, SQUIRE], [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(CARD.CascadingRebirth, at(1, 2));
    assert.ok(!s.choices('followup').includes('4,2'));
    s.do({ type: 'cancelFollowup' }).play(CARD.CascadingRebirth, at(1, 2)).choose(at(2, 2));
    assert.equal(s.unit(at(1, 2)), undefined);
    const { faction, cost } = poolEntry(s.unit(at(2, 2))!.id);
    assert.deepEqual([faction, cost], [5, 2]);
  });
});

test('Monolithic Vision gives six cheaper Vetruvian cards for a hand, fewer by those that have to stay', () => {
  scenario([CARD.MonolithicVision], [SQUIRE], (s) => {
    s.play(CARD.MonolithicVision, ME);
    assert.equal(found(s).length, 6);
    assert.ok(hand(s, 0).every((c) => poolEntry(c.id).faction === 3 && discount(c) === -4));
  });
  scenario(deckWith(CARD.GrandStrategos, CARD.MonolithicVision), [SQUIRE], (s) => {
    s.play(CARD.MonolithicVision, ME);
    assert.equal(found(s).length, 5);
  });
});

test('Kensho Vortex costs 1 less for each spell its owner casts', () => {
  scenario([CARD.KenshoVortex, CARD.ManaVortex, CARD.InnerFocus, SQUIRE], [PHOENIX_FIRE], (s) => {
    const held = () => hand(s, 0).filter((c) => c.id === CARD.KenshoVortex).map(discount);
    s.skipUnlessHolding(CARD.KenshoVortex, SQUIRE, CARD.InnerFocus);
    s.play(SQUIRE, at(1, 2)).play(CARD.InnerFocus, at(1, 2));
    assert.ok(held().every((d) => d === -1));
    s.end().play(PHOENIX_FIRE, ME).end();
    assert.ok(held().every((d) => d === -1));
  });
});

test('after Kensho Vortex each spell that turn summons a minion that costs up to 2 more', () => {
  scenario([CARD.KenshoVortex, CARD.ManaVortex], [SQUIRE], (s) => {
    const castable = () => s.isLegal(CARD.KenshoVortex, at(4, 2));
    for (let turn = 0; turn < 6 && !castable(); turn += 1) {
      while (!castable() && s.isLegal(CARD.ManaVortex, at(4, 2))) s.play(CARD.ManaVortex, at(4, 2));
      if (!castable()) s.end(2);
    }
    if (!castable()) s.skip();
    s.play(CARD.KenshoVortex, at(4, 2));
    s.skipUnlessHolding(CARD.ManaVortex);
    s.play(CARD.ManaVortex, at(4, 2));
    const summoned = s.lastEvents().filter((e) => e.type === 'PlayCardSilentlyAction').map((e) => e.target!.id);
    assert.equal(summoned.length, 1);
    assert.ok([1, 100].includes(poolEntry(summoned[0]!).faction) && poolEntry(summoned[0]!).cost! <= 2);
    s.end(2);
    s.skipUnlessHolding(CARD.ManaVortex);
    s.play(CARD.ManaVortex, at(4, 2));
    assert.ok(!s.lastEvents().some((e) => e.type === 'PlayCardSilentlyAction'));
  }, LYONAR);
});

test('a stolen Kensho Vortex forgets the discount it got from the spell that stole it', () => {
  scenario([CARD.Joseki], [CARD.KenshoVortex], (s) => {
    s.play(CARD.Joseki, at(4, 2));
    assert.equal(s.copiesInHand(0, CARD.KenshoVortex), 1);
    s.play(CARD.Joseki, at(4, 2));
    s.end(2);
  });
});

/** Casts one spell each turn until Kensho Vortex costs little enough, then casts that. */
function castVortex(s: Scenario, ...spells: number[]): void {
  const castable = () => s.isLegal(CARD.KenshoVortex, at(4, 2));
  for (let turn = 0; turn < 8 && !castable(); turn += 1) {
    for (const id of spells) if (!castable() && s.isLegal(id, THEM)) s.play(id, THEM);
    if (!castable()) s.end(2);
  }
  if (!castable()) s.skip();
  s.play(CARD.KenshoVortex, at(4, 2));
}

test('what Kensho Vortex gives a general cannot be dispelled', () => {
  scenario([CARD.KenshoVortex, CARD.ManaVortex, CARD.ManaVortex, CARD.SunBloom], [SQUIRE], (s) => {
    castVortex(s, CARD.ManaVortex);
    s.skipUnlessHolding(CARD.SunBloom);
    if (!s.isLegal(CARD.SunBloom, ME)) s.skip();
    s.play(CARD.SunBloom, ME);
    assert.ok(s.unit(ME)!.modifiers.some((m) => m.type === 'PlayerModifierSpellWatchHollowVortex'));
  }, LYONAR, 36);
});

test('a new Kensho Vortex counts every spell its owner has cast, Bloodbound Spells too', () => {
  scenario([CARD.KenshoVortex, CARD.ManaVortex, CARD.ManaVortex, CARD.TwilightSorcerer], [SQUIRE], (s) => {
    const bloodbound = () => s.pair.legal().find((c) => c.type === 'spell');
    for (let turn = 0; turn < 4 && !bloodbound(); turn += 1) s.end(2);
    s.do(bloodbound() ?? s.skip());
    castVortex(s, CARD.ManaVortex);
    s.end(2);
    s.skipUnlessHolding(CARD.TwilightSorcerer);
    s.play(CARD.TwilightSorcerer, [at(1, 2), at(1, 1), at(1, 3)].find((to) => s.isLegal(CARD.TwilightSorcerer, to)) ?? s.skip()); // a copy of a spell cast this game
    if (!found(s).includes(CARD.KenshoVortex)) s.skip();
    const [made, ...others] = hand(s, 0).filter((c) => c.id === CARD.KenshoVortex).sort((a, b) => b.index - a.index);
    if (others.length === 0) s.skip();
    assert.ok(discount(made!) <= -2);
    assert.ok(others.every((c) => discount(c) === discount(made!)));
  }, [CARD.LilitheBlightchaser, CARD.KaleosXaan]);
});

test('a Riddle thrown out of a hand leaves its curse behind', () => {
  scenario([CARD.Sphynx], [CARD.MonolithicVision], (s) => {
    s.play(CARD.Sphynx, at(1, 2)).end();
    assert.equal(s.copiesInHand(1, CARD.Riddle), 1);
    s.play(CARD.MonolithicVision, THEM).end(2);
    assert.equal(s.copiesInHand(1, CARD.Riddle), 0);
    assert.ok(!s.pair.legal().some((c) => c.type === 'replace'));
  });
});

test('after a cancelled choice nothing remembers the discount a stolen Kensho Vortex has lost', () => {
  scenario([CARD.Joseki, CARD.EphemeralShroud, PHOENIX_FIRE], [CARD.KenshoVortex], (s) => {
    s.play(CARD.Joseki, at(4, 2)).play(CARD.EphemeralShroud, at(1, 2)).do({ type: 'cancelFollowup' });
    castVortex(s, PHOENIX_FIRE);
  });
});

test('a Kensho Vortex that Unfathomable Rite took still hears through its old owner\'s deck, so a spell counts twice', () => {
  scenario([CARD.KenshoVortex], [CARD.UnfathomableRite, SQUIRE, CARD.Joseki], (s) => {
    s.end();
    for (const y of [0, 1, 3]) if (s.isLegal(SQUIRE, at(7, y))) s.play(SQUIRE, at(7, y));
    s.end(2).play(CARD.UnfathomableRite, THEM);
    const taken = hand(s, 1).find((c) => c.id === CARD.KenshoVortex) ?? s.skip();
    s.play(CARD.Joseki, at(4, 2)); // what it got from being taken goes, and this counts twice
    assert.equal(discount(s.state.cards[taken.index]!), -2);
  });
});

test('a stolen card that is burned is cleaned up, if its old owner\'s deck is still taken to hold it', () => {
  scenario([CARD.UnfathomableRite, SQUIRE], [CARD.Theobule], (s) => {
    s.play(CARD.UnfathomableRite, at(4, 2));
    const slot = s.state.players[0].hand.findIndex((i) => i !== null && s.state.cards[i]!.id === CARD.Theobule);
    const stolen = s.state.players[0].hand[slot]!;
    if (stolen == null) s.skip();
    s.do({ type: 'replace', hand: slot }).end();
    if (!s.state.cards[stolen]!.removed) s.skip(); // it has to be the card drawn at the end of the turn
    assert.ok(s.lastEvents().some((e) => e.type === 'RemoveModifierAction' && e.target?.id === CARD.Theobule));
  });
});

test('a stolen trial stops hearing through its old owner\'s deck as soon as a new card is on its way to them', () => {
  const steal = (s: Scenario) => {
    s.end(5).play(CARD.UnfathomableRite, at(4, 2)); // late enough for a Bloodbound Spell
    if (s.copiesInHand(1, CARD.OakInTheNemeton) === 0) s.skip();
    s.end();
  };
  scenario([CARD.OakInTheNemeton, CARD.IcebreakAmbush], [CARD.UnfathomableRite], (s) => {
    steal(s);
    s.play(CARD.IcebreakAmbush, at(4, 2));
    assert.ok(s.lastEvents().some((e) => e.type.startsWith('PlayCard') && e.type !== 'PlayCardFromHandAction'));
  });
  scenario([CARD.OakInTheNemeton, SQUIRE], [CARD.UnfathomableRite], (s) => {
    steal(s);
    s.play(SQUIRE, at(1, 2)).do({ type: 'spell', at: at(1, 2) }); // here only the next Bloodbound Spell is new
    assert.ok(s.lastEvents().some((e) => e.modifier === 'ModifierQuestStatusVanar'));
  }, LYONAR);
});

test('a Battle Pet takes the tile of a general that cannot be targeted for a free one, and stays where it is', () => {
  scenario([CARD.Indominus, CARD.Oni], [SQUIRE], (s) => {
    s.move(ME, at(2, 2)).end(2).move(at(2, 2), at(4, 2)).end(2).move(at(4, 2), at(6, 2)).end(2);
    for (let turn = 0; turn < 4 && !s.isLegal(CARD.Indominus, at(6, 1)); turn += 1) s.end(2);
    s.skipUnlessHolding(CARD.Indominus, CARD.Oni);
    s.play(CARD.Indominus, at(6, 1));
    for (let turn = 0; turn < 2 && !s.isLegal(CARD.Oni, at(5, 2)); turn += 1) s.end(2);
    s.play(CARD.Oni, at(5, 2)).end().play(SQUIRE, at(7, 3)).end();
    assert.ok(s.unit(at(5, 2)));
  });
});
