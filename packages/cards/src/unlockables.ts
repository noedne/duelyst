// Bloodborn and Ancient Bonds cards other than spells. Printed stats are extracted; what the cards do is written here.

import { keywords, type ModifierSpec, type ModifierType, type UnitDefinition } from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';

const minion = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities });
const buff = (atk: number, maxHP = 0): ModifierSpec => ({ type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) } });
const THIS_TURN = { durationEndTurn: 1 };
const EVERYWHERE = 9;
const WRAITHLING = 315;
/** Blazing Spines, Bonechill Barrier, Gravity Well and Frost Bomb. */
const VANAR_WALLS = [524, 525, 523, 544];
/** Gives your general something for as long as this is in play. */
const whileInPlay = (...gives: ModifierSpec[]): ModifierSpec => ({ type: 'ModifierCardControlledPlayerModifiers', affects: ['me'], gives });
/** What your spells cost, in your hand, as your Bloodbound Spell, or both. */
const spellCost = (type: ModifierType, reaches: ('hand' | 'spell')[], change: ModifierSpec): ModifierSpec => ({
  type, bonusMana: 0, aura: { to: 'allies', radius: 0, generals: false, kind: 'spell', reaches, grants: [change] },
});
const FREE: ModifierSpec = { type: 'ModifierManaCostChange', buffs: { manaCost: 0 }, absolute: ['manaCost'], fixed: ['manaCost'] };

export const UNLOCKABLE_MINIONS: UnitDefinition[] = [
  unit(431, { abilities: [{ type: 'ModifierOnSpawnCopyMyGeneral' }] }), // Spirit of Valknu, what Valknus Seal hatches

  // ---- Blood Surge ----
  minion(32, { type: 'ModifierSynergizeHealMyGeneral', amount: 3 }), // Scintilla
  minion(132, { type: 'ModifierSynergizeTeleportRandomEnemy' }), // Twilight Fox
  minion(134, { type: 'ModifierSynergizeDamageEnemyGeneral', amount: 2 }), // Whiplash
  minion(235, { type: 'ModifierSynergizeApplyModifiersToGeneral', affects: ['me'], gives: [{ ...keywords.FRENZY, ...THIS_TURN }] }), // Zephyr
  minion(331, { type: 'ModifierSynergizeApplyModifiersToWraithlings', radius: EVERYWHERE, cards: [WRAITHLING], gives: [buff(1, 1)] }), // Furosa
  minion(428, { type: 'ModifierSynergizeApplyModifiersToGeneral', affects: ['me'], gives: [{ type: 'ModifierDoubleAttackStat', ...THIS_TURN }] }), // Drogon
  minion(429, { type: 'ModifierSynergizeApplyModifiers', radius: EVERYWHERE, withSelf: true, gives: [buff(1)] }), // Thraex
  minion(536, { type: 'ModifierSynergizeSpawnVanarToken', summonOneOf: VANAR_WALLS }), // Myriad
  minion(11089, { type: 'ModifierSynergizeDamageEnemy', amount: 6 }), // Meltdown

  // ---- The Bloodbound Spell changed, refreshed or made cheaper ----
  minion(31, keywords.FORCEFIELD, whileInPlay({ type: 'PlayerModifierChangeSignatureCard', card: 20247 })), // Sunbreaker: Tempest
  minion(133, { type: 'ModifierOpeningGambitChangeSignatureCard', card: 20248 }), // Geomancer: Phoenix Fire
  minion(11088, { type: 'ModifierOpeningGambitRefreshSignatureCard' }), // Cryptographer
  minion(11087, whileInPlay(spellCost('PlayerModifierManaModifier', ['spell'], FREE))), // Sanguinar
  minion(541, whileInPlay(spellCost('PlayerModifierManaModifierOncePerTurn', ['hand', 'spell'], { // Ghost Seraphim
    type: 'ModifierManaCostChange', buffs: { manaCost: -5 },
  }))),
  minion(236, whileInPlay({ type: 'Modifier', buffs: { speed: 2 }, worksIn: ['board'] })), // Incinera: your general moves 2 more
];
