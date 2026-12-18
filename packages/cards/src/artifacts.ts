// Artifacts. Names and costs are extracted; what your general gets is written here.

import { keywords, type ArtifactDefinition, type ModifierSpec } from '../../kernel/src/index.ts';
import { printed } from './printed.ts';

export const artifact = (id: number, ...gives: ModifierSpec[]): ArtifactDefinition => {
  const { name, cost } = printed(id);
  return { kind: 'artifact', id, name, cost, gives };
};
const attack = (atk: number): ModifierSpec => ({ type: 'Modifier', buffs: { atk } });

export const CORE_ARTIFACTS: ArtifactDefinition[] = [
  // Lyonar
  artifact(30001, { type: 'Modifier', aura: { to: 'allies', radius: 1, generals: false, grants: [attack(2)] } }), // Skywind Glaives
  artifact(30004, attack(1)), // Sunstone Bracers
  artifact(30018, attack(2), { type: 'ModifierAbsorbDamage', amount: 2 }), // Arclyte Regalia
  // Songhai
  artifact(30007, attack(1), keywords.backstab(4)), // Mask of Shadows
  artifact(30009, keywords.RANGED), // Cyclone Mask
  artifact(30010, { type: 'ModifierSpellWatchDamageGeneral', amount: 1 }), // Bloodrage Mask
  // Vetruvian
  artifact(30006, attack(2)), // Staff of Y'Kir
  artifact(30008, keywords.BLAST), // Wildfire Ankh
  artifact(30011, attack(3), { // Hexblade: minions it damages drop to 1 attack
    type: 'ModifierDealDamageWatchModifyTarget', gives: [{ type: 'Modifier', buffs: { atk: 1 }, absolute: ['atk'] }],
  }),
  // Abyssian
  artifact(30002, { type: 'ModifierDeathWatchBuffSelf', gives: [attack(2)] }), // Soul Grimwar
  artifact(30005, { type: 'ModifierDealDamageWatchSpawnEntity', summon: 315 }), // Horn of the Forsaken
  artifact(30014, { type: 'ModifierKillWatchHealSelf', amount: 2 }, attack(2)), // Spectral Blade
  // Magmar
  artifact(30012, attack(4)), // Adamantite Claws
  artifact(30013, keywords.FRENZY), // Iridium Scale
  artifact(30017, { type: 'ModifierMyMinionOrGeneralDamagedWatchBuffSelf', gives: [attack(2)] }), // Twin Fang
  // Vanar
  artifact(30015, attack(3)), // Snowpiercer
  artifact(30016, { type: 'ModifierEndTurnWatchDamageNearbyEnemy', amount: 2 }), // Coldbiter
  artifact(30019, attack(2), { type: 'ModifierDealDamageWatchModifyTarget', gives: [{ type: 'ModifierStunnedVanar' }] }), // Winterblade
];
