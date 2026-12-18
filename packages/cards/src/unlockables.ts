// Bloodborn and Ancient Bonds cards other than spells. Printed stats are extracted; what the cards do is written here.

import type { UnitDefinition } from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';

export const UNLOCKABLE_MINIONS: UnitDefinition[] = [
  unit(431, { abilities: [{ type: 'ModifierOnSpawnCopyMyGeneral' }] }), // Spirit of Valknu, what Valknus Seal hatches
];
