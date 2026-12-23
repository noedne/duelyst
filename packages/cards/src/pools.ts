// Minions of every set that pick from wide pools of cards, and two that leave how much they do to chance.
// Spells that do are in spells.ts.

import { keywords, type ModifierSpec, type PoolFilter, type UnitDefinition } from '../../kernel/src/index.ts';
import { ARCANYST, MECH, FACTION, OBELYSKS } from './ids.ts';
import { minion, PET } from './shared.ts';

export const costsLess = (by: number): ModifierSpec => ({ type: 'ModifierManaCostChange', buffs: { manaCost: -by } });
const LEGENDARY = 4;
/** Every tribe, in the original's order. */
const TRIBES = [1, 2, 3, 4, 5, 6, 7];

/** Cards you could put in a deck. The original checks each of these only where it matters, or forgets to. */
export const COLLECTIBLE = { hidden: false, token: false, general: false } satisfies PoolFilter;
const SONGHAI_SPELLS: PoolFilter = { faction: FACTION.songhai, kind: 'spell', hidden: false };
const ANY_TRIBE = TRIBES.map((race): PoolFilter => ({ race, token: false, hidden: false }));

export const POOL_MINIONS: UnitDefinition[] = [
  // Core
  minion(11041, { type: 'ModifierOpeningGambitDrawFactionCards', summonFrom: [{ ...COLLECTIBLE, mythron: false }], count: 2 }), // Sworn Sister L'Kian
  minion(11049, { type: 'ModifierOpeningGambitGrincher', summonFrom: [{ kind: 'artifact', hidden: false }], gives: [costsLess(3)] }), // Grincher
  // Shimzar
  minion(125, PET, { type: 'ModifierDyingWishXho', summonFrom: [SONGHAI_SPELLS], gives: [costsLess(1)] }), // Xho
  minion(231, { type: 'ModifierDyingWishSpawnRandomEntity', summonOneOf: OBELYSKS }), // Allomancer
  minion(11061, PET, { type: 'ModifierDyingWishDrawMechazorCard', summonFrom: [{ race: MECH }] }), // Z0r: MECHAZ0R itself too
  // Bloodborn and Ancient Bonds
  minion(137, keywords.RUSH, { type: 'ModifierMyAttackWatchGetSonghaiSpells', summonFrom: [SONGHAI_SPELLS], count: 3 }), // Calligrapher
  minion(11094, { type: 'ModifierSpellWatchDrawRandomArcanyst', summonFrom: [{ race: ARCANYST, token: false, hidden: false }] }), // Blue Conjurer
  minion(11095, { type: 'ModifierOpeningGambitSpawnTribal', summonFrom: ANY_TRIBE }, { type: 'ModifierDyingWishSpawnTribal', summonFrom: ANY_TRIBE }), // Grimes
  // First Watch
  minion(11110, { // Matter Shaper
    type: 'ModifierOpeningGambitRemoveArtifactToDrawArtifactFromFaction', summonFrom: [{ kind: 'artifact', hidden: false, token: false }],
  }),
  minion(11122, keywords.RANGED, { type: 'ModifierMyAttackWatchGamble' }), // Bloodsworn Gambler
  // Coreshatter
  minion(11145, { // Orbo
    type: 'ModifierOpeningGambitTransformHandIntoLegendaries',
    summonFrom: [{ ...COLLECTIBLE, rarity: LEGENDARY }, { ...COLLECTIBLE, rarity: LEGENDARY, faction: FACTION.neutral }],
  }),
  minion(11153, keywords.FORCEFIELD, keywords.AIRDROP, { type: 'ModifierEndTurnWatchAnyPlayerPullRandomUnits' }), // Lodestar
];
