// Abilities that act as turns start and end. As in watchers.ts.

import type { Card, Modifier, ModifierSpec, ModifierType } from './types.ts';
import type { Resolver } from './resolver.ts';
import type { ModifierBehaviour } from './behaviour.ts';
import { allTiles, isActive, statsOf } from './queries.ts';
import { pickSome } from './spawning.ts';
import { applyModifier, removeModifier, savedListOf } from './lifecycle.ts';
import { createCard, isBlocked, unitStillAt, unitsOnBoard } from './board.ts';
import { endOfTurn, endOfEveryTurn, startOfTurn, growing } from './when.ts';
import {
  type TurnRun, myGeneral, enemyGeneral, damage, heal, give, returnToHand, healSelf, unitsAround, enemiesAround, myMinionsNear, enemyUnits, buffSelf,
  buffMyMinionsNear, damageMyGeneral, damageEnemyGeneral, summonNext, playNext,
} from './what.ts';

/**
 * Crystal Arbiter: at the end of your turn, a buff for the opponent's. Arriving on the opponent's turn,
 * a buff for the rest of it. The buffs are its own, not its ability's.
 */
const crystalArbiter = (): ModifierBehaviour => {
  const lasting = (turns: number): TurnRun => (r, card, m) => give(r, card, (m.gives ?? []).map((g) => ({ ...g, durationEndTurn: turns })));
  const watch = endOfTurn(lasting(2));
  return {
    ...watch,
    activated(r, card, m) {
      watch.activated!(r, card, m);
      if (r.state.current !== card.owner) lasting(1)(r, card, m);
    },
  };
};
const doom = (run: TurnRun): ModifierBehaviour => ({ removable: false, limit: 1, ...endOfTurn(run) });
const becomes = (r: Resolver, card: Card, modifier: Modifier, type: ModifierType) => {
  applyModifier(r, card, { type });
  removeModifier(r, card, modifier);
};
const buffMyGeneral: TurnRun = (r, card, m) => {
  for (const spec of m.gives ?? []) applyModifier(r, myGeneral(r, card), spec, m);
};

export const TURNS = {
  // ---- As a turn ends ----
  // Psychic Conduit's: gives the unit back as the turn ends.
  ModifierEndTurnWatchSwapAllegiance: endOfTurn((r, card) => r.submit({ type: 'SwapUnitAllegianceAction', target: card })),
  ModifierEndTurnWatchRefreshArtifacts: endOfTurn((r, card) => {
    r.submit({ type: 'RefreshArtifactChargesAction', player: card.owner!, source: card, target: myGeneral(r, card) });
  }),
  ModifierEndEveryTurnWatchDamageOwner: endOfEveryTurn((r, card, m) => {
    r.submit({ type: 'DamageAction', player: card.owner!, source: card, target: myGeneral(r, card), amount: m.amount! });
  }),
  ModifierEndTurnWatchApplyModifiers: endOfTurn(buffMyMinionsNear),
  ModifierEndTurnWatchGainTempBuff: crystalArbiter(),
  ModifierEndTurnWatchDamageAllMinions: endOfTurn((r, card, m) => {
    for (const at of allTiles(r.ctx)) {
      const unit = unitStillAt(r, at);
      if (unit && unit !== card && !unit.general) damage(r, card, unit, m.amount!);
    }
  }),
  ModifierEndTurnWatchDamageNearbyEnemy: endOfTurn((r, card, m) => {
    for (const unit of enemiesAround(r, card)) if (!unit.general) damage(r, card, unit, m.amount!);
  }),
  // Eternity Painter. The original adds how tired each enemy was to the one card its ability names, so all
  // it ever paints get the whole list, and are as tired as the first was.
  ModifierEndTurnWatchTransformNearbyEnemies: endOfTurn((r, card, m) => {
    const labels = r.state.lists[m.index] ??= savedListOf(m);
    const painted: Card[] = [];
    for (const unit of enemiesAround(r, card).filter((u) => !u.general)) {
      const label: ModifierSpec = {
        type: 'ModifierTransformed',
        exhaustion: { exhausted: unit.exhausted, movesMade: unit.movesMade, attacksMade: unit.attacksMade },
      };
      r.submit({ type: 'RemoveAction', player: card.owner!, target: unit });
      labels.push(label);
      for (const earlier of painted) earlier.unattached.push(label);
      const target = createCard(r, m.summon!, unit.owner!, labels as ModifierSpec[]);
      painted.push(target);
      r.submit({ type: 'PlayCardAsTransformAction', player: unit.owner!, to: { x: unit.x, y: unit.y }, target });
    }
  }),
  ModifierEndTurnWatchHealNearby: endOfTurn((r, card, m) => {
    for (const unit of unitsAround(r, card)) if (unit.owner === card.owner && !unit.general) heal(r, card, unit, m.amount!);
  }),
  ModifierEndTurnWatchSpawnEgg: endOfTurn(summonNext),
  ModifierEndTurnWatchSpawnRandomEntity: endOfTurn(summonNext),
  ModifierEndTurnWatchSpawnTile: endOfTurn(playNext),
  ModifierEndTurnWatchApplyModifiersRandomly: endOfTurn((r, card, m) => {
    for (const unit of pickSome(r, myMinionsNear(r, card, m), m.count ?? 1)) give(r, unit, m.gives);
  }),
  // Hallowed Ground: heals your unit on it as your turn ends. The heal is whoever's turn it is.
  ModifierHallowedGround: endOfTurn((r, card, m) => {
    const unit = unitStillAt(r, card);
    if (unit?.owner === card.owner) healSelf(r, unit, m.amount!, card);
  }),
  PlayerModifierEndTurnRespawnEntityWithBuff: {
    activeIn: 'everywhere',
    removable: false,
    endTurn(r, card, m) {
      r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: m.at!, summon: m.summon!, summonWith: m.summonWith ?? [] });
    },
  },
  PlayerModifierEndTurnRespawnEntityAnywhere: {
    activeIn: 'everywhere',
    removable: false,
    endTurn(r, card, m) {
      const free = allTiles(r.ctx).filter((at) => !isBlocked(r, at));
      if (free.length === 0) return;
      r.submit({
        type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to: free[r.randomInt(free.length)]!,
        summon: m.summon!, summonWith: m.summonWith ?? [],
      });
    },
  },

  // ---- Doom ----
  // Doom: at the end of each of its owner's turns, a step closer.
  ModifierDoomed3: doom((r, card, m) => becomes(r, card, m, 'ModifierDoomed2')),
  ModifierDoomed2: doom((r, card, m) => { if (m.endTurnsElapsed > 1) becomes(r, card, m, 'ModifierDoomed'); }),
  ModifierDoomed: doom((r, card, m) => {
    if (m.endTurnsElapsed <= 1) return; // it came at the end of this same turn
    r.submit({ type: 'KillAction', player: card.owner!, source: enemyGeneral(r, card), target: card });
    removeModifier(r, card, m);
  }),

  // ---- As a turn starts ----
  ModifierStartTurnWatchSummonDervish: startOfTurn(playNext),
  // Wasteland Wraith: every enemy minion, then itself.
  ModifierStartTurnWatchDestroySelfAndEnemies: startOfTurn((r, card) => {
    for (const unit of enemyUnits(r, card).filter((u) => !u.general)) r.submit({ type: 'KillAction', player: card.owner!, source: card, target: unit });
    r.submit({ type: 'KillAction', player: card.owner!, source: card, target: card });
  }),
  // Lavastorm Obelysk: rightwards, then leftwards, with no source. The original spells the flag for
  // generals two ways, so they are always spared.
  ModifierStartTurnWatchDamageEnemiesInRow: startOfTurn((r, card, m) => {
    const { columns } = r.ctx.rules.board;
    const right = Array.from({ length: columns - card.x - 1 }, (_, i) => card.x + 1 + i);
    const left = Array.from({ length: card.x }, (_, i) => card.x - 1 - i);
    for (const x of [...right, ...left]) {
      const unit = unitStillAt(r, { x, y: card.y });
      if (unit && unit.owner !== card.owner && !unit.general) r.submit({ type: 'DamageAction', player: card.owner!, target: unit, amount: m.amount! });
    }
  }),
  ModifierStartTurnWatchBounceToActionBar: {
    limit: 1,
    ...startOfTurn((r, card) => { if (isActive(card)) returnToHand(r, card); }),
  },
  ModifierStartTurnWatchDamageEnemyGeneralBuffSelf: startOfTurn((r, card, m) => {
    damageEnemyGeneral(r, card, m);
    buffSelf(r, card, m);
  }),
  ModifierStartTurnWatchDamageMyGeneral: startOfTurn(damageMyGeneral),
  ModifierStartTurnWatchDamageRandom: startOfTurn((r, card, m) => { // anyone, itself included
    for (const unit of pickSome(r, unitsOnBoard(r), 1)) damage(r, card, unit, m.amount!);
  }),
  ModifierStartTurnWatchSwapStats: startOfTurn((r, card) => {
    card.damage = 0;
    const { atk, hp } = statsOf(r.ctx, card, false);
    applyModifier(r, card, { type: 'Modifier', buffs: { atk: hp, maxHP: atk }, absolute: ['atk', 'maxHP'] });
  }),
  ModifierStartTurnWatchApplyTempArtifactModifier: { // Iris Barrier
    activated(r, card, m) { if (r.state.current === card.owner) buffMyGeneral(r, card, m); },
    ...startOfTurn((r, card, m) => buffMyGeneral(r, card, m)),
  },

  // ---- Grow ----
  ModifierGrow: growing(buffSelf),
  ModifierGrowPermanent: growing((r, card, m) => give(r, card, m.gives)), // outlives what caused it
  ModifierGrowOnBothTurns: {}, // read by Grow
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;
