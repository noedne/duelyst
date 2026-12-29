// What each action does when it executes. These only change state or queue more actions;
// timing belongs to the resolver.

import type { Action, ActionType, Card, Position, PlayerIndex } from './types.ts';
import type { Resolver } from './resolver.ts';
import {
  allTiles, availableMana, baseSpellOf, boardCards, cardAt, definitionOf, destructibleArtifacts, generalOf, has, isActive, manaCrystals, must, onBoard, statsOf, wornArtifacts,
  opponentOf,
} from './queries.ts';
import { damageOf } from './behaviour.ts';
import { BEHAVIOURS } from './modifiers.ts';
import { cast } from './spells.ts';
import { corners, freeTilesAround } from './spawning.ts';
import { arriveIn, detach, isBlocked, noticeDeck, placeOnBoard, readySpell, tileAt, unitStillAt } from './board.ts';
import { applyModifier, attach, moveModifier, parentOf, removeModifier, specOf, swapGenerals, unattach } from './lifecycle.ts';
import { announce, stopBuffering } from './events.ts';

/** These run at once, in the middle of whatever queued them. */
export const DEPTH_FIRST: ReadonlySet<ActionType> = new Set([
  'ApplyModifierAction', 'RemoveModifierAction', 'RevealHiddenCardAction', 'SwapGeneralAction',
]);

const targetOf = (r: Resolver, action: Action) => cardAt(r.state, must(action.target));
const sourceOf = (r: Resolver, action: Action) => cardAt(r.state, must(action.source));
const ownerOf = (card: Card) => must(card.owner);

const refresh = (card: Card) => Object.assign(card, { exhausted: false, movesMade: 0, attacksMade: 0 });

function dealDamage(r: Resolver, action: Action): void {
  action.damage = damageOf(r, action);
  if (action.target === null) return; // random damage with nobody to hit, or a spell for a general that can't be found
  const target = targetOf(r, action);
  if (!isActive(target)) return;
  if (statsOf(r.ctx, target).hp > 0) target.damage += action.damage;
  if (statsOf(r.ctx, target).hp <= 0) {
    r.submit({ type: 'DieAction', source: action.source === null ? null : sourceOf(r, action), target });
  }
}

/** Puts a card in a hand slot (the first free one by default). Burns it if there is none. */
function putInHand(r: Resolver, action: Action, card: Card, slot?: number): void {
  const { hand } = r.state.players[action.player];
  detach(r, card); // first, so a card drawn twice, as by two Nekomatas, can go back in the slot it was in
  const at = slot ?? hand.indexOf(null);
  if (at === -1) {
    vanish(r, action, card);
    noticeDeck(r, card);
    return;
  }
  hand[at] = card.index;
  arriveIn(r, card, 'hand');
}

function putInDeck(r: Resolver, card: Card, player: PlayerIndex): void {
  detach(r, card);
  r.state.players[player].deck.push(card.index);
  delete r.state.players[player].deckBefore;
  arriveIn(r, card, 'deck');
}

function remove(r: Resolver, action: Action): void {
  const card = targetOf(r, action);
  detach(r, card);
  card.removed = true;
  card.awaitingCleanup = action.index;
}

/**
 * Marks a card as gone without ever having been on the board. Nothing reaches it any more, so it keeps its abilities,
 * unless it was stolen from a deck that is out of date. Then its old owner's events have it cleaned up.
 */
function vanish(r: Resolver, action: Action, card: Card): void {
  Object.assign(card, { removed: true, location: 'void' });
  if (r.state.players.some(({ deckBefore }) => deckBefore?.cards.includes(card.index))) card.awaitingCleanup = action.index;
}

/** Takes a card out of a hand or deck, for good. */
function discard(r: Resolver, action: Action): void {
  const card = targetOf(r, action);
  detach(r, card);
  vanish(r, action, card);
  noticeDeck(r, card);
  // Its abilities stop, but without noticing: a Riddle thrown out of a hand leaves its curse behind for good.
  for (const modifier of card.modifiers) modifier.active = false;
}

/** The tile was chosen before execution. If it is no longer free, nothing happens. */
function teleport(r: Resolver, action: Action): void {
  const unit = sourceOf(r, action);
  const to = must(action.to);
  if (isActive(unit) && onBoard(r.ctx, to) && !isBlocked(r, to)) Object.assign(unit, to);
  else action.to = action.from;
}

function play(r: Resolver, action: Action): void {
  const card = targetOf(r, action);
  const at = must(action.to);
  r.state.putOnBoard.push({ card: card.index, player: action.player, type: action.type });
  if (isActive(card)) { // two abilities picked the same one
    // The second copies where the card was from when it was picked, and a card remembers that as where it is.
    if (action.option === 'fromDeck') card.misfiled = true;
    return;
  }
  if (card.kind === 'unit' && !action.type.endsWith('AsTransformAction')) r.state.unitsSummoned.push({ card: card.index, player: action.player });
  const landsOnOthers = action.type === 'PlayCardFromHandAction' && card.modifiers.some((m) => m.type === 'ModifierCustomSpawnOnOtherUnit');
  if (card.kind === 'unit' && isBlocked(r, at) && !landsOnOthers) { // something got there first
    detach(r, card); // lost, even if it came from a deck or a hand
    vanish(r, action, card);
    return;
  }
  if (card.kind === 'tile') {
    const old = tileAt(r, at);
    if (old) r.submit({ type: 'DieAction', source: card, target: old });
  }
  card.playedBy = action.index;
  card.playedIn = action.root ?? action.index;
  placeOnBoard(r, card, at, () => {
    if (card.kind === 'spell') cast(r, action, card);
    if (card.kind === 'artifact') equip(r, card);
  });
  if (card.kind === 'spell' || card.kind === 'artifact') { // these leave as soon as they have taken effect
    detach(r, card);
    card.removed = true;
    card.awaitingCleanup = action.index;
  }
}

// ---- Artifacts ----

/** Gives the general what the artifact grants. The oldest of too many artifacts is lost. */
export function equip(r: Resolver, card: Card): void {
  const definition = definitionOf(r.ctx, card.id);
  if (definition.kind !== 'artifact') return;
  const { maxArtifacts, artifactDurability } = r.ctx.rules;
  const general = generalOf(r.state, ownerOf(card));
  const worn = wornArtifacts(r.state, general);
  if (worn.length >= maxArtifacts) for (const modifier of worn[0]!) removeModifier(r, general, modifier);
  for (const spec of card.gives ?? definition.gives) {
    applyModifier(r, general, { ...spec, removable: false, durability: artifactDurability });
  }
}

export const EXECUTE: Record<ActionType, (r: Resolver, action: Action) => void> = {
  DrawStartingHandAction(r, action) {
    const player = r.state.players[action.player];
    player.hasStartingHand = true;
    const slots = action.slots ?? [];
    if (slots.length === 0) return;
    const returned = slots.map((slot) => cardAt(r.state, must(player.hand[slot])));
    const { mulliganCopies } = r.ctx.rules;
    const pool = mulliganCopies ? [...player.deck]
      : player.deck.filter((index) => !returned.some((card) => card.id === cardAt(r.state, index).id));
    if (returned.length > pool.length) {
      // Without copies, it still draws from these and the returned cards, and then keeps the hand.
      if (!mulliganCopies) slots.forEach((_, i) => r.nextInDeck(pool.length + returned.length - i));
      return;
    }
    const drawn = slots.map((slot) => ({ slot, index: must(pool.splice(r.nextInDeck(pool.length), 1)[0]) }));
    for (const card of returned) putInDeck(r, card, action.player);
    drawn.sort((a, b) => a.slot - b.slot);
    for (const { slot, index } of drawn) putInHand(r, action, cardAt(r.state, index), slot);
  },

  PlayCardFromHandAction(r, action) {
    if (targetOf(r, action).kind === 'unit') r.state.minionsPlayed.push({ card: must(action.target), player: action.player });
    if (action.playedAs !== undefined) {
      const original = cardAt(r.state, action.playedAs);
      detach(r, original);
      vanish(r, action, original);
    }
    play(r, action);
  },
  /** The spell has to become ready again before its next use. */
  PlaySignatureCardAction(r, action) {
    play(r, action);
    r.state.players[action.player].spellActive = false;
    r.submit({ type: 'GenerateSignatureCardAction', player: action.player });
  },
  GenerateSignatureCardAction(r, action) { readySpell(r, action.player, action.spell); },

  PlayCardAction: play,
  PlayCardSilentlyAction: play,
  CloneEntityAction: play,
  CloneEntityAsTransformAction: play,
  PlayCardAsTransformAction: play,

  /** Swaps in a card with a different name, if the deck has one. */
  ReplaceCardFromHandAction(r, action) {
    const player = r.state.players[action.player];
    const slot = must(action.slots?.[0]);
    const old = cardAt(r.state, must(player.hand[slot]));
    if (action.option !== 'forced') player.replacesMade += 1;
    const positions = player.deck.map((_, i) => i);
    let chosen = player.deck.length - 1;
    while (positions.length > 0) {
      const position = must(positions.splice(r.nextInDeck(positions.length), 1)[0]);
      if (cardAt(r.state, must(player.deck[position])).id !== old.id) { chosen = position; break; }
    }
    const card = cardAt(r.state, must(player.deck[chosen]));
    putInDeck(r, old, action.player); // even if it is still the other player's, as a card a trial gave back is
    putInHand(r, action, card, slot);
    action.target = card.index;
    action.replaced = old.index;
  },

  /** The next card, unless another was chosen beforehand. */
  DrawCardAction(r, action) {
    const { deck, hand } = r.state.players[action.player];
    const { overdrawBurns, trueFatigue, fatigueDamage, decksInOrder } = r.ctx.rules;
    if (!overdrawBurns && !hand.includes(null)) {
      action.to = null;
      action.target = null; // even if a card was chosen: it stays where it is
      return;
    }
    const index = action.target ?? deck[r.nextInDeck(deck.length)];
    if (index === undefined) {
      if (decksInOrder) return;
      const target = generalOf(r.state, action.player);
      r.submit(trueFatigue ? { type: 'HurtingDamageAction', player: action.player, target }
        : { type: 'DamageAction', player: action.player, target, amount: fatigueDamage });
      return;
    }
    action.target = index;
    const card = cardAt(r.state, index);
    card.owner = action.player;
    putInHand(r, action, card);
  },

  /** As a draw, but the card is lost, and an empty deck does no harm. */
  BurnCardAction(r, action) {
    const { deck } = r.state.players[action.player];
    const index = deck[r.nextInDeck(deck.length)];
    if (index === undefined) return;
    action.target = index;
    const card = cardAt(r.state, index);
    detach(r, card);
    vanish(r, action, card);
  },

  MoveAction(r, action) {
    const unit = sourceOf(r, action);
    Object.assign(unit, must(action.to));
    unit.movesMade += 1;
    // Extra moves and attacks come in pairs, so a second move uses up an attack.
    unit.attacksMade = Math.max(unit.attacksMade, unit.movesMade - 1);
  },

  AttackAction(r, action) {
    const attacker = sourceOf(r, action);
    dealDamage(r, action);
    if (!action.parent) {
      attacker.attacksMade += 1;
      attacker.movesMade = Math.max(attacker.movesMade, attacker.attacksMade); // no moving after attacking
    }
  },

  Action() {},

  ForcedAttackAction: dealDamage, // doesn't use up an attack
  DamageAction: dealDamage,
  DamageAsAttackAction: dealDamage,
  /** Each strikes the other for its Attack, the source first. */
  FightAction(r, action) {
    const [source, target] = [sourceOf(r, action), targetOf(r, action)];
    r.submit({ type: 'DamageAsAttackAction', player: ownerOf(source), source, target });
    r.submit({ type: 'DamageAsAttackAction', player: ownerOf(target), source: target, target: source });
  },
  RandomDamageAction: dealDamage,
  HurtingDamageAction: dealDamage,

  HealAction(r, action) {
    if (action.target === null) {
      action.healed = 0;
      return;
    }
    const unit = targetOf(r, action);
    const before = statsOf(r.ctx, unit).hp; // health stops at 0, so healing a corpse can come to nothing
    if (isActive(unit)) unit.damage = Math.max(0, unit.damage - must(action.amount));
    action.healed = statsOf(r.ctx, unit).hp - before;
    if (action.healed > 0) r.state.heals[action.player] += 1;
    if (action.healed > 0) r.state.healedThisTurn = true;
  },
  SetDamageAction(r, action) { targetOf(r, action).damage = must(action.amount); },
  KillAction(r, action) {
    if (action.target === null) return; // after random damage with nobody to hit
    r.submit({ type: 'DieAction', source: action.source === null ? null : sourceOf(r, action), target: targetOf(r, action) });
  },
  PutCardInHandAction(r, action) {
    const card = targetOf(r, action);
    // The original wrote down a stolen card's abilities when it queued this. One gained since is still there, but
    // only until the card next gains or loses another.
    for (const modifier of card.modifiers) if (action.newestThen !== undefined && modifier.index > action.newestThen) modifier.fleeting = true;
    putInHand(r, action, card);
  },
  PutCardInDeckAction(r, action) {
    const card = targetOf(r, action);
    putInDeck(r, card, ownerOf(card));
  },
  RemoveCardFromHandAction: discard,
  RemoveCardFromDeckAction(r, action) {
    // The original only marks a card leaving a deck as removed. One that goes on to a hand keeps its
    // abilities working on the way, so they don't start again.
    if (action.option !== 'changingHands') return discard(r, action);
    const card = targetOf(r, action);
    detach(r, card);
    card.removed = true;
  },

  RefreshArtifactChargesAction(r, action) {
    const { artifactDurability } = r.ctx.rules;
    for (const m of targetOf(r, action).modifiers) if (m.durability !== undefined) m.durability = artifactDurability;
  },
  RestoreChargeToAllArtifactsAction(r, action) {
    const { artifactDurability } = r.ctx.rules;
    for (const m of targetOf(r, action).modifiers) if (m.durability !== undefined && m.durability < artifactDurability) m.durability += 1;
  },
  RemoveRandomArtifactAction(r, action) {
    if (action.target === null) return;
    const general = targetOf(r, action);
    const worn = destructibleArtifacts(r.ctx, r.state, general);
    if (worn.length === 0) return;
    for (const modifier of [...worn[r.randomInt(worn.length)]!].reverse()) removeModifier(r, general, modifier);
  },
  RemoveArtifactsAction(r, action) {
    if (action.target === null) return;
    const general = targetOf(r, action);
    for (const modifier of general.modifiers.filter((m) => m.durability !== undefined).reverse()) removeModifier(r, general, modifier);
  },

  /** Another unit takes over from a fallen general, along with everything that acts on the player. */
  SwapGeneralAction(r, action) {
    const [old, heir] = [sourceOf(r, action), targetOf(r, action)];
    // (One of the heir's own gifts to its general would go instead. No unit has both yet.)
    const moving = old.modifiers.filter((m) => m.type.startsWith('PlayerModif')
      || parentOf(r, m)?.type === 'ModifierCardControlledPlayerModifiers');
    Object.assign(old, { general: false, wasGeneral: true });
    heir.general = true;
    heir.spell = baseSpellOf(r.ctx, old);
    const { receivers } = r.state.players[ownerOf(heir)];
    receivers.unshift(receivers.splice(receivers.indexOf(heir.index), 1)[0]!);
    for (const modifier of moving) moveModifier(r, modifier, old, heir);
  },

  DieAction: remove,
  RemoveAction: remove,

  RandomTeleportAction: teleport,
  TeleportAction: teleport,
  /** Where the units were when it was made, unless one of them had yet to arrive. */
  SwapUnitsAction(r, action) {
    const [source, target] = [sourceOf(r, action), targetOf(r, action)];
    let [to, from] = [must(action.to), must(action.from)];
    if (!onBoard(r.ctx, to) || !onBoard(r.ctx, from)) {
      [to, from] = [{ x: target.x, y: target.y }, { x: source.x, y: source.y }];
      Object.assign(action, { to, from });
    }
    if (!onBoard(r.ctx, to) || !onBoard(r.ctx, from)) return;
    Object.assign(source, to);
    Object.assign(target, from);
  },
  TeleportInFrontOfUnitAction(r, action) {
    const unit = cardAt(r.state, must(action.inFrontOf));
    action.to = { x: unit.x + (unit.owner === 0 ? 1 : -1), y: unit.y };
    teleport(r, action);
  },
  TeleportBehindUnitAction(r, action) {
    const unit = cardAt(r.state, must(action.behind));
    action.to = { x: unit.x + (unit.owner === 0 ? -1 : 1), y: unit.y };
    teleport(r, action);
  },

  SwapUnitAllegianceAction(r, action) {
    const unit = targetOf(r, action);
    unit.owner = opponentOf(unit.owner);
    unit.exhausted = true;
    if (has(unit, 'ModifierFirstBlood')) r.submit({ type: 'RefreshExhaustionAction', source: unit, target: unit });
    for (const modifier of [...unit.modifiers]) {
      BEHAVIOURS[modifier.type].ownerChanged?.(r, unit, modifier);
      swapGenerals(r, modifier);
      if (!BEHAVIOURS[modifier.type].hidden) continue;
      removeModifier(r, unit, modifier);
      applyModifier(r, unit, specOf(modifier));
    }
  },

  EndTurnAction(r) {
    r.state.turnEnded = true;
    r.state.turn += 1;
    r.state.turnsOf.push(r.state.current);
    r.state.players[r.state.current].replacesMade = 0;
    announce(r, 'endTurn');
  },

  StartTurnAction(r) {
    const { state, ctx } = r;
    state.healedThisTurn = false; // the original's turn starts here, so heals as it starts count
    if (state.extraTurn) state.extraTurn = false; // not deleted: see GameState
    else state.current = opponentOf(state.current);
    for (const card of boardCards(state)) refresh(card);
    const left = availableMana(state, opponentOf(state.current)); // after an extra turn, what they already had
    state.players.forEach((player, i) => {
      if (i === state.current) {
        // Player 2 starts with an extra mana, so nobody gains any on the first turn change.
        if (player.maxMana < ctx.rules.maxMana && state.turn > 1) player.maxMana += 1;
        player.mana = player.maxMana;
      } else {
        player.mana = Math.min(left, player.maxMana);
      }
    });
    announce(r, 'startTurn');
  },

  /** The final cards don't use it, but the original still has it. */
  TakeAnotherTurnAction(r) { r.state.extraTurn = true; },

  RefreshExhaustionAction(r, action) { refresh(targetOf(r, action)); },
  SetExhaustionAction(r, action) {
    refresh(targetOf(r, action));
    Object.assign(targetOf(r, action), action.exhaustion);
  },
  ApplyExhaustionAction(r, action) { targetOf(r, action).exhausted = true; },

  ActivateSignatureCardAction(r, action) { r.state.players[action.player].spellActive = true; },

  BonusManaAction(r, action) {
    const { owner } = targetOf(r, action);
    if (owner === null) return;
    const bonusMana = Math.min(action.amount ?? 1, r.ctx.rules.maxMana - availableMana(r.state, owner));
    applyModifier(r, generalOf(r.state, owner), { type: 'PlayerModifierManaModifier', bonusMana, durationEndTurn: 1 });
  },

  BonusManaCoreAction(r, action) {
    const player = r.state.players[action.player];
    if (manaCrystals(r.state, action.player) < r.ctx.rules.maxMana) player.maxMana += 1;
  },

  RemoveManaCoreAction(r, action) {
    const player = r.state.players[action.player];
    for (let i = 0; i < must(action.amount) && manaCrystals(r.state, action.player) > 0; i += 1) player.maxMana -= 1;
  },

  DrawToXCardsAction(r, action) {
    const held = r.state.players[action.player].hand.filter((i) => i !== null).length;
    for (let i = held; i < must(action.amount); i += 1) r.submit({ type: 'DrawCardAction', player: action.player });
  },

  ApplyModifierAction(r, action) {
    const modifier = must(action.modifier);
    modifier.appliedBy = action.index;
    attach(r, targetOf(r, action), modifier);
  },

  RemoveModifierAction(r, action) { unattach(r, targetOf(r, action), must(action.modifier)); },

  RevealHiddenCardAction() {}, // only tells the opponent's client what the card was
  EndFollowupAction(r) { stopBuffering(r); },
  StopBufferingEventsAction(r) { stopBuffering(r); },
  RollbackToSnapshotAction(r) { r.requestRollback(); },
};

/** Where a random teleport may land. */
function tilesFor(r: Resolver, action: Action): Position[] {
  if (action.around) return freeTilesAround(r, action.around);
  if (action.option === 'corners') return corners(r.ctx);
  if (action.option === 'oneStep') {
    const { x, y } = sourceOf(r, action);
    return allTiles(r.ctx).filter((t) => Math.abs(t.x - x) + Math.abs(t.y - y) <= 1);
  }
  const { columns } = r.ctx.rules.board;
  if (action.option === 'left') return allTiles(r.ctx).filter(({ x }) => x < Math.floor(columns / 2));
  if (action.option === 'right') return allTiles(r.ctx).filter(({ x }) => x >= Math.ceil(columns / 2));
  return allTiles(r.ctx);
}

/** Choices an action makes just before it executes, ahead of any modifier. */
export function prepare(r: Resolver, action: Action): void {
  if (action.type === 'RandomTeleportAction') {
    const free = tilesFor(r, action).filter((at) => !isBlocked(r, at));
    action.to = free.length > 0 ? free[r.randomInt(free.length)]! : action.from;
  }
  if (action.type === 'RandomDamageAction') {
    const { owner } = sourceOf(r, action);
    const enemies = allTiles(r.ctx).map((at) => unitStillAt(r, at)).filter((unit) => unit !== undefined)
      .filter((unit) => unit.owner !== owner && (!unit.general || action.option === 'generals'));
    const unit = enemies.length > 0 ? enemies[r.randomInt(enemies.length)]! : null;
    action.target = unit && unit.index;
    action.to = unit && { x: unit.x, y: unit.y };
  }
}
