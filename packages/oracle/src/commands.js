// Plain-data player commands, and the bridge from them to the engine's actions.
// The engine's own validators decide what is legal; nothing is re-implemented here.
//
//   { type: 'mulligan', player, indices }   { type: 'move' | 'attack', from, to }
//   { type: 'play', hand, at }              { type: 'spell', at }      (bloodbound spell)
//   { type: 'followup', at }                { type: 'cancelFollowup' }
//   { type: 'replace', hand }               { type: 'endTurn' }

/**
 * @typedef {import('./original').Session} Session
 * @typedef {import('./original').Action} Action
 * @typedef {import('./original').Position} Position
 * @typedef {import('./views').Command} Command
 */

/**
 * @param {Position} at
 * @returns {Position}
 */
const xy = ({ x, y }) => ({ x, y });

/** @param {Session} session */
function pendingFollowup(session) {
  const card = session.getValidatorFollowup().getCardWaitingForFollowups();
  return card ? card.getCurrentFollowupCard() : null;
}

/**
 * The engine's action for a command, or a falsy value if there is nothing to act on.
 * @param {Session} session
 * @param {Command} cmd
 * @returns {Action | null | undefined | false}
 */
function toAction(session, cmd) {
  const board = session.getBoard();
  const player = session.getCurrentPlayer();
  switch (cmd.type) {
    case 'mulligan':
      return session.players[cmd.player === 1 ? 0 : 1].actionDrawStartingHand(cmd.indices);
    case 'move': {
      const unit = board.getUnitAtPosition(cmd.from);
      return unit && unit.actionMove(xy(cmd.to));
    }
    case 'attack': {
      const unit = board.getUnitAtPosition(cmd.from);
      const target = board.getUnitAtPosition(cmd.to);
      return unit && target && unit.actionAttack(target);
    }
    case 'play': return player.actionPlayCardFromHand(cmd.hand, cmd.at.x, cmd.at.y);
    case 'spell': return player.actionPlaySignatureCard(cmd.at.x, cmd.at.y);
    case 'followup': {
      const card = pendingFollowup(session);
      return card && player.actionPlayFollowup(card, cmd.at.x, cmd.at.y);
    }
    case 'cancelFollowup': return session.actionRollbackSnapshot();
    case 'replace': return player.actionReplaceCardFromHand(cmd.hand);
    case 'endTurn': return session.actionEndTurn();
    default: throw new Error(`Unknown command: ${/** @type {{ type: string }} */ (cmd).type}`);
  }
}

/**
 * @param {Session} session
 * @param {Command} cmd
 */
function isLegal(session, cmd) {
  const action = toAction(session, cmd);
  if (!action) return false;
  session.validateAction(action, false);
  return !!action.getIsValid();
}

/**
 * Every legal command for the current player (mulligans are handled separately).
 * @param {Session} session
 * @returns {Command[]}
 */
function legalCommands(session) {
  if (!session.isActive()) return [];
  const followup = pendingFollowup(session);
  if (followup) {
    /** @type {Command[]} */
    const choices = [
      ...followup.getValidTargetPositions().map((p) => (/** @type {const} */ ({ type: 'followup', at: xy(p) }))),
      { type: 'cancelFollowup' },
      { type: 'endTurn' },
    ];
    return choices.filter((c) => isLegal(session, c));
  }

  /** @type {Command[]} */
  const out = [];
  const seen = new Set(); // the engine can list a tile twice, once for its unit and once for its tile card
  /** @param {Command} cmd */
  const add = (cmd) => {
    const key = JSON.stringify(cmd);
    if (!seen.has(key) && isLegal(session, cmd)) out.push(cmd);
    seen.add(key);
  };
  const player = session.getCurrentPlayer();
  const board = session.getBoard();
  const units = board.getUnits();

  for (const unit of units.filter((u) => u.getOwner() === player)) {
    const from = xy(unit.getPosition());
    // Asking about every tile is slow, so skip what the engine's own validator is sure to refuse.
    if (unit.getCanMove()) {
      const ends = unit.getMovementRange().getValidPositions(board, unit).map((path) => /** @type {Position} */ (path.at(-1)));
      const inRange = new Set(ends.map((end) => `${end.x},${end.y}`));
      for (const to of board.getPositions()) if (inRange.has(`${to.x},${to.y}`)) add({ type: 'move', from, to });
    }
    // The original would also let it attack itself. The engine leaves that out on purpose: see docs/oddities.md.
    if (unit.getCanAttack()) for (const target of units) {
      if (target !== unit) add({ type: 'attack', from, to: xy(target.getPosition()) });
    }
  }
  player.getDeck().getCardsInHand().forEach((card, hand) => {
    if (!card) return;
    // A trial that looks back can leave a held card with the other player, until its holder tries to play it.
    if (card.getOwnerId() !== player.getPlayerId()) {
      card.setOwnerId(player.getPlayerId());
      card.flushCachedValidTargetPositions();
    }
    if (card.getManaCost() <= player.getRemainingMana()) {
      for (const at of card.getValidTargetPositions()) add({ type: 'play', hand, at: xy(at) });
    }
    add({ type: 'replace', hand });
  });
  const spell = player.getCurrentSignatureCard();
  if (spell && player.getIsSignatureCardActive()) {
    for (const at of spell.getValidTargetPositions()) add({ type: 'spell', at: xy(at) });
  }
  add({ type: 'endTurn' });
  return out;
}

module.exports = { toAction, legalCommands, pendingFollowup };
