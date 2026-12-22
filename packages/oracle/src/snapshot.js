// Turns a live engine session into plain, ID-free JSON.
//
// Reading through the engine's getters fills its caches, which can change later
// results. (Vale Ascension, for example, keeps the list of dead units from the first
// time anyone asks whether it is playable.) So observe() saves every object's private
// fields first and puts them back afterwards: looking must never change the game.

const { SDK } = require('./sdk');

/**
 * @typedef {import('./original').Session} Session
 * @typedef {import('./original').Card} Card
 * @typedef {import('./original').Modifier} Modifier
 * @typedef {import('./views').ModifierView} ModifierView
 * @typedef {import('./views').CardView} CardView
 * @typedef {import('./views').HeldView} HeldView
 * @typedef {import('./views').StateView} StateView
 */

const { CardType } = SDK;

/**
 * @template {{ _private: Record<string, unknown> } | null} T
 * @param {T} o
 * @returns {o is NonNullable<T>}
 */
const hasPrivate = (o) => !!o && !!o._private;

/**
 * @param {Modifier | null} m
 * @returns {m is Modifier}
 */
const isModifier = (m) => !!m;

/** @param {unknown} v */
const isPlain = (v) => v !== null && typeof v === 'object'
  && (Array.isArray(v) || Object.getPrototypeOf(v) === Object.prototype);

/**
 * Runs a read-only function against the session and undoes any caching it caused.
 * @template T
 * @param {Session} session
 * @param {() => T} read
 * @returns {T}
 */
function observe(session, read) {
  const objects = [session, session.board, ...session.players,
    ...session.players.map((p) => p.deck),
    ...Object.values(session.cardsByIndex),
    // Removed modifiers take no part in anything, and by the end of a game they are most of them.
    ...Object.values(session.modifiersByIndex).filter((m) => m && !m.isRemoved)].filter(hasPrivate);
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
  // The owner of a card isn't private, but playing a card from a hand sets it, and so does asking whether one could.
  const owners = Object.values(session.cardsByIndex).map((card) => ({ card, owner: card.ownerId }));
  try {
    return read();
  } finally {
    for (const { card, owner } of owners) card.ownerId = owner;
    objects.forEach((o, i) => { o._private = /** @type {Record<string, unknown>} */ (originals[i]); });
  }
}

/**
 * @param {Session} session
 * @param {string | null} ownerId
 * @returns {1 | 2 | null}
 */
const ownerOf = (session, ownerId) => {
  const i = session.players.findIndex((p) => p.getPlayerId() === ownerId);
  return i === -1 ? null : i === 0 ? 1 : 2; // or null for neutral cards, such as mana tiles
};

/**
 * @param {Modifier} m
 * @returns {ModifierView}
 */
function modifierView(m) {
  const p = m._private;
  /** @type {ModifierView} */
  const out = { type: m.type, active: !!p.cachedIsActive };
  if (m.attributeBuffs) out.buffs = { ...m.attributeBuffs };
  for (const key of /** @type {const} */ (['attributeBuffsAbsolute', 'attributeBuffsRebased', 'attributeBuffsFixed'])) {
    const attributes = m[key];
    if (attributes && attributes.length) out[key] = attributes.slice();
  }
  if (m.maxDurability > 0) out.durability = m.durability;
  if (m.type === 'ModifierAbsorbDamage') out.canAbsorb = m.canAbsorb;
  if (m.intensifyLevel !== undefined) out.level = m.intensifyLevel;
  if (m.type.startsWith('ModifierQuestStatus')) out.trial = trialView(m);
  if (m.durationEndTurn > 0) out.endTurnsLeft = m.durationEndTurn - (m.numEndTurnsElapsed || 0);
  if (m.durationStartTurn > 0) out.startTurnsLeft = m.durationStartTurn - (m.numStartTurnsElapsed || 0);
  if (m.type === 'PlayerModifierManaModifier') out.bonusMana = m.bonusMana;
  if (m.getIsManagedByAura()) out.fromAura = true;
  return out;
}

/**
 * How far a Mythron's trial is. Two of them have only a text. The one that counts mana costs is left without its
 * count: the label holds the trial's own list, so while it is being replaced it already shows the next count.
 * @param {Modifier} m
 */
function trialView(m) {
  if (m.questCompleted === undefined) return { completed: /quest_completed/.test(m.appliedDescription ?? '') };
  const count = m.numMinionsSummoned ?? m.deathSpellActionCount ?? m.numBuffSpells ?? m.numTokensFound;
  return { completed: m.questCompleted, ...(count === undefined ? {} : { count }) };
}

/** @type {Record<number, CardView['kind']>} */
const KINDS = { [CardType.Tile]: 'tile', [CardType.Unit]: 'unit', [CardType.Spell]: 'spell', [CardType.Artifact]: 'artifact' };

/**
 * @param {Session} session
 * @param {Card & { position: import('./original').Position }} card
 * @returns {CardView}
 */
function boardCardView(session, card) {
  /** @type {CardView} */
  const out = {
    id: card.getBaseCardId(),
    kind: KINDS[card.getType()] ?? 'other',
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
  const modifiers = card.getModifiers().filter(isModifier).map(modifierView);
  if (modifiers.length) out.modifiers = modifiers;
  return out;
}

/**
 * @param {Card | null | undefined} card
 * @returns {HeldView | null}
 */
function handCardView(card) {
  if (!card) return null;
  const modifiers = card.getModifiers().filter(isModifier).map(modifierView);
  return { id: card.getBaseCardId(), cost: card.getManaCost(), ...(modifiers.length ? { modifiers } : {}) };
}

/**
 * Board cards in the order the engine delivers events to them (per owner), because
 * that order decides which simultaneous trigger fires first.
 * @param {Session} session
 */
function eventOrder(session) {
  const onBoard = new Set(session.board.cardIndices.map((i) => session.cardsByIndex[i]));
  const ordered = [
    ...session.players[0]._private.eventReceivingCardsOnBoard,
    ...session.players[1]._private.eventReceivingCardsOnBoard,
    ...session._private.eventReceivingCardsOnBoard,
  ].filter((c) => onBoard.has(c));
  return [...new Set([...ordered, ...onBoard])]
    .filter(/** @returns {c is Card & { position: import('./original').Position }} */ (c) => !!c && !!c.position);
}

/**
 * @param {Session} session
 * @returns {StateView}
 */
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
      deck: p.deck.drawPile.map((i) => /** @type {Card} */ (session.cardsByIndex[i]).getBaseCardId()),
    })),
    board: eventOrder(session).map((c) => boardCardView(session, c)),
  }));
}

module.exports = { snapshot, observe, ownerOf };
