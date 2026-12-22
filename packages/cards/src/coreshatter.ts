// Coreshatter cards other than spells. Printed stats are extracted; what the cards do is written here.

import { keywords, type ModifierSpec, type UnitDefinition } from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';

const minion = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities });
const buff = (atk: number, maxHP = 0): ModifierSpec => ({ type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) } });

/** Does more each time you play one, and shows how much it would do now. */
const intensifies = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => minion(id, ...abilities, { type: 'ModifierCounterIntensify' });

const CRESTFALLEN = 43;
const TREANT = 516;

export const CORESHATTER_MINIONS: UnitDefinition[] = [
  // ---- Intensify ----
  intensifies(53, { type: 'ModifierIntensifyOneManArmy', summon: CRESTFALLEN }), // Legion
  intensifies(160, { type: 'ModifierIntensifyTempBuffNearbyMinion', gives: [{ ...buff(2), durationEndTurn: 1 }] }), // Coalfist
  intensifies(258, { type: 'ModifierIntensifyDamageEnemyGeneral', amount: 1 }, { type: 'ModifierIntensifyBuffSelf', gives: [buff(0, 1)] }), // Dustdrinker
  intensifies(361, { type: 'ModifierIntensifyBuffSelf', gives: [buff(5)] }), // Bonecrusher
  intensifies(451, { type: 'ModifierIntensifyBuffSelf', gives: [buff(1, 1)] }), // Angered Okkadok
  intensifies(567, { type: 'ModifierIntensifySpawnEntitiesNearby', summon: TREANT }), // Thicket Augur
  intensifies(11150, keywords.AIRDROP, { type: 'ModifierIntensifyDamageNearby', amount: 1 }), // Riftwalker
];
