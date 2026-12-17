// Turns a live engine session into plain, ID-free JSON.
//
// Reading through the engine's getters fills its caches, which can change later
// results. (Vale Ascension, for example, keeps the list of dead units from the first
// time anyone asks whether it is playable.) So observe() saves every object's private
// fields first and puts them back afterwards: looking must never change the game.

const { SDK } = require('./sdk');

const { CardType } = SDK;

const isPlain = (v) => v !== null && typeof v === 'object'
  && (Array.isArray(v) || Object.getPrototypeOf(v) === Object.prototype);

/** Runs a read-only function against the session and undoes any caching it caused. */
function observe(session, read) {
  const objects = [session, session.board, ...session.players,
    ...session.players.map((p) => p.deck),
    ...Object.values(session.cardsByIndex),
    // Removed modifiers take no part in anything, and by the end of a game they are most of them.
    ...Object.values(session.modifiersByIndex).filter((m) => m && !m.isRemoved)].filter((o) => o && o._private);
  // Each object works on a copy while we look, and gets its own private fields back afterwards.
  const originals = objects.map((o) => o._private);
  for (const o of objects) {
    const copy = { ...o._private };
    for (const key in copy) {
      const value = copy[key];
      if (value !== null && typeof value === 'object' && key.startsWith('cached') && isPlain(value)) {
        copy[key] = Array.isArray(value) ? value.slice() : { ...value };
      }
    }
    o._private = copy;
  }
  try {
    return read();
  } finally {
    objects.forEach((o, i) => { o._private = originals[i]; });
  }
}

const ownerOf = (session, ownerId) => {
  const i = session.players.findIndex((p) => p.getPlayerId() === ownerId);
  return i === -1 ? null : i + 1; // 1, 2, or null for neutral (e.g. mana tiles)
};

function modifierView(m) {
  const p = m._private;
  const out = { type: m.type, active: !!p.cachedIsActive };
  if (m.attributeBuffs) out.buffs = { ...m.attributeBuffs };
  for (const key of ['attributeBuffsAbsolute', 'attributeBuffsRebased', 'attributeBuffsFixed']) {
    if (m[key] && m[key].length) out[key] = m[key].slice();
  }
  if (m.maxDurability > 0) out.durability = m.durability;
  if (m.type === 'ModifierAbsorbDamage') out.canAbsorb = m.canAbsorb;
  if (m.durationEndTurn > 0) out.endTurnsLeft = m.durationEndTurn - (m.numEndTurnsElapsed || 0);
  if (m.durationStartTurn > 0) out.startTurnsLeft = m.durationStartTurn - (m.numStartTurnsElapsed || 0);
  if (m.type === 'PlayerModifierManaModifier') out.bonusMana = m.bonusMana;
  if (m.getIsManagedByAura()) out.fromAura = true;
  return out;
}

function boardCardView(session, card) {
  const out = {
    id: card.getId(),
    kind: { [CardType.Tile]: 'tile', [CardType.Unit]: 'unit', [CardType.Spell]: 'spell', [CardType.Artifact]: 'artifact' }[card.getType()] ?? 'other',
    owner: ownerOf(session, card.getOwnerId()),
    x: card.position.x,
    y: card.position.y,
  };
  if (card.getATK) {
    Object.assign(out, {
      atk: card.getATK(),
      hp: card.getHP(),
      maxHp: card.getMaxHP(),
      damage: card.damage,
      speed: card.getSpeed(),
      reach: card.getReach(),
      attacks: card.getAttacks(),
      moves: card.getMoves(),
      exhausted: card.exhausted,
      movesMade: card.movesMade,
      attacksMade: card.attacksMade,
    });
    if (card.isGeneral) out.general = true;
  }
  const modifiers = card.getModifiers().filter(Boolean).map(modifierView);
  if (modifiers.length) out.modifiers = modifiers;
  return out;
}

function handCardView(card) {
  if (!card) return null;
  const modifiers = card.getModifiers().filter(Boolean).map(modifierView);
  return { id: card.getId(), cost: card.getManaCost(), ...(modifiers.length ? { modifiers } : {}) };
}

// Board cards in the order the engine delivers events to them (per owner), because
// that order decides which simultaneous trigger fires first.
function eventOrder(session) {
  const onBoard = new Set(session.board.cardIndices.map((i) => session.cardsByIndex[i]));
  const ordered = [
    ...session.players[0]._private.eventReceivingCardsOnBoard,
    ...session.players[1]._private.eventReceivingCardsOnBoard,
    ...session._private.eventReceivingCardsOnBoard,
  ].filter((c) => onBoard.has(c));
  return [...new Set([...ordered, ...onBoard])].filter((c) => c && c.position);
}

function snapshot(session) {
  return observe(session, () => ({
    status: session.status,
    turn: session.turns.length,
    current: session.players.findIndex((p) => p.isCurrentPlayer) + 1,
    buffering: !!session.getIsBufferingEvents(),
    players: session.players.map((p) => ({
      mana: p.remainingMana,
      maxMana: p.maximumMana,
      winner: !!p.isWinner,
      spellActive: !!p.signatureCardActive,
      spell: handCardView(p.getCurrentSignatureCard()),
      replaced: p.deck.numCardsReplacedThisTurn,
      hand: Array.from(p.deck.hand, (i) => handCardView(i == null ? null : session.cardsByIndex[i])),
      deck: p.deck.drawPile.map((i) => session.cardsByIndex[i].getId()),
    })),
    board: eventOrder(session).map((c) => boardCardView(session, c)),
  }));
}

module.exports = { snapshot, observe, ownerOf };
