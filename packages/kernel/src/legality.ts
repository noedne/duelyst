// One definition of what is legal, used for checking commands and for listing them.

import type { Card, Command, GameState, Position } from './types.ts';
import {
  allTiles, availableMana, bloodboundSpell, boardCards, canMove, canSummonAt, canTarget, cardAt, costOf, definitionOf, has,
  inReach, isHidden, isLocked, isReady, isStunned, isUncontrollable, mustAttackElsewhere, onBoard, pendingChoice, reachableTiles, replacesAllowed,
  samePlace, shrugsOff, statsOf, unitAt, type Context,
} from './queries.ts';

/** Why a unit can't move anywhere at all, whoever is asking. */
function whyHeld(ctx: Context, unit: Card): string | null {
  if (isStunned(unit)) return 'That unit is stunned';
  if (has(unit, 'ModifierProvoked')) return 'That unit is provoked';
  return canMove(ctx, unit) ? null : 'That unit cannot move';
}

/** Why a unit can't move to a tile, whoever is asking. */
export function whyCantMove(ctx: Context, state: GameState, unit: Card, to: Position): string | null {
  return whyHeld(ctx, unit) ?? whyOutOfRange(ctx, state, unit, to);
}

function whyOutOfRange(ctx: Context, state: GameState, unit: Card, to: Position): string | null {
  return reachableTiles(ctx, state, unit).some((p) => samePlace(p, to)) ? null : 'That tile is out of range';
}

/** A Battle Pet whose ability doesn't work, as when two Radiant Standards pick it, can be told what to do. */
const actsByItself = (unit: Card) => isUncontrollable(unit) && has(unit, 'ModifierBattlePet');

/** Why a unit can't attack another, apart from being too weak or too tired to. */
export function whyCantAttack(ctx: Context, state: GameState, unit: Card, target: Card, at: Position = target): string | null {
  if (isStunned(unit)) return 'That unit is stunned';
  if (!inReach(ctx, unit, at)) return 'That target is out of range';
  if (has(target, 'ModifierImmuneToAttacks')) return 'That unit cannot be attacked';
  if (target.damage === 0 && has(target, 'ModifierImmuneToAttackIfNotDamaged')) return 'That unit cannot be attacked while unhurt';
  if (has(target, 'ModifierImmuneToAttacksByMinions') && !unit.general) return 'That unit cannot be attacked by minions';
  if (target.general && has(unit, 'ModifierCannotAttackGeneral')) return 'That unit cannot attack generals';
  return mustAttackElsewhere(state, unit, target) ? 'That unit is provoked by something else' : null;
}

/** Why the current player can't move a unit anywhere at all. */
function whyMustStay(ctx: Context, state: GameState, unit: Card | undefined): string | null {
  if (!unit || unit.owner !== state.current) return 'Not your unit';
  if (actsByItself(unit)) return 'That unit acts by itself';
  if (isHidden(unit)) return 'That unit cannot move';
  return whyHeld(ctx, unit);
}

/** Magesworn: neither player can cast spells that cost so little. */
const tooCheapToCast = (ctx: Context, state: GameState, card: Card): boolean => boardCards(state).some((c) => (
  c.modifiers.some((m) => m.active && m.type === 'ModifierCannotCastSpellsByCost' && costOf(ctx, card) <= m.amount!)));

type CommandOf<T extends Command['type']> = Extract<Command, { type: T }>;
type TurnCommand = Exclude<Command['type'], 'mulligan'>;
type Choice = NonNullable<ReturnType<typeof pendingChoice>>;
type Checks = { [T in TurnCommand]: (ctx: Context, state: GameState, command: CommandOf<T>) => string | null };

/** What the current player may do when there is no choice to make. */
const CHECKS: Checks = {
  endTurn: () => null,

  spell(ctx, state, command) {
    const player = state.players[state.current];
    const spell = bloodboundSpell(ctx, state);
    if (!spell) return 'That general has no Bloodbound Spell';
    if (!player.spellActive) return 'Your Bloodbound Spell is not ready';
    if (costOf(ctx, spell.card) > availableMana(state, state.current)) return 'Not enough mana';
    if (tooCheapToCast(ctx, state, spell.card)) return 'That spell costs too little';
    if (boardCards(state).some((c) => c.owner !== state.current && has(c, 'ModifierEnemyCannotCastBBS'))) return 'An enemy prevents Bloodbound Spells';
    if (shrugsOff(ctx, state, spell.card.id, state.current, command.at)) return 'Immune to your spells';
    return canTarget(ctx, state, state.current, spell.definition.targets, command.at) ? null : 'Not a valid target';
  },

  followup: () => 'There is no choice to make',
  cancelFollowup: () => 'There is no choice to make',

  move(ctx, state, command) {
    const unit = unitAt(state, command.from);
    return whyMustStay(ctx, state, unit) ?? whyOutOfRange(ctx, state, unit!, command.to);
  },

  attack(ctx, state, command) {
    const unit = unitAt(state, command.from);
    const target = unitAt(state, command.to);
    if (!unit || unit.owner !== state.current) return 'Not your unit';
    // Two units can end up on one tile, as when two Freeblades swap with the same minion. The
    // original then lets either attack that tile, which finds the same unit both times.
    if (!target || isHidden(target) || (target === unit && !isShared(state, unit))) return 'Nothing to attack there';
    if (!ctx.rules.friendlyFire && target.owner === unit.owner) return 'That is your own unit';
    if (actsByItself(unit)) return 'That unit acts by itself';
    const { atk, reach } = statsOf(ctx, unit);
    if (isHidden(unit) || !isReady(ctx, unit) || atk <= 0 || reach <= 0) return 'That unit cannot attack';
    return whyCantAttack(ctx, state, unit, target);
  },

  play(ctx, state, command) {
    const index = state.players[state.current].hand[command.hand];
    if (index == null) return 'No card in that slot';
    const card = { ...cardAt(state, index), owner: state.current }; // see lookBack() in trials.ts: it can still count as the other player's
    const definition = definitionOf(ctx, card.id);
    if (definition.kind === 'tile') return 'Tiles cannot be played from hand';
    if (isLocked(state, card)) return 'Its trial is not over';
    if (costOf(ctx, card) > availableMana(state, state.current)) return 'Not enough mana';
    if (definition.kind === 'artifact') return onBoard(ctx, command.at) ? null : 'Not on the board';
    if (definition.kind === 'spell') {
      if (tooCheapToCast(ctx, state, card)) return 'That spell costs too little';
      if (shrugsOff(ctx, state, card.id, state.current, command.at)) return 'Immune to your spells';
      return canTarget(ctx, state, state.current, definition.targets, command.at)
        ? null : 'Not a valid target';
    }
    return canSummonAt(ctx, state, card, command.at) ? null : 'Cannot summon there';
  },

  replace(ctx, state, command) {
    const player = state.players[state.current];
    if (player.hand[command.hand] == null) return 'No card in that slot';
    if (has(cardAt(state, player.hand[command.hand]!), 'ModifierCannotBeReplaced')) return 'That card cannot be replaced';
    if (player.replacesMade >= replacesAllowed(ctx, state, state.current)) return 'No more replacing this turn';
    return player.deck.length > 0 ? null : 'Your deck is empty';
  },
};

/** Looks up the check for this kind of command, with the command typed to match. */
const check = <T extends TurnCommand>(type: T, ctx: Context, state: GameState, command: CommandOf<T>) => CHECKS[type](ctx, state, command);

function whyCantMulligan({ rules }: Context, state: GameState, command: CommandOf<'mulligan'>): string | null {
  const player = state.players[command.player - 1];
  if (!player) return 'No such player';
  if (state.status !== 'new') return 'The game has already started';
  if (player.hasStartingHand) return 'Already chose an opening hand';
  if (command.indices.length > rules.mulligans) return "Can't replace that many cards";
  if (new Set(command.indices).size !== command.indices.length) return 'Same card chosen twice';
  if (command.indices.some((i) => player.hand[i] == null)) return 'No card in that slot';
  return null;
}

/** While a card waits for its second target, only that target, cancelling or ending the turn will do. */
function whyCantChoose(ctx: Context, state: GameState, command: Command, choice: Choice): string | null {
  if (command.type === 'endTurn' || command.type === 'cancelFollowup') return null;
  if (command.type !== 'followup') return 'Choose a target for the card you just played';
  if (!canTarget(ctx, state, state.current, choice.followUp.targets, command.at, choice.card)) return 'Not a valid target';
  let root = choice.card;
  while (root.followUpOf !== undefined) root = cardAt(state, root.followUpOf);
  return root.kind === 'spell' && shrugsOff(ctx, state, choice.followUp.spell, state.current, command.at) ? 'Immune to your spells' : null;
}

/** Why a command can't be played right now, or null if it can. */
export function whyIllegal(ctx: Context, state: GameState, command: Command): string | null {
  if (state.status === 'over') return 'The game is over';
  if (command.type === 'mulligan') return whyCantMulligan(ctx, state, command);
  if (state.status !== 'active') return 'The game has not started';
  const choice = pendingChoice(state);
  if (choice) return whyCantChoose(ctx, state, command, choice);
  // Commands can come from outside as JSON, so the type may be anything.
  return Object.hasOwn(CHECKS, command.type) ? check(command.type, ctx, state, command) : 'Unknown command';
}

/** Where the current player can move the unit on this tile. Asking about each tile in turn is slow: each time looks at all of them. */
export function movesFrom(ctx: Context, state: GameState, from: Position): Position[] {
  const unit = unitAt(state, from);
  return whyMustStay(ctx, state, unit) ? [] : reachableTiles(ctx, state, unit!);
}

/**
 * Every legal command for the current player. Opening hands are chosen separately.
 * What could never be legal is left out before checking the rest, because checking is what takes the time.
 */
export function legalCommands(ctx: Context, state: GameState): Command[] {
  if (state.status !== 'active') return [];
  const tiles = allTiles(ctx);
  if (pendingChoice(state)) {
    const choices: Command[] = [{ type: 'endTurn' }, { type: 'cancelFollowup' }, ...tiles.map((at): Command => ({ type: 'followup', at }))];
    return choices.filter((c) => whyIllegal(ctx, state, c) === null);
  }
  const candidates: Command[] = [{ type: 'endTurn' }];
  for (const at of tiles) candidates.push({ type: 'spell', at });
  for (const unit of boardCards(state).filter((c) => c.kind === 'unit' && c.owner === state.current)) {
    const from = { x: unit.x, y: unit.y };
    if (isReady(ctx, unit)) {
      const moves = movesFrom(ctx, state, from);
      for (const to of tiles) {
        if (moves.some((p) => samePlace(p, to))) candidates.push({ type: 'move', from, to });
        if (unitAt(state, to)) candidates.push({ type: 'attack', from, to });
      }
    }
  }
  const mana = availableMana(state, state.current);
  state.players[state.current].hand.forEach((index, hand) => {
    if (index == null) return;
    candidates.push({ type: 'replace', hand });
    if (costOf(ctx, cardAt(state, index)) > mana) return;
    for (const at of tiles) candidates.push({ type: 'play', hand, at });
  });
  // Units sharing a tile have the same commands, listed once.
  const seen = new Set<string>();
  return candidates.filter((c) => {
    const key = JSON.stringify(c);
    if (seen.has(key)) return false;
    seen.add(key);
    return c.type === 'move' || whyIllegal(ctx, state, c) === null; // moves were worked out above
  });
}

const isShared = (state: GameState, unit: Card) => boardCards(state).some((c) => c.kind === 'unit' && c !== unit && samePlace(c, unit));
