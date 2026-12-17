// What each action does when it executes. These only change state or queue more actions;
// timing belongs to the resolver.

import type { Action, ActionType, Card } from './types.ts';
import type { Resolver } from './resolver.ts';
import {
  allTiles, availableMana, boardCards, cardAt, definitionOf, generalOf, has, isActive, must, onBoard, spellOf, statsOf, wornArtifacts,
} from './queries.ts';
import { damageOf } from './behaviour.ts';
import { BEHAVIOURS } from './modifiers.ts';
import { cast } from './spells.ts';
import { corners } from './spawning.ts';

/** These run at once, in the middle of whatever queued them. */
export const DEPTH_FIRST: ReadonlySet<ActionType> = new Set([
  'ApplyModifierAction', 'RemoveModifierAction', 'RevealHiddenCardAction', 'SwapGeneralAction',
]);

/** These put a card on the board. */
export const PLAYS: ReadonlySet<ActionType> = new Set([
  'PlayCardFromHandAction', 'PlaySignatureCardAction', 'PlayCardAction', 'PlayCardSilentlyAction', 'CloneEntityAction',
  'CloneEntityAsTransformAction', 'PlayCardAsTransformAction',
]);

const targetOf = (r: Resolver, action: Action) => cardAt(r.state, must(action.target));
const sourceOf = (r: Resolver, action: Action) => cardAt(r.state, must(action.source));
const ownerOf = (card: Card) => must(card.owner);

const refresh = (card: Card) => Object.assign(card, { exhausted: false, movesMade: 0, attacksMade: 0 });

function dealDamage(r: Resolver, action: Action): void {
  action.damage = damageOf(r, action);
  if (action.target === null) return; // random damage with nobody to hit
  const target = targetOf(r, action);
  if (!isActive(target)) return;
  if (statsOf(r.ctx, target).hp > 0) target.damage += action.damage;
  if (statsOf(r.ctx, target).hp <= 0) {
    r.submit({ type: 'DieAction', source: action.source === null ? null : sourceOf(r, action), target });
  }
}

/** Puts a card in a hand slot (the first free one by default). Burns it if there is none. */
function putInHand(r: Resolver, card: Card, slot?: number): void {
  const { hand } = r.state.players[ownerOf(card)];
  const at = slot ?? hand.findIndex((i) => i === null);
  r.detach(card);
  if (at === -1) {
    card.removed = true;
    return;
  }
  hand[at] = card.index;
  card.location = 'hand';
  card.removed = false;
  r.arrive(card);
}

function putInDeck(r: Resolver, card: Card): void {
  r.detach(card);
  card.location = 'deck';
  card.removed = false;
  r.state.players[ownerOf(card)].deck.push(card.index);
  r.arrive(card);
}

function remove(r: Resolver, action: Action): void {
  const card = targetOf(r, action);
  r.detach(card);
  card.removed = true;
  card.awaitingCleanup = action.index;
}

/** The tile was chosen before execution. If it is no longer free, nothing happens. */
function teleport(r: Resolver, action: Action): void {
  const unit = sourceOf(r, action);
  const to = must(action.to);
  if (isActive(unit) && onBoard(r.ctx, to) && !r.isBlocked(to)) Object.assign(unit, to);
  else action.to = action.from;
}

function play(r: Resolver, action: Action): void {
  const card = targetOf(r, action);
  const at = must(action.to);
  if (isActive(card)) return; // two abilities picked the same one
  if (card.kind === 'unit' && r.isBlocked(at)) { // something got there first
    r.detach(card); // lost, even if it came from a deck or a hand
    Object.assign(card, { removed: true, location: 'void' });
    return;
  }
  if (card.kind === 'tile') {
    const old = r.tileAt(at);
    if (old) r.submit({ type: 'DieAction', source: card, target: old });
  }
  card.summoned = action.type !== 'PlayCardAsTransformAction' && action.type !== 'CloneEntityAsTransformAction';
  card.playedBy = action.index;
  r.placeOnBoard(card, at, () => {
    if (card.kind === 'spell') cast(r, action, card);
    if (card.kind === 'artifact') equip(r, card);
  });
  if (card.kind === 'spell' || card.kind === 'artifact') { // these leave as soon as they have taken effect
    r.detach(card);
    card.removed = true;
    card.awaitingCleanup = action.index;
  }
}

// ---- Artifacts ----

/** Gives the general what the artifact grants. The oldest of too many artifacts is lost. */
function equip(r: Resolver, card: Card): void {
  const definition = definitionOf(r.ctx, card.id);
  if (definition.kind !== 'artifact') return;
  const { maxArtifacts, artifactDurability } = r.ctx.rules;
  const general = generalOf(r.state, ownerOf(card));
  const worn = wornArtifacts(r.state, general);
  if (worn.length >= maxArtifacts) for (const modifier of worn[0]!) r.removeModifier(general, modifier);
  for (const spec of definition.gives) {
    r.applyModifier(general, { ...spec, removable: false, durability: artifactDurability });
  }
}

export const EXECUTE: Record<ActionType, (r: Resolver, action: Action) => void> = {
  DrawStartingHandAction(r, action) {
    const player = r.state.players[action.player];
    player.hasStartingHand = true;
    const slots = action.slots ?? [];
    if (slots.length === 0) return;
    const returned = slots.map((slot) => cardAt(r.state, must(player.hand[slot])));
    const pool = [...player.deck];
    if (returned.length > pool.length) return;
    const drawn = slots.map((slot) => ({ slot, index: must(pool.splice(r.randomInt(pool.length), 1)[0]) }));
    for (const card of returned) putInDeck(r, card);
    drawn.sort((a, b) => a.slot - b.slot);
    for (const { slot, index } of drawn) putInHand(r, cardAt(r.state, index), slot);
  },

  PlayCardFromHandAction(r, action) {
    if (action.playedAs !== undefined) {
      const original = cardAt(r.state, action.playedAs);
      r.detach(original);
      Object.assign(original, { removed: true, location: 'void' });
    }
    play(r, action);
  },
  /** The spell has to become ready again before its next use. */
  PlaySignatureCardAction(r, action) {
    play(r, action);
    r.state.players[action.player].spellActive = false;
    r.submit({ type: 'GenerateSignatureCardAction', player: action.player });
  },
  GenerateSignatureCardAction(r, action) { r.readySpell(action.player); },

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
    player.replacesMade += 1;
    const positions = player.deck.map((_, i) => i);
    let chosen = player.deck.length - 1;
    while (positions.length > 0) {
      const position = must(positions.splice(r.randomInt(positions.length), 1)[0]);
      if (cardAt(r.state, must(player.deck[position])).id !== old.id) { chosen = position; break; }
    }
    const card = cardAt(r.state, must(player.deck[chosen]));
    putInDeck(r, old);
    putInHand(r, card, slot);
    action.target = card.index;
    action.replaced = old.index;
  },

  /** A random card, unless it was chosen beforehand. */
  DrawCardAction(r, action) {
    const { deck } = r.state.players[action.player];
    const index = action.target ?? deck[r.randomInt(deck.length)];
    if (index === undefined) {
      r.submit({ type: 'HurtingDamageAction', player: action.player, target: generalOf(r.state, action.player) });
      return;
    }
    action.target = index;
    const card = cardAt(r.state, index);
    card.owner = action.player;
    putInHand(r, card);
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

  DamageAction: dealDamage,
  RandomDamageAction: dealDamage,
  HurtingDamageAction: dealDamage,

  HealAction(r, action) {
    const unit = targetOf(r, action);
    const before = statsOf(r.ctx, unit).hp; // health stops at 0, so healing a corpse can come to nothing
    if (isActive(unit)) unit.damage = Math.max(0, unit.damage - must(action.amount));
    action.healed = statsOf(r.ctx, unit).hp - before;
    if (action.healed > 0) r.state.heals[action.player] += 1;
  },
  KillAction(r, action) {
    if (action.target === null) return; // after random damage with nobody to hit
    r.submit({ type: 'DieAction', source: action.source === null ? null : sourceOf(r, action), target: targetOf(r, action) });
  },
  PutCardInHandAction(r, action) { putInHand(r, targetOf(r, action)); },

  RefreshArtifactChargesAction(r, action) {
    const { artifactDurability } = r.ctx.rules;
    for (const m of targetOf(r, action).modifiers) if (m.durability !== undefined) m.durability = artifactDurability;
  },
  RemoveRandomArtifactAction(r, action) {
    const general = targetOf(r, action);
    const worn = wornArtifacts(r.state, general);
    if (worn.length === 0) return;
    for (const modifier of [...worn[r.randomInt(worn.length)]!].reverse()) r.removeModifier(general, modifier);
  },
  RemoveArtifactsAction(r, action) {
    const general = targetOf(r, action);
    for (const modifier of general.modifiers.filter((m) => m.durability !== undefined).reverse()) r.removeModifier(general, modifier);
  },

  /** Another unit takes over from a fallen general, along with everything that acts on the player. */
  SwapGeneralAction(r, action) {
    const [old, heir] = [sourceOf(r, action), targetOf(r, action)];
    // (One of the heir's own gifts to its general would go instead. No unit has both yet.)
    const moving = old.modifiers.filter((m) => m.type.startsWith('PlayerModif')
      || r.parentOf(m)?.type === 'ModifierCardControlledPlayerModifiers');
    Object.assign(old, { general: false, wasGeneral: true });
    heir.general = true;
    heir.spell = spellOf(r.ctx, old);
    const { receivers } = r.state.players[ownerOf(heir)];
    receivers.unshift(receivers.splice(receivers.indexOf(heir.index), 1)[0]!);
    for (const modifier of moving) r.moveModifier(modifier, old, heir);
  },

  DieAction: remove,
  RemoveAction: remove,

  RandomTeleportAction: teleport,
  TeleportAction: teleport,
  SwapUnitsAction(r, action) {
    Object.assign(sourceOf(r, action), must(action.to));
    Object.assign(targetOf(r, action), must(action.from));
  },
  TeleportInFrontOfUnitAction(r, action) {
    const unit = cardAt(r.state, must(action.inFrontOf));
    action.to = { x: unit.x + (unit.owner === 0 ? 1 : -1), y: unit.y };
    teleport(r, action);
  },

  SwapUnitAllegianceAction(r, action) {
    const unit = targetOf(r, action);
    unit.owner = unit.owner === 0 ? 1 : 0;
    unit.exhausted = true;
    if (has(unit, 'ModifierFirstBlood')) r.submit({ type: 'RefreshExhaustionAction', source: unit, target: unit });
    for (const modifier of [...unit.modifiers]) {
      BEHAVIOURS[modifier.type].ownerChanged?.(r, unit, modifier);
      r.swapGenerals(modifier);
      if (!BEHAVIOURS[modifier.type].hidden) continue;
      r.removeModifier(unit, modifier);
      r.applyModifier(unit, r.specOf(modifier));
    }
  },

  EndTurnAction(r) {
    r.state.turnEnded = true;
    r.state.turn += 1;
    r.state.players[r.state.current].replacesMade = 0;
    r.announce('endTurn');
  },

  StartTurnAction(r) {
    const { state, ctx } = r;
    state.current = state.current === 0 ? 1 : 0;
    for (const card of boardCards(state)) refresh(card);
    const left = availableMana(state, state.current === 0 ? 1 : 0);
    state.players.forEach((player, i) => {
      if (i === state.current) {
        // Player 2 starts with an extra mana, so nobody gains any on the first turn change.
        if (player.maxMana < ctx.rules.maxMana && state.turn > 1) player.maxMana += 1;
        player.mana = player.maxMana;
      } else {
        player.mana = Math.min(left, player.maxMana);
      }
    });
    r.announce('startTurn');
  },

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
    const bonusMana = Math.min(1, r.ctx.rules.maxMana - availableMana(r.state, owner));
    r.applyModifier(generalOf(r.state, owner), { type: 'PlayerModifierManaModifier', bonusMana, durationEndTurn: 1 });
  },

  BonusManaCoreAction(r, action) {
    const player = r.state.players[action.player];
    if (player.maxMana < r.ctx.rules.maxMana) player.maxMana += 1;
  },

  DrawToXCardsAction(r, action) {
    const held = r.state.players[action.player].hand.filter((i) => i !== null).length;
    for (let i = held; i < must(action.amount); i += 1) r.submit({ type: 'DrawCardAction', player: action.player });
  },

  ApplyModifierAction(r, action) {
    const modifier = must(action.modifier);
    modifier.appliedBy = action.index;
    r.attach(targetOf(r, action), modifier);
  },

  RemoveModifierAction(r, action) { r.unattach(targetOf(r, action), must(action.modifier)); },

  RevealHiddenCardAction() {}, // only tells the opponent's client what the card was
  EndFollowupAction(r) { r.stopBuffering(); },
  StopBufferingEventsAction(r) { r.stopBuffering(); },
  RollbackToSnapshotAction(r) { r.requestRollback(); },
};

/** Choices an action makes just before it executes, ahead of any modifier. */
export function prepare(r: Resolver, action: Action): void {
  if (action.type === 'RandomTeleportAction') {
    const free = (action.option === 'corners' ? corners(r.ctx) : allTiles(r.ctx)).filter((at) => !r.isBlocked(at));
    action.to = free.length > 0 ? free[r.randomInt(free.length)]! : action.from;
  }
  if (action.type === 'RandomDamageAction') {
    const { owner } = sourceOf(r, action);
    const enemies = allTiles(r.ctx).map((at) => r.unitAt(at)).filter((unit) => unit !== undefined)
      .filter((unit) => unit.owner !== owner && (!unit.general || action.option === 'generals'));
    const unit = enemies.length > 0 ? enemies[r.randomInt(enemies.length)]! : null;
    action.target = unit && unit.index;
    action.to = unit && { x: unit.x, y: unit.y };
  }
}
