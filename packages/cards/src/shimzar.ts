// Shimzar cards. Printed stats are extracted; what the cards do is written here.

import {
  keywords, type ArtifactDefinition, type FollowUp, type ModifierSpec, type UnitDefinition,
} from '../../kernel/src/index.ts';
import { unit } from './abilities.ts';
import { artifact } from './artifacts.ts';
import { HIDDEN } from './printed.ts';

const { PROVOKE, RANGED, CELERITY, FLYING, FORCEFIELD } = keywords;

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
const NEUTRAL_PET_TOKEN = { summonFrom: { faction: NEUTRAL, race: BATTLE_PET, token: true } } as const;

export const SHIMZAR_MINIONS: UnitDefinition[] = [
  // ---- Battle Pets ----
  minion(11001, PET), // Amu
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
  quietly(targeted(11066, { spell: HIDDEN.callPet, targets: { side: 'ally', race: BATTLE_PET }, effects: [{ type: 'callPet' }] }, PET)), // Sol

  // ---- Opening Gambits ----
  minion(11056, { type: 'ModifierOpeningGambitDrawRandomBattlePet', ...NEUTRAL_PET_TOKEN }), // Golden Mantella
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
];

export const SHIMZAR_ARTIFACTS: ArtifactDefinition[] = [
  artifact(30023, { type: 'Modifier', buffs: { atk: 1 } }, { // Crescent Spear: +1 spell damage
    type: 'ModifierCardControlledPlayerModifiers', affects: ['me'], gives: [{ type: 'PlayerModifierSpellDamageModifier', amount: 1 }],
  }),
  artifact(30020, { // Ghost Azalea: +1 Attack for each of your shadow creep
    type: 'ModifierDynamicCountModifySelfByShadowTilesOnBoard', card: 40004, gives: [{ type: 'Modifier', buffs: { atk: 1 } }],
  }),
];
