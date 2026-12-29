import type { Ruleset } from './types.ts';

/** The final version of the game, as preserved in OpenDuelyst. */
export const FINAL_RULES: Ruleset = {
  board: { columns: 9, rows: 5 },
  handSize: 6,
  openingHand: 5,
  mulligans: 2,
  mulliganCopies: true,
  drawPerTurn: 1,
  overdrawBurns: true,
  replacesPerTurn: 1,
  startingMana: 2,
  maxMana: 9,
  fatigueDamage: 2,
  trueFatigue: true,
  maxArtifacts: 3,
  brokenArtifactsCount: true,
  latestDeathFirst: false,
  artifactDurability: 3,
  manaTiles: [{ x: 4, y: 0 }, { x: 4, y: 4 }, { x: 5, y: 2 }],
  friendlyFire: true,
  decksInOrder: false,
};

export const MANA_TILE_ID = 40001;

/**
 * Turns until a player's Bloodbound Spell is ready, given the completed turn count.
 * Player 1 gets it on turns 4, 8 and 12, player 2 on 5, 9 and 13, then every turn.
 */
export function turnsUntilSpell(player: 0 | 1, turn: number, isCurrent: boolean): number {
  if (turn >= 12) return isCurrent ? 0 : 1;
  const ready = [4, 8, 12].map((t) => t + player).find((t) => turn <= t);
  return (ready ?? turn) - turn;
}
