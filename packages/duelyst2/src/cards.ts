// Duelyst II's cards: those that can be played as they should. MISSING says what the others need.

import type { ArtifactDefinition, CardDefinition, SpellDefinition, TileDefinition, UnitDefinition } from '../../kernel/src/index.ts';
import { EXTRACTED, type Extracted } from './extracted.ts';
import { HIDDEN } from '../../cards/src/printed.ts';
import { SECOND_CHOICES, SPELLS } from './spells.ts';

function whyMissing({ id, kind, lacks, followUps, class: own, does }: Extracted): string | null {
  if (lacks) return lacks.join(', ');
  if (own) return own;
  if (kind === 'spell' && !SPELLS[id]) return does!;
  return followUps && !(SPELLS[id]?.followUp ?? SECOND_CHOICES[id]) ? 'a second choice' : null;
}

function define(card: Extracted): CardDefinition {
  const { id, name, kind, cost = 0, race, token, abilities } = card;
  const more = { ...(race ? { race } : {}), ...(token ? { token } : {}), ...(abilities ? { abilities } : {}) };
  if (kind === 'spell') return { kind, id, name, cost, ...(card.direct ? { direct: true } : {}), ...(abilities ? { abilities } : {}), ...SPELLS[id]! } satisfies SpellDefinition;
  if (kind === 'artifact') return { kind, id, name, cost, gives: card.gives ?? [] } satisfies ArtifactDefinition;
  if (kind === 'tile') return { kind, id, name, abilities: abilities ?? [] } satisfies TileDefinition;
  const followUp = SECOND_CHOICES[id];
  return {
    id, name, cost, atk: card.atk!, hp: card.hp!, speed: card.speed!, reach: card.reach!,
    ...(card.general ? { general: true } : {}), ...more, ...(followUp ? { followUp } : {}),
  } satisfies UnitDefinition;
}

/** What no game here can have: Rasha's Curse's second choice, which is part of that card in ours, and a tile of a special mode. */
const UNUSED = new Set([20452, 40026]);
/** What each card that isn't here yet needs, by its ID. */
export const MISSING = new Map(EXTRACTED.flatMap((card) => {
  if (UNUSED.has(card.id)) return [];
  const why = whyMissing(card);
  return why === null ? [] : [[card.id, `${card.name}: ${why}`] as const];
}));

/** Picks a card out of so many that it needs them all. */
const isRandom = (definition: CardDefinition) => JSON.stringify(definition).includes('"summonFrom"');

/** What a card can put into play or in a hand. */
export function leadsTo(definition: CardDefinition): number[] {
  const found: number[] = [];
  (function look(value: unknown, key = '') {
    if (Array.isArray(value)) value.forEach((part) => look(part, key));
    else if (value && typeof value === 'object') Object.entries(value).forEach(([name, part]) => look(part, name));
    else if (typeof value === 'number' && ['summon', 'summonOneOf', 'card', 'cards'].includes(key)) found.push(value);
  }([{ ...definition, id: 0 }]));
  return found;
}

const KNOWN = new Set([...EXTRACTED.map((card) => card.id), ...Object.values(HIDDEN)]);
const ready = EXTRACTED.filter((card) => !MISSING.has(card.id) && !UNUSED.has(card.id)).map(define);
// One that leads to a missing card is missing too.
for (let before = -1; before !== MISSING.size;) {
  before = MISSING.size;
  for (const card of ready) {
    const lost = leadsTo(card).find((id) => MISSING.has(id) || !KNOWN.has(id));
    if (lost !== undefined && !MISSING.has(card.id)) MISSING.set(card.id, `${card.name}: needs ${MISSING.get(lost) ?? lost}`);
  }
}
for (const card of ready) if (MISSING.size > 0 && isRandom(card)) MISSING.set(card.id, `${card.name}: needs every card`);
export const CARDS: CardDefinition[] = ready.filter((card) => !MISSING.has(card.id));
