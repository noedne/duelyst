// Coreshatter cards other than spells. Printed stats are extracted; what the cards do is written here.

import { keywords, type ArtifactDefinition, type ModifierSpec, type UnitDefinition } from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';
import { artifact } from './artifacts.ts';
import { whileInPlay } from './minions.ts';
import { HIDDEN } from './printed.ts';

const minion = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities });
const buff = (atk: number, maxHP = 0): ModifierSpec => ({ type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) } });

/** Does more each time you play one, and shows how much it would do now. */
const intensifies = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => minion(id, ...abilities, { type: 'ModifierCounterIntensify' });

/** While it is worn, for minions everywhere on the board. */
const everywhere = (who: { only?: number[]; having?: ModifierSpec['type'] }, ...grants: ModifierSpec[]): ModifierSpec => ({
  type: 'Modifier', worksIn: ['board'], aura: { to: 'allies', radius: EVERYWHERE, generals: false, ...who, grants },
});
const EVERYWHERE = 9;
const THIS_TURN = { durationEndTurn: 1 };
const DERVISH = 3;

const CRESTFALLEN = 43;
const TREANT = 516;
const WINDCLIFFE_PROTECTOR = 55;
const WINDCLIFFE_ALARMIST = 56;
const HAILSTONE_PRISON = 20160;
const KHANUUM_KA = 260;
const SCARAB = 262;
const WRAITHLING = 315;
const EGG = 411;
const VORACITY = 566;
const PUKA = 11155;
const BIG_SCARZIG = 11158;
const WATERBALL = 20352;
const BRILLIANT_PLUME = 20388;

/** A Mythron starts in hand and can't leave it unplayed. Its general keeps its emblems for good. `trialFirst` is the order it has them in. */
const mythron = (id: number, trial: ModifierSpec, emblems: ModifierSpec[], trialFirst = false): UnitDefinition => {
  const summoned: ModifierSpec = { type: 'ModifierOnSummonFromHandApplyEmblems', gives: emblems.map((emblem) => ({ ...emblem, removable: false })) };
  return minion(id, { type: 'ModifierStartsInHand' }, { type: 'ModifierCannotBeReplaced' }, ...(trialFirst ? [trial, summoned] : [summoned, trial]), { type: 'ModifierCannotBeRemovedFromHand' });
};
const forGood = (ability: ModifierSpec): ModifierSpec => ({ ...ability, removable: false });
const GRAND_STRATEGOS = 57;
/** The structures that Wartech's cards with Build are played as. */
const BUILDINGS = [46, 52, 147, 153, 248, 255, 349, 356, 443, 450, 551, 559, 11130, 11140];

export const CORESHATTER_MINIONS: UnitDefinition[] = [
  // ---- Mythrons: see trials.ts ----
  mythron(GRAND_STRATEGOS, { type: 'ModifierFateLyonarSmallMinionQuest', amount: 12 }, [{ type: 'PlayerModifierEmblemEndTurnWatchLyonarSmallMinionQuest', card: GRAND_STRATEGOS }]),
  mythron(154, { type: 'ModifierFateSonghaiMinionQuest', amount: 7 }, [{ type: 'PlayerModifierEmblemSummonWatchSonghaiMeltdownQuest' }]), // Hideatsu the Ebon Ox
  mythron(259, { type: 'ModifierFateVetruvianMovementQuest' }, [ // Notion of Starless Eternity
    { type: 'PlayerModifierEmblemSituationalVetQuestFrenzy', count: 1, gives: [keywords.FRENZY] },
    { type: 'PlayerModifierEmblemSituationalVetQuestFlying', count: 2, gives: [keywords.FLYING] },
    { type: 'PlayerModifierEmblemSituationalVetQuestCelerity', count: 3, gives: [keywords.CELERITY] },
  ], true),
  mythron(357, { type: 'ModifierFateAbyssianDyingQuest', amount: 6 }, [ // Underlord Xor'Xuul
    { type: 'PlayerModifierEmblemSummonWatchAbyssUndyingQuest', gives: [forGood({ type: 'ModifierQuestBuffAbyssian' })] },
  ]),
  mythron(456, { type: 'ModifierFateMagmarBuffQuest', amount: 7 }, [ // Hatefurnace
    { type: 'PlayerModifierEmblemSummonWatchFromHandMagmarBuffQuest', gives: [forGood(keywords.RUSH), forGood(keywords.FRENZY)] },
  ]),
  mythron(564, { type: 'ModifierFateVanarTokenQuest', amount: 5, cards: BUILDINGS }, [ // Oak in the Nemeton
    { type: 'PlayerModifierEmblemSummonWatchVanarTokenQuest', gives: [forGood({ ...buff(4, 4), type: 'ModifierQuestBuffVanar' })] },
  ], true),
  mythron(11149, { type: 'ModifierFateSingleton' }, [ // Mythron Wanderer
    { type: 'PlayerModifierEmblemSummonWatchSingletonQuest', gives: [forGood({ ...buff(1, 1), type: 'ModifierQuestBuffNeutral' })] },
  ]),

  // ---- Intensify ----
  intensifies(53, { type: 'ModifierIntensifyOneManArmy', summon: CRESTFALLEN }), // Legion
  intensifies(160, { type: 'ModifierIntensifyTempBuffNearbyMinion', gives: [{ ...buff(2), durationEndTurn: 1 }] }), // Coalfist
  intensifies(258, { type: 'ModifierIntensifyDamageEnemyGeneral', amount: 1 }, { type: 'ModifierIntensifyBuffSelf', gives: [buff(0, 1)] }), // Dustdrinker
  intensifies(361, { type: 'ModifierIntensifyBuffSelf', gives: [buff(5)] }), // Bonecrusher
  intensifies(451, { type: 'ModifierIntensifyBuffSelf', gives: [buff(1, 1)] }), // Angered Okkadok
  intensifies(567, { type: 'ModifierIntensifySpawnEntitiesNearby', summon: TREANT }), // Thicket Augur
  intensifies(11150, keywords.AIRDROP, { type: 'ModifierIntensifyDamageNearby', amount: 1 }), // Riftwalker

  // ---- Lyonar ----
  minion(54, { type: 'ModifierBandingFlying', gives: [{ ...keywords.FLYING, type: 'ModifierBandedFlying' }] }), // Gryphon Fledgling
  minion(WINDCLIFFE_PROTECTOR, keywords.PROVOKE, { type: 'ModifierFriendsguard', card: WINDCLIFFE_ALARMIST, summon: WINDCLIFFE_ALARMIST }),
  unit(WINDCLIFFE_ALARMIST, {
    followUp: {
      spell: HIDDEN.summonFromDeck, needs: { inDeck: WINDCLIFFE_PROTECTOR }, targets: { empty: true, near: 'allies' }, effects: [{ type: 'summonFromDeck', card: WINDCLIFFE_PROTECTOR }],
    },
  }),
  minion(58, whileInPlay(['me'], { type: 'ModifierInvulnerable' })), // Indominus
  minion(59, keywords.PROVOKE, { type: 'ModifierStartTurnWatchImmolateDamagedMinions', amount: 4 }), // War Exorcist

  // ---- Songhai ----
  minion(155, { type: 'ModifierMyMoveWatchAnyReasonDrawCard' }), // Bakezori
  minion(156, keywords.backstab(1), { type: 'ModifierBackstabWatchSummonBackstabMinion', amount: 2 }), // Kaido Expert
  minion(157, keywords.backstab(2), { // Massacre Artist
    type: 'ModifierBackstabWatchApplyPlayerModifiers',
    affects: ['opponent'],
    gives: [{
      type: 'PlayerModifierTeamAlwaysBackstabbed',
      ...THIS_TURN,
      aura: { to: 'allies', self: true, radius: EVERYWHERE, generals: true, grants: [{ type: 'ModifierAlwaysBackstabbed' }] },
    }],
  }),
  minion(159, keywords.RANGED, { type: 'ModifierSummonWatchApplyModifiersToRanged', gives: [keywords.RUSH] }), // Xenkai Cannoneer

  // ---- Vetruvian ----
  unit(256, { followUp: { spell: HAILSTONE_PRISON, targets: { side: 'ally', near: 'source' }, effects: [{ type: 'returnToHand' }] } }), // Orbrider
  minion(257, { type: 'ModifierEnemyCannotCastBBS' }), // Fifth Canopic
  minion(KHANUUM_KA, keywords.RUSH, keywords.FLYING, { type: 'ModifierDyingWishGoldenGuide', race: DERVISH, summon: KHANUUM_KA }),
  minion(261, { type: 'ModifierBlastAttackStrong' }, { type: 'ModifierMyAttackWatchScarabBlast', summon: SCARAB }), // Swarmking Scarab
  minion(263, { type: 'ModifierEquipFriendlyArtifactWatchGainAttackEqualToCost' }), // Atom Klinger

  // ---- Abyssian ----
  minion(358, { // Hexclaw
    type: 'ModifierDyingWishApplyModifiersToGenerals', affects: ['opponent'], gives: [{ type: 'ModifierStartTurnWatchDamageMyGeneral', amount: 1 }],
  }),
  minion(359, { type: 'ModifierDyingWishReduceManaCostOfDyingWish', gives: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -1 } }] }), // Carrion Collector
  minion(362, { type: 'ModifierOpeningGambitMoveEnemyGeneralForward' }, keywords.FRENZY), // Chittering Tiller
  minion(363, { type: 'ModifierMyAttackMinionWatchKillTargetSummonThisOnSpace' }), // Gibbet

  // ---- Magmar ----
  minion(452, { type: 'ModifierMyAttackWatchAreaAttack' }, keywords.RANGED), // Mortar-maw
  minion(453, { type: 'ModifierImmuneToDamageByWeakerEnemies' }), // Beastclad Hunter
  minion(454, { type: 'ModifierMyOtherMinionsDamagedWatchDamagedMinionGrows' }, { type: 'ModifierGrow', gives: [buff(1, 1)] }), // Oropsisaur
  minion(455, { type: 'ModifierOpeningGambitDamageEverything', amount: 1 }), // Krater
  minion(458, { type: 'ModifierTakeDamageWatchOpponentDrawCard' }), // Haruspex

  // ---- Vanar ----
  minion(560, { type: 'ModifierOpeningGambitRefreshSignatureCard' }, { type: 'ModifierOpeningGambitChangeSignatureCardForThisTurn', card: WATERBALL }), // Cloudcaller
  minion( // Malicious Wisp
    561,
    { type: 'ModifierOpeningGambitDestroyManaCrystal', affects: ['opponent'], amount: 1 },
    { type: 'ModifierOpeningGambitBonusManaCrystal' },
    { type: 'ModifierDyingWishDestroyManaCrystal', affects: ['me'], amount: 1 },
    { type: 'ModifierDyingWishBonusManaCrystal', affects: ['opponent'] },
  ),
  minion(563, { type: 'ModifierEntersBattlefieldWatchApplyModifiers', gives: [{ type: 'ModifierStunnedVanar' }] }), // Meltwater Moose
  minion(565, { type: 'ModifierEnemyStunWatchTransformThis', summon: VORACITY }), // Disciple of Yggdra
  minion(VORACITY, { type: 'ModifierEnemyStunWatchFullyHeal' }),

  // ---- Neutral ----
  unit(11141, { followUp: { spell: HIDDEN.copiesToDeck, targets: { side: 'ally' }, effects: [{ type: 'copiesToDeck', count: 3 }] } }), // Mirrorrim
  minion(11142, { type: 'ModifierEnemySpellWatchHealMyGeneral', amount: 1 }), // Aer Pridebeak
  minion(11144, { type: 'ModifierEndTurnWatchGainLastSpellPlayedThisTurn' }), // Alcuin Fugitive
  minion(11146, { type: 'ModifierDyingWishDamageGeneral', amount: 4 }), // Sellsoul
  minion(11148, { type: 'Modifier', buffs: { speed: 3 }, absolute: ['speed'], worksIn: ['board'] }), // Prongbok
  unit(11151, { // Fizzling Mystic
    followUp: { spell: HIDDEN.healOrDamage, targets: { side: 'any', generals: true }, effects: [{ type: 'healOrDamage', amount: 2 }] },
  }),
  minion(11152, { type: 'ModifierReplaceWatchShuffleCardIntoDeck', summon: BRILLIANT_PLUME }), // Araras Prophet
  minion(11154, { type: 'ModifierOpponentSummonWatchSummonMinionInFront', summon: PUKA }), // Chirpuka
  minion(11156, { type: 'ModifierSummonWatchBurnOpponentCards', count: 3 }), // Mnemovore
  minion(11157, { type: 'ModifierKillWatchAndSurviveScarzig', summon: BIG_SCARZIG }), // Scarzig
  minion(BIG_SCARZIG, keywords.CELERITY, { type: 'ModifierMyAttackWatchApplyModifiersToAllies', gives: [buff(1, 1)] }),
  minion(11159, { // Hsuku
    type: 'ModifierEndTurnWatchAnyPlayerHsuku',
    gives: [buff(2), buff(1, 1), buff(0, 2)],
    orGives: [keywords.FRENZY, keywords.CELERITY, keywords.PROVOKE, keywords.FLYING],
  }),
];

export const CORESHATTER_ARTIFACTS: ArtifactDefinition[] = [
  artifact(30051, everywhere({ only: [WRAITHLING] }, buff(2, 2))), // Wraithcrown
  artifact(30052, buff(1), everywhere({ having: 'ModifierBackstab' }, { type: 'ModifierMyAttackWatchApplyModifiers', gives: [buff(1, 1)] })), // Horned Mask
  artifact(30053, buff(3), { type: 'ModifierMyGeneralAttackWatchSpawnRandomEntityFromDeck', amount: 3 }), // Radiant Standard
  artifact(30054, buff(1), { type: 'ModifierStartTurnWatchRestoreChargeToArtifacts' }), // Obdurator
  artifact(30055, buff(1), everywhere({ only: [EGG] }, keywords.FORCEFIELD)), // Zoetic Charm
  artifact(30056, buff(1), { type: 'ModifierKillWatchRefreshExhaustionIfTargetStunned', alsoGenerals: true }), // Resonance Scythe
];
