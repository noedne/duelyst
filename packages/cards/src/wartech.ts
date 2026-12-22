// Wartech cards other than spells. Printed stats are extracted; what the cards do is written here.

import { keywords, type ArtifactDefinition, type EffectOf, type ModifierSpec, type ModifierType, type UnitDefinition } from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';
import { artifact } from './artifacts.ts';
import { costs, makesMechaz0r, mechaz0rPart, whileInPlay } from './minions.ts';
import { HIDDEN } from './printed.ts';

const minion = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities });
const buff = (atk: number, maxHP = 0): ModifierSpec => ({ type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) } });
const EVERYWHERE = 9;
const [MECH, VESPYR] = [4, 5];

/** Played as a structure, which becomes this card after some of its owner's turns. `rest` is what happens then. */
const build = (id: number, token: number, turns: number, type: ModifierType = 'ModifierBuilding', rest: Partial<ModifierSpec> = {}): ModifierSpec => ({
  type: 'ModifierBuild', build: { token, ability: { type, builds: { card: id, turns }, ...rest } },
});
const PORTAL: ModifierSpec = { type: 'ModifierPortal' };
/** What those structures are: nothing but walls that count as minions could be summoned beside them. */
const STRUCTURES = [46, 52, 147, 153, 248, 255, 349, 356, 443, 450, 551, 559, 11130, 11140];

const SILVERGUARD_KNIGHT = 11;
const IRONCLIFFE_GUARDIAN = 17;
const EIGHT_GATES = 20143;
const WIND_DERVISH = 217;
const FIEND = 332;
const EGG = 411;
const RIPPER = 442;
const MECH_PROGRESS = 20349;
const MECHAZ0R = 19001;
const URSAPLOMB = 553;
const SHADOW_CREEP = 40004;
const NIGHT_HOWLER = 535;
/** Vorpal Reaver, Moonrider, Abyssal Tormentor and Klaxon, in the original's order. */
const DEMONS = [314, 352, 360, 330];
/** What Reliquarian forges, by the faction of the minion it takes. */
const RELICS: EffectOf<'forge'>['relics'] = {
  1: { card: 30042, ability: { type: 'ModifierTakeDamageWatchHealMyGeneral' }, strength: 'amount' },
  2: { card: 30043, ability: { type: 'ModifierMyAttackOrCounterattackWatchDamageRandomEnemy' }, strength: 'amount' },
  3: { card: 30044, ability: { type: 'ModifierMyAttackWatchSummonDeadMinions' }, strength: 'count' },
  4: { card: 30045, ability: { type: 'ModifierMyAttackMinionWatchStealGeneralHealth' }, strength: 'amount' },
  5: { card: 30046, ability: { type: 'ModifierDealDamageWatchApplyModifiersToAllies' }, strength: 'buff' },
  6: { card: 30047, ability: { type: 'ModifierMyAttackWatchSpawnMinionNearby', summon: NIGHT_HOWLER }, strength: 'count' },
};
const EMPTY_RELIC = 30041;
/** Everyone on the board, generals too, moves one tile at a time. */
const slowsEnemies: ModifierSpec = {
  type: 'Modifier', worksIn: ['board'], aura: {
    to: 'enemies', radius: EVERYWHERE, generals: true,
    grants: [{ type: 'Modifier', buffs: { speed: 1 }, absolute: ['speed'], fixed: ['speed'], worksIn: ['board'] }],
  },
};

export const WARTECH_MINIONS: UnitDefinition[] = [
  // ---- Build ----
  ...STRUCTURES.map((id) => minion(id, PORTAL)),
  minion(47, build(47, 46, 1, 'ModifierBuildCompleteApplyModifiersToNearbyAllies', { gives: [buff(0, 3)] })), // Vigilator
  minion(49, { type: 'ModifierSummonWatchNearbyTransform', summon: IRONCLIFFE_GUARDIAN }, build(49, 52, 2), PORTAL), // Ironcliffe Monument
  minion(148, build(148, 147, 2, 'ModifierBuildCompleteGainTempMana', { amount: 2 })), // Manakite Drifter
  minion(149, build(149, 153, 2), keywords.backstab(2), { // Penumbraxx
    type: 'ModifierBackstabWatchTransformToBuilding', build: { token: 153, ability: { type: 'ModifierBuilding', builds: { card: 149, turns: 1 } } },
  }),
  minion(249, keywords.BLAST, build(249, 248, 2)), // Barren Shrike
  minion(253, { type: 'ModifierStartTurnWatchSummonDervish', summon: WIND_DERVISH }, PORTAL, // Simulacra Obelysk
    build(253, 255, 2, 'ModifierBuildCompleteReplicateAndSummonDervish')),
  minion(350, build(350, 349, 1)), // Void Talon
  minion(353, build(353, 356, 3), PORTAL, { type: 'ModifierInvulnerable' }, { type: 'ModifierDeathWatchSpawnRandomDemon', summonOneOf: DEMONS }), // Gate to the Undervault
  minion(360, keywords.PROVOKE, { // Abyssal Tormentor, from Coreshatter: the Gate can summon it
    type: 'Modifier',
    aura: {
      to: 'allies', radius: EVERYWHERE, generals: false, kind: 'tile', only: [SHADOW_CREEP],
      grants: [{ type: 'ModifierStackingShadowsBonusDamageEqualNumberTiles' }],
    },
  }),
  minion(444, build(444, 443, 3)), // Biomimetic Hulk
  minion(445, build(445, 450, 2), { type: 'ModifierMyAttackWatchApplyModifiersToAllies', gives: [buff(3, 3)] }), // Gigaloth
  minion(554, build(554, 551, 1), keywords.AIRDROP), // Protosensor
  minion(556, build(556, 559, 2, 'ModifierBuildingSlowEnemies'), slowsEnemies), // Draugar Eyolith
  minion(11137, build(11137, 11130, 2, 'ModifierBuildCompleteHealGeneral', { amount: 5 })), // Rescue-RX
  minion(11138, build(11138, 11140, 1), { type: 'ModifierMyBuildWatchDrawCards', count: 1 }), // Architect-T2K5
  minion(11139, { type: 'ModifierOpeningGambitProgressBuild' }), // Timekeeper

  // ---- Blood Surge ----
  minion(45, { type: 'ModifierSynergizeSummonMinionNearGeneral', summon: SILVERGUARD_KNIGHT }), // Prominence
  minion(150, { type: 'ModifierSynergizePutCardInHand', summon: EIGHT_GATES }), // Wildfire Tenketsu
  minion(247, { type: 'ModifierSynergizeSummonMinionNearby', summon: WIND_DERVISH, count: 2 }), // Gust
  minion(352, { type: 'ModifierSynergizeSummonMinionNearby', summon: FIEND }), // Moonrider
  minion(447, { type: 'ModifierSynergizeDamageClosestEnemy', amount: 5 }), // Armada
  minion(542, { type: 'ModifierSynergizeRazorArchitect' }), // Hydrogarm
  minion(11125, { type: 'ModifierSynergizeDrawBloodboundSpell' }), // Bloodbound Mentor
  minion(11131, { type: 'ModifierSynergizeBuffSelf', gives: [buff(2, 2)] }), // Redsteel Minos

  // ---- Mechs ----
  mechaz0rPart(44, { type: 'Modifier', aura: { to: 'allies', radius: EVERYWHERE, generals: false, race: MECH, grants: [buff(1, 1)] } }), // Oakenheart
  makesMechaz0r(250, 2), // Silica Weaver
  minion(151, keywords.backstab(2), { type: 'ModifierBackstabWatchAddCardToHand', summon: MECH_PROGRESS }), // Dusk Rigger
  minion(351, { type: 'ModifierDyingWishAddCardToDeck', summon: MECHAZ0R }), // Nightmare Operant
  minion(446, { type: 'ModifierSummonWatchFromActionBarByRaceBothPlayersDraw', race: MECH }), // Seismoid
  minion(552, { type: 'ModifierSummonWatchByRaceSummonCopy', race: MECH }), // Echo Deliverant
  minion(11123, { type: 'ModifierSituationalBuffSelfIfHaveMech', gives: [keywords.RUSH] }), // Metaltooth
  minion(11126, { type: 'ModifierOpeningGambitDrawCopyFromDeck' }), // Replicant
  minion(11127, { type: 'ModifierSummonWatchAnywhereByRaceBuffSelf', race: MECH, gives: [buff(2, 2)] }), // Project Omega
  minion(11128, { type: 'ModifierKillWatchDeceptibot', alsoGenerals: true }), // Deceptib0t
  minion(11129, { type: 'ModifierSummonWatchMechsShareKeywords' }), // SILVER

  // ---- Others ----
  minion(48, { type: 'ModifierSummonWatchNearbyApplyModifiersToBoth', gives: [buff(1, 1)] }), // Surgeforger
  minion(50, { type: 'ModifierSituationalBuffSelfIfFullHealth', gives: [buff(3)] }), // Decorated Enlistee
  minion(145, { type: 'ModifierSpellWatchApplyModifiers', gives: [{ ...buff(1), durationEndTurn: 2 }] }), // Suzumebachi
  minion(146, whileInPlay(['me'], costs(-2, 'spell', {}, { spellToo: true }))), // Second-Sword Sarugi
  minion(251, { type: 'ModifierDyingWishDrawEnemyLegendaryArtifact', summonFrom: [{ kind: 'artifact', rarity: 4, hidden: false }] }), // Skyppy
  minion(252, { type: 'ModifierOpeningGambitSniperZen' }), // Grapnel Paradigm
  minion(347, { type: 'ModifierDeathWatchBuffMinionsInHand', gives: [buff(2, 2)] }), // Stygian Observer
  minion(348, { type: 'ModifierDyingWishDestroyRandomEnemyNearby' }), // Cacophynos
  minion(441, { type: 'ModifierOpeningGambitProgenitor' }), // Progenitor
  minion(448, { type: 'ModifierRebirth', summon: EGG }, { type: 'ModifierMyAttackOrCounterattackWatchTransformIntoEgg' }), // Erratic Raptyr
  minion(URSAPLOMB, { type: 'ModifierCannotStrikeback' }), // from Aspect of the Bear
  minion(555, { type: 'ModifierDoubleDamageToStunnedEnemies' }), // Cryoblade
  minion(557, { // Denadoro
    type: 'ModifierProvidesAlwaysInfiltrated',
    worksIn: ['board'],
    aura: { to: 'allies', self: true, radius: EVERYWHERE, generals: false, grants: [{ type: 'ModifierAlwaysInfiltrated' }] },
  }),
  minion(11124, whileInPlay(['me'], costs(-1, 'artifact', { type: 'PlayerModifierManaModifierOncePerTurn' }))), // Lost Artificer
  minion(11132, { type: 'ModifierOpeningGambitRemoveCardsFromDecksByCost', amount: 2 }), // Qorrhlmaa
  minion(11133, keywords.PROVOKE, { type: 'ModifierEnemyAttackWatchGainAttack', gives: [buff(2)] }), // Impervious Giago
  minion(11134, { type: 'ModifierDeathWatchFriendlyMinionSwapAllegiance' }), // Capricious Marauder
  unit(11135, { // Recombobulus
    followUp: { spell: HIDDEN.teleportRandomly, targets: { side: 'any' }, effects: [{ type: 'teleportRandomly', oneStep: true }] },
  }),
  unit(11136, { // Reliquarian
    followUp: { spell: HIDDEN.forgeArtifact, targets: { side: 'ally' }, effects: [{ type: 'forge', relics: RELICS, plain: EMPTY_RELIC }] },
  }),
];

export const WARTECH_ARTIFACTS: ArtifactDefinition[] = [
  ...[EMPTY_RELIC, ...Object.values(RELICS).map(({ card }) => card)].map((id) => artifact(id)), // what they do depends on the minion
  artifact(30048, { // Sunbond Pavise
    type: 'ModifierAuraAboveAndBelow',
    worksIn: ['board'],
    aura: { to: 'allies', radius: 1, generals: false, besideGeneralsColumn: true, grants: [keywords.PROVOKE, buff(2)] },
  }),
  artifact(30038, { type: 'ModifierSpellWatchDrawCard' }), // Ornate Hiogi
  artifact(30050, { // Iris Barrier
    type: 'ModifierStartTurnWatchApplyTempArtifactModifier', gives: [{ type: 'ModifierImmuneToDamage', durationEndTurn: 1, removable: false }],
  }),
  artifact(30039, { // Furor Chakram
    type: 'Modifier', worksIn: ['board'], aura: { to: 'allies', radius: EVERYWHERE, generals: false, grants: [keywords.FRENZY, buff(2)] },
  }),
  artifact(30049, buff(1), { type: 'ModifierKillWatchSpawnEgg', summon: RIPPER, alsoGenerals: true }), // Rage Reactor
  artifact(30040, buff(2), { // Animus Plate
    type: 'ModifierMyAttackOrCounterattackWatchApplyModifiersToFriendlyMinions', race: VESPYR, gives: [buff(2, 2)],
  }),
];
