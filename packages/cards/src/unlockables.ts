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
const EGG = 411;
const [GOLEM, ARCANYST] = [1, 2];
const ARCANE_ILLUSION = 10309;
const SHADOW_CREEP = 40004;
const NIGHT_HOWLER = 535;
const MIST_DRAGON_SEAL = 20168;
/** Lessons of Power, Wisdom and Courage, in the original's order. */
const LESSONS = [20250, 20252, 20251];
const ALL_MY_MINIONS = { to: 'allies', radius: EVERYWHERE, generals: false, kind: 'unit' } as const;
const ALL_ENEMIES = { to: 'enemies', radius: EVERYWHERE, generals: true, kind: 'unit' } as const;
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
  // ---- Bond: each time it starts working, if another of your cards in play shares its tribe ----
  minion(34, { type: 'ModifierBondApplyModifiers', reaching: ALL_MY_MINIONS, gives: [buff(1, 1)] }), // Warblade
  minion(135, { type: 'ModifierBondPutCardsInHand', cards: [MIST_DRAGON_SEAL] }), // Sparrowhawk
  minion(238, { type: 'ModifierBondDrawCards', count: 2 }), // Dreamshaper
  minion(336, { type: 'ModifierBondNightshroud' }), // Nightshroud
  minion(432, { type: 'ModifierRebirth', summon: EGG }, { type: 'ModifierBondHealMyGeneral', amount: 3 }), // Ragebinder
  minion(539, { type: 'ModifierBondSpawnEntity', summon: NIGHT_HOWLER }), // Kindred Hunter
  minion(11092, { // Boulder Breacher
    type: 'ModifierBondApplyModifiers', reaching: ALL_ENEMIES, gives: [{ type: 'ModifierCannotStrikeback', ...THIS_TURN }],
  }),
  minion(11097, keywords.FLYING, { type: 'ModifierBondPutCardsInHand', cards: LESSONS }), // Trinity Wing
  minion(11090, { type: 'ModifierBelongsToAllRaces' }), // Ghoulie

  // ---- Tribes, damage, kills and spells ----
  minion(35, { // Sol Pontiff: Zeal, your Golems have +2 Attack
    type: 'ModifierBandingApplyModifiers', gives: [{ type: 'Modifier', aura: { ...ALL_MY_MINIONS, self: true, race: GOLEM, grants: [buff(2)] } }],
  }),
  minion(136, { type: 'ModifierSpellWatchBuffAlliesByRace', race: ARCANYST, gives: [buff(1)] }), // Kindling
  minion(430, { type: 'ModifierMyGeneralDamagedWatchBuffSelfAttackForSame' }), // Rancour
  minion(537, { type: 'ModifierKillWatchRefreshExhaustion', alsoGenerals: true }), // Sleet Dasher
  minion(540, { type: 'ModifierSpellWatchPutCardInHand', summon: ARCANE_ILLUSION }), // Circulus
  minion(11091, { // Feralu
    type: 'ModifierFeralu', aura: { to: 'allies', radius: EVERYWHERE, generals: false, tribal: true, grants: [buff(1, 1)] },
  }),
  minion(337, { type: 'ModifierNocturne', cards: [WRAITHLING, SHADOW_CREEP] }), // Nocturne

  minion(236, whileInPlay({ type: 'Modifier', buffs: { speed: 2 }, worksIn: ['board'] })), // Incinera: your general moves 2 more
];
