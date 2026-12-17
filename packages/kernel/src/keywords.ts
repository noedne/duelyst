// Keywords, under the names players know. The type names are the original engine's.

import type { ModifierSpec } from './types.ts';

const INFINITE_SPEED = 14;
const RANGED_REACH = 13; // on top of the usual 1

export const PROVOKE: ModifierSpec = {
  type: 'ModifierProvoke',
  aura: { to: 'enemies', radius: 1, generals: true, grants: [{ type: 'ModifierProvoked' }] },
};
export const FLYING: ModifierSpec = { type: 'ModifierFlying', buffs: { speed: INFINITE_SPEED } };
export const RANGED: ModifierSpec = { type: 'ModifierRanged', buffs: { reach: RANGED_REACH } };
export const AIRDROP: ModifierSpec = { type: 'ModifierAirdrop' };
export const RUSH: ModifierSpec = { type: 'ModifierFirstBlood' };
export const CELERITY: ModifierSpec = { type: 'ModifierTranscendance', buffs: { attacks: 1, moves: 1 } };
export const FORCEFIELD: ModifierSpec = { type: 'ModifierForcefield' };
export const FRENZY: ModifierSpec = { type: 'ModifierFrenzy' };
export const BLAST: ModifierSpec = { type: 'ModifierBlastAttack' };
export const backstab = (backstabBonus: number): ModifierSpec => ({ type: 'ModifierBackstab', backstabBonus });
