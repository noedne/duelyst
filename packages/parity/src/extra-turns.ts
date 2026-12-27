// Games where the turns don't alternate, for cards that ask what died in an earlier one. Both engines play them in
// extra-turns.test.ts, and the Rust kernel replays them.

import type { Command, PlayerSetup, PositionSetup } from '../../kernel/src/index.ts';
import { CARD } from '../../cards/src/index.ts';

export interface ExtraTurnGame {
  name: string;
  position: Omit<PositionSetup, 'seed'>;
  commands: Command[];
  /** Before which commands the next turn is made an extra one. */
  extraTurns: number[];
  /** How many of the minion that died are there at the end. */
  back: number;
}

/** It has a Dying Wish, for Corpse Combustion, and isn't a token. */
export const LOST = CARD.Jaxi;
const LOST_AT = { x: 4, y: 0 };
const END: Command = { type: 'endTurn' };
const KILL: Command = { type: 'play', hand: 0, at: LOST_AT };

const player = (general: number, x: number, hand: number[]): PlayerSetup => (
  { general, at: { x, y: 2 }, mana: 9, hand, deck: Array.from({ length: 8 }, () => CARD.SilverguardSquire) });

/** Player 1 loses a minion to a Phoenix Fire, and later tries to bring it back. */
function lose(name: string, card: number, killer: 1 | 2, turns: Command[], extraTurns: number[], back: number): ExtraTurnGame {
  return {
    name,
    position: {
      players: [
        player(CARD.ArgeonHighmayne, 1, killer === 1 ? [CARD.PhoenixFire, card] : [CARD.SilverguardSquire, card]),
        player(CARD.KaleosXaan, 7, [CARD.PhoenixFire]),
      ],
      board: [{ id: LOST, player: 1, at: LOST_AT }],
    },
    commands: [...turns, { type: 'play', hand: 1, at: { x: 2, y: 2 } }],
    extraTurns,
    back,
  };
}

const CARDS = [
  { card: CARD.ZuraelTheLifegiver, name: 'Zurael', afterTwoOwn: 1, afterTwoTheirs: 0 },
  { card: CARD.CorpseCombustion, name: 'Corpse Combustion', afterTwoOwn: 0, afterTwoTheirs: 1 },
  { card: CARD.NetherSummoning, name: 'Nether Summoning', afterTwoOwn: 0, afterTwoTheirs: 1 },
];

export const EXTRA_TURN_GAMES: ExtraTurnGame[] = CARDS.flatMap(({ card, name, afterTwoOwn, afterTwoTheirs }) => [
  lose(`${name} leaves what died in your own turn before an extra one`, card, 1, [KILL, END], [0], 0),
  lose(`${name} after the opponent's turn and one of your own`, card, 2, [END, KILL, END, END], [3], afterTwoOwn),
  lose(`${name} after two turns of the opponent's, with a death in the first`, card, 2, [END, KILL, END, END], [1], afterTwoTheirs),
  lose(`${name} after two turns of the opponent's, with a death in the second`, card, 2, [END, END, KILL, END], [1], 1),
]);
