// Puts kernel state into the same ID-free form the oracle exports.

import {
  costOf, creepDamage, statsOf, type Card, type Context, type GameState, type Modifier,
} from '../../kernel/src/index.ts';
import type { HeldView, View } from './oracle.ts';

const modifierView = (m: Modifier) => ({
  type: m.type,
  active: m.active,
  ...(m.buffs ? { buffs: m.buffs } : {}),
  ...(m.rebased ? { attributeBuffsRebased: m.rebased } : {}),
  ...(m.absolute ? { attributeBuffsAbsolute: m.absolute } : {}),
  ...(m.fixed ? { attributeBuffsFixed: m.fixed } : {}),
  ...(m.type === 'ModifierCostEqualGeneralHealth'
    ? { attributeBuffsAbsolute: ['manaCost'], attributeBuffsFixed: ['manaCost'] } : {}),
  ...(m.durability !== undefined ? { durability: m.durability } : {}),
  ...(m.type === 'ModifierAbsorbDamage' ? { canAbsorb: !m.used } : {}),
  ...(m.type === 'ModifierCounterIntensifyDescription' ? { level: m.amount } : {}),
  ...(m.type.startsWith('ModifierQuestStatus') ? { trial: { completed: m.completed === true, ...(m.amount === undefined || m.type === 'ModifierQuestStatusSonghai' ? {} : { count: m.amount }) } } : {}),
  ...(m.durationEndTurn ? { endTurnsLeft: m.durationEndTurn - m.endTurnsElapsed } : {}),
  ...(m.durationStartTurn ? { startTurnsLeft: m.durationStartTurn - m.startTurnsElapsed } : {}),
  ...(m.type === 'PlayerModifierManaModifier' ? { bonusMana: m.bonusMana } : {}),
  ...(m.fromAura ? { fromAura: true as const } : {}),
});

const heldView = (ctx: Context, card: Card) => ({
  id: card.id, cost: costOf(ctx, card), ...(card.modifiers.length ? { modifiers: card.modifiers.map(modifierView) } : {}),
});

function cardView(ctx: Context, state: GameState, card: Card) {
  const place = { id: card.id, kind: card.kind, owner: card.owner === null ? null : card.owner === 0 ? 1 as const : 2 as const, x: card.x, y: card.y };
  const modifiers = card.modifiers.length ? { modifiers: card.modifiers.map(modifierView) } : {};
  if (card.kind === 'spell' || card.kind === 'artifact') return { ...place, ...modifiers };
  const { atk, hp, maxHp, speed, reach, attacks, moves } = statsOf(ctx, card);
  return {
    ...place,
    atk: card.kind === 'tile' ? creepDamage(state, card) : atk, hp, maxHp, damage: card.damage, speed, reach, attacks, moves,
    exhausted: card.exhausted,
    movesMade: card.movesMade,
    attacksMade: card.attacksMade,
    ...(card.general ? { general: true as const } : {}),
    ...modifiers,
  };
}

export function viewOf(ctx: Context, state: GameState): View {
  const card = (i: number) => state.cards[i]!;
  const receivers = new Set([
    ...state.players[0].receivers, ...state.players[1].receivers, ...state.neutralReceivers, ...state.board,
  ]);
  return {
    status: state.status,
    turn: state.turn,
    current: state.current + 1,
    buffering: state.buffering,
    players: state.players.map((p) => ({
      mana: p.mana,
      maxMana: p.maxMana,
      winner: p.winner,
      spellActive: p.spellActive,
      spell: p.spell === null ? null : heldView(ctx, card(p.spell)),
      replaced: p.replacesMade,
      hand: p.hand.map((i) => (i === null ? null : heldView(ctx, card(i)))),
      deck: p.deck.map((i) => card(i).id),
    })),
    board: [...receivers].filter((i) => state.board.includes(i)).map((i) => cardView(ctx, state, card(i))),
  };
}

/**
 * When a game ends, the original dismantles it: modifiers go, stats change with them,
 * and event order is lost. That is housekeeping rather than rules, so finished games are
 * compared without any of those. The result is only for comparing.
 */
export function comparable(view: View): unknown {
  if (view.status !== 'over') return view;
  const place = (c: { kind: string; x: number; y: number }) => `${c.kind}${c.x}${c.y}`;
  const bare = (held: HeldView | null) => {
    if (!held) return null;
    const { modifiers: _, cost: _c, ...card } = held;
    return card;
  };
  return {
    ...view,
    players: view.players.map((p) => ({ ...p, spell: bare(p.spell), hand: p.hand.map(bare) })),
    board: view.board.map(({
      modifiers: _, atk: _a, hp: _h, maxHp: _m, speed: _s, reach: _r, attacks: _t, moves: _v, ...card
    }) => card)
      .sort((a, b) => place(a).localeCompare(place(b))),
  };
}
