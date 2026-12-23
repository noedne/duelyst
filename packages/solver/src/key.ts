// Tells whether two positions are the same for the rest of the game, however they came about.
//
// Playing the same things in another order gives other numbers to cards, abilities and actions, and those are left
// out. What stays is all that a rule can ask about: where everything is and what it can do, which came first on the
// board, since that decides what is triggered first, and what has happened that some card looks back on.

import type { Card, GameState, Modifier } from '../../kernel/src/index.ts';

/** Numbers that only say which card, ability or action, and those that follow from the rest of the position. */
const NUMBERING: ReadonlySet<string> = new Set(['index', 'parent', 'sourceCard', 'appliedBy', 'coverage', 'listFrom', 'copyOf', 'broughtBy', 'tally', 'pets', 'petsCalled']);

export function positionKey(state: GameState): string {
  const { players, cards, turn } = state;
  const idOf = (index: number | null | undefined) => (index == null ? null : cards[index]?.id ?? null);
  const ids = (list: number[]) => list.map(idOf);

  const modifier = (m: Modifier, card: Card): unknown[] => {
    const plain = Object.entries(m).filter(([name, value]) => !NUMBERING.has(name) && value !== undefined).sort(([a], [b]) => (a < b ? -1 : 1));
    const parent = m.parent == null ? null : card.modifiers.findIndex((other) => other.index === m.parent); // -1 if on another card, as an aura's is
    return [plain, parent, idOf(m.sourceCard), m.tally?.length, m.pets, m.petsCalled, m.broughtBy === undefined ? undefined : m.broughtBy >= 0];
  };
  const card = (index: number | null): unknown => {
    if (index === null) return null;
    const c = cards[index]!;
    return [
      c.id, c.owner, c.x, c.y, c.damage, c.exhausted, c.movesMade, c.attacksMade, c.general, c.wasGeneral, c.spell, c.baseHp, c.played,
      c.removed, c.misfiled, c.gives, c.arrived === turn, c.unattached, c.modifiers.map((m) => modifier(m, c)),
    ];
  };
  const played = (list: { card: number; player: number }[]) => list.map((one) => `${idOf(one.card)} ${one.player}`);

  return JSON.stringify([
    state.status, state.current, state.buffering, state.followUp && [idOf(state.followUp.card), state.followUp.choice],
    state.board.map(card),
    players.map((p) => [
      p.mana, p.maxMana, p.spellActive, p.replacesMade, p.winner, card(p.spell), p.hand.map(card), p.deck.map(card),
      p.receivers.filter((i) => cards[i]!.location === 'board').map((i) => [idOf(i), cards[i]!.x, cards[i]!.y]),
    ]),
    // What some cards look back on. The last minion played matters to one of them, so that is kept apart.
    state.heals, state.healedThisTurn, state.spellsThisTurn, state.fallen.map((dead) => ids(dead).sort()),
    ids(state.spellsCast).sort(), played(state.minionsPlayed).sort(), played(state.minionsPlayed.slice(-1)),
    played(state.unitsSummoned).sort(), state.attackers.map((units) => units.length),
    state.summonedThisTurn.map((i) => [idOf(i), cards[i]!.owner, cards[i]!.removed, cards[i]!.x, cards[i]!.y]),
    state.damageThisTurn.map((d) => [idOf(d.source), d.amount, d.type]), state.unresolved.map((a) => a.type),
  ]);
}
