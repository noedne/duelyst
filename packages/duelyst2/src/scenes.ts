// Rare cases of Duelyst II, scripted. The game itself plays them, for the Rust kernel to replay. See record.ts.

import type { Command, PositionSetup } from '../../kernel/src/index.ts';

export interface Scene { name: string; position: PositionSetup; commands: Command[] }

const [ARGEON, KALEOS, MANAFORGER, PHOENIX_FIRE, BLOODTEAR_ALCHEMIST] = [60, 161, 11177, 20423, 11217];
const forging: PositionSetup = {
  players: [
    { general: ARGEON, at: { x: 2, y: 2 }, mana: 9, hand: [PHOENIX_FIRE, PHOENIX_FIRE, BLOODTEAR_ALCHEMIST, PHOENIX_FIRE, PHOENIX_FIRE], deck: [PHOENIX_FIRE, PHOENIX_FIRE] },
    { general: KALEOS, at: { x: 6, y: 2 }, mana: 9 },
  ],
  board: [{ id: MANAFORGER, player: 1, at: { x: 0, y: 0 } }],
};
const fire = (hand: number): Command => ({ type: 'play', hand, at: { x: 6, y: 2 } });
const CANCELLED: Command[] = [{ type: 'play', hand: 2, at: { x: 3, y: 2 } }, { type: 'cancelFollowup' }];
const ROUND: Command[] = [{ type: 'endTurn' }, { type: 'endTurn' }];

export const SCENES: Scene[] = [
  { name: 'Manaforger remembers two spells through a cancelled choice', position: forging, commands: [fire(0), fire(1), ...CANCELLED, fire(3), fire(4)] },
  { name: 'a used up Manaforger works again next turn, though a choice was cancelled', position: forging, commands: [fire(0), fire(1), fire(3), ...CANCELLED, ...ROUND, fire(4)] },
  { name: 'Manaforger counts afresh next turn', position: forging, commands: [fire(0), ...CANCELLED, ...ROUND, fire(1), fire(3), fire(4)] },
];
