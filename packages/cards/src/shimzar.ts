// Shimzar cards. Printed stats are extracted; what the cards do is written here.

import {
  keywords, type ArtifactDefinition, type FollowUp, type ModifierSpec, type PoolFilter, type UnitDefinition,
} from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';
import { artifact } from './artifacts.ts';
import { obelysk } from './minions.ts';
import { HIDDEN } from './printed.ts';

const { PROVOKE, RANGED, CELERITY, FLYING, FORCEFIELD } = keywords;

const buff = (atk: number, maxHP = 0, rest: Partial<ModifierSpec> = {}): ModifierSpec => ({
  type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) }, ...rest,
});
const THIS_TURN = { durationEndTurn: 1 };
const EVERYWHERE = 9;
const whileInPlay = (...gives: ModifierSpec[]): ModifierSpec => ({ type: 'ModifierCardControlledPlayerModifiers', affects: ['me'], gives });

const minion = (id: number, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities });
const targeted = (id: number, followUp: FollowUp, ...abilities: ModifierSpec[]): UnitDefinition => unit(id, { abilities, followUp });
/** The original forgot to call these Opening Gambits. */
const quietly = (definition: UnitDefinition): UnitDefinition => ({ ...definition, notOpeningGambit: true });

/** Acts by itself at the start of its owner's turn: see pets.ts. */
const PET: ModifierSpec = { type: 'ModifierBattlePet' };
const [VESPYR, STRUCTURE, BATTLE_PET] = [5, 6, 7];
const WRAITHLING = 315;
const EGG = 411;
const IRON_DERVISH = 225;
const NEUTRAL = 100;
/** The original's class sets these, not its card data. */
const CANT_MOVE: ModifierSpec = { type: 'ModifierCantMove', buffs: { speed: 0 }, absolute: ['speed'], fixed: ['speed'], worksIn: ['board'] };
/** Fog, Ubo, Sai, Rok, Dex and Oni, which only other cards make. */
const NEUTRAL_PET_TOKENS: PoolFilter = { faction: NEUTRAL, race: BATTLE_PET, token: true };
const NEUTRAL_PET_TOKEN = { summonFrom: [NEUTRAL_PET_TOKENS] };
/** Bur and Icy, then the neutral tokens. */
const VANAR_OR_TOKEN_PET = { summonFrom: [{ faction: 6, race: BATTLE_PET, token: false }, NEUTRAL_PET_TOKENS] };
const SHADOW_CREEP = 40004;
const SOULBURN_OBELYSK = 230;
const NIGHT_HOWLER = 535;
const GHOULIE = 11090;
const BLOODFIRE_TOTEM = 234;
const BLAZING_SPINES = 524;
const PRISONERS = [11065, 11069, 11070, 11072, 11073];
const SCIONS_WISHES = [20095, 20096, 20097];

export const SHIMZAR_MINIONS: UnitDefinition[] = [
  // ---- Battle Pets ----
  minion(11001, PET), // Amu
  minion(427, PET), // Kin, what Thumping Wave leaves
  minion(11004, PET), // Yun
  minion(26, PET, PROVOKE), // Slo
  minion(126, PET, RANGED), // Ace
  minion(11051, PET, { type: 'ModifierDoubleDamageToGenerals' }, RANGED), // Ion
  minion(11053, PET, { type: 'ModifierImmuneToDamageByGeneral' }), // Koi
  minion(420, PET, { type: 'ModifierGrow', gives: [{ type: 'Modifier', buffs: { atk: 1, maxHP: 1 } }] }), // Gro
  minion(421, PET, { type: 'ModifierRebirth', summon: EGG }), // Rex
  minion(326, PET, { type: 'ModifierDyingWishSpawnEntityInCorner', summon: 326 }), // Gor: a copy of itself
  minion(228, PET, { type: 'ModifierDyingWishSpawnEntity', summon: IRON_DERVISH, count: 2, nearby: true }), // Pax
  targeted(25, { // Fiz: restore 2 health to anything
    spell: HIDDEN.heal, targets: { side: 'any', generals: true }, effects: [{ type: 'heal', amount: 2 }],
  }, PET),
  targeted(530, { // Icy: stun an enemy nearby
    spell: HIDDEN.applyModifiers,
    targets: { side: 'enemy', generals: true, near: 'source' },
    effects: [{ type: 'apply', modifiers: [{ type: 'ModifierStunnedVanar' }] }],
  }, PET),
  minion(10998, { type: 'ModifierDyingWishDrawRandomBattlePet', ...NEUTRAL_PET_TOKEN }, PET), // Fog
  minion(10999, PET, FLYING), // Ubo
  minion(11003, PET), // Sai
  minion(11050, PET, CANT_MOVE), // Rok
  minion(11067, PET, CELERITY), // Dex
  minion(11074, PET, FORCEFIELD), // Oni
  minion(11060, PET, { type: 'ModifierTakeDamageWatchSpawnRandomBattlePet', ...NEUTRAL_PET_TOKEN }), // Rawr
  minion(227, PET, { type: 'ModifierDyingWishDispelNearestEnemy' }), // Rae
  minion(327, PET, { type: 'ModifierTakeDamageWatchSpawnShadowCreep' }), // Ooz
  minion(531, PET, { type: 'ModifierSurviveDamageWatchBur', ...VANAR_OR_TOKEN_PET }), // Bur
  minion(11059, { // Zukong: your Battle Pets do as you say
    type: 'Modifier', aura: { to: 'allies', radius: EVERYWHERE, generals: false, race: BATTLE_PET, grants: [{ type: 'ModifierTamedBattlePet' }] },
  }),
  minion(11052, { type: 'ModifierFriendlyDeathWatchForBattlePetDrawCard', race: BATTLE_PET, cards: [GHOULIE], count: 1 }), // Hydrax
  minion(11063, { type: 'ModifierOpeningGambitBuffSelfByBattlePetsHandStats', race: BATTLE_PET }), // Calculator
  quietly(targeted(11066, { spell: HIDDEN.callPet, targets: { side: 'ally', race: BATTLE_PET }, effects: [{ type: 'callPet' }] }, PET)), // Sol

  // ---- Opening Gambits ----
  minion(11056, { type: 'ModifierOpeningGambitDrawRandomBattlePet', ...NEUTRAL_PET_TOKEN }), // Golden Mantella
  minion(27, { type: 'ModifierOpeningGambitDrawCard', count: 1 }), // Sun Wisp
  minion(226, { // Falcius: your general gets +2 Attack and takes no damage this turn
    type: 'ModifierOpeningGambitApplyModifiersToGeneral', affects: ['me'], gives: [buff(2, 0, THIS_TURN), { type: 'ModifierImmuneToDamage', ...THIS_TURN }],
  }),
  minion(325, { type: 'ModifierOpeningGambitDamageEnemiesNearShadowCreep', amount: 2 }), // Night Fiend
  targeted(128, { // Ki Beholder: an enemy minion can't move next turn
    spell: HIDDEN.applyModifiers,
    targets: { side: 'enemy' },
    effects: [{
      type: 'apply',
      modifiers: [{ ...CANT_MOVE, durationEndTurn: 2 }],
    }],
  }, RANGED),
  targeted(532, { // Huldra: a friendly Vespyr gains Celerity
    spell: HIDDEN.applyModifiers, targets: { side: 'ally', race: VESPYR }, effects: [{ type: 'apply', modifiers: [CELERITY] }],
  }),
  targeted(533, { // Iceblade Dryad: a friendly Vespyr gains Flying and +1/+1
    spell: HIDDEN.applyModifiers,
    targets: { side: 'ally', race: VESPYR },
    effects: [{ type: 'apply', modifiers: [FLYING, { type: 'Modifier', buffs: { atk: 1, maxHP: 1 } }] }],
  }),
  quietly(targeted(328, { // Blood Baronette: double a nearby Wraithling's Attack and Health
    spell: HIDDEN.doubleStats, targets: { side: 'ally', only: [WRAITHLING], near: 'source' }, effects: [{ type: 'doubleStats' }],
  })),
  targeted(422, { spell: HIDDEN.hatch, targets: { side: 'ally', carrying: ['ModifierEgg'] }, effects: [{ type: 'hatch' }] }), // Wild Inceptor
  minion(229, { // Wind Slicer: Structures in your hand cost 1 less
    type: 'ModifierOpeningGambitApplyModifiersToHand', kind: 'unit', race: STRUCTURE, gives: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -1 } }],
  }),
  minion(329, { // Arcane Devourer: the next minion you summon this turn costs 1
    type: 'ModifierOpeningGambitApplyPlayerModifiers',
    affects: ['me'],
    gives: [{
      type: 'PlayerModifierManaModifierSingleUse',
      bonusMana: 0,
      durationEndTurn: 1,
      aura: {
        to: 'allies', radius: 0, generals: false, kind: 'unit', reaches: ['hand'],
        grants: [{ type: 'ModifierManaCostChange', buffs: { manaCost: 1 }, absolute: ['manaCost'], fixed: ['manaCost'] }],
      },
    }],
  }),

  // ---- Dying Wish ----
  minion(11057, { type: 'ModifierDyingWishDamageNearbyEnemies', amount: 3 }), // Gnasher
  minion(330, PROVOKE, { type: 'ModifierDyingWishSpawnTileAnywhere', summon: SHADOW_CREEP, count: 6 }), // Klaxon

  // ---- Damage, attacks and moves ----
  minion(130, { type: 'ModifierTakeDamageWatchDamageAllEnemies', amount: 1 }), // Battle Panddo
  minion(232, { type: 'ModifierTakeDamageWatchSpawnEntity', summon: SOULBURN_OBELYSK }), // Nimbus
  obelysk(SOULBURN_OBELYSK, undefined, { type: 'ModifierTakeDamageWatchDestroy' }),
  minion(534, FORCEFIELD, { type: 'ModifierMyAttackOrAttackedWatchSpawnMinionNearby', summon: NIGHT_HOWLER }), // Frostiva
  minion(11058, { type: 'ModifierDealDamageWatchKillNeutralTarget' }), // Soboro
  minion(127, { type: 'ModifierMyTeamMoveWatchAnyReasonBuffTarget', gives: [buff(1, 1)] }), // Onyx Jaguar
  minion(529, { type: 'ModifierInfiltrate', gives: [{ type: 'ModifierSnowRippler', ...VANAR_OR_TOKEN_PET }] }), // Snow Rippler

  // ---- Turns, draws, replaces and summons ----
  minion(28, { // Radiant Dragoon: at the end of your turn, a random friendly minion gets +1 Health
    type: 'ModifierEndTurnWatchApplyModifiersRandomly', radius: EVERYWHERE, withSelf: true, count: 1, gives: [buff(0, 1)],
  }),
  minion(30, { type: 'ModifierBandingChangeCardDraw', gives: [whileInPlay({ type: 'PlayerModifierCardDrawModifier', extraDraws: 2 })] }), // Solarius
  minion(423, { type: 'ModifierGrow', gives: [buff(1, 1)] }, { // Moloki Huntress
    type: 'Modifier', aura: { to: 'allies', radius: EVERYWHERE, generals: false, self: true, grants: [{ type: 'ModifierGrowOnBothTurns' }] },
  }),
  minion(424, { type: 'ModifierRebirth', summon: EGG }, { type: 'ModifierSummonWatchDreadnaught', card: EGG, gives: [buff(2, 2)] }), // Dreadnought
  minion(426, { type: 'ModifierAnyDrawCardWatchBuffSelf', gives: [buff(1, 1)] }), // Visionar
  minion(11064, PROVOKE, { type: 'ModifierInquisitorKron', summonOneOf: PRISONERS }), // Inquisitor Kron

  // ---- Costs ----
  minion(425, { // Mandrake: costs 1 less for each minion played from a hand
    type: 'ModifierAnySummonWatchFromActionBarApplyModifiersToSelf', worksIn: ['hand', 'deck'], gives: [{ type: 'ModifierManaCostChange', buffs: { manaCost: -1 } }],
  }),
  minion(233, { type: 'ModifierPantheran', cards: SCIONS_WISHES }), // Pantheran
  minion(BLOODFIRE_TOTEM, { type: 'ModifierPortal' }, { type: 'ModifierEndEveryTurnWatchDamageOwner', amount: 1 }),
];

export const SHIMZAR_ARTIFACTS: ArtifactDefinition[] = [
  artifact(30023, { type: 'Modifier', buffs: { atk: 1 } }, { // Crescent Spear: +1 spell damage
    type: 'ModifierCardControlledPlayerModifiers', affects: ['me'], gives: [{ type: 'PlayerModifierSpellDamageModifier', amount: 1 }],
  }),
  artifact(30021, { type: 'Modifier', buffs: { atk: 3 } }, { // White Asp: Blazing Spines where your general kills a minion
    type: 'ModifierKillWatchSpawnEntity', summon: BLAZING_SPINES, alsoAllies: true,
  }),
  artifact(30022, { type: 'Modifier', buffs: { atk: 1 } }, { // Spinecleaver: a Bloodfire Totem for the enemy where your general kills one
    type: 'ModifierKillWatchSpawnEnemyEntity', summon: BLOODFIRE_TOTEM,
  }),
  artifact(30024, { type: 'Modifier', buffs: { atk: 4 } }, { type: 'ModifierEndTurnWatchRefreshArtifacts' }), // Dawn's Eye
  artifact(30025, { type: 'Modifier', buffs: { atk: 3 } }, { type: 'ModifierDealDamageWatchHatchEggs' }), // Morin-Khur
  artifact(30020, { // Ghost Azalea: +1 Attack for each of your shadow creep
    type: 'ModifierDynamicCountModifySelfByShadowTilesOnBoard', card: 40004, gives: [{ type: 'Modifier', buffs: { atk: 1 } }],
  }),
];
