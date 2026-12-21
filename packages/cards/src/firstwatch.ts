// First Watch cards other than spells. Printed stats are extracted; what the cards do is written here.

import { keywords, type ArtifactDefinition, type ModifierSpec, type ModifierType, type TileDefinition, type UnitDefinition } from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';
import { artifact } from './artifacts.ts';
import { HIDDEN } from './printed.ts';

const minion = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities });
/** Gives something to your other minions next to this. */
const nearbyAllies = (...grants: ModifierSpec[]): ModifierSpec => ({ type: 'Modifier', aura: { to: 'allies', radius: 1, generals: false, grants } });
const buff = (atk: number, maxHP = 0): ModifierSpec => ({ type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) } });
/**
 * Played face down as its faction's token, which turns into this card on the opponent's turn
 * when they do what the ability waits for.
 */
const sentinel = (id: number, token: number, wakes: ModifierType): ModifierSpec => ({
  type: 'ModifierSentinelSetup', sentinel: { token, ability: { type: wakes, reveal: { card: id } } },
});
const [SONGHAI_SENTINEL, ABYSS_SENTINEL, VANAR_SENTINEL] = [141, 342, 546];
const FIEND = 332;
const AZURE_DRAKE = 521;
const WIND_DERVISH = 217;
const SAND_PORTAL = 40006;
const SABERSPINE_CUB = 11113;
const KOMODO_CHARGER = 10018;
const IRON_DERVISH = 225;
const DERVISH: ModifierSpec = { type: 'ModifierStartTurnWatchSummonDervish', summon: WIND_DERVISH };

export const FIRSTWATCH_MINIONS: UnitDefinition[] = [
  // ---- Nothing new ----
  minion(41, nearbyAllies({ type: 'ModifierImmuneToSpellsByEnemy' })), // War Judicator
  minion(242, DERVISH, DERVISH, DERVISH, { type: 'ModifierPortal' }), // Trygon Obelysk
  minion(11109, { type: 'ModifierImmuneToAttacks' }), // Sinister Silhouette

  // ---- Sentinels, and what watches for the opponent's spells ----
  minion(143, keywords.backstab(2), keywords.FLYING, sentinel(143, SONGHAI_SENTINEL, 'ModifierSentinelOpponentGeneralAttack')), // Mizuchi
  minion(144, { type: 'ModifierEnemySpellWatchCopySpell' }, sentinel(144, SONGHAI_SENTINEL, 'ModifierSentinelOpponentSpellCast')), // Mind Cage Oni
  minion(343, { // Skullprophet: the enemy general has -1 Attack
    type: 'ModifierCardControlledPlayerModifiers', affects: ['opponent'], gives: [{ ...buff(-1), worksIn: ['board'] }],
  }, sentinel(343, ABYSS_SENTINEL, 'ModifierSentinelOpponentGeneralAttack')),
  minion(344, sentinel(344, ABYSS_SENTINEL, 'ModifierSentinelOpponentSummonCopyIt')), // Bound Tormentor
  minion(345, { type: 'ModifierEnemySpellWatchPutCardInHand', summon: FIEND }, sentinel(345, ABYSS_SENTINEL, 'ModifierSentinelOpponentSpellCast')), // Xerroloth
  minion(547, sentinel(547, VANAR_SENTINEL, 'ModifierSentinelOpponentSummonSwapPlaces')), // Freeblade
  minion(548, keywords.RANGED, { type: 'ModifierMyAttackWatchSpawnMinionNearby', summon: AZURE_DRAKE }, // Drake Dowager
    sentinel(548, VANAR_SENTINEL, 'ModifierSentinelOpponentGeneralAttack')),
  minion(549, { type: 'ModifierEnemySpellWatchBuffSelf', gives: [buff(3, 3)] }, sentinel(549, VANAR_SENTINEL, 'ModifierSentinelOpponentSpellCast')), // Moonlit Basilysk
  minion(37, { type: 'ModifierEnemySpellWatchBuffSelf', gives: [buff(1, 1)] }), // Pureblade Enforcer

  // ---- Exhuming Sands ----
  unit(246, { // Sandswirl Reader: the sands go down before the minion leaves
    followUp: {
      spell: HIDDEN.bounceAndSpawn, targets: { side: 'any', near: 'source' },
      effects: [{ type: 'summon', card: SAND_PORTAL }, { type: 'returnToHand' }],
    },
  }),

  // ---- Ranged, and Zeal's Ranged ----
  minion(39, { type: 'ModifierBandingRanged', gives: [{ ...keywords.RANGED, type: 'ModifierBandedRanged' }] }), // Solpiercer
  minion(11112, keywords.RANGED, { type: 'ModifierMyGeneralAttackWatchSpawnEntity', summon: SABERSPINE_CUB }), // Letigress

  // ---- Obelysks, and other one-off minions ----
  minion(243, DERVISH, { type: 'ModifierStartTurnWatchDamageEnemiesInRow', amount: 6 }, { type: 'ModifierPortal' }), // Lavastorm Obelysk
  minion(550, { type: 'ModifierEndTurnWatchGainTempBuff', gives: [buff(3)] }), // Crystal Arbiter
  minion(439, { type: 'ModifierSpellWatchDamageAllMinions', amount: 1 }), // Catalyst Quillbeast
  minion(341, { type: 'ModifierOpeningGambitStealEnemyGeneralHealth', amount: 2 }, { type: 'ModifierDyingWishPutCardInHand', summon: 341 }), // Desolator
  minion(138, { type: 'ModifierMyMoveWatchAnyReasonDamageNearbyEnemyMinions', amount: 2 }), // Flamewreath
  minion(11111, { type: 'ModifierKillWatchBounceEnemyToActionBar' }), // Quahog
  minion(11103, { type: 'ModifierOpeningGambitSpawnEnemyMinionNearOpponent', summon: KOMODO_CHARGER, count: 2 }), // Komodo Hunter
  minion(244, { type: 'ModifierStartTurnWatchDestroySelfAndEnemies' }), // Wasteland Wraith
  minion(545, keywords.FLYING, { type: 'ModifierInfiltrate', gives: [{ type: 'ModifierMyAttackWatchBonusManaCrystal' }] }), // Shivers
  minion(435, { type: 'ModifierOpponentSummonWatchSummonEgg', summon: 435 }), // Rizen
  minion(339, { type: 'ModifierOpponentSummonWatchDamageBuffMinionInHand', gives: [buff(1)] }), // Phantasm
  minion(543, { type: 'ModifierCardControlledPlayerModifiers', affects: ['me'], gives: [{ type: 'ModifierImmuneToAttacksByMinions' }] }), // Matron Elveiti
];

export const FIRSTWATCH_TILES: TileDefinition[] = [
  { kind: 'tile', id: SAND_PORTAL, name: 'ExhumingSands', abilities: [{ type: 'ModifierSandPortal', summon: IRON_DERVISH }] },
];

export const FIRSTWATCH_ARTIFACTS: ArtifactDefinition[] = [
  artifact(30032, nearbyAllies(keywords.FORCEFIELD)), // Halo Bulwark
  artifact(30033, { type: 'Modifier', buffs: { atk: 1 } }, { type: 'Modifier', buffs: { speed: 1 }, worksIn: ['board'] }), // Unbounded Energy Amulet
  artifact(30036, { type: 'ModifierKillWatchSpawnEntity', summon: SAND_PORTAL, alsoGenerals: true }), // Oblivion Sickle
];
