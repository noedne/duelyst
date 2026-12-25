// A first selection of Duelyst II's cards: some that only differ in numbers, and some that need new rules.

import {
  keywords, type CardDefinition, type Casting, type Effect, type ModifierSpec, type SpellDefinition, type UnitDefinition,
} from '../../kernel/src/index.ts';

const unit = (id: number, name: string, [cost, atk, hp]: [number, number, number], abilities: ModifierSpec[] = [], extra: Partial<UnitDefinition> = {}): UnitDefinition => ({
  id, name, cost, atk, hp, speed: 2, reach: 1, ...(abilities.length ? { abilities } : {}), ...extra,
});
const spell = (id: number, name: string, cost: number, casting: Casting, direct = false): SpellDefinition => ({
  kind: 'spell', id, name, cost, ...(direct ? { direct } : {}), ...casting,
});
const damage = (amount: number): Effect => ({ type: 'damage', amount });
const GOLEM = 1;
const ARCANYST = 2;
const CHRYSALIS = 9;
const EGG = 469;
const MAGMA = 474;

export const MINIONS: UnitDefinition[] = [
  unit(184, 'Rhythmweaver', [1, 1, 2], [{ type: 'ModifierTakeDamageWatchDrawSpell' }], { race: ARCANYST }),
  unit(370, 'Blood Siren', [2, 3, 2], [{ type: 'ModifierDyingWishHealOrDealDamage', amount: 2 }]),
  unit(379, 'Reaper of the Nine Moons', [4, 4, 3], [keywords.FLYING, { type: 'ModifierDyingWishTeleportGeneral' }]),
  unit(471, 'Veteran Silithar', [4, 4, 5], [{ type: 'ModifierD2Rebirth', summon: EGG }]),
  unit(11164, 'Sand Burrower', [3, 3, 3], [{ type: 'ModifierImmuneToAttackIfNotDamaged' }]),
  unit(11169, 'Ephemeral Shroud', [2, 2, 2], [], { followUp: { spell: 20030, targets: { anyTile: true, near: 'source' }, effects: [{ type: 'dispel' }] } }),
  unit(11190, 'Shield Oracle', [3, 1, 5], [{ type: 'modifierRedirectDamageInfront' }]),
  unit(11244, 'Deathblighter', [6, 6, 8], [{ type: 'ModifierPreventAllHealing' }]),
  unit(11252, 'Moebius', [0, 0, 1], [{ type: 'ModifierOpeningGambitBuffBySpendingMana', gives: [{ type: 'Modifier', buffs: { atk: 1, maxHP: 1 } }] }]),
  unit(11281, 'Tethermancer', [4, 2, 6], [{ type: 'ModifierOpeningGambitReplenishManaTiles' }]),
  unit(11286, 'Worldcore Golem', [9, 12, 12], [{ type: 'ModifierAdjustManaCostByMinionsOnBoard', buffs: { manaCost: 0 } }], { race: GOLEM }),
  unit(11294, 'Decapotheosis', [4, 0, 6], [{ type: 'ModifierImmuneToSpells' }, { type: 'ModifierTakeDamageWatchCloneSelf', summon: 11294 }]),
];

export const SPELLS: SpellDefinition[] = [
  spell(20406, 'Auryn Nexus', 1, { targets: { side: 'any' }, effects: [{ type: 'apply', modifiers: [{ type: 'Modifier', buffs: { maxHP: 4 } }] }] }, true),
  spell(20410, 'Lionheart Blessing', 0, {
    targets: { side: 'ally' },
    effects: [{ type: 'apply', modifiers: [{ type: 'ModifierBandingDealDamageWatchDrawCard', gives: [{ type: 'ModifierDealDamageWatchDrawCard' }] }] }],
  }, true),
  spell(20435, 'Gotatsu', 1, {
    targets: { side: 'any' },
    effects: [damage(1), { type: 'applyToOwnGeneral', modifiers: [{ type: 'PlayerModifierCardDrawModifier', extraDraws: 1, durationStartTurn: 1 }] }],
  }, true),
  spell(20468, 'Dark Seed', 5, { targets: 'anywhere', area: 'enemyGeneral', effects: [{ type: 'damageByHand' }] }),
  spell(20476, 'Flash Reincarnation', 1, {
    targets: 'anywhere', area: 'ownGeneral', effects: [{ type: 'apply', modifiers: [{ type: 'PlayerModifierStartTurnGainBonusMana', amount: 2, durationEndTurn: 3 }] }],
  }),
  spell(20484, 'Metamorphosis', 5, {
    targets: 'anywhere', area: { units: { side: 'enemy' } }, effects: [{ type: 'transform', card: MAGMA, justAsTired: true, tiredTwice: true, turns: 2 }],
  }),
  spell(20504, 'Polarity', 0, { targets: { side: 'any' }, effects: [{ type: 'swapStats' }] }, true),
];

/** What only the cards above put into play. */
export const TOKENS: UnitDefinition[] = [
  unit(EGG, 'Egg', [0, 0, 1], [], { speed: 0, race: CHRYSALIS, token: true }),
  unit(MAGMA, 'Magma', [0, 1, 1], [], { token: true }),
];

export const TRIAL_CARDS: CardDefinition[] = [...MINIONS, ...SPELLS, ...TOKENS];
