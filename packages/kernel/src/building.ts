// Build: a card played as a structure, which turns into the real card some turns later.

import type { Card, Modifier, ModifierSpec, ModifierType } from './types.ts';
import type { Resolver } from './resolver.ts';
import type { ModifierBehaviour } from './behaviour.ts';
import { cardAt, generalOf } from './queries.ts';
import { counter } from './counter.ts';
import { gainedInHand } from './modifiers.ts';
import { applyModifier, createFromList, listed } from './lifecycle.ts';
import { createCard, unitStillAt, unitsOnBoard } from './board.ts';
import { friendsAround } from './what.ts';
import { freeTilesAround, pickSome } from './spawning.ts';

const DERVISH = 217;

/** Abilities that finish a building. All are kinds of ModifierBuilding in the original. */
const BUILDINGS: ReadonlySet<ModifierType> = new Set([
  'ModifierBuilding', 'ModifierBuildCompleteApplyModifiersToNearbyAllies', 'ModifierBuildCompleteGainTempMana',
  'ModifierBuildCompleteHealGeneral', 'ModifierBuildCompleteReplicateAndSummonDervish', 'ModifierBuildingSlowEnemies',
]);

const buildingOn = (card: Card): Modifier | undefined => card.modifiers.find((m) => m.active && BUILDINGS.has(m.type));

/**
 * The structure goes, and what it was building takes its place, ready to act. Copies of a structure share a list of
 * what their cards will have, as copies of an egg do.
 */
function finish(r: Resolver, card: Card, m: Modifier): void {
  const player = card.owner!;
  const here = { x: card.x, y: card.y };
  const target = createFromList(r, m, { type: 'ModifierTransformed', exhaustion: { exhausted: false, movesMade: 0, attacksMade: 0 } }, (list) => (
    createCard(r, m.builds!.card, player, list.filter(({ type }) => !BUILDINGS.has(type)))));
  const standing = unitStillAt(r, here);
  if (standing) r.submit({ type: 'RemoveAction', player, target: standing });
  r.submit({ type: 'PlayCardAsTransformAction', player, to: here, target });
}

type Then = (r: Resolver, card: Card, modifier: Modifier) => void;

const building = (then?: Then): ModifierBehaviour => {
  const progress: Then = (r, card, m) => {
    if (m.turnsLeft === undefined || m.turnsLeft <= 0) return;
    m.turnsLeft -= 1;
    if (m.turnsLeft > 0) return;
    finish(r, card, m);
    then?.(r, card, m);
  };
  return {
    removable: false,
    limit: 1,
    identity: true,
    sharesList: true,
    attaching(r, card) { applyModifier(r, card, { type: 'ModifierCounterBuildProgress' }); },
    activated(_r, _card, m) { Object.assign(m, { turnsLeft: m.builds!.turns, endTurnsElapsed: 0 }); },
    startTurn(r, card, m) { if (r.state.current === card.owner) progress(r, card, m); },
    progress,
  };
};

const countdown = counter('ModifierCounterBuildProgressDescription', (_r, card) => buildingOn(card)?.turnsLeft ?? 0);

/** Slowed for good, whatever else happens. */
const SLOWS_ENEMIES: ModifierSpec = {
  type: 'Modifier',
  removable: false,
  worksIn: ['board'],
  aura: {
    to: 'enemies', radius: 9, generals: true,
    grants: [{ type: 'Modifier', buffs: { speed: 1 }, absolute: ['speed'], fixed: ['speed'], worksIn: ['board'] }],
  },
};

export const BUILDING = {
  // The structure that leaves the hand passes on what the card gained there, other than changes to its cost.
  ModifierBuild: {
    activeIn: ['hand'],
    removable: false,
    limit: 1,
    modify(r, card, m, action) {
      if (action.type !== 'PlayCardFromHandAction' || action.target !== card.index) return;
      const { token, ability } = m.build!;
      const gained = gainedInHand(r, card);
      const structure = createCard(r, token, card.owner!, [{ ...ability, builds: { ...ability.builds!, ...(gained.length > 0 ? { with: gained } : {}) } }]);
      action.playedAs = card.index;
      action.target = structure.index;
    },
  },
  ModifierBuilding: building(),
  ModifierBuildCompleteApplyModifiersToNearbyAllies: building((r, card, m) => {
    for (const unit of friendsAround(r, card)) if (!unit.general) for (const spec of m.gives ?? []) applyModifier(r, unit, spec);
  }),
  ModifierBuildCompleteGainTempMana: building((r, card, m) => {
    r.submit({ type: 'BonusManaAction', source: card, target: generalOf(r.state, card.owner!), amount: m.amount! });
  }),
  ModifierBuildCompleteHealGeneral: building((r, card, m) => {
    r.submit({ type: 'HealAction', player: card.owner!, target: generalOf(r.state, card.owner!), amount: m.amount! });
  }),
  // Simulacra Obelysk: another building like it, then a Wind Dervish, on two tiles around it. Its list holds two things:
  // labels for the obelysk, and what each building like it will build.
  ModifierBuildCompleteReplicateAndSummonDervish: building((r, card, m) => {
    const player = card.owner!;
    const tiles = freeTilesAround(r, card);
    const [first] = pickSome(r, tiles, 1);
    if (!first) return;
    const { type, builds } = m;
    const another = createFromList(r, m, listed(r, m, { type, builds: { card: builds!.card, turns: builds!.turns } }), (list) => (
      createCard(r, card.id, player, list.filter((ability) => BUILDINGS.has(ability.type)))));
    r.submit({ type: 'PlayCardSilentlyAction', player, source: card, to: first, target: another });
    for (const to of pickSome(r, tiles.filter((at) => at !== first), 1)) {
      r.submit({ type: 'PlayCardSilentlyAction', player, source: card, to, summon: DERVISH });
    }
  }),
  ModifierBuildingSlowEnemies: (() => {
    const base = building();
    return { ...base, activated(r: Resolver, card: Card, m: Modifier) { base.activated!(r, card, m); applyModifier(r, card, SLOWS_ENEMIES, m); } };
  })(),
  ModifierCounterBuildProgress: {
    ...countdown,
    after(r, card, m, action) { if (action.type === 'StartTurnAction') r.trigger(card, m, () => countdown.recount!(r, card, m)); },
  },
  ModifierCounterBuildProgressDescription: { activeIn: 'everywhere', limit: 1 },
  // Architect-T2K5: something of its owner's has just been built.
  ModifierMyBuildWatchDrawCards: {
    afterCleanup(r, card, m, action) {
      const { type, trigger, player } = action;
      if (type !== 'PlayCardAsTransformAction' || player !== card.owner || !trigger) return;
      if (!BUILDINGS.has(trigger) && trigger !== 'ModifierOpeningGambitProgressBuild') return;
      for (let i = 0; i < m.count!; i += 1) r.submit({ type: 'DrawCardAction', player: card.owner });
    },
  },
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;

/** Timekeeper: each of its owner's buildings is a turn closer. */
export function progressBuildings(r: Resolver, card: Card): void {
  const mine = unitsOnBoard(r).filter((unit) => unit !== card && unit.owner === card.owner).map(({ index }) => index);
  for (const unit of mine.map((i) => cardAt(r.state, i))) {
    const m = buildingOn(unit);
    if (m) (BUILDING as Partial<Record<ModifierType, ModifierBehaviour>>)[m.type]!.progress!(r, unit, m);
  }
}
