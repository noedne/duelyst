// Core set minions whose abilities are more than keywords. Grouped by what sets them off.

import { keywords, type FollowUp, type ModifierSpec, type UnitDefinition } from '../../kernel/src/index.ts';
import { thenClone, thenTeleport, unit } from './abilities.ts';
import { HIDDEN } from './printed.ts';

const { PROVOKE, FLYING, RANGED, AIRDROP, RUSH, CELERITY, FORCEFIELD, FRENZY, BLAST, backstab } = keywords;

const buff = (atk: number, maxHP = 0, rest: Partial<ModifierSpec> = {}): ModifierSpec => ({
  type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) }, ...rest,
});
const THIS_TURN = { durationEndTurn: 1 };
const EVERYWHERE = 9;

/** A minion with these abilities. */
const minion = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities });
const targeted = (id: number, followUp: FollowUp, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities, followUp });

/** Minions from somewhere else that these summon. */
const WRAITHLING = 315;
const EGG = 411;
const TREANT = 516;

const [ARCANYST, GOLEM, VESPYR, DERVISH] = [2, 1, 5, 3];

/** Cards of one kind in your hand cost this much more or less. */
export const costs = (
  manaCost: number, kind: 'unit' | 'spell' | 'artifact', rest: Partial<ModifierSpec> = {}, more: { race?: number; spellToo?: boolean } = {},
): ModifierSpec => ({
  type: 'PlayerModifierManaModifier',
  bonusMana: 0,
  aura: {
    to: 'allies', radius: 0, generals: false, kind, ...(more.race ? { race: more.race } : {}),
    reaches: more.spellToo ? ['hand', 'spell'] : ['hand'],
    grants: [{ type: 'ModifierManaCostChange', buffs: { manaCost } }],
  },
  ...rest,
});
export const whileInPlay = (affects: ('me' | 'opponent')[], ...gives: ModifierSpec[]): ModifierSpec => ({
  type: 'ModifierCardControlledPlayerModifiers', affects, gives,
});

const MECHAZ0R = 19001;
/** Every fifth part lets you summon MECHAZ0R, on any free tile. */
export const mechaz0rPart = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => makesMechaz0r(id, 1, ...abilities);
export const makesMechaz0r = (id: number, parts: number, ...abilities: ModifierSpec[]): UnitDefinition => targeted(id, {
  spell: HIDDEN.deployMechaz0r,
  needs: 'mechaz0r',
  targets: { empty: true },
  effects: [{ type: 'summon', card: MECHAZ0R }, { type: 'applyToOwnGeneral', modifiers: [{ type: 'PlayerModifierMechazorSummoned' }] }],
}, ...abilities, {
  type: 'ModifierOpeningGambitApplyMechazorPlayerModifiers', gives: [{ type: 'PlayerModifierMechazorBuildProgress', amount: parts }],
});

/** Gone at the end of the turn. */
const WIND_DERVISH = 217;
export const obelysk = (id: number, forDervishes?: ModifierSpec, ...more: ModifierSpec[]): UnitDefinition => minion(
  id,
  { type: 'ModifierStartTurnWatchSummonDervish', summon: WIND_DERVISH },
  { type: 'ModifierPortal' },
  ...(forDervishes ? [{
    type: 'Modifier', aura: { to: 'allies', radius: EVERYWHERE, generals: false, race: DERVISH, grants: [forDervishes] },
  } satisfies ModifierSpec] : []),
  ...more,
);

const rebirth = (): ModifierSpec => ({ type: 'ModifierRebirth', summon: EGG });

export const CORE_MINIONS: UnitDefinition[] = [
  // ---- Targeted Opening Gambits ----
  targeted(10979, { spell: HIDDEN.damage, targets: { side: 'enemy', near: 'source' }, effects: [{ type: 'damage', amount: 2 }] }), // Maw
  targeted(10981, { spell: HIDDEN.heal, targets: { side: 'any', generals: true }, effects: [{ type: 'heal', amount: 2 }] }), // Healing Mystic
  targeted(10992, { spell: HIDDEN.applyModifiers, targets: { side: 'ally', near: 'source' }, effects: [{ type: 'apply', modifiers: [buff(1, 1)] }] }), // Songweaver
  targeted(11075, { spell: HIDDEN.applyModifiers, targets: { side: 'ally', near: 'source' }, effects: [{ type: 'apply', modifiers: [PROVOKE] }] }, PROVOKE), // Wood-Wen
  targeted(313, { // Blood Siren
    spell: HIDDEN.applyModifiers,
    targets: { side: 'enemy', generals: true, near: 'source' },
    effects: [{ type: 'apply', modifiers: [buff(-2, 0, THIS_TURN)] }],
  }),
  targeted(319, { spell: HIDDEN.killByAttack, targets: { side: 'enemy', maxAtk: 2, near: 'source' }, effects: [{ type: 'kill' }] }), // Nightsorrow Assassin
  targeted(10953, { spell: HIDDEN.killRanged, targets: { side: 'enemy', havingKind: 'ModifierRanged' }, effects: [{ type: 'kill' }] }), // Crossbones

  targeted(219, { spell: HIDDEN.copyTarget, targets: { side: 'enemy' }, effects: [{ type: 'sourceBecomesCopy' }] }), // Mirror Master
  targeted(517, { spell: HIDDEN.swap, targets: { side: 'any' }, effects: [{ type: 'swapWithSource' }] }), // Hearth-Sister
  targeted(10016, { spell: HIDDEN.repulsion, targets: { side: 'enemy', near: 'source' }, effects: [], then: thenTeleport() }), // Repulsor Beast
  targeted(10020, { spell: HIDDEN.dispel, targets: { anyTile: true, near: 'source' }, effects: [{ type: 'dispel' }] }), // Ephemeral Shroud
  targeted(19044, { // Silhouette Tracer
    spell: HIDDEN.teleportGeneral, targets: { empty: true, within: 3, from: 'general' }, effects: [{ type: 'teleportOwnGeneral' }],
  }),
  targeted(10994, { spell: HIDDEN.takeControl, targets: { side: 'enemy', maxAtk: 2, near: 'source' }, effects: [{ type: 'takeControl' }] }), // Zen'Rui
  targeted(11009, { spell: HIDDEN.teleportRandomly, targets: { side: 'any', near: 'source' }, effects: [{ type: 'teleportRandomly' }] }), // Ghost Lynx
  targeted(11018, { spell: HIDDEN.revive, needs: 'fallenMinion', targets: { empty: true, near: 'source' }, effects: [{ type: 'revive' }] }), // Keeper of the Vale
  targeted(11024, { // Hollow Grovekeeper: destroy a minion with Provoke or Frenzy, and gain both
    spell: HIDDEN.grovekeeper,
    targets: { side: 'any', near: 'source', carrying: ['ModifierProvoke', 'ModifierBandedProvoke', 'ModifierFrenzy'] },
    effects: [{ type: 'kill' }, { type: 'applyToSource', modifiers: [PROVOKE, FRENZY] }],
  }),

  // ---- Other Opening Gambits ----
  minion(407, { type: 'ModifierOpeningGambitDamageMyGeneral', amount: 4 }, RUSH), // Elucidator
  minion(19051, { type: 'ModifierOpeningGambitDamageBothGenerals', amount: 3 }), // Flameblood Warlock
  minion(11043, { type: 'ModifierOpeningGambitDamageEverything', amount: 1 }), // Blistering Skorn
  minion(10959, { type: 'ModifierOpeningGambitDamageInFront', amount: 3 }), // Dancing Blades
  minion(11082, { type: 'ModifierOpeningGambitDamageInFrontRow', amount: 3 }, FLYING), // Dust Wailer
  minion(19042, { type: 'ModifierOpeningGambitDamageNearby', amount: 2 }), // Frostbone Naga
  minion(11030, { type: 'ModifierOpeningGambitDamageNearbyForAttack' }), // Sunset Paragon
  minion(10980, { type: 'ModifierOpeningGambitDamageNearbyMinions', amount: 3 }), // Deathblighter
  minion(11084, { type: 'ModifierOpeningGambitHealMyGeneral', amount: 3 }), // Azure Herald
  minion(10995, { type: 'ModifierOpeningGambitHealBothGenerals', amount: 4 }), // Emerald Rejuvenator
  minion(10306, { type: 'ModifierOpeningGambitDispel' }), // Lightbender
  minion(10013, { type: 'ModifierOpeningGambitDrawCardBothPlayers' }), // Phase Hound
  minion(10985, { type: 'ModifierOpeningGambitBuffSelfByOpponentHandCount', gives: [buff(1, 1)] }), // The High Hand
  minion(312, FRENZY, { type: 'ModifierOpeningGambitSacrificeNearbyBuffSelf', gives: [buff(2, 2)] }), // Deepfire Devourer
  minion(513, { type: 'ModifierOpeningGambitApplyModifiers', radius: EVERYWHERE, gives: [buff(2, 0, THIS_TURN)] }), // Razorback
  minion(514, PROVOKE, { // Ancient Grove
    type: 'ModifierOpeningGambitApplyModifiers', radius: EVERYWHERE, gives: [{ type: 'ModifierDyingWishSpawnEntity', summon: TREANT }],
  }),
  minion(11015, { type: 'ModifierOpeningGambitApplyModifiersRandomly', radius: EVERYWHERE, count: 2, gives: [buff(0, 2)] }), // Sun Elemental
  minion(317, { type: 'ModifierOpeningGambitSpawnEntity', summon: WRAITHLING }), // Gloomchaser
  minion(10963, RANGED, { type: 'ModifierOpeningGambitSpawnEntityInEachCorner', summon: 10972 }), // Jax Truesight
  minion(10997, AIRDROP, { type: 'OpeningGambitTeleportAllNearby' }), // Paddo

  // ---- Dying Wishes ----
  minion(10982, { type: 'ModifierDyingWishDrawCard' }), // Void Hunter
  minion(11031, { type: 'ModifierDyingWishDrawCard' }), // Necroseer
  minion(208, FLYING, { type: 'ModifierDyingWishDrawCard' }), // Wind Shrike
  minion(19050, { type: 'ModifierDyingWishApplyModifiers', radius: 1, gives: [buff(0, 4)] }), // Azure Horn Shaman
  minion(220, PROVOKE, { type: 'ModifierDyingWishDamageEnemyGeneralHealGeneral', amount: 5 }), // Aymara Healer
  minion(11085, { type: 'ModifierDyingWishDispelAllEnemies' }), // Ironclad
  minion(19045, { type: 'ModifierDyingWishReSpawnEntityAnywhere' }), // Sarlac the Eternal
  minion(314, CELERITY, { type: 'ModifierDyingWishSpawnEntityAnywhere', summon: WRAITHLING, count: 6 }), // Vorpal Reaver
  minion(11014, { type: 'ModifierDyingWishSpawnEntityInCorner', summon: 10972 }), // Jaxi
  minion(10976, { type: 'ModifierDyingWishSpawnEntityNearbyGeneral', summon: 10977 }), // Dioltas
  minion(412, rebirth()), // Young Silithar
  minion(413, rebirth()), // Veteran Silithar

  // ---- Attacking and moving ----
  minion(112, { type: 'ModifierMyAttackWatchBuffSelf', gives: [buff(1, 1)] }, keywords.backstab(2)), // Gore Horn
  minion(11079, { type: 'ModifierMyMinionAttackWatchHealGeneral', amount: 1 }), // Day Watcher
  minion(11029, FORCEFIELD, { type: 'ModifierMyAttackOrAttackedWatchDrawCard' }), // E'Xun
  minion(11006, FLYING, { type: 'ModifierMyMoveWatchSpawnEntity', summon: 11006 }), // Black Locust
  minion(11007, { type: 'ModifierMyMoveWatchApplyModifiers', radius: 1, gives: [buff(1, 1)] }), // Wind Runner
  minion(11008, { type: 'ModifierMyMoveWatchDrawCard' }), // Mogwai

  // ---- Dealing damage ----
  minion(320, RUSH, { type: 'ModifierDamageGeneralOnAttack', amount: 4 }), // Spectral Revenant
  minion(19049, { type: 'ModifierDealDamageWatchDrawCard' }), // Sojourner
  minion(10301, { type: 'ModifierDealDamageWatchHealMyGeneral', amount: 2 }), // Sun Seer
  minion(10991, { type: 'ModifierDealDamageWatchHealorDamageGeneral', amount: 3 }), // Purgatos
  minion(117, { type: 'ModifierDealDamageWatchKillTarget' }), // Celestial Phantom
  minion(10974, RANGED, { type: 'ModifierDealDamageWatchTeleportToMe' }), // Syvrel the Exile
  minion(11048, { type: 'ModifierEnvyBaer' }), // Envybaer
  minion(10989, RANGED, { type: 'ModifierHealSelfWhenDealingDamage' }), // Hank Hart
  minion(11032, { type: 'ModifierDoubleDamageToGenerals' }), // Bloodletter

  // ---- Taking damage ----
  minion(324, { type: 'ModifierEnemyTakeDamageWatchHealMyGeneral', amount: 1 }), // Shadow Sister
  minion(11025, PROVOKE, { type: 'ModifierTakeDamageWatchDispel' }), // Tethermancer
  minion(114, { type: 'ModifierTakeDamageWatchDamageEnemy', amount: 1 }), // Jade Monk
  minion(10986, { type: 'ModifierTakeDamageWatchDamageEnemyGeneralForSame' }), // Eclipse
  minion(419, { type: 'ModifierTakeDamageWatchDamageNearbyEnemiesForSame' }), // Earth Sister
  minion(122, { type: 'ModifierTakeDamageWatchPutCardInHand', summon: 20081 }), // Lantern Fox > Phoenix Fire
  minion(11013, { // Khymera
    type: 'ModifierTakeDamageWatchSpawnRandomToken',
    summonOneOf: [416, 10972, TREANT, 504, 521, 10309, 518, WRAITHLING, 113, 19001, 522, 509, 11012],
  }),
  minion(10014, { type: 'ModifierSurviveDamageWatchReturnToHand' }), // Black Sand Burrower
  minion(10954, RANGED, { type: 'ModifierMyGeneralDamagedWatchBuffSelf', gives: [buff(1)] }), // Sworn Avenger
  minion(11045, { type: 'ModifierMyGeneralDamagedWatchBuffSelfAndDrawACard', gives: [buff(2)] }), // Ruby Rifter
  minion(10956, { type: 'ModifierMyGeneralDamagedWatchDamageNearby', amount: 7 }), // Red Synja
  minion(10955, { type: 'ModifierMyGeneralDamagedWatchHealSelf' }), // Sworn Defender
  minion(10009, { type: 'ModifierImmuneToDamageByGeneral' }), // Silvertongue Corsair
  minion(11081, { type: 'ModifierImmuneToDamageFromMinionsAndGenerals' }), // Quartermaster Gauj
  minion(113, { type: 'ModifierImmuneToAttacks' }), // Onyx Bear, a token

  // ---- Deaths and healing ----
  minion(311, { type: 'ModifierDeathWatchBuffSelf', gives: [buff(1, 1)] }), // Shadow Watcher
  minion(318, { type: 'ModifierDeathWatchDamageEnemyGeneral', amount: 1 }), // Sharian Shadowdancer
  minion(310, { type: 'ModifierDeathWatchSpawnEntity', summon: WRAITHLING }), // Bloodmoon Priestess
  minion(29, { type: 'ModifierHealWatchBuffGeneral', gives: [buff(1)] }), // Sunforge Lancer
  minion(15, { type: 'ModifierHealWatchBuffSelf', gives: [buff(1, 1)] }), // Lightchaser
  minion(22, { type: 'ModifierHealWatchDamageNearbyEnemies', amount: 2 }), // Sunriser
  minion(24, { type: 'ModifierHealWatchPutCardInHand', summon: 20066 }), // Sun Sister > True Strike

  // ---- Cards and spells ----
  minion(417, { type: 'ModifierOpponentDrawCardWatchBuffSelf', gives: [buff(2, 2)] }), // Vindicator
  minion(11086, { type: 'ModifierOpponentDrawCardWatchDamageEnemyGeneral', amount: 2 }), // Decimus
  minion(11020, FLYING, { type: 'ModifierReplaceWatchBuffSelf', gives: [buff(2, 0, THIS_TURN)] }), // Wings of Paradise
  minion(11019, { type: 'ModifierReplaceWatchDamageEnemy', amount: 2 }), // White Widow
  minion(115, { type: 'ModifierSpellWatchApplyModifiers', gives: [buff(1, 1)] }), // Chakri Avatar
  minion(116, { type: 'ModifierSpellWatchBloodLeech', amount: 1 }), // Four Winds Magi
  minion(10305, { type: 'ModifierSpellWatchBuffAlliesByRace', race: ARCANYST, gives: [buff(0, 2)] }), // Owlbeast Sage
  minion(10303, { type: 'ModifierSpellWatchSpawnEntity', summon: 10309 }), // Prismatic Illusionist
  minion(11011, { type: 'ModifierSpellWatchSpawnEntity', summon: 11012 }), // Firestarter

  // ---- Summoning ----
  minion(221, { type: 'ModifierSummonWatchBuffSelf', gives: [buff(1)] }, FRENZY), // Portal Guardian
  minion(321, { type: 'ModifierSummonWatchByEntityBuffSelf', card: WRAITHLING, gives: [buff(2)] }), // Black Solus
  minion(512, { type: 'ModifierSummonWatchByRaceBuffSelf', race: VESPYR, gives: [buff(1)] }), // Borean Bear
  minion(519, { type: 'ModifierSummonWatchByRaceDamageEnemyMinion', race: VESPYR, amount: 2 }), // Snow Elemental
  minion(515, { type: 'ModifierSummonWatchFromActionBarSpawnEntity', summon: 518 }), // Voice of the Wind
  minion(19047, { type: 'ModifierSummonWatchNearbyApplyModifiers', gives: [buff(1, 1)] }), // Mirkblood Devourer
  minion(19030, { type: 'ModifierOpponentSummonWatchBuffSelf', gives: [buff(1, 1)] }), // Crimson Oculus
  minion(10960, { type: 'ModifierOpponentSummonWatchDamageEnemyGeneral', amount: 1 }), // Venom Toth

  // ---- Every turn ----
  minion(11046, { type: 'ModifierEndTurnWatchApplyModifiers', radius: 1, gives: [buff(1)] }), // Shiro
  minion(415, { type: 'ModifierEndTurnWatchDamageAllMinions', amount: 1 }), // Spirit Harvester
  minion(11023, PROVOKE, { type: 'ModifierEndTurnWatchDamageNearbyEnemy', amount: 2 }), // Bonereaper
  minion(10973, RANGED, { type: 'ModifierEndTurnWatchHealNearby', amount: 2 }), // Lux Ignis
  minion(414, rebirth(), { type: 'ModifierEndTurnWatchSpawnEgg', summon: EGG }), // Silithar Elder
  minion(10966, { type: 'ModifierEndTurnWatchSpawnRandomEntity', summonOneOf: [10967, 10968, 10969, 10970, 10971] }), // Pandora
  minion(308, { type: 'ModifierEndTurnWatchSpawnTile', summon: 40004 }), // Abyssal Crawler > Shadow Creep
  minion(402, { type: 'ModifierGrow', gives: [buff(1, 1)] }), // Earth Walker
  minion(403, { type: 'ModifierGrow', gives: [buff(2, 2)] }), // Grimrock
  minion(404, { type: 'ModifierGrow', gives: [buff(4, 4)] }), // Kolossus
  minion(121, RUSH, { type: 'ModifierStartTurnWatchBounceToActionBar' }), // Tusk Boar
  minion(19046, { type: 'ModifierStartTurnWatchDamageEnemyGeneralBuffSelf', amount: 4, gives: [buff(4)] }), // Dark Nemesis
  minion(119, { type: 'ModifierStartTurnWatchDamageMyGeneral', amount: 2 }), // Hamon Bladeseeker
  minion(408, { type: 'ModifierStartTurnWatchDamageRandom', amount: 4 }), // Unstable Leviathan

  // ---- MECHAZ0R ----
  mechaz0rPart(19002), // Helm of MECHAZ0R
  mechaz0rPart(19003, AIRDROP), // Wings of MECHAZ0R
  mechaz0rPart(19004, RANGED), // Cannon of MECHAZ0R
  mechaz0rPart(19005, FRENZY), // Sword of MECHAZ0R
  mechaz0rPart(19006, FORCEFIELD), // Chassis of MECHAZ0R
  minion(11040, { type: 'ModifierMechazorWatchPutMechazorInHand', card: HIDDEN.deployMechaz0r, summon: MECHAZ0R }), // Alter Rexx

  // ---- Dervishes ----
  minion(WIND_DERVISH, { type: 'ModifierEphemeral' }, RUSH),
  obelysk(214), // Ethereal Obelysk
  obelysk(215, buff(1)), // Fireblaze Obelysk
  obelysk(216, buff(0, 1)), // Windstorm Obelysk
  targeted(211, { // Dunecaster: a Wind Dervish also stays for good
    spell: HIDDEN.dunecaster,
    targets: { side: 'ally', race: DERVISH },
    effects: [{ type: 'apply', modifiers: [buff(2, 2)] }, { type: 'removeAbility', ability: 'ModifierEphemeral', from: WIND_DERVISH }],
  }),
  targeted(212, thenClone()), // Orb Weaver

  // ---- Artifacts, decks and hands ----
  minion(10961, { type: 'ModifierOpeningGambitDrawArtifactFromDeck' }), // Artifact Hunter
  minion(218, { type: 'ModifierOpeningGambitRefreshArtifacts' }), // Nightfall Mechanyst
  minion(10957, { type: 'ModifierOpeningGambitRemoveRandomArtifact' }), // Coiled Crawler
  minion(222, FLYING, { type: 'ModifierDyingWishEquipArtifactFromDeck', count: 2 }), // Oserix
  minion(322, FLYING, { type: 'ModifierDyingWishSpawnUnitFromOpponentsDeck' }), // Reaper of the Nine Moons
  minion(10304, { type: 'ModifierOpeningGambitRetrieveMostRecentSpell' }), // Alcuin Loremaster
  minion(10022, { type: 'ModifierOpeningGambitRetrieveRandomSpell' }), // Twilight Sorcerer
  minion(10965, { type: 'ModifierOpeningGambitMindwarp' }), // Mindwarper
  minion(11078, { type: 'ModifierOpeningGambitPutCardInOpponentHand', summon: 20224 }), // Sphynx > Riddle
  minion(11022, { type: 'ModifierSummonSelfOnReplace', amount: 2 }), // Dreamgazer
  minion(11036, { type: 'ModifierUnseven' }), // Unseven
  minion(510, { type: 'ModifierInfiltrate', gives: [{ type: 'ModifierDyingWishPutCardInHandClean', summon: 510 }] }), // Snow Chaser
  minion(118, { type: 'ModifierSpellDamageWatchPutCardInHand', summon: 20141 }), // Storm Kage > Kage Lightning
  minion(11047, { type: 'ModifierSpellWatchScientist' }), // The Scientist
  minion(11017, { type: 'ModifierSummonWatchFromActionBarByOpeningGambitBuffSelf', gives: [buff(2)] }), // Araki Headhunter
  minion(10983, { type: 'ModifierOpeningGambitSpawnCopiesOfEntityAnywhere', count: 2 }), // Ash Mephyt
  minion(11083, { type: 'ModifierOpeningGambitSpawnCopiesOfEntityNearby', count: 1 }), // Zyx

  // ---- Walls ----
  minion(523, { type: 'ModifierWall' }, PROVOKE), // Gravity Well
  minion(524, { type: 'ModifierWall' }), // Blazing Spines
  minion(525, { type: 'ModifierWall' }, { type: 'ModifierStunWhenAttacked' }), // Bonechill Barrier

  // ---- Costs ----
  minion(10302, whileInPlay(['me'], costs(-1, 'spell', { type: 'PlayerModifierManaModifierOncePerTurn' }))), // Manaforger
  minion(19038, whileInPlay(['me'], costs(-1, 'unit', { type: 'PlayerModifierManaModifierOncePerTurn' }, { race: GOLEM }))), // Golem Metallurgist
  minion(19043, whileInPlay(['opponent'], costs(1, 'spell'))), // Archon Spellbinder
  minion(120, { // Keshrai Fanblade: your opponent's spells cost 2 more next turn, Bloodbound ones included
    type: 'ModifierOpeningGambitApplyPlayerModifiers', affects: ['opponent'], gives: [costs(2, 'spell', { durationEndTurn: 2 }, { spellToo: true })],
  }),
  minion(409, { type: 'ModifierReduceCostOfMinionsAndDamageThem', amount: 1, gives: [costs(-1, 'unit')] }), // Kujata
  minion(11035, FLYING, { // Skywing: Flying minions in your hand
    type: 'Modifier',
    aura: {
      to: 'allies', radius: 1, generals: false, reaches: ['board', 'hand'], having: 'ModifierFlying',
      grants: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -1 } }],
    },
  }),
  minion(11039, { type: 'ModifierOpeningGambitApplyModifiersToHand', kind: 'spell', gives: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -1 } }] }), // Abjudicator
  minion(11021, { type: 'ModifierBuffSelfOnReplace', gives: [{ type: 'Modifier', buffs: { atk: 3, maxHP: 3, manaCost: -3 } }] }), // Astral Crusader
  minion(11042, { // Chakkram
    type: 'ModifierCostChangeIfMyGeneralDamagedLastTurn', gives: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -2 }, durationEndTurn: 2 }],
  }),
  minion(11044, PROVOKE, { type: 'ModifierCostEqualGeneralHealth' }), // Blood Taura

  // ---- Helping or hindering players while in play ----
  minion(224, whileInPlay(['me'], buff(1))), // Sand Sister
  minion(10975, whileInPlay(['me', 'opponent'], { type: 'PlayerModifierCardDrawModifier', extraDraws: 1 })), // Spelljammer
  minion(10993, whileInPlay(['me'], { type: 'PlayerModifierReplaceCardModifier', extraReplaces: 1 })), // Aethermaster
  minion(11077, whileInPlay(['me'], FORCEFIELD)), // Grove Lion
  minion(436, FORCEFIELD, { type: 'ModifierGrow', gives: [buff(7, 7)] }, FRENZY, // Grandmaster Kraigon
    whileInPlay(['me'], FORCEFIELD, { type: 'ModifierGrowPermanent', gives: [buff(7, 7)] }, FRENZY)),

  // ---- Zeal and Infiltrate ----
  minion(9, { type: 'ModifierBandingAttack', gives: [{ type: 'ModifierBanded', buffs: { atk: 1 } }] }), // Windblade Adept
  minion(13, { type: 'ModifierBandingAttack', gives: [{ type: 'ModifierBanded', buffs: { atk: 8 } }] }), // Windblade Commander
  minion(11, PROVOKE, { type: 'ModifierBandingAttack', gives: [{ type: 'ModifierBanded', buffs: { atk: 2 } }] }), // Silverguard Knight
  minion(16, { type: 'ModifierBandingHeal', gives: [{ type: 'ModifierBandedHeal', buffs: {} }] }), // Suntide Maiden
  minion(505, { type: 'ModifierInfiltrate', gives: [buff(2)] }), // Crystal Cloaker
  minion(511, FLYING, { type: 'ModifierInfiltrate', gives: [buff(3)] }), // Wolfraven
  minion(507, { type: 'ModifierInfiltrate', gives: [buff(1), CELERITY] }), // Arctic Rhyno

  // ---- Auras ----
  minion(18, { // Elyx Stormblade
    type: 'Modifier', aura: { to: 'allies', radius: EVERYWHERE, generals: true, self: true, grants: [{ type: 'Modifier', buffs: { speed: 1 } }] },
  }, PROVOKE),
  minion(19039, PROVOKE, { type: 'Modifier', aura: { to: 'allies', radius: EVERYWHERE, generals: false, race: GOLEM, grants: [PROVOKE] } }), // Golem Vanquisher
  minion(11034, PROVOKE, { // Golden Justicar
    type: 'Modifier',
    aura: { to: 'allies', radius: EVERYWHERE, generals: false, having: 'ModifierProvoke', grants: [{ type: 'Modifier', buffs: { speed: 2 } }] },
  }),
  minion(11033, RANGED, { type: 'Modifier', aura: { to: 'allies', radius: EVERYWHERE, generals: false, having: 'ModifierRanged', grants: [buff(1)] } }), // Arrow Whistler
  minion(528, { type: 'Modifier', aura: { to: 'allies', radius: EVERYWHERE, generals: false, having: 'ModifierInfiltrate', grants: [buff(1, 1)] } }), // Wind Sister

  // ---- Grandmasters ----
  minion(20, { type: 'ModifierBackupGeneral' }), // Zir: becomes your general when yours dies
  minion(131, whileInPlay(['opponent'], { type: 'ModifierBattlePet' })), // Zendo: the enemy general acts by itself
  minion(237, FLYING, BLAST, whileInPlay(['opponent'], { type: 'ModifierTakesDoubleDamage' })), // Nosh-Rak
  minion(333, { // Variax: a stronger Bloodbound Spell
    type: 'ModifierOpeningGambitGrandmasterVariax', spells: { 0: 20239, 323: 20238, 355: 20311 },
  }),
  minion(538, { type: 'ModifierOpeningGambitSpawnVanarTokensAroundGeneral', summonOneOf: [524, 525, 523, 544] }), // Embla
  minion(544, { type: 'ModifierWall' }, { type: 'ModifierDyingWishDamageNearbyEnemies', amount: 2 }), // Frost Bomb

  // ---- Random abilities ----
  minion(10990, { // Rook: one at the end of each of your turns
    type: 'ModifierRook',
    gives: [
      BLAST,
      backstab(5),
      { type: 'ModifierInfiltrate', gives: [buff(5)] },
      { type: 'ModifierGrow', gives: [buff(5, 5)] },
      { type: 'ModifierBandingHealSelfAndGeneral', gives: [{ type: 'ModifierEndTurnWatchHealSelfAndGeneral', amount: 5 }] },
      { type: 'ModifierDeathWatchDrawToXCards', amount: 5 },
    ],
  }),
  minion(11010, { type: 'ModifierSpiritScribe', gives: [FRENZY, FLYING, CELERITY, PROVOKE, RANGED] }), // Grailmaster: one for each minion you summon
  minion(11076, { type: 'ModifierElkowl', gives: [FRENZY, FLYING, CELERITY, PROVOKE, RANGED, RUSH, rebirth(), BLAST] }), // Elkowl: two at once

  // ---- Spells ----
  minion(124, whileInPlay(['me'], { type: 'PlayerModifierSpellDamageModifier', amount: 1 })), // Lightning Sister
  minion(210, { type: 'ModifierImmuneToSpellsByEnemy' }), // Sand Howler
  minion(11016, { // Prophet of the White Palm: spells do no damage until the end of your opponent's turn
    type: 'ModifierOpeningGambitApplyPlayerModifiers',
    affects: ['me'],
    gives: [{
      type: 'PlayerModifierPreventSpellDamage',
      durationEndTurn: 2,
      aura: { to: 'everyone', radius: EVERYWHERE, generals: true, self: true, grants: [{ type: 'ModifierImmuneToSpellDamage' }] },
    }],
  }),

  // ---- Shadow creep ----
  minion(309, { type: 'ModifierDynamicCountModifySelfByShadowTilesOnBoard', card: 40004, gives: [buff(1, 1)] }), // Abyssal Juggernaut
  minion(316, { // Darkspine Elemental: your creep hurts twice as much
    type: 'Modifier',
    aura: {
      to: 'allies', radius: EVERYWHERE, generals: false, kind: 'tile', only: [40004], grants: [{ type: 'ModifierStackingShadowsBonusDamage', amount: 2 }],
    },
  }),

  // ---- One of a kind ----
  minion(33, { type: 'ModifierMyHealWatchAnywhereBuffSelf', gives: [buff(1, 1)] }, PROVOKE, CELERITY), // Excelsious
  minion(209, { type: 'ModifierBlastAttackStrong' }), // Starfire Scarab
  minion(506, { type: 'ModifierDyingWishBonusManaCrystal' }), // Crystal Wisp
  minion(10987, { // Lady Locke
    type: 'ModifierOpeningGambitApplyPlayerModifiers',
    affects: ['me'],
    gives: [{ type: 'PlayerModifierSummonWatchApplyModifiers', gives: [PROVOKE, buff(1, 1)], ...THIS_TURN }],
  }, PROVOKE),
  minion(10988, { type: 'ModifierStartTurnWatchSwapStats' }), // Moebius
  minion(10996, { type: 'ModifierOpeningGambitLifeGive' }), // Zurael the Lifegiver
  minion(11038, { type: 'ModifierEndTurnWatchApplyModifiers', radius: EVERYWHERE, gives: [buff(0, 1)] }, { type: 'ModifierPortal' }), // Bastion
  minion(11080, FORCEFIELD, { type: 'ModifierInvalidateRush' }), // Night Watcher
  minion(19010, { // Wind Stopper
    type: 'ModifierRangedProvoke',
    aura: { to: 'enemies', radius: EVERYWHERE, generals: true, havingKind: 'ModifierRanged', grants: [{ type: 'ModifierRangedProvoked' }] },
  }),
];
