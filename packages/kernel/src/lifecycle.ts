// How modifiers come and go: applying and removing them, switching them on and off, auras
// growing and shrinking, and timed ones running out. Part of the resolver, which calls these
// in the order the original does.

import type { Card, GameState, Modifier, ModifierSpec, SharedList } from './types.ts';
import type { Resolver } from './resolver.ts';
import { cardAt, generalOf, isActive, statsOf, opponentOf } from './queries.ts';
import { copyData } from './copy.ts';
import { coveredBy } from './behaviour.ts';
import { BEHAVIOURS, worksWhere } from './modifiers.ts';

/** Whether cards made with these abilities would share a list with others. */
export const usesLists = (specs: ModifierSpec[] | undefined): specs is ModifierSpec[] => (
  specs?.some(({ copyOf, summonWith }) => copyOf?.list !== undefined || usesLists(summonWith)) ?? false);

/** The same abilities, sharing new lists that start out as the old ones are now. */
export function withNewLists(r: Resolver, specs: ModifierSpec[], into: GameState['lists']): ModifierSpec[] {
  return specs.map((spec) => {
    const { copyOf, summonWith } = spec;
    const copy = copyData(spec);
    if (summonWith) copy.summonWith = withNewLists(r, summonWith, into);
    if (copyOf?.list !== undefined) {
      const list = r.nextIndex();
      into[list] = copyData(r.state.lists[copyOf.list]!);
      copy.copyOf = { ...copyOf, list };
    }
    return copy;
  });
}

/** For a card that is made with this, but should have it as something gained since. */
export const gained = (spec: ModifierSpec): ModifierSpec => ({ ...spec, copyOf: { ends: 0, starts: 0, sourceCard: null, ...spec.copyOf, gained: true } });

/** `inherent` is for what the card was made with, rather than what it gained since. */
export function applyModifier(r: Resolver, card: Card, spec: ModifierSpec, parent: Modifier | null = null, inherent = false): void {
  // While running, the original makes the action even for a card that is gone. Nothing is attached then.
  if (card.removed && !r.running) return;
  const modifier = newModifier(r, spec, parent);
  if (inherent && !spec.copyOf?.gained) modifier.inherent = true;
  if (r.running) r.submit({ type: 'ApplyModifierAction', target: card, modifier });
  else { // setting up the game, or restoring it
    attach(r, card, modifier);
  }
}

export function removeModifier(r: Resolver, card: Card, modifier: Modifier): void {
  // While restoring the game, the original can't yet remove anything, so a shadow creep
  // count gains a second label until it next changes.
  if (r.running && !modifier.removed) r.submit({ type: 'RemoveModifierAction', target: card, modifier });
}

export function newModifier(r: Resolver, spec: ModifierSpec, parent: Modifier | null = null): Modifier {
  const { copyOf, ...own } = copyData(spec);
  return {
    ...own, index: r.nextIndex(), active: false, wasActive: false,
    removed: false, endTurnsElapsed: copyOf?.ends ?? 0, startTurnsElapsed: copyOf?.starts ?? 0, parent: parent?.index ?? null,
    // The original asks the whole line of parents, so what an aura's gift gives counts too.
    fromAura: parent !== null && (parent.aura !== undefined || BEHAVIOURS[parent.type].met !== undefined || parent.fromAura),
    appliedBy: -1, sourceCard: copyOf?.sourceCard ?? null,
    ...(copyOf?.list === undefined ? {} : { listFrom: copyOf.list, savedList: copyData(r.state.lists[copyOf.list]!) }),
    ...(usesLists(spec.summonWith) ? { savedWith: withNewLists(r, spec.summonWith, r.state.lists) } : {}),
    ...(spec.aura ? { coverage: { cards: [], leaving: [], stale: true } } : {}),
  };
}

/** A modifier's definition, without anything that has happened to it. */
export function specOf(modifier: Modifier): ModifierSpec {
  const {
    index: _i, active: _a, wasActive: _w, removed: _r, depleted: _d, endTurnsElapsed: _e, startTurnsElapsed: _t,
    met: _m, triggered: _g, used: _u, counted: _n, countedBefore: _h, cost: _k,
    parent: _p, fromAura: _f, inherent: _in, absorbed: _o, savedFrom: _sf, appliedBy: _b, sourceCard: _s,
    list: _l, listFrom: _x, savedList: _v, savedWith: _j, pets: _q, coverage: _c,
    cardsLeft: _cl, turnsLeft: _tl, fulfilled: _ff, fleeting: _fl, tally: _ta, ...spec
  } = modifier;
  return spec;
}

/** What a copy of a unit gets: everything on it that isn't there because of an aura. */
export function copiesOf(r: Resolver, card: Card): ModifierSpec[] {
  // The original never copies a player's modifiers, which live on the general.
  return card.modifiers.filter((m) => !m.fromAura && !m.type.startsWith('PlayerModif') && (m.cloneable ?? BEHAVIOURS[m.type].cloneable ?? true))
    .sort((a, b) => Number(isIdentity(a)) - Number(isIdentity(b)))
    .map((m) => cloneOf(r, m));
}

/** A modifier as a copy of its card would get it. */
export function cloneOf(r: Resolver, m: Modifier): ModifierSpec {
  const shared = BEHAVIOURS[m.type].sharesList;
  if (shared) r.state.lists[m.index] ??= savedListOf(m);
  return {
    ...specOf(m),
    ...(m.savedWith ? { summonWith: m.savedWith } : {}),
    copyOf: {
      ends: m.endTurnsElapsed, starts: m.startTurnsElapsed, sourceCard: m.sourceCard,
      ...(shared ? { list: m.index } : {}),
      ...(m.inherent ? {} : { gained: true as const }),
    },
  };
}

/** For a building, the list is what the card it becomes will have. */
export function savedListOf({ savedList, builds, gives = [] }: Modifier): SharedList {
  return copyData(savedList ?? (builds ? builds.with ?? [] : gives));
}

/**
 * The list an ability uses up or adds to. A unit's own starts out as printed. Its copies all
 * use one list, separate from the unit's, so what one of them takes is gone for the others.
 */
export function listOf(r: Resolver, modifier: Modifier): SharedList {
  if (modifier.listFrom !== undefined) return r.state.lists[modifier.listFrom]!;
  return modifier.list ??= savedListOf(modifier);
}

/**
 * Makes the card that a unit's ability puts in play, from a list the ability adds one thing to each time. Copies
 * of the ability share the list. So later cards get what was added for earlier ones, and so does an earlier one
 * that has yet to be played.
 */
export function createFromList(r: Resolver, modifier: Modifier, added: ModifierSpec, create: (list: ModifierSpec[]) => Card): Card {
  const list = listOf(r, modifier) as ModifierSpec[];
  list.push(added);
  const card = create(list);
  const { listFrom } = modifier;
  if (listFrom === undefined) return card;
  const earlier = r.hatching.get(listFrom) ?? [];
  for (const other of earlier) if (!other.played && other.id === card.id) other.unattached.push(added);
  r.hatching.set(listFrom, [...earlier, card]);
  return card;
}

/** An ability for a card made from a list. If the list is shared, all who get the ability from it share a list of its own. */
export function listed(r: Resolver, modifier: Modifier, ability: ModifierSpec): ModifierSpec {
  if (modifier.listFrom === undefined) return ability;
  const list = r.nextIndex();
  r.state.lists[list] = [];
  return { ...ability, copyOf: { ends: 0, starts: 0, sourceCard: null, list } };
}

/** What makes a card this card beyond what is printed on it: such as what hatches from an egg. */
export function identityOf(r: Resolver, card: Card): ModifierSpec[] { return copiesOf(r, card).filter(isIdentity); }

export function isIdentity(modifier: ModifierSpec): boolean {
  const { identity = false } = BEHAVIOURS[modifier.type];
  return typeof identity === 'function' ? identity(modifier) : identity;
}

/** The card loses these, but whatever gave them still knows them, and later takes them back for all to see. */
function dropFleeting(card: Card): void {
  const dropped = card.modifiers.filter((m) => m.fleeting);
  if (dropped.length === 0) return;
  card.modifiers = card.modifiers.filter((m) => !m.fleeting);
  card.dropped = [...card.dropped ?? [], ...dropped];
}

export function attach(r: Resolver, card: Card, modifier: Modifier): void {
  if (card.removed) return;
  modifier.sourceCard ??= r.arriving.at(-1)?.index ?? card.index;
  dropFleeting(card);
  card.modifiers.push(modifier);
  BEHAVIOURS[modifier.type].attaching?.(r, card, modifier);
  sync(r, card, modifier);
}

export function unattach(r: Resolver, card: Card, modifier: Modifier): void {
  const current = [...card.modifiers, ...card.dropped ?? []].find((m) => m.index === modifier.index);
  if (!current) return;
  BEHAVIOURS[current.type].removing?.(r, card, current);
  dropFleeting(card);
  card.modifiers = card.modifiers.filter((m) => m !== current);
  if (card.dropped) card.dropped = card.dropped.filter((m) => m !== current);
  current.removed = true;
  sync(r, card, current);
  r.trigger(card, current, () => { // whatever it gave goes with it, even if an aura has lost track
    for (const { on, owned } of givenBy(r, current).reverse()) removeModifier(r, on, owned);
  });
}

/** Modifiers that came from another one, in the order it gave them. */
function givenBy(r: Resolver, modifier: Modifier): { on: Card; owned: Modifier }[] {
  return Object.values(r.state.cards)
    .flatMap((on) => [...on.modifiers, ...on.dropped ?? []].filter((m) => m.parent === modifier.index).map((owned) => ({ on, owned })))
    .sort((a, b) => a.owned.index - b.owned.index);
}

/** When a card changes sides, what it does to each general switches over. */
export function swapGenerals(r: Resolver, modifier: Modifier): void {
  for (const { on, owned } of givenBy(r, modifier).filter(({ on, owned }) => on.general && !owned.fromAura)) {
    moveModifier(r, owned, on, generalOf(r.state, opponentOf(on.owner)), modifier);
  }
}

/** Takes a modifier off one card and puts a fresh one, just as old, on another. */
export function moveModifier(r: Resolver, modifier: Modifier, from: Card, to: Card, parent: Modifier | null = parentOf(r, modifier)): void {
  const { endTurnsElapsed, startTurnsElapsed, sourceCard } = modifier;
  const copy = newModifier(r, specOf(modifier), parent);
  Object.assign(copy, { endTurnsElapsed, startTurnsElapsed, sourceCard });
  removeModifier(r, from, modifier);
  r.submit({ type: 'ApplyModifierAction', target: to, modifier: copy });
}

export function parentOf(r: Resolver, { parent }: Modifier): Modifier | null {
  if (parent === null) return null;
  return Object.values(r.state.cards).flatMap((card) => card.modifiers).find((m) => m.index === parent) ?? null;
}

export function sync(r: Resolver, card: Card, modifier: Modifier): void {
  refreshActive(r, card, modifier);
  shrinkAura(r, card, modifier);
  growAura(r, card, modifier);
}

const whereabouts = (card: Card): Card['location'] => (card.misfiled && card.location === 'board' ? 'deck' : card.location);

export function shouldBeActive(r: Resolver, card: Card, modifier: Modifier): boolean {
  if (r.state.status !== 'active' || modifier.removed || modifier.triggered || !worksWhere(modifier, whereabouts(card))) return false;
  const parent = card.modifiers.find((m) => m.index === modifier.parent);
  if (parent && BEHAVIOURS[parent.type].met && !parent.met) return false;
  const { limit, sameAs } = BEHAVIOURS[modifier.type];
  if (limit === undefined) return true;
  // One that is already working only gives way to earlier ones. Otherwise any of them keeps it out.
  const rivals = modifier.active ? card.modifiers.slice(0, card.modifiers.indexOf(modifier)) : card.modifiers;
  return rivals.filter((m) => m !== modifier && m.active && m.type === modifier.type && m.originalCard === modifier.originalCard
    && (sameAs?.(m, modifier) ?? true)).length < limit;
}

export function checkCondition(r: Resolver, card: Card, modifier: Modifier): void {
  const { met } = BEHAVIOURS[modifier.type];
  if (met) modifier.met = modifier.active && met(r, card, modifier);
}

export function refreshActive(r: Resolver, card: Card, modifier: Modifier): void {
  modifier.wasActive = modifier.active;
  modifier.active = shouldBeActive(r, card, modifier);
  if (modifier.coverage) modifier.coverage.stale = true;
  checkCondition(r, card, modifier);
  BEHAVIOURS[modifier.type].recount?.(r, card, modifier);
  if (modifier.active) BEHAVIOURS[modifier.type].counting?.(r, card, modifier);
  // Replacing a unit's health also heals it completely.
  if (modifier.active && !modifier.wasActive && (modifier.heals || modifier.rebased?.includes('maxHP'))) card.damage = 0;
  // Gaining or losing a health buff can kill.
  if (modifier.active !== modifier.wasActive && modifier.buffs?.maxHP !== undefined
    && isActive(card) && r.arriving.at(-1) !== card && statsOf(r.ctx, card).hp <= 0) {
    r.trigger(card, modifier, () => r.submit({ type: 'DieAction', target: card }));
  }
  if (modifier.durability === 0 && !modifier.removed) {
    removeModifier(r, card, modifier);
    return;
  }
  const behaviour = BEHAVIOURS[modifier.type];
  r.trigger(card, modifier, () => {
    if (modifier.active && !modifier.wasActive) behaviour.activated?.(r, card, modifier);
    if (!modifier.active && modifier.wasActive) behaviour.deactivated?.(r, card, modifier);
    behaviour.refreshed?.(r, card, modifier);
  });
}

function lookAgain(r: Resolver, card: Card, modifier: Modifier): void {
  const { coverage } = modifier;
  if (!coverage?.stale || !modifier.aura) return;
  coverage.stale = false;
  const before = coverage.cards;
  coverage.cards = coveredBy(r, card, modifier.aura);
  coverage.leaving = before.filter((i) => !coverage.cards.includes(i));
}

export function shrinkAura(r: Resolver, card: Card, modifier: Modifier): void {
  const { recount, auraShrinks } = BEHAVIOURS[modifier.type];
  recount?.(r, card, modifier);
  if (modifier.active) auraShrinks?.(r, card, modifier);
  const { coverage } = modifier;
  if (!coverage || (!modifier.active && !modifier.wasActive)) return;
  if (modifier.active) lookAgain(r, card, modifier);
  r.trigger(card, modifier, () => {
    const { leaving } = coverage;
    coverage.leaving = [];
    takeBack(r, modifier, leaving);
    if (!modifier.active) {
      const { cards } = coverage;
      coverage.cards = [];
      takeBack(r, modifier, cards);
    }
  });
}

export function growAura(r: Resolver, card: Card, modifier: Modifier): void {
  const { recount, auraGrows } = BEHAVIOURS[modifier.type];
  recount?.(r, card, modifier);
  if (modifier.active) auraGrows?.(r, card, modifier);
  if (!modifier.active || !modifier.aura || !modifier.coverage) return;
  const { aura, coverage } = modifier;
  lookAgain(r, card, modifier);
  r.trigger(card, modifier, () => {
    for (const index of coverage.cards) {
      const target = cardAt(r.state, index);
      if (target.modifiers.some((m) => m.parent === modifier.index)) continue;
      for (const spec of aura.grants) applyModifier(r, target, spec, modifier);
    }
  });
}

function takeBack(r: Resolver, modifier: Modifier, from: number[]): void {
  for (const index of from) {
    const target = cardAt(r.state, index);
    for (const granted of target.modifiers.filter((m) => m.parent === modifier.index).reverse()) {
      removeModifier(r, target, granted);
    }
  }
}

export function age(r: Resolver, card: Card, modifier: Modifier, moment: 'start' | 'end'): void {
  if (!modifier.active && !worksWhere(modifier, whereabouts(card))) return;
  if (moment === 'end') {
    modifier.endTurnsElapsed += 1;
    // Before an extra turn, what is on your cards runs out a turn sooner, and what is on the opponent's a turn later.
    if (r.state.extraTurn && modifier.durationEndTurn) {
      if (card.owner !== r.state.current) modifier.durationEndTurn += 1;
      else if (modifier.durationEndTurn > 1) modifier.durationEndTurn -= 1;
    }
  }
  else modifier.startTurnsElapsed += 1;
  const [elapsed, duration] = moment === 'end'
    ? [modifier.endTurnsElapsed, modifier.durationEndTurn]
    : [modifier.startTurnsElapsed, modifier.durationStartTurn];
  if (!duration || elapsed < duration) return;
  if (!modifier.active) removeModifier(r, card, modifier);
  else r.trigger(card, modifier, () => {
    BEHAVIOURS[modifier.type].expired?.(r, card, modifier);
    removeModifier(r, card, modifier);
  });
}
