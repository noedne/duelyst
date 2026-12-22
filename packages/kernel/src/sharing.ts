// Cards that hand one unit's keywords to another: SILVER, Abhorrent Unbirth and Neurolink.

import type { Card, ModifierSpec } from './types.ts';
import type { Resolver } from './resolver.ts';
import { AIRDROP, BLAST, CELERITY, FLYING, FORCEFIELD, FRENZY, PROVOKE, RANGED, RUSH, backstab } from './keywords.ts';
import { belongsTo, EGG, hasKind } from './queries.ts';
import { applyModifier } from './lifecycle.ts';
import { allUnits } from './board.ts';

/** The most Grow or Backstab SILVER adds up to. */
const MOST = 999;
const REBIRTH: ModifierSpec = { type: 'ModifierRebirth', summon: EGG };
/** In the order the original looks for them. */
const KEYWORDS = [BLAST, CELERITY, FLYING, FORCEFIELD, FRENZY, PROVOKE, RANGED, REBIRTH, RUSH];
const grow = (by: number): ModifierSpec => ({ type: 'ModifierGrow', gives: [{ type: 'Modifier', buffs: by ? { atk: by, maxHP: by } : {} }] });

type Counted = 'ModifierGrow' | 'ModifierBackstab';
const makes = (type: Counted, by: number): ModifierSpec => (type === 'ModifierGrow' ? grow(by) : backstab(by));

/** Each working Grow or Backstab on a unit. */
const amountsOf = (unit: Card, type: Counted): number[] => unit.modifiers
  .filter((m) => m.active && (m.type === type || (type === 'ModifierGrow' && m.type === 'ModifierGrowPermanent')))
  .map((m) => (type === 'ModifierGrow' ? m.gives?.[0]?.buffs?.atk : m.backstabBonus) ?? 0);
const add = (numbers: number[]) => numbers.reduce((sum, n) => sum + n, 0);

/** One of each keyword these units have, in the order it is found, then their Grow and their Backstab added up. */
export function keywordsOf(units: Card[], withAirdrop: boolean): ModifierSpec[] {
  const found: ModifierSpec[] = [];
  const wanted = withAirdrop ? [...KEYWORDS, AIRDROP] : KEYWORDS;
  for (const unit of units) for (const keyword of wanted) if (!found.includes(keyword) && hasKind(unit, keyword.type)) found.push(keyword);
  for (const type of ['ModifierGrow', 'ModifierBackstab'] as const) {
    const amounts = units.flatMap((unit) => amountsOf(unit, type));
    if (amounts.length > 0) found.push(makes(type, add(amounts)));
  }
  return found;
}

/** Every minion of a tribe on a card's side gets the keywords any of them has. */
export function shareKeywords(r: Resolver, card: Card, race: number): void {
  const units = allUnits(r).filter((unit) => unit.owner === card.owner && !unit.general && belongsTo(r.ctx, unit, race));
  const total = (type: Counted) => units.flatMap((unit) => amountsOf(unit, type)).reduce((sum, n) => Math.min(MOST, sum + n), 0);
  const backstabs = total('ModifierBackstab');
  const grows = total('ModifierGrow');
  const [blast, celerity, flying, forcefield, frenzy, ...others] = KEYWORDS.map((keyword) => units.some((unit) => hasKind(unit, keyword.type)) && keyword);
  const airdrop = units.some((unit) => hasKind(unit, 'ModifierAirdrop')) && AIRDROP;
  const order = ['ModifierBackstab', blast, celerity, flying, forcefield, frenzy, 'ModifierGrow', ...others, airdrop] as const;
  for (const unit of units) {
    for (const next of order) {
      if (!next) continue;
      if (typeof next === 'object') {
        if (!hasKind(unit, next.type)) applyModifier(r, unit, next);
        continue;
      }
      const missing = (next === 'ModifierGrow' ? grows : backstabs) - add(amountsOf(unit, next));
      if (missing > 0) applyModifier(r, unit, makes(next, missing));
    }
  }
}
