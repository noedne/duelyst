// Taking another turn. No card of the original's final version does, but the rules for it are still there.
// So both engines are told directly that the next turn is an extra one, and then compared as usual.

import test from 'node:test';
import assert from 'node:assert/strict';
import { CARD } from '../../cards/src/index.ts';
import { DUELYST } from '../../cards/src/game.ts';
import { Pair, playOut, WEIGHTS } from '../src/compare.ts';
import { EXTRA_TURN_GAMES, LOST } from '../src/extra-turns.ts';
import { SeededRng } from '../src/oracle.ts';
import { THEMES } from '../src/themes.ts';

function giveExtraTurn({ oracle, state }: Pair): void {
  oracle.session.skipSwapCurrentPlayerNextTurn();
  state.extraTurn = true;
}

const GENERALS = DUELYST.cards.flatMap((card) => ('general' in card && card.general ? [card.id] : []));

test('themed games with extra turns are the same', () => {
  let extra = 0;
  for (const [i, cards] of Object.values(THEMES).entries()) {
    if (i % 4 !== 0) continue; // the original is slow
    const bot = new SeededRng(i + 1);
    const deck = () => [bot.pick(GENERALS), ...Array.from({ length: DUELYST.deckSize - 1 }, () => bot.pick(cards))];
    const meddle = (pair: Pair) => {
      if (pair.state.extraTurn || bot.next() > 0.08) return;
      giveExtraTurn(pair);
      extra += 1;
    };
    const { mismatch } = playOut({ seed: i + 1, decks: [deck(), deck()], startingMana: 9 }, bot, { weights: WEIGHTS, sensible: true, maxTurns: 10, meddle });
    assert.equal(mismatch, null, `theme ${i}`);
  }
  assert.ok(extra > 50, `only ${extra} extra turns`);
});

test('an extra turn is a whole turn, and only one', () => {
  const pair = new Pair({
    seed: 1, decks: [[], []],
    position: {
      players: [
        { general: CARD.ArgeonHighmayne, at: { x: 2, y: 2 }, mana: 9, hand: [CARD.SilverguardSquire], deck: [CARD.SilverguardSquire, CARD.SilverguardSquire] },
        { general: CARD.KaleosXaan, at: { x: 6, y: 2 }, mana: 9, deck: [CARD.PhoenixFire] },
      ],
    },
  });
  giveExtraTurn(pair);
  pair.apply({ type: 'play', hand: 0, at: { x: 3, y: 2 } });
  pair.apply({ type: 'endTurn' });
  const [me, foe] = pair.state.players;
  assert.deepEqual([pair.state.current, me.mana, foe.mana, me.deck.length, foe.deck.length], [0, 9, 9, 1, 1]);
  pair.apply({ type: 'move', from: { x: 3, y: 2 }, to: { x: 4, y: 2 } });
  pair.apply({ type: 'endTurn' });
  assert.equal(pair.state.current, 1);
  assert.equal(pair.state.extraTurn, false);
  assert.equal(pair.mismatch, null);
});

for (const { name, position, commands, extraTurns, back } of EXTRA_TURN_GAMES) {
  test(name, () => {
    const pair = new Pair({ seed: 1, decks: [[], []], position });
    commands.forEach((command, i) => {
      if (extraTurns.includes(i)) giveExtraTurn(pair);
      pair.apply(command);
      assert.equal(pair.mismatch, null);
    });
    const { board, cards } = pair.state;
    assert.equal(board.filter((i) => cards[i]!.id === LOST).length, back);
  });
}

test('cancelling a choice takes back an extra turn only if there has been one before', () => {
  for (const before of [false, true]) {
    const pair = new Pair({
      seed: 1, decks: [[], []],
      position: {
        players: [
          { general: CARD.ArgeonHighmayne, at: { x: 2, y: 2 }, mana: 9, hand: [CARD.EphemeralShroud], deck: [CARD.SilverguardSquire, CARD.SilverguardSquire] },
          { general: CARD.KaleosXaan, at: { x: 4, y: 2 }, mana: 9, deck: [CARD.PhoenixFire] },
        ],
      },
    });
    if (before) {
      giveExtraTurn(pair);
      pair.apply({ type: 'endTurn' });
    }
    pair.apply({ type: 'play', hand: 0, at: { x: 3, y: 2 } });
    assert.ok(pair.state.followUp);
    giveExtraTurn(pair);
    pair.apply({ type: 'cancelFollowup' });
    pair.apply({ type: 'endTurn' });
    assert.equal(pair.mismatch, null);
    assert.equal(pair.state.current, before ? 1 : 0);
  }
});
