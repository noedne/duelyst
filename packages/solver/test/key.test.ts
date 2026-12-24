// Checks that positions with the same key have the same future, with cards of every kind. The puzzles use few of them.

import test from 'node:test';
import assert from 'node:assert/strict';
import { ALL_CARDS, CARD } from '../../cards/src/index.ts';
import type { Command, GameState } from '../../kernel/src/index.ts';
import { SeededRng } from '../../parity/src/oracle.ts';
import { positionKey } from '../src/key.ts';
import { engine } from '../src/puzzles.ts';

const kinds = (kind?: string) => ALL_CARDS.filter((card) => ('kind' in card ? card.kind : undefined) === kind && !('general' in card)).map(({ id }) => id);
const [spells, minions, artifacts] = [kinds('spell'), kinds(), kinds('artifact')];
/** Cards whose effect depends on what has been played, summoned or lost. */
const LOOKS_BACK = /LastSpell|RecentSpell|RandomSpell|repeatMinion|reviveWith|Intensify|remakeArtifact|LifeGive|Sirocco|SpellWatchAnywhere|FateSonghai|FateMagmar|FateAbyssian|FateLyonar/;
const lookingBack = ALL_CARDS.filter((card) => LOOKS_BACK.test(JSON.stringify(card))).map(({ id }) => id).filter((id) => !artifacts.includes(id));

/** Null if it isn't possible, or if anything is left to chance or still to be chosen. */
function play(state: GameState, command: Command): GameState | null {
  let lucky = false;
  const step = engine.step(state, command, { choose: (max) => { lucky ||= max > 1; return 0; } });
  return step.ok && !lucky && !step.state.followUp && step.state.status === 'active' ? step.state : null;
}

/** What can be seen of a position, worked out without the key. */
function seen({ board, cards, players }: GameState): string {
  const show = (index: number | null) => {
    if (index === null) return null;
    const { id, owner, x, y, damage, exhausted, modifiers } = cards[index]!;
    return [id, owner, x, y, damage, exhausted, modifiers.map(({ type, active, buffs, amount }) => [type, active, buffs, amount])];
  };
  return JSON.stringify([board.map(show), players.map(({ mana, hand, deck, winner }) => [mana, winner, hand.map(show), deck.map(show)])]);
}

/** Everything that can come of a command, or null if that is too much to try. */
function results(state: GameState, command: Command): string[] | null {
  const found = new Set<string>();
  for (let wanted: number[] | null = [], tried = 0; wanted; tried += 1) {
    if (tried === 300) return null;
    const draws: number[] = [];
    const sizes: number[] = [];
    const from: number[] = wanted;
    const step = engine.step(state, command, { choose: (max) => { draws.push(from[draws.length] ?? 0); sizes.push(max); return draws.at(-1)!; } });
    assert.ok(step.ok);
    found.add(seen(step.state));
    const last = draws.findLastIndex((drawn, i) => drawn + 1 < sizes[i]!);
    wanted = last === -1 ? null : [...draws.slice(0, last), draws[last]! + 1];
  }
  return [...found].sort();
}

test('two cards played in either order have the same future if the key is the same, whatever looks back on them', () => {
  assert.ok(lookingBack.includes(CARD.AlcuinLoremaster) && lookingBack.includes(CARD.Meditate));
  const bot = new SeededRng(5);
  let met = 0;
  for (let i = 0; i < 1500; i += 1) {
    const other = () => bot.pick(bot.int(3) > 0 ? spells : minions);
    const look = lookingBack[i % lookingBack.length]!;
    const start = engine.createPosition({
      players: [
        { general: CARD.KaleosXaan, at: { x: 3, y: 2 }, mana: 9, hand: [other(), other(), look], deck: [bot.pick(spells)] },
        { general: CARD.ArgeonHighmayne, at: { x: 6, y: 2 }, mana: 9 },
      ],
      board: [{ id: CARD.SilverguardSquire, player: 1, at: { x: 4, y: 1 } }, { id: CARD.SilverguardSquire, player: 2, at: { x: 5, y: 3 } }],
    });
    const plays = (hand: number, state = start) => engine.legalCommands(state).filter((command) => command.type === 'play' && command.hand === hand);
    const [one, two] = [plays(0), plays(1)];
    if (one.length === 0 || two.length === 0) continue;
    const pair = [bot.pick(one), bot.pick(two)] as const;
    const ends = [pair, [pair[1], pair[0]] as const].map(([first, second]) => {
      const between = play(start, first);
      return between && play(between, second);
    });
    const [a = null, b = null] = ends;
    if (!a || !b || positionKey(a) !== positionKey(b)) continue;
    met += 1;
    assert.equal(seen(a), seen(b));
    const next = plays(2, a);
    assert.deepEqual(plays(2, b), next);
    if (next.length === 0) continue;
    const command = bot.pick(next);
    const [after, swapped] = [results(a, command), results(b, command)];
    if (after && swapped) assert.deepEqual(after, swapped, JSON.stringify([pair, command, look]));
  }
  assert.ok(met > 100, `only ${met} positions were reached in two ways`);
});
