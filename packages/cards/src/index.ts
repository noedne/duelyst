import { keywords, type CardDefinition, type ModifierSpec, type PoolEntry, type UnitDefinition } from '../../kernel/src/index.ts';
import units from './plain-units.json' with { type: 'json' };
import withKeywords from './keyword-units.json' with { type: 'json' };
import pool from './pool.json' with { type: 'json' };
import { ABILITY_CARDS } from './abilities.ts';
import { CORE_ARTIFACTS } from './artifacts.ts';
import { CORE_MINIONS } from './minions.ts';
import { SHIMZAR_ARTIFACTS, SHIMZAR_MINIONS } from './shimzar.ts';
import { SPELLS } from './spells.ts';
import { UNLOCKABLE_ARTIFACTS, UNLOCKABLE_MINIONS } from './unlockables.ts';
import { WARTECH_ARTIFACTS, WARTECH_MINIONS } from './wartech.ts';
import { POOL_MINIONS } from './pools.ts';
import { CORESHATTER_ARTIFACTS, CORESHATTER_MINIONS } from './coreshatter.ts';
import { FIRSTWATCH_ARTIFACTS, FIRSTWATCH_MINIONS, FIRSTWATCH_TILES } from './firstwatch.ts';

export { ABILITY_CARDS } from './abilities.ts';
export { CORE_ARTIFACTS } from './artifacts.ts';
export { CORE_MINIONS } from './minions.ts';
export { SHIMZAR_ARTIFACTS, SHIMZAR_MINIONS } from './shimzar.ts';
export { BLOODBOUND_SPELLS, CORE_SPELLS } from './spells.ts';
export { CARD } from './names.ts';
export { UNLOCKABLE_ARTIFACTS, UNLOCKABLE_MINIONS } from './unlockables.ts';
export { WARTECH_ARTIFACTS, WARTECH_MINIONS } from './wartech.ts';
export { POOL_MINIONS } from './pools.ts';
export { CORESHATTER_ARTIFACTS, CORESHATTER_MINIONS } from './coreshatter.ts';
export { FIRSTWATCH_ARTIFACTS, FIRSTWATCH_MINIONS, FIRSTWATCH_TILES } from './firstwatch.ts';

// The JSON files are generated from the original: npm run extract-cards

/** Generals, and every unit in the original with no abilities. */
export const PLAIN_UNITS: UnitDefinition[] = units;

const KEYWORDS: Record<string, ModifierSpec> = {
  Provoke: keywords.PROVOKE,
  Flying: keywords.FLYING,
  Ranged: keywords.RANGED,
  Airdrop: keywords.AIRDROP,
  Rush: keywords.RUSH,
  Celerity: keywords.CELERITY,
  Forcefield: keywords.FORCEFIELD,
  Frenzy: keywords.FRENZY,
  Blast: keywords.BLAST,
};

/** Every unit in the original whose only abilities are keywords. */
export const KEYWORD_UNITS: UnitDefinition[] = withKeywords.map(({ keywords: names, backstab, ...unit }) => ({
  ...unit,
  abilities: names.map((name) => {
    if (name === 'Backstab') return keywords.backstab(backstab ?? 0);
    const spec = KEYWORDS[name];
    if (!spec) throw new Error(`Unknown keyword: ${name}`);
    return spec;
  }),
}));

export const ALL_CARDS: CardDefinition[] = [...PLAIN_UNITS, ...KEYWORD_UNITS, ...ABILITY_CARDS, ...CORE_MINIONS, ...SHIMZAR_MINIONS, ...UNLOCKABLE_MINIONS, ...FIRSTWATCH_MINIONS, ...WARTECH_MINIONS, ...CORESHATTER_MINIONS, ...POOL_MINIONS, ...SPELLS, ...CORE_ARTIFACTS, ...SHIMZAR_ARTIFACTS, ...UNLOCKABLE_ARTIFACTS, ...FIRSTWATCH_ARTIFACTS, ...WARTECH_ARTIFACTS, ...CORESHATTER_ARTIFACTS, ...FIRSTWATCH_TILES];

/** Every card of the original that others can pick at random, in its order. */
export const POOL = pool as PoolEntry[];
