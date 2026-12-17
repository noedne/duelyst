// What each action does when it executes. These only change state or queue more actions;
// timing belongs to the resolver.

import type { Action, ActionType, Card, Casting, Effect, ModifierSpec, PlayerIndex, Position, When } from './types.ts';
import type { Resolver } from './resolver.ts';
import {
  allTiles, availableMana, blockAround, boardCards, EGG, inFrontOf, isAdjacent, raceOf, type Context, cardAt, definitionOf, fallenMinions, generalOf, has, isActive, matches, onBoard,
  samePlace, spellOf, squareFrom, statsOf, wornArtifacts,
} from './queries.ts';
import { damageOf } from './behaviour.ts';
import { BEHAVIOURS, hatch } from './modifiers.ts';
import { corners, freeTilesAround, pickFromDeck, pickSome } from './spawning.ts';

/** These run at once, in the middle of whatever queued them. */
export const DEPTH_FIRST: ReadonlySet<ActionType> = new Set([
  'ApplyModifierAction', 'RemoveModifierAction', 'RevealHiddenCardAction', 'SwapGeneralAction',
]);

/** These put a card on the board. */
export const PLAYS: ReadonlySet<ActionType> = new Set([
  'PlayCardFromHandAction', 'PlaySignatureCardAction', 'PlayCardAction', 'PlayCardSilentlyAction', 'CloneEntityAction',
  'CloneEntityAsTransformAction', 'PlayCardAsTransformAction',
]);

const must = <T>(value: T | null | undefined): T => {
  if (value == null) throw new Error('Action is missing something it needs');
  return value;
};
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

// ---- Spells ----

function affectedTiles(r: Resolver, { player }: Action, { targets, area }: Casting, at: Position): Position[] {
  const { state, ctx } = r;
  const place = ({ x, y }: Position) => ({ x, y });
  if (area === undefined) {
    if (typeof targets === 'string' || !('side' in targets) || 'empty' in targets) return [at];
    const unit = r.unitAt(at);
    return unit && matches(ctx, unit, targets, player) ? [at] : [];
  }
  if (typeof area === 'object' && 'units' in area) {
    const within = area.square ? squareFrom(ctx, at) ?? [] : allTiles(ctx);
    const generals = r.units().filter((unit) => unit.general);
    const { half, awayFromGenerals, byTile } = area;
    const units = r.units().filter((unit) => matches(ctx, unit, area.units, player) && within.some((t) => samePlace(t, unit))
      && (!half || isOnHalf(ctx, unit, half === 'mine' ? player : player === 0 ? 1 : 0))
      && (!awayFromGenerals || !generals.some((general) => isAdjacent(general, unit))));
    return byTile ? allTiles(ctx).filter((t) => units.some((unit) => samePlace(t, unit))) : units.map(place);
  }
  const general = generalOf(state, player);
  switch (area) {
    case 'nowhere': return [];
    case 'square': return squareFrom(ctx, at) ?? [];
    case 'middle': return blockAround(ctx, at) ?? [];
    case 'bothGenerals': return [place(generalOf(state, player === 0 ? 1 : 0)), place(general)];
    case 'ownGeneral': return [place(general)];
    case 'enemyGeneral': return [place(generalOf(state, player === 0 ? 1 : 0))];
    case 'inFrontOfGeneral': {
      const front = { x: general.x + (player === 0 ? 1 : -1), y: general.y };
      return onBoard(ctx, front) ? [front] : [];
    }
    case 'inFrontOfEnemies': {
      const step = player === 0 ? -1 : 1;
      return r.units().filter((unit) => unit.owner !== player).map((unit) => ({ x: unit.x + step, y: unit.y }))
        .filter((tile) => onBoard(ctx, tile) && !r.isBlocked(tile));
    }
    case 'enemiesInGeneralsColumn': {
      const enemy = generalOf(state, player === 0 ? 1 : 0);
      return allTiles(ctx).filter((t) => t.x === enemy.x && r.unitAt(t)?.owner === enemy.owner);
    }
    default: {
      if ('ownTiles' in area) {
        return boardCards(state).filter((c) => c.kind === 'tile' && c.id === area.ownTiles && c.owner === player).map(place);
      }
      if ('randomEnemies' in area) {
        return pickSome(r, r.units().filter((unit) => unit.owner !== player && !unit.general), area.randomEnemies).map(place);
      }
      return pickSome(r, freeTilesAround(r, general), area.randomNearGeneral);
    }
  }
}

const ONCE: ReadonlySet<Effect['type']> = new Set(['draw', 'drawUntilFull', 'drawPerMinion', 'drawKind', 'giveOpponent', 'randomCard', 'applyToAllOf', 'reviveRecent']);
const happensOnce = (effect: Effect) => ONCE.has(effect.type) || (effect.type === 'applyToOwnGeneral' && effect.once === true);

function isFor(r: Resolver, when: When, at: Position, player: PlayerIndex): boolean {
  const unit = r.unitAt(at);
  if (!unit) return false;
  const { side, minion, race, notRace, carrying } = when;
  return (!side || (unit.owner === player) === (side === 'ally'))
    && (!minion || !unit.general)
    && (race === undefined || raceOf(r.ctx, unit) === race)
    && (notRace === undefined || raceOf(r.ctx, unit) !== notRace)
    && (!carrying || unit.modifiers.some((m) => m.type === carrying));
}

function cast(r: Resolver, action: Action, spell: Card): void {
  const definition = definitionOf(r.ctx, spell.id);
  const casting = action.cast ?? (definition.kind === 'spell' ? definition : null);
  if (!casting) return;
  if (spell.followUpOf === undefined) r.state.spellsCast.push(spell.index);
  const { targets } = casting;
  if (typeof targets === 'object' && ('occupied' in targets || ('side' in targets && targets.side !== 'enemy'))) {
    const aimedAt = r.unitAt(must(action.to));
    if (aimedAt) action.aimedAt = aimedAt.index;
  }
  for (const tile of affectedTiles(r, action, casting, must(action.to))) {
    for (const effect of casting.effects) if (!happensOnce(effect)) applyEffect(r, action, effect, tile);
  }
  for (const effect of casting.effects) if (happensOnce(effect)) applyEffect(r, action, effect, must(action.to));
}

/** One unit takes another's place, for the same player. The first doesn't die. */
function become(r: Resolver, player: PlayerIndex, unit: Card, card: number, summonWith: ModifierSpec[]): void {
  r.submit({ type: 'RemoveAction', player, target: unit });
  r.submit({ type: 'PlayCardAsTransformAction', player: ownerOf(unit), to: { x: unit.x, y: unit.y }, summon: card, summonWith });
}

/** Which half of the board a player starts on. The middle column is nobody's. */
const isOnHalf = ({ rules }: Context, { x }: Position, player: PlayerIndex): boolean => (
  player === 0 ? x <= Math.floor(rules.board.columns / 2 - 1) : x >= Math.floor(rules.board.columns / 2 + 1));

/** Where an effect lands, and what it needs to act there. */
interface Spot { r: Resolver; action: Action; player: PlayerIndex; at: Position; unit: Card | undefined }
type EffectOf<T extends Effect['type']> = Extract<Effect, { type: T }>;
type Effects = { [T in Effect['type']]: (spot: Spot, effect: EffectOf<T>) => void };

const EFFECTS: Effects = {
  damage({ r, player, unit }, effect) { if (unit) r.submit({ type: 'DamageAction', player, target: unit, amount: effect.amount }); },
  damageOwnGeneral({ r, player }, effect) { r.submit({ type: 'DamageAction', player, target: generalOf(r.state, player), amount: effect.amount }); },
  heal({ r, player, unit }, effect) { if (unit) r.submit({ type: 'HealAction', player, target: unit, amount: effect.amount }); },
  healOwnGeneral({ r, player }, effect) { r.submit({ type: 'HealAction', player, target: generalOf(r.state, player), amount: effect.amount }); },
  apply({ r, player, unit }, effect) {
    if (!unit) return;
    for (const spec of effect.modifiers) {
      r.applyModifier(unit, spec.type === 'ModifierShadowScar' ? { ...spec, summonFor: player } : spec);
    }
  },
  applyToOwnGeneral({ r, player }, effect) { for (const spec of effect.modifiers) r.applyModifier(generalOf(r.state, player), spec); },
  removeAbility({ r, unit }, effect) {
    if (unit?.id !== effect.from) return;
    for (const modifier of unit.modifiers.filter((m) => m.type === effect.ability)) r.removeModifier(unit, modifier);
  },
  kill({ r, player, unit }) { if (unit) r.submit({ type: 'KillAction', player, target: unit }); },
  dispel({ r, at, unit }) {
    const tile = r.tileAt(at);
    for (const card of [unit, tile]) if (card) r.applyModifier(card, { type: 'ModifierSilence' });
  },
  takeControl({ r, unit }) { if (unit) r.submit({ type: 'SwapUnitAllegianceAction', target: unit }); },
  teleportSource({ r, action, player, at }) {
    const source = r.unitAt(sourceOf(r, action));
    if (source) r.submit({ type: 'TeleportAction', player, source, to: at });
  },
  cloneSource({ r, action, player, at }) {
    const source = r.unitAt(sourceOf(r, action));
    if (source && !r.isBlocked(at)) r.submit({ type: 'CloneEntityAction', player, source, to: at, target: r.cloneUnit(source, player) });
  },
  sourceBecomesCopy({ r, action, player, unit }) {
    const source = r.unitAt(sourceOf(r, action));
    if (!source || !unit) return;
    const copy = r.cloneUnit(unit, player);
    r.submit({ type: 'RemoveAction', player, target: source });
    r.submit({ type: 'CloneEntityAsTransformAction', player, source: unit, to: { x: source.x, y: source.y }, target: copy });
  },
  transform({ r, player, unit }, effect) {
    if (!unit) return;
    become(r, player, unit, effect.card, [
      ...(effect.justAsTired ? [{
        type: 'ModifierTransformed', exhaustion: { exhausted: unit.exhausted, movesMade: unit.movesMade, attacksMade: unit.attacksMade },
      } satisfies ModifierSpec] : []),
      ...(effect.turns ? [{
        type: 'ModifierRemoveAndReplaceEntity', summon: unit.id, summonWith: r.identityOf(unit), durationEndTurn: effect.turns,
      } satisfies ModifierSpec] : []),
    ]);
  },
  remove({ r, player, unit }) { if (unit) r.submit({ type: 'RemoveAction', player, target: unit }); },
  egg({ r, player, unit }) {
    if (!unit) return;
    const egg = unit.modifiers.find((m) => m.type === 'ModifierEgg');
    if (unit.id !== EGG) become(r, player, unit, EGG, [{ type: 'ModifierEgg', summon: unit.id, summonWith: r.identityOf(unit) }]);
    else if (egg) r.trigger(unit, egg, () => hatch(r, unit, egg));
  },
  consume({ r, player, at, unit }, effect) {
    if (!unit) return;
    r.submit({ type: 'KillAction', player, target: unit });
    r.applyModifier(generalOf(r.state, ownerOf(unit)), {
      type: 'PlayerModifierEndTurnRespawnEntityWithBuff', durationEndTurn: 1, at, summon: unit.id, summonWith: [...r.identityOf(unit), effect.buff],
    });
  },
  martyr({ r, player, unit }) {
    if (!unit) return;
    const { hp } = statsOf(r.ctx, unit);
    r.submit({ type: 'KillAction', player, target: unit });
    r.submit({ type: 'HealAction', player, target: generalOf(r.state, ownerOf(unit)), amount: hp });
  },
  ready({ r, player, unit }) { if (unit) r.submit({ type: 'RefreshExhaustionAction', player, target: unit }); },
  healFully({ r, player, unit }) { if (unit && unit.damage > 0) r.submit({ type: 'HealAction', player, target: unit, amount: unit.damage }); },
  damageByHand({ r, player, unit }) {
    const held = r.state.players[player === 0 ? 1 : 0].hand.filter((i) => i !== null).length;
    if (unit) r.submit({ type: 'DamageAction', player, target: unit, amount: held });
  },
  addHealthToAttack({ r, unit }) { if (unit) r.applyModifier(unit, { type: 'Modifier', buffs: { atk: statsOf(r.ctx, unit).hp } }); },
  swapStats({ r, unit }) {
    if (!unit) return;
    const { atk, hp } = statsOf(r.ctx, unit, false);
    r.applyModifier(unit, { type: 'Modifier', buffs: { atk: hp, maxHP: atk }, absolute: ['atk', 'maxHP'], heals: true, removable: false });
  },
  buffPerArtifact({ r, unit }, effect) {
    const worn = unit ? wornArtifacts(r.state, unit).length : 0;
    if (worn > 0) r.applyModifier(unit!, { type: 'Modifier', buffs: { atk: worn * effect.atk }, durationEndTurn: 1 });
  },
  toFrontOfGeneral({ r, player, unit }) {
    if (unit) r.submit({ type: 'TeleportAction', player, source: unit, to: inFrontOf(generalOf(r.state, player)) });
  },
  around({ r, action, player, at }, effect) {
    const near = allTiles(r.ctx).filter((tile) => isAdjacent(tile, at)).filter((tile) => {
      const neighbour = r.unitAt(tile);
      return neighbour && (neighbour.owner === player) === (effect.side === 'ally') && (effect.generals || !neighbour.general);
    });
    for (const tile of near) for (const inner of effect.effects) applyEffect(r, action, inner, tile);
  },
  reviveRecent({ r, player }, effect) {
    const { fallen, turn } = r.state;
    const dead = [...fallen[turn] ?? [], ...fallen[turn - 1] ?? []].map((i) => cardAt(r.state, i)).filter((card) => card.removed);
    for (const to of pickSome(r, freeTilesAround(r, generalOf(r.state, player)), Math.min(effect.count, dead.length))) {
      const { id } = dead.splice(r.randomInt(dead.length), 1)[0]!;
      r.submit({ type: 'PlayCardSilentlyAction', player, to, summon: id });
    }
  },
  swapWithSource({ r, action, player, unit }) {
    const source = r.unitAt(sourceOf(r, action));
    if (source && unit) r.submit({ type: 'SwapUnitsAction', player, source, target: unit });
  },
  teleportRandomly({ r, player, unit }) { if (unit) r.submit({ type: 'RandomTeleportAction', player, source: unit }); },
  teleportOwnGeneral({ r, player, at }) { r.submit({ type: 'TeleportAction', player, source: generalOf(r.state, player), to: at }); },
  revive({ r, player, at }) {
    const fallen = fallenMinions(r.state, player);
    if (fallen.length > 0) {
      r.submit({ type: 'PlayCardSilentlyAction', player, to: at, summon: fallen[r.randomInt(fallen.length)]!.id });
    }
  },
  applyToSource({ r, action }, effect) {
    const source = r.unitAt(sourceOf(r, action));
    if (source) for (const spec of effect.modifiers) r.applyModifier(source, spec);
  },
  summon({ r, player, at }, effect) {
    if (r.isBlocked(at) && definitionOf(r.ctx, effect.card).kind !== 'tile') return; // something summoned in reaction to the spell may have claimed it
    r.submit({
      type: effect.silent ? 'PlayCardSilentlyAction' : 'PlayCardAction',
      player, to: at, summon: effect.card, ...(effect.with ? { summonWith: effect.with } : {}),
    });
  },
  breakInto({ r, player, at, unit }, effect) {
    if (!unit) return;
    const { atk } = statsOf(r.ctx, unit);
    r.submit({ type: 'KillAction', player, target: unit });
    for (const to of pickSome(r, freeTilesAround(r, at), atk)) r.submit({ type: 'PlayCardSilentlyAction', player, to, summon: effect.card });
  },
  applyToAllOf({ r, player }, effect) {
    for (const minion of r.units()) {
      if (minion.id !== effect.card || minion.owner !== player || minion.modifiers.some((m) => m.type === effect.modifier.type)) continue;
      r.applyModifier(minion, effect.modifier);
    }
  },
  buffThisTurnsSummons({ r, player }, effect) {
    for (const summoned of r.units()) {
      if (summoned.owner !== player || !summoned.summoned || !r.arrivedThisTurn(summoned)) continue;
      for (const spec of effect.modifiers) r.applyModifier(summoned, spec);
    }
  },
  removeRandomArtifact({ r, player }, effect) {
    const enemy = generalOf(r.state, player === 0 ? 1 : 0);
    if (!effect.ifCrowded || freeTilesAround(r, enemy).length === 0) r.submit({ type: 'RemoveRandomArtifactAction', target: enemy });
  },
  removeArtifacts({ r, unit }) { if (unit) r.submit({ type: 'RemoveArtifactsAction', target: unit }); },
  returnToHand({ r, player, unit }) {
    if (!unit) return;
    r.submit({ type: 'RemoveAction', player, target: unit });
    r.submit({ type: 'PutCardInHandAction', player: ownerOf(unit), summon: unit.id, summonWith: r.identityOf(unit) });
  },
  summonFromEnemyDeck({ r, player, at }) {
    const [stolen] = pickFromDeck(r, player === 0 ? 1 : 0, 'unit', 1);
    if (!stolen) return;
    stolen.owner = player; // for now, even if it has to stay where it is
    if (!r.isBlocked(at)) r.submit({ type: 'PlayCardSilentlyAction', player, to: at, target: stolen });
  },
  drawUntilFull({ r, player }) {
    for (const slot of r.state.players[player].hand) if (slot === null) r.submit({ type: 'DrawCardAction', player });
  },
  drawPerMinion({ r, player }) {
    for (const minion of r.units()) if (minion.owner === player && !minion.general) r.submit({ type: 'DrawCardAction', player });
  },
  drawKind({ r, player }, effect) {
    for (const card of pickFromDeck(r, player, effect.kind, effect.count, effect.race)) r.submit({ type: 'DrawCardAction', player, target: card });
  },
  giveOpponent({ r, player }, effect) { r.submit({ type: 'PutCardInHandAction', player: player === 0 ? 1 : 0, summon: effect.card }); },
  draw({ r, player }, effect) {
    r.submit({ type: 'DrawCardAction', player });
    if (effect.who === 'both') r.submit({ type: 'DrawCardAction', player: player === 0 ? 1 : 0 });
  },
  randomCard({ r, player }, effect) {
    r.submit({
      type: 'PutCardInHandAction', player, summon: effect.from[r.randomInt(effect.from.length)]!,
      ...(effect.with ? { summonWith: effect.with } : {}),
    });
  },
};

/** Looks up the entry for this kind of effect, with the effect typed to match. */
const run = <T extends Effect['type']>(type: T, spot: Spot, effect: EffectOf<T>): void => EFFECTS[type](spot, effect);

function applyEffect(r: Resolver, action: Action, effect: Effect, at: Position): void {
  const { player } = action;
  const unit = r.unitAt(at);
  if (effect.when && !isFor(r, effect.when, at, player)) return;
  run(effect.type, { r, action, player, at, unit }, effect);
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
