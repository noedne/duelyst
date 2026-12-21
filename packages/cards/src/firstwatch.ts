// First Watch cards other than spells. Printed stats are extracted; what the cards do is written here.

import { keywords, type ArtifactDefinition, type ModifierSpec, type UnitDefinition } from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';
import { artifact } from './artifacts.ts';

const minion = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities });
/** Gives something to your other minions next to this. */
const nearbyAllies = (...grants: ModifierSpec[]): ModifierSpec => ({ type: 'Modifier', aura: { to: 'allies', radius: 1, generals: false, grants } });
const WIND_DERVISH = 217;
const DERVISH: ModifierSpec = { type: 'ModifierStartTurnWatchSummonDervish', summon: WIND_DERVISH };

export const FIRSTWATCH_MINIONS: UnitDefinition[] = [
  // ---- Nothing new ----
  minion(41, nearbyAllies({ type: 'ModifierImmuneToSpellsByEnemy' })), // War Judicator
  minion(242, DERVISH, DERVISH, DERVISH, { type: 'ModifierPortal' }), // Trygon Obelysk
  minion(11109, { type: 'ModifierImmuneToAttacks' }), // Sinister Silhouette
];

export const FIRSTWATCH_ARTIFACTS: ArtifactDefinition[] = [
  artifact(30032, nearbyAllies(keywords.FORCEFIELD)), // Halo Bulwark
  artifact(30033, { type: 'Modifier', buffs: { atk: 1 } }, { type: 'Modifier', buffs: { speed: 1 }, worksIn: ['board'] }), // Unbounded Energy Amulet
];
