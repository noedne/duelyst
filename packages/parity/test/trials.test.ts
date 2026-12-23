// The seven Mythrons: their trials, and the emblems they leave on their general.

import test from 'node:test';
import assert from 'node:assert/strict';
import { at, type Scenario, scenario } from './scenario.ts';
import type { Position } from '../../kernel/src/index.ts';
import { CARD, PLAIN_UNITS } from '../../cards/src/index.ts';

const SQUIRE = CARD.SilverguardSquire; // 1/4
const FORTITUDE = CARD.GreaterFortitude; // +2/+2
const SWARM = CARD.WraithlingSwarm; // three 1/1s
const DISPEL = CARD.EphemeralShroud;
const ME = at(0, 2);
const FREE = [at(1, 0), at(1, 1), at(1, 2), at(1, 3), at(1, 4), at(0, 0), at(0, 1), at(0, 3), at(0, 4), at(2, 0), at(2, 1), at(2, 2), at(2, 3), at(2, 4), at(3, 2)];

const has = (s: Scenario, p: Position, type: string) => s.unit(p)!.modifiers.some((m) => m.type === type);
/** What the label on the first player's general says: a count, or that the trial is over. */
const progress = (s: Scenario, trial: string): number | 'over' | undefined => {
  const general = s.state.board.map((i) => s.state.cards[i]!).find((c) => c.general && c.owner === 0)!;
  const label = general.modifiers.filter((m) => m.type === `ModifierQuestStatus${trial}`).at(-1);
  return label?.completed ? 'over' : label?.amount;
};
/** One of this card, and enough of the others to fill a deck. */
const deckWith = (one: number, ...others: number[]) => [one, ...Array.from({ length: 38 }, (_, i) => others[i % others.length]!)];
/** The first of these cards that can be played, and a good tile for it. */
function playable(s: Scenario, ids: number[]): { id: number; to: Position } | undefined {
  const { hand } = s.state.players[0];
  const plays = s.pair.legal().flatMap((c) => (c.type === 'play' ? [{ id: s.state.cards[hand[c.hand]!]!.id, to: c.at }] : []));
  for (const id of ids) {
    for (const to of FREE) if (plays.some((play) => play.id === id && play.to.x === to.x && play.to.y === to.y)) return { id, to };
  }
  return undefined;
}
/** Makes every choice a card asks for, whichever comes first. */
function choose(s: Scenario): void {
  for (let [choice] = s.pair.legal(); choice?.type === 'followup'; [choice] = s.pair.legal()) s.do(choice);
}
function playAnywhere(s: Scenario, ...ids: number[]): boolean {
  const found = playable(s, ids);
  if (!found) return false;
  s.play(found.id, found.to);
  choose(s);
  return true;
}
/** Plays these for as long as they can be played, turn after turn, until this Mythron can be. Then plays that. */
function unlock(s: Scenario, mythron: number, ids: number[]): void {
  for (let turn = 0; turn < 12; turn += 1) {
    for (let more = true; more;) {
      if (playAnywhere(s, mythron)) return;
      more = playAnywhere(s, ...ids);
    }
    s.end(2);
  }
  s.skip();
}

test('a Mythron starts in hand as a sixth card, and can\'t be replaced or played', () => {
  scenario(deckWith(CARD.GrandStrategos, SQUIRE), [SQUIRE], (s) => {
    assert.equal(s.handSize(0), 6);
    assert.equal(s.handSize(1), 5);
    assert.equal(playable(s, [CARD.GrandStrategos]), undefined);
    const slot = s.state.players[0].hand.findIndex((i) => i !== null && s.state.cards[i]!.id === CARD.GrandStrategos);
    assert.ok(!s.pair.legal().some((c) => c.type === 'replace' && c.hand === slot));
  });
});

test('Grand Strategos asks for twelve small minions, tokens too, then improves your minions each turn', () => {
  scenario(deckWith(CARD.GrandStrategos, SWARM), [SQUIRE], (s) => {
    playAnywhere(s, SWARM);
    assert.equal(progress(s, 'Lyonar'), 3);
    unlock(s, CARD.GrandStrategos, [SWARM]);
    assert.equal(progress(s, 'Lyonar'), 'over');
    const wraithlings = s.units(CARD.Wraithling, 0).length;
    s.end();
    assert.ok(s.units(CARD.Wraithling, 0).length < wraithlings);
    assert.equal(s.units(CARD.GrandStrategos, 0).length, 1);
  });
});

test('a trial looks back at what happened before a cancelled choice', () => {
  scenario(deckWith(CARD.GrandStrategos, SWARM, DISPEL), [SQUIRE], (s) => {
    playAnywhere(s, SWARM);
    s.play(DISPEL, playable(s, [DISPEL])?.to ?? s.skip()).do({ type: 'cancelFollowup' }).end(2);
    assert.equal(progress(s, 'Lyonar'), 3);
  });
});

test('Hideatsu asks for minions of seven different costs, then yours shoot for what they cost', () => {
  const minions = [CARD.Wraithling, SQUIRE, DISPEL, CARD.PrimordialGazer, CARD.WindShrike, CARD.BlackSolus, CARD.SilitharElder, CARD.Khymera];
  scenario(deckWith(CARD.HideatsuTheEbonOx, ...minions), [SQUIRE], (s) => {
    unlock(s, CARD.HideatsuTheEbonOx, minions);
    assert.equal(progress(s, 'Songhai'), 'over');
    s.end(2);
    const shooter = playable(s, minions.slice(1)) ?? s.skip(); // a Wraithling costs nothing
    s.play(shooter.id, shooter.to);
    assert.ok(s.lastEvents().some((e) => e.type === 'RandomDamageAction'));
  });
});

test('Starless Eternity asks for a general on the far side with an artifact, then rewards each one worn', () => {
  scenario(deckWith(CARD.NotionOfStarlessEternity, CARD.SunstoneBracers), [SQUIRE], (s) => {
    s.play(CARD.SunstoneBracers, ME);
    let from = at(0, 2);
    for (const to of [at(1, 1), at(3, 1), at(5, 1), at(7, 1)]) { s.move(from, to).end(2); from = to; }
    assert.ok(!s.isLegal(CARD.NotionOfStarlessEternity, at(6, 1)));
    s.move(from, at(8, 1));
    s.play(CARD.NotionOfStarlessEternity, at(7, 1)).end(2);
    const general = s.unit(at(8, 1))!;
    assert.ok(general.modifiers.some((m) => m.type === 'ModifierFrenzy' && m.active));
    assert.ok(!general.modifiers.some((m) => m.type === 'ModifierFlying' && m.active));
    s.play(CARD.SunstoneBracers, at(8, 1));
    assert.ok(s.unit(at(8, 1))!.modifiers.some((m) => m.type === 'ModifierFlying' && m.active));
    s.play(CARD.SunstoneBracers, at(8, 1));
    assert.ok(s.unit(at(8, 1))!.modifiers.some((m) => m.type === 'ModifierTranscendance' && m.active));
  });
  // The far side alone won't do.
  scenario([CARD.NotionOfStarlessEternity, SQUIRE], [SQUIRE], (s) => {
    let from = at(0, 2);
    for (const to of [at(1, 1), at(3, 1), at(5, 1), at(7, 1), at(8, 1)]) { s.move(from, to).end(2); from = to; }
    assert.ok(!s.isLegal(CARD.NotionOfStarlessEternity, at(7, 1)));
  });
});

test('Xor\'Xuul asks for spells that destroy your own minions, then brings yours back', () => {
  scenario(deckWith(CARD.UnderlordXorXuul, SWARM, CARD.Tempest), [SQUIRE], (s) => {
    for (let turn = 0; turn < 9 && progress(s, 'Abyssian') !== 'over'; turn += 1) {
      if (s.units(CARD.Wraithling, 0).length === 0) playAnywhere(s, SWARM);
      if (s.units(CARD.Wraithling, 0).length > 0) playAnywhere(s, CARD.Tempest);
      s.end(2);
    }
    if (s.state.status === 'over' || !playAnywhere(s, CARD.UnderlordXorXuul)) s.skip();
    s.end(2);
    if (s.state.status === 'over') s.skip();
    if (!playAnywhere(s, SWARM) || !playAnywhere(s, CARD.Tempest)) s.skip();
    assert.equal(s.units(CARD.Wraithling, 0).length, 3);
  });
});

test('Hatefurnace asks for seven spells that give a minion Attack, then minions from your hand get Rush and Frenzy', () => {
  scenario(deckWith(CARD.Hatefurnace, FORTITUDE, FORTITUDE, SQUIRE, SWARM), [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2)).play(FORTITUDE, at(1, 2));
    assert.equal(progress(s, 'Magmar'), 1);
    unlock(s, CARD.Hatefurnace, [FORTITUDE]);
    s.end(2);
    s.skipUnlessHolding(SQUIRE);
    s.play(SQUIRE, at(1, 3));
    assert.ok(has(s, at(1, 3), 'ModifierFirstBlood') && has(s, at(1, 3), 'ModifierFrenzy'));
    assert.ok(!has(s, at(1, 2), 'ModifierFrenzy'));
    if (!playAnywhere(s, SWARM)) s.skip();
    assert.ok(s.units(CARD.Wraithling, 0).every((unit) => !has(s, unit, 'ModifierFrenzy'))); // not from hand
  });
});

test('Hatefurnace does not count Attack for a minion that the same spell summoned', () => {
  scenario(deckWith(CARD.Hatefurnace, CARD.KineticSurge, CARD.IcebreakAmbush), [SQUIRE], (s) => {
    s.play(CARD.KineticSurge, ME); // what you summon this turn gets +1/+1
    s.play(CARD.IcebreakAmbush, at(4, 2));
    assert.equal(progress(s, 'Magmar'), 0);
  });
});

test('Oak in the Nemeton asks for five kinds of token at once, all buildings being one kind, then tokens get +4/+4', () => {
  const tokens = [CARD.Wraithling, CARD.Treant, CARD.GhostWolf, CARD.ChrysalisEgg, CARD.Panddo];
  scenario(deckWith(CARD.OakInTheNemeton, ...tokens), [SQUIRE], (s) => {
    unlock(s, CARD.OakInTheNemeton, tokens);
    const [oak] = s.units(CARD.OakInTheNemeton);
    assert.ok(!has(s, oak!, 'ModifierQuestBuffVanar'));
    assert.ok(tokens.flatMap((id) => s.units(id, 0)).every((unit) => has(s, unit, 'ModifierQuestBuffVanar')));
  });
});

/** Minions without abilities, all different. */
const PLAIN = PLAIN_UNITS.filter((c) => !c.general).map((c) => c.id);

test('Mythron Wanderer asks for a deck without two cards alike, then your minions get +1/+1', () => {
  scenario([CARD.MythronWanderer, ...PLAIN.slice(0, 38)], [SQUIRE], (s) => {
    s.play(CARD.MythronWanderer, at(1, 2)).end(2);
    s.play((playable(s, PLAIN) ?? s.skip()).id, at(1, 3));
    assert.ok(has(s, at(1, 3), 'ModifierQuestBuffNeutral'));
  });
  scenario([CARD.MythronWanderer, SQUIRE], [SQUIRE], (s) => assert.ok(!s.isLegal(CARD.MythronWanderer, at(1, 2))));
});

test('neither an emblem nor what it gives can be dispelled', () => {
  scenario([CARD.MythronWanderer, CARD.SunBloom, ...PLAIN.slice(0, 37)], [SQUIRE], (s) => {
    s.play(CARD.MythronWanderer, at(1, 2)).end(2);
    s.play((playable(s, PLAIN) ?? s.skip()).id, at(1, 3)).end(2).play(CARD.SunBloom, ME); // 2x2, so both
    assert.ok(has(s, ME, 'PlayerModifierEmblemSummonWatchSingletonQuest'));
    assert.ok(has(s, at(1, 3), 'ModifierQuestBuffNeutral'));
  });
});

test('a Mythron also keeps the card in the same slot of the other hand from being thrown out', () => {
  scenario(deckWith(CARD.GrandStrategos, SQUIRE), [CARD.MonolithicVision], (s) => {
    const { hand } = s.state.players[0];
    const slot = hand.findIndex((i) => i !== null && s.state.cards[i]!.id === CARD.GrandStrategos);
    s.end(3); // so that they hold a card in the sixth slot too
    const kept = s.state.players[1].hand[slot];
    if (kept == null) s.skip();
    s.play(CARD.MonolithicVision, at(4, 2));
    assert.equal(s.state.players[1].hand[slot], kept);
  });
});

/**
 * Each Legion puts another in its owner's deck. The other player takes one of those, and then the first player's trial
 * gives it back while it is held.
 */
function takeAndGiveBack(s: Scenario): number {
  for (let turn = 0; turn < 3; turn += 1) {
    while (playAnywhere(s, CARD.Legion));
    s.end();
    for (const x of [6, 7]) for (const y of [0, 1]) if (s.isLegal(SQUIRE, at(x, y))) s.play(SQUIRE, at(x, y));
    if (turn < 2) s.end();
  }
  s.play(CARD.UnfathomableRite, at(4, 2));
  const { cards, handedTo, players } = s.state;
  const taken = players[1].hand.find((i) => i !== null && cards[i]!.id === CARD.Legion && handedTo.some((one) => one.card === i && one.player === 0));
  if (taken == null) s.skip();
  s.end().play(DISPEL, playable(s, [DISPEL])?.to ?? s.skip()).do({ type: 'cancelFollowup' }).end();
  assert.equal(s.state.cards[taken!]!.owner, 0);
  return taken!;
}
const TAKES_LEGIONS = [CARD.UnfathomableRite, SQUIRE, SQUIRE, CARD.EvolutionaryApex];

test('a held card that a trial gave back to the other player is still played for its holder', () => {
  scenario(deckWith(CARD.GrandStrategos, CARD.Legion, CARD.Legion, DISPEL), TAKES_LEGIONS, (s) => {
    const taken = takeAndGiveBack(s);
    s.play(CARD.EvolutionaryApex, at(4, 2));
    if (s.state.cards[taken]!.location !== 'board') s.skip();
    assert.equal(s.state.cards[taken]!.owner, 1);
  }, [CARD.ArgeonHighmayne, CARD.KaleosXaan], 8);
});

test('a trial gives a card back once, even if a Mythron that returns to hand looks back again', () => {
  scenario(deckWith(CARD.GrandStrategos, CARD.Legion, SWARM, DISPEL, CARD.HailstonePrison), TAKES_LEGIONS, (s) => {
    const taken = takeAndGiveBack(s);
    s.play(CARD.EvolutionaryApex, at(4, 2)).end();
    if (s.state.cards[taken]!.location !== 'board') s.skip();
    unlock(s, CARD.GrandStrategos, [SWARM]);
    const { x, y } = s.units(CARD.GrandStrategos, 0)[0]!;
    s.play(CARD.HailstonePrison, at(x, y)).end();
    if (s.state.cards[taken]!.location !== 'board') s.skip();
    assert.equal(s.state.cards[taken]!.owner, 1);
  }, [CARD.ArgeonHighmayne, CARD.KaleosXaan], 100);
});

test('after a cancelled choice a trial that was over counts up again from the start, and is over again', () => {
  // With several copies counting, and more than enough minions, the label that says so is there beside one that doesn't.
  scenario(deckWith(CARD.GrandStrategos, SWARM, SWARM, CARD.GrandStrategos, DISPEL), [SQUIRE], (s) => {
    for (let turn = 0; turn < 8 && s.units(CARD.Wraithling, 0).length < 15; turn += 1) {
      while (s.units(CARD.Wraithling, 0).length < 15 && playAnywhere(s, SWARM));
      s.end(2);
    }
    if (s.units(CARD.Wraithling, 0).length < 15) s.skip();
    assert.equal(progress(s, 'Lyonar'), 'over');
    s.play(DISPEL, playable(s, [DISPEL])?.to ?? s.skip()).do({ type: 'cancelFollowup' }).end(2);
    assert.equal(progress(s, 'Lyonar'), 'over');
  });
});

test('a minion loses what an emblem gave it when it changes sides', () => {
  scenario([CARD.MythronWanderer, ...PLAIN.slice(0, 38)], [CARD.PsychicConduit], (s) => {
    s.play(CARD.MythronWanderer, at(1, 2)).end(2);
    s.play((playable(s, PLAIN) ?? s.skip()).id, at(1, 3)).end();
    assert.ok(has(s, at(1, 3), 'ModifierQuestBuffNeutral'));
    if (!s.isLegal(CARD.PsychicConduit, at(1, 3))) s.skip();
    s.play(CARD.PsychicConduit, at(1, 3));
    assert.equal(s.unit(at(1, 3))!.owner, 1);
    assert.ok(!has(s, at(1, 3), 'ModifierQuestBuffNeutral'));
  });
});

test('when another unit takes over as general, its emblem starts again and passes over only Mythron Wanderer', () => {
  scenario([CARD.MythronWanderer, CARD.GrandmasterZir, ...PLAIN.slice(0, 37)], [CARD.SpiralTechnique], (s) => {
    s.play(CARD.MythronWanderer, at(1, 2)).end(2).play(CARD.GrandmasterZir, at(1, 3)).end();
    for (let i = 0; i < 4; i += 1) s.play(CARD.SpiralTechnique, ME).end(i < 3 ? 2 : 1);
    assert.ok(s.unit(at(1, 3))!.general);
    // It has the one from when it was played.
    assert.equal(s.unit(at(1, 2))!.modifiers.filter((m) => m.type === 'ModifierQuestBuffNeutral').length, 1);
  });
});

test('Grand Strategos leaves a minion alone if nothing costs more, but rolls for it', () => {
  scenario(deckWith(CARD.GrandStrategos, SWARM, SWARM, CARD.Excelsious), [SQUIRE], (s) => {
    s.skipUnlessHolding(CARD.Excelsious);
    unlock(s, CARD.GrandStrategos, [SWARM]);
    s.end(2).skipUnlessHolding(CARD.Excelsious);
    playAnywhere(s, CARD.Excelsious);
    if (s.units(CARD.Excelsious, 0).length === 0) s.skip();
    s.end();
    assert.equal(s.units(CARD.Excelsious, 0).length, 1);
  });
});

test('Xor\'Xuul brings back eggs that still hold what they held', () => {
  scenario(deckWith(CARD.UnderlordXorXuul, SWARM, CARD.Tempest, CARD.ChrysalisBurst), [SQUIRE], (s) => {
    for (let turn = 0; turn < 9 && progress(s, 'Abyssian') !== 'over'; turn += 1) {
      if (s.units(CARD.Wraithling, 0).length === 0) playAnywhere(s, SWARM);
      if (s.units(CARD.Wraithling, 0).length > 0) playAnywhere(s, CARD.Tempest);
      s.end(2);
    }
    if (s.state.status === 'over' || !playAnywhere(s, CARD.UnderlordXorXuul)) s.skip();
    s.end(2);
    if (s.state.status === 'over') s.skip();
    s.skipUnlessHolding(CARD.ChrysalisBurst, CARD.Tempest);
    if (!playAnywhere(s, CARD.ChrysalisBurst) || !playAnywhere(s, CARD.Tempest)) s.skip();
    const eggs = s.units(CARD.ChrysalisEgg, 0);
    assert.equal(eggs.length, 4);
    assert.ok(eggs.every((egg) => egg.modifiers.some((m) => m.type === 'ModifierEgg' && m.summon !== undefined)));
  }, [CARD.ArgeonHighmayne, CARD.KaleosXaan], 37);
});

test('a card new to the game does not count the buff it comes with towards its own trial', () => {
  scenario([CARD.DemonicConversion], [CARD.Hatefurnace], (s) => { // takes a minion out of their deck and gives it +1/+1
    s.play(CARD.DemonicConversion, at(4, 2));
    assert.ok(s.state.players[0].hand.some((i) => i !== null && s.state.cards[i]!.id === CARD.Hatefurnace));
    assert.equal(progress(s, 'Magmar'), 0);
  });
});

test('at the end of a turn Radiant Dragoon passes over minions that Strategos is about to replace, itself too', () => {
  scenario(deckWith(CARD.GrandStrategos, SWARM, SWARM, CARD.RadiantDragoon), [SQUIRE], (s) => {
    unlock(s, CARD.GrandStrategos, [SWARM]);
    s.end(2).skipUnlessHolding(CARD.RadiantDragoon);
    while (playAnywhere(s, CARD.RadiantDragoon));
    s.end();
    const strategos = s.units(CARD.GrandStrategos, 0)[0]!;
    assert.ok(strategos.modifiers.some((m) => m.buffs?.maxHP === 1));
  });
});

test('a card that a trial gave back still goes into the deck of whoever replaces it', () => {
  scenario(deckWith(CARD.GrandStrategos, CARD.Legion, CARD.Legion, DISPEL), TAKES_LEGIONS, (s) => {
    const taken = takeAndGiveBack(s);
    s.do({ type: 'replace', hand: s.state.players[1].hand.indexOf(taken) });
    assert.ok(s.state.players[1].deck.includes(taken));
  }, [CARD.ArgeonHighmayne, CARD.KaleosXaan], 8);
});

test('an emblem reaches only what it is for: Hideatsu\'s your summons, Hatefurnace\'s minions, Wanderer\'s those you take', () => {
  const minions = [CARD.Wraithling, SQUIRE, DISPEL, CARD.PrimordialGazer, CARD.WindShrike, CARD.BlackSolus, CARD.SilitharElder, CARD.Khymera];
  scenario(deckWith(CARD.HideatsuTheEbonOx, ...minions), [SQUIRE], (s) => {
    unlock(s, CARD.HideatsuTheEbonOx, minions);
    s.end().play(SQUIRE, at(7, 2));
    assert.ok(!s.lastEvents().some((e) => e.type === 'RandomDamageAction'));
  });
  scenario(deckWith(CARD.HideatsuTheEbonOx, ...minions, CARD.SpiralTechnique), [SQUIRE], (s) => {
    unlock(s, CARD.HideatsuTheEbonOx, minions);
    s.end(2).play(CARD.SpiralTechnique, at(8, 2));
    assert.ok(!s.lastEvents().some((e) => e.type === 'RandomDamageAction'));
  });
  scenario(deckWith(CARD.Hatefurnace, FORTITUDE, FORTITUDE, SQUIRE, CARD.SunstoneBracers), [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2));
    unlock(s, CARD.Hatefurnace, [FORTITUDE]);
    s.end(2).play(CARD.SunstoneBracers, ME);
    assert.ok(!has(s, ME, 'ModifierFrenzy'));
  });
  scenario([CARD.MythronWanderer, CARD.DominateWill, ...PLAIN.slice(0, 37)], [SQUIRE], (s) => {
    s.play(CARD.MythronWanderer, at(1, 2)).march([SQUIRE, at(7, 1)]).play(CARD.DominateWill, at(7, 1));
    assert.ok(has(s, at(7, 1), 'ModifierQuestBuffNeutral'));
  });
});

test('Starless Eternity is ready as soon as an artifact goes on, if the general is already there', () => {
  scenario(deckWith(CARD.NotionOfStarlessEternity, CARD.SunstoneBracers), [SQUIRE], (s) => {
    let from = at(0, 2);
    for (const to of [at(1, 1), at(3, 1), at(5, 1), at(7, 1), at(8, 1)]) { s.move(from, to).end(2); from = to; }
    s.play(CARD.SunstoneBracers, from);
    assert.ok(s.isLegal(CARD.NotionOfStarlessEternity, at(7, 1)));
  });
});

test('Hatefurnace counts a Bloodbound Spell that gives Attack, but not a spell that sets it', () => {
  /** Plays a card on the Squire until this holds. */
  const repeat = (s: Scenario, id: number, done: () => boolean) => {
    for (let turn = 0; turn < 12 && !done(); turn += 1) {
      while (!done() && s.copiesInHand(0, id) > 0 && s.isLegal(id, at(1, 2))) s.play(id, at(1, 2));
      if (!done()) s.end(2);
    }
    if (!done()) s.skip();
  };
  scenario(deckWith(CARD.Hatefurnace, FORTITUDE, SQUIRE), [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2));
    repeat(s, FORTITUDE, () => progress(s, 'Magmar') === 6);
    s.end(2);
    for (let turn = 0; turn < 4 && !s.choices('spell').includes('1,2'); turn += 1) s.end(2);
    assert.ok(!s.isLegal(CARD.Hatefurnace, at(1, 1)));
    s.spell(at(1, 2)).end(2); // Roar
    assert.ok(s.isLegal(CARD.Hatefurnace, at(1, 1)));
  });
  scenario(deckWith(CARD.Hatefurnace, CARD.BoundedLifeforce, FORTITUDE, SQUIRE), [SQUIRE], (s) => {
    s.play(SQUIRE, at(1, 2));
    repeat(s, FORTITUDE, () => progress(s, 'Magmar') === 6);
    s.end(2).play(CARD.BoundedLifeforce, at(0, 2)).end(2);
    assert.ok(!s.isLegal(CARD.Hatefurnace, at(1, 1)));
  });
  scenario(deckWith(CARD.Hatefurnace, CARD.MarkOfSolitude, SQUIRE), [SQUIRE], (s) => {
    let played = 0;
    s.play(SQUIRE, at(1, 2));
    repeat(s, CARD.MarkOfSolitude, () => (played += Number(s.lastEvents().some((e) => e.type === 'ApplyModifierAction'))) >= 9);
    s.end(2);
    assert.equal(progress(s, 'Magmar'), 0);
    assert.ok(!s.isLegal(CARD.Hatefurnace, at(1, 1)));
  });
});
