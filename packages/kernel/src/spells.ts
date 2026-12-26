// What a spell does: which tiles it reaches, and what each of its effects does there.

import type { Action, Card, Casting, Effect, EffectOf, ModifierSpec, ModifierType, PlayerIndex, PoolFilter, Position, RustEffect, When } from './types.ts';
import type { Resolver } from './resolver.ts';
import {
  allTiles, baseAtkOf, baseMaxHpOf, blockAround, boardCards, EGG, inFrontOf, isAdjacent, belongsTo, type Context, cardAt, costOf, definitionOf,
  factionOf, generalOf, has, isHidden, isLocked, isStunned, matches, must, onBoard, poolOf, samePlace, squareFrom, statsOf, unitDefinition,
  wornArtifacts, deckOf, opponentOf,
} from './queries.ts';
import { BEHAVIOURS, hatch } from './modifiers.ts';
import { callPet } from './pets.ts';
import { freeTilesAround, isOurTile, pickFromDeck, pickFromPool, pickSome, summonBesideEach } from './spawning.ts';
import {
  allUnits, anyUnitStillAt, cloneUnit, createCard, isBlocked, isDoomed, otherHalf, tileAt, unitStillAt, unitsOnBoard,
} from './board.ts';
import { applyModifier, gained, identityOf, removeModifier } from './lifecycle.ts';
import { keywordsOf } from './sharing.ts';
import { asTiredAs } from './what.ts';
import { timesCast } from './intensify.ts';

const BATTLE_PET = 7; // the race

const sourceOf = (r: Resolver, action: Action) => cardAt(r.state, must(action.source));
const ownerOf = (card: Card) => must(card.owner);

function affectedTiles(r: Resolver, { player }: Action, { targets, area }: Casting, at: Position): Position[] {
  const { state, ctx } = r;
  const place = ({ x, y }: Position) => ({ x, y });
  if (area === undefined) {
    if (typeof targets === 'string' || !('side' in targets) || 'empty' in targets) return [at];
    // The original checks a target's Attack and whether it is a Battle Pet only when the spell is played,
    // so a unit buffed on the way, as by Kindling, is still affected.
    const { maxAtk: _a, notBattlePet: _p, ...stillAsked } = targets;
    const unit = unitStillAt(r, at);
    return unit && matches(ctx, unit, stillAsked, player) ? [at] : [];
  }
  if (typeof area === 'object' && 'units' in area) {
    const mine = generalOf(state, player);
    const within = area.square ? squareFrom(ctx, at) ?? []
      : area.aroundGeneral ? allTiles(ctx).filter((t) => isAdjacent(t, mine)) : allTiles(ctx);
    const generals = ([0, 1] as const).map((p) => generalOf(state, p)); // even those that can't be found
    const { half, awayFromGenerals, byTile, alone } = area;
    const units = unitsOnBoard(r).filter((unit) => matches(ctx, unit, area.units, player) && within.some((t) => samePlace(t, unit))
      && (!half || isOnHalf(ctx, unit, half === 'mine' ? player : opponentOf(player)))
      && (!awayFromGenerals || !generals.some((general) => isAdjacent(general, unit)))
      && (!alone || !unitsOnBoard(r).some((other) => other.owner === unit.owner && isAdjacent(other, unit) && !isDoomed(r, other))));
    return byTile ? allTiles(ctx).filter((t) => units.some((unit) => samePlace(t, unit))) : units.map(place);
  }
  const general = generalOf(state, player);
  switch (area) {
    case 'nowhere': return [];
    case 'square': return squareFrom(ctx, at) ?? [];
    case 'middle': return blockAround(ctx, at) ?? [];
    case 'bothGenerals': return [place(generalOf(state, opponentOf(player))), place(general)];
    case 'ownGeneral': return [place(general)];
    case 'enemyGeneral': return [place(generalOf(state, opponentOf(player)))];
    case 'inFrontOfGeneral': {
      const front = { x: general.x + (player === 0 ? 1 : -1), y: general.y };
      return onBoard(ctx, front) ? [front] : [];
    }
    case 'inFrontOfEnemies':
    case 'behindEnemies': {
      const step = (player === 0 ? -1 : 1) * (area === 'behindEnemies' ? -1 : 1);
      return unitsOnBoard(r).filter((unit) => unit.owner !== player).map((unit) => ({ x: unit.x + step, y: unit.y }))
        .filter((tile) => onBoard(ctx, tile) && !isBlocked(r, tile));
    }
    case 'edges': {
      const [right, top] = [ctx.rules.board.columns - 1, ctx.rules.board.rows - 1];
      return [
        ...Array.from({ length: right + 1 }, (_, x) => [{ x, y: 0 }, { x, y: top }]).flat(),
        ...Array.from({ length: top - 1 }, (_, i) => [{ x: 0, y: i + 1 }, { x: right, y: i + 1 }]).flat(),
      ];
    }
    case 'besideGeneral': return [1, -1].map((step) => ({ x: general.x + step, y: general.y })).filter((t) => onBoard(ctx, t));
    case 'middleColumn': {
      const x = Math.floor(ctx.rules.board.columns / 2);
      return Array.from({ length: ctx.rules.board.rows }, (_, y) => ({ x, y }));
    }
    case 'generalAndNeighbours':
      return [place(general), ...allTiles(ctx).filter((t) => isAdjacent(t, general) && unitStillAt(r, t)?.owner === player)];
    case 'generalsDiagonals':
      return [[-1, 1], [-1, -1], [1, 1], [1, -1]].map(([dx, dy]) => ({ x: general.x + dx!, y: general.y + dy! })).filter((t) => onBoard(ctx, t));
    case 'row': return allTiles(ctx).filter((t) => t.y === at.y);
    case 'column': case 'summonedLately': throw new Error(`Only the Rust kernel has the area ${area}`);
    case 'threeInColumn': return allTiles(ctx).filter((t) => t.x === at.x && Math.abs(t.y - at.y) <= 1);
    case 'enemiesInGeneralsColumn': {
      const enemy = generalOf(state, opponentOf(player));
      return allTiles(ctx).filter((t) => t.x === enemy.x && unitStillAt(r, t)?.owner === enemy.owner);
    }
    default: {
      if ('plus' in area) {
        const other = place(generalOf(state, area.plus === 'ownGeneral' ? player : opponentOf(player)));
        return samePlace(other, at) ? [other] : [place(at), other];
      }
      if ('ownTiles' in area) {
        return boardCards(state).filter((c) => c.kind === 'tile' && c.id === area.ownTiles && c.owner === player).map(place);
      }
      if ('nextToTiles' in area) {
        const tiles = boardCards(state).filter((c) => c.kind === 'tile' && c.id === area.nextToTiles);
        return allTiles(ctx).filter((t) => tiles.some((tile) => isAdjacent(t, tile)));
      }
      if ('randomEnemies' in area) {
        return pickSome(r, unitsOnBoard(r).filter((unit) => unit.owner !== player && !unit.general), area.randomEnemies).map(place);
      }
      if ('randomOnTheirSide' in area) {
        const theirs = allTiles(ctx).filter((t) => isOnHalf(ctx, t, opponentOf(player)) && !isBlocked(r, t));
        return pickSome(r, theirs, area.randomOnTheirSide);
      }
      if ('randomAnywhere' in area) return pickSome(r, allTiles(ctx).filter((t) => !isBlocked(r, t)), area.randomAnywhere);
      if ('randomNearEnemyGeneral' in area) return pickSome(r, freeTilesAround(r, generalOf(state, opponentOf(player))), area.randomNearEnemyGeneral);
      return pickSome(r, freeTilesAround(r, general), area.randomNearGeneral);
    }
  }
}

const ONCE: ReadonlySet<Effect['type']> = new Set([
  'draw', 'damageGenerals', 'swapDeckCards', 'randomFromPool', 'newHand', 'summonBesideEach', 'reviveDyingWishes', 'callAllPets',
  'applyToHand', 'replaceMinionsHeld', 'drawUntilFull', 'drawPerMinion', 'drawKind', 'giveOpponent', 'randomCard', 'applyToAllOf',
  'reviveRecent', 'growAll', 'stealArtifact', 'intensifyHealth', 'intensifySummon', 'intensifyCreep', 'intensifyLure', 'copyLastSpell',
  'summonEach', 'drawIfTiles', 'stealDeck', 'stealMinion', 'reviveWith',
]);
const happensOnce = (effect: Effect) => ONCE.has(effect.type) || (effect.type === 'applyToOwnGeneral' && effect.once === true);

function isFor(r: Resolver, when: When, at: Position, player: PlayerIndex): boolean {
  const unit = unitStillAt(r, at);
  if (!unit) return false;
  const { side, minion, general, race, notRace, carrying, zeal } = when;
  return (!side || (unit.owner === player) === (side === 'ally'))
    && (!minion || !unit.general)
    && (!general || unit.general)
    && (race === undefined || belongsTo(r.ctx, unit, race))
    && (notRace === undefined || !belongsTo(r.ctx, unit, notRace))
    && (!carrying || unit.modifiers.some((m) => m.type === carrying))
    && (!zeal || unit.modifiers.some((m) => m.type.startsWith('ModifierBanding'))); // every kind of ModifierBanding
}

export function cast(r: Resolver, action: Action, spell: Card): void {
  const definition = definitionOf(r.ctx, spell.id);
  const casting = action.cast ?? (definition.kind === 'spell' ? definition : null);
  if (!casting) return;
  if (spell.followUpOf === undefined) r.state.spellsCast.push(spell.index);
  const { targets } = casting;
  if (typeof targets === 'object' && ('occupied' in targets || ('side' in targets && targets.side !== 'enemy'))) {
    const aimedAt = unitStillAt(r, must(action.to));
    if (aimedAt) action.aimedAt = aimedAt.index;
  }
  // Once per tile, as in the original, even where two units share one.
  const tiles = affectedTiles(r, action, casting, must(action.to));
  for (const tile of tiles.filter((t, i) => tiles.findIndex((u) => samePlace(u, t)) === i)) {
    for (const effect of casting.effects) if (!happensOnce(effect)) applyEffect(r, action, effect, tile);
  }
  for (const effect of casting.effects) if (happensOnce(effect)) applyEffect(r, action, effect, must(action.to));
}

/** One unit takes another's place, for the same player. The first doesn't die. */
function become(r: Resolver, player: PlayerIndex, unit: Card, card: number, summonWith: ModifierSpec[]): void {
  r.submit({ type: 'RemoveAction', player, target: unit });
  r.submit({ type: 'PlayCardAsTransformAction', player: ownerOf(unit), to: { x: unit.x, y: unit.y }, summon: card, summonWith });
}

const drawUntilFull = (r: Resolver, player: PlayerIndex) => {
  for (const slot of r.state.players[player].hand) if (slot === null) r.submit({ type: 'DrawCardAction', player });
};
function findCards(r: Resolver, player: PlayerIndex, from: PoolFilter[], count: number, summonWith?: ModifierSpec[]): void {
  for (let i = 0; i < count; i += 1) {
    r.submit({ type: 'PutCardInHandAction', player, summon: pickFromPool(r, from), ...(summonWith ? { summonWith: summonWith.map(gained) } : {}) });
  }
}
const spellOf = (r: Resolver, action: Action) => cardAt(r.state, must(action.target));
const tilesOf = (r: Resolver, player: PlayerIndex, id: number): number => boardCards(r.state)
  .filter((c) => c.kind === 'tile' && c.id === id && c.owner === player).length;
/** Units next to one, in the order of the tiles. Some of the original's spells count those that can't be targeted. */
const neighbours = (r: Resolver, unit: Card, find = unitStillAt) => allTiles(r.ctx).filter((t) => isAdjacent(t, unit)).flatMap((t) => find(r, t) ?? []);
/** The original leaves out a stat that is 0. */
const statBuffs = (atk: number, maxHP: number) => ({ ...(atk ? { atk } : {}), ...(maxHP ? { maxHP } : {}) });

/** Which half of the board a player starts on. The middle column is nobody's. */
const isOnHalf = ({ rules }: Context, { x }: Position, player: PlayerIndex): boolean => (
  player === 0 ? x <= Math.floor(rules.board.columns / 2 - 1) : x >= Math.floor(rules.board.columns / 2 + 1));

/** Where an effect lands, and what it needs to act there. */
interface Spot {
  r: Resolver; action: Action; player: PlayerIndex; at: Position; unit: Card | undefined;
  /** A general is here, but can't be found. Some spells still send their damage or healing, at nobody. */
  missed: boolean;
}
type OwnEffect = Exclude<Effect, RustEffect>;
type Effects = { [T in OwnEffect['type']]: (spot: Spot, effect: EffectOf<T>) => void };

const artifactGives = (r: Resolver, id: number): readonly ModifierSpec[] => {
  const definition = definitionOf(r.ctx, id);
  return definition.kind === 'artifact' ? definition.gives : [];
};
const FORGED: ModifierSpec = { type: 'ModifierForgedArtifactDescription' };
/** Dying Wishes that act for whoever cast the spell that gave them. */
const FOR_CASTER: ReadonlySet<ModifierType> = new Set(['ModifierShadowScar', 'ModifierInkhornGaze']);

const EFFECTS: Effects = {
  damage({ r, player, unit, missed }, effect) { if (unit || missed) r.submit({ type: 'DamageAction', player, target: unit, amount: effect.amount }); },
  damageMoreIfHealed({ r, player, unit }, effect) {
    if (unit) r.submit({ type: 'DamageAction', player, target: unit, amount: r.state.healedThisTurn ? effect.healed : effect.amount });
  },
  damageMoreWithEgg({ r, player, unit }, effect) {
    const egg = unitsOnBoard(r).some((u) => u.owner === player && u.id === EGG);
    if (unit) r.submit({ type: 'DamageAction', player, target: unit, amount: egg ? effect.withEgg : effect.amount });
  },
  healOrDamage({ r, action, player, unit: target }, effect) {
    if (!target) return;
    if (target.owner === player) r.submit({ type: 'HealAction', player, target, amount: effect.amount });
    else r.submit({ type: 'DamageAction', player, source: spellOf(r, action), target, amount: effect.amount });
  },
  damageAndSplash({ r, action, player, unit }, effect) {
    if (!unit) return;
    const friends = neighbours(r, unit).filter((u) => u.owner === unit.owner);
    r.submit({ type: 'DamageAction', player, target: unit, amount: effect.amount });
    for (const target of friends) r.submit({ type: 'DamageAction', player, source: spellOf(r, action), target, amount: effect.splash });
  },
  detonate({ r, action, player, unit }, effect) {
    if (!unit) return;
    const enemies = neighbours(r, unit).filter((u) => u.owner !== unit.owner);
    r.submit({ type: 'KillAction', player, target: unit });
    for (const target of enemies) r.submit({ type: 'DamageAction', player: ownerOf(unit), source: spellOf(r, action), target, amount: effect.amount });
  },
  betray({ r, player }) {
    const target = generalOf(r.state, opponentOf(player));
    for (const source of neighbours(r, target, anyUnitStillAt).filter((u) => u.owner === target.owner)) {
      if (statsOf(r.ctx, source).atk > 0) r.submit({ type: 'ForcedAttackAction', player, source, target });
    }
  },
  attackItself({ r, player, unit }) {
    if (unit && statsOf(r.ctx, unit).atk > 0) r.submit({ type: 'ForcedAttackAction', player, source: unit, target: unit });
  },
  drawPerMinionNearGeneral({ r, player }) {
    for (const unit of neighbours(r, generalOf(r.state, player), anyUnitStillAt)) {
      if (unit.owner === player && !unit.general) r.submit({ type: 'DrawCardAction', player });
    }
  },
  forge({ r, action, player, at, unit }, { relics, plain }) {
    if (!unit) return;
    const { atk } = statsOf(r.ctx, unit);
    const faction = factionOf(r.ctx, unit);
    const relic = relics[faction];
    r.submit({ type: 'KillAction', player, target: unit });
    const target = createCard(r, relic?.card ?? plain, player, [FORGED]);
    const strength = !relic ? {}
      : relic.strength === 'buff' ? { gives: [{ type: 'Modifier' as const, buffs: statBuffs(atk, atk) }] }
        : { [relic.strength]: atk };
    target.gives = [...relic ? [{ ...relic.ability, ...strength }] : [], { type: 'Modifier', buffs: statBuffs(atk, 0) }];
    r.submit({ type: 'PlayCardSilentlyAction', player, source: spellOf(r, action), to: at, target });
  },
  bamboozle({ r, player, unit }, effect) {
    if (!unit) return;
    if (unit.id !== effect.card) return become(r, player, unit, effect.card, []);
    r.submit({ type: 'KillAction', player, target: unit });
    drawUntilFull(r, player);
  },
  swapWithGeneral({ r, player, unit }) { if (unit) r.submit({ type: 'SwapUnitsAction', player, source: generalOf(r.state, player), target: unit }); },
  copyToHand({ r, player, unit }) { if (unit) r.submit({ type: 'PutCardInHandAction', player, summon: unit.id, summonWith: identityOf(r, unit) }); },
  healthBecomesAttack({ r, unit }) {
    if (unit) applyModifier(r, unit, { type: 'Modifier', buffs: { maxHP: statsOf(r.ctx, unit).atk }, absolute: ['maxHP'], removable: false, heals: true });
  },
  removeManaCrystals({ r, action, unit }, effect) {
    if (unit) r.submit({ type: 'RemoveManaCoreAction', player: ownerOf(unit), source: spellOf(r, action), amount: effect.count });
  },
  addGeneralsAttack({ r, player, unit }) {
    const { atk } = statsOf(r.ctx, generalOf(r.state, player));
    if (unit && atk > 0) applyModifier(r, unit, { type: 'Modifier', buffs: { atk } });
  },
  doubleBuffs({ r, unit }) {
    if (!unit) return;
    const stats = statsOf(r.ctx, unit);
    const [atk, maxHP] = [stats.atk - baseAtkOf(r.ctx, unit), stats.maxHp - baseMaxHpOf(r.ctx, unit)];
    if (atk || maxHP) applyModifier(r, unit, { type: 'Modifier', buffs: statBuffs(atk, maxHP) });
  },
  mergeMinions({ r, player, at }, effect) {
    const minions = unitsOnBoard(r).filter((u) => u.owner === player && !u.general);
    const stats = minions.map((u) => statsOf(r.ctx, u));
    const [atk, hp] = [stats.reduce((sum, s) => sum + s.atk, 0), stats.reduce((sum, s) => sum + s.hp, 0)];
    const summonWith = keywordsOf(minions, true);
    if (atk > 0 || hp > 0) summonWith.push({ type: 'Modifier', buffs: statBuffs(atk, hp) });
    for (const target of minions) r.submit({ type: 'KillAction', player, target });
    if (!isBlocked(r, at)) r.submit({ type: 'PlayCardAction', player, to: at, summon: effect.card, summonWith });
  },
  shareKeywordsWithGeneral({ r, player }) {
    const minions = allUnits(r).filter((u) => u.owner === player && !u.general);
    for (const keyword of keywordsOf(minions, false)) applyModifier(r, generalOf(r.state, player), { ...keyword, durationEndTurn: 1 });
  },
  damageOwnGeneral({ r, player }, effect) { r.submit({ type: 'DamageAction', player, target: generalOf(r.state, player), amount: effect.amount }); },
  heal({ r, player, unit, missed }, effect) { if (unit || missed) r.submit({ type: 'HealAction', player, target: unit, amount: effect.amount }); },
  /** The original looks for your general on its tile, and if it can't be found there sends the spell's damage at nobody instead. */
  healOwnGeneral({ r, player }, effect) {
    const general = generalOf(r.state, player);
    if (isHidden(general)) r.submit({ type: 'DamageAction', player, target: null, amount: effect.amount });
    else r.submit({ type: 'HealAction', player, target: general, amount: effect.amount });
  },
  apply({ r, player, unit }, effect) {
    if (!unit) return;
    for (const spec of effect.modifiers) {
      applyModifier(r, unit, FOR_CASTER.has(spec.type) ? { ...spec, summonFor: player } : spec);
    }
  },
  applyToOwnGeneral({ r, player }, effect) { for (const spec of effect.modifiers) applyModifier(r, generalOf(r.state, player), spec); },
  removeAbility({ r, unit }, effect) {
    if (unit?.id !== effect.from) return;
    for (const modifier of unit.modifiers.filter((m) => m.type === effect.ability)) removeModifier(r, unit, modifier);
  },
  kill({ r, player, unit }) { if (unit) r.submit({ type: 'KillAction', player, target: unit }); },
  dispel({ r, at }) {
    for (const card of [anyUnitStillAt(r, at), tileAt(r, at)]) if (card) applyModifier(r, card, { type: 'ModifierSilence' });
  },
  takeControl({ r, unit }) { if (unit) r.submit({ type: 'SwapUnitAllegianceAction', target: unit }); },
  fight({ r, action, player, unit }) {
    const source = unitStillAt(r, sourceOf(r, action));
    if (source && unit) r.submit({ type: 'FightAction', player, source, target: unit });
  },
  teleportSource({ r, action, player, at }) {
    const source = unitStillAt(r, sourceOf(r, action));
    if (source) r.submit({ type: 'TeleportAction', player, source, to: at });
  },
  cloneSource({ r, action, player, at }) {
    const source = unitStillAt(r, sourceOf(r, action));
    if (source && !isBlocked(r, at)) r.submit({ type: 'CloneEntityAction', player, source, to: at, target: cloneUnit(r, source, player) });
  },
  sourceBecomesCopy({ r, action, player, unit }) {
    const source = unitStillAt(r, sourceOf(r, action));
    if (!source || !unit) return;
    const copy = cloneUnit(r, unit, player);
    r.submit({ type: 'RemoveAction', player, target: source });
    r.submit({ type: 'CloneEntityAsTransformAction', player, source: unit, to: { x: source.x, y: source.y }, target: copy });
  },
  transform({ r, player, unit }, effect) {
    if (!unit) return;
    become(r, player, unit, effect.card, [
      ...(effect.justAsTired ? [asTiredAs(unit)] : []),
      ...(effect.turns ? [{
        type: 'ModifierRemoveAndReplaceEntity', summon: unit.id, summonWith: identityOf(r, unit), durationEndTurn: effect.turns, originalCard: unit.id,
      } satisfies ModifierSpec] : []),
      ...(effect.tiredTwice ? [asTiredAs(unit)] : []),
      ...effect.with ?? [],
    ]);
  },
  remove({ r, player, unit }) { if (unit) r.submit({ type: 'RemoveAction', player, target: unit }); },
  egg({ r, player, unit }) {
    if (!unit) return;
    const egg = unit.modifiers.find((m) => m.type === 'ModifierEgg');
    if (unit.id !== EGG) become(r, player, unit, EGG, [{ type: 'ModifierEgg', summon: unit.id, summonWith: identityOf(r, unit) }]);
    else if (egg) r.trigger(unit, egg, () => hatch(r, unit, egg));
  },
  consume({ r, player, at, unit }, effect) {
    if (!unit) return;
    r.submit({ type: 'KillAction', player, target: unit });
    applyModifier(r, generalOf(r.state, ownerOf(unit)), {
      type: 'PlayerModifierEndTurnRespawnEntityWithBuff', durationEndTurn: 1, at, summon: unit.id, summonWith: [...identityOf(r, unit), effect.buff],
    });
  },
  echo({ r, player, unit }) {
    if (!unit || unit.general) return;
    applyModifier(r, generalOf(r.state, player), {
      type: 'PlayerModifierEndTurnRespawnEntityAnywhere', durationEndTurn: 1, summon: unit.id, summonWith: identityOf(r, unit),
    });
    r.submit({ type: 'KillAction', player, target: unit });
  },
  martyr({ r, player, unit }) {
    if (!unit) return;
    const { hp } = statsOf(r.ctx, unit);
    r.submit({ type: 'KillAction', player, target: unit });
    r.submit({ type: 'HealAction', player, target: generalOf(r.state, ownerOf(unit)), amount: hp });
  },
  sacrificeForAttack({ r, player, unit }) {
    if (!unit) return;
    const { atk } = statsOf(r.ctx, unit);
    r.submit({ type: 'KillAction', player, target: unit });
    r.submit({ type: 'DamageAction', player, target: generalOf(r.state, opponentOf(player)), amount: atk });
  },
  damagePerTile({ r, player, at, unit }, effect) {
    const elsewhere = boardCards(r.state).filter((c) => c.kind === 'tile' && c.id === effect.tile && c.owner === player && !samePlace(c, at));
    if (unit) r.submit({ type: 'DamageAction', player, target: unit, amount: 1 + elsewhere.length });
  },
  buffPerTribe({ r, player, unit }, effect) {
    const count = allUnits(r).filter((u) => u.owner === player && belongsTo(r.ctx, u, effect.race)).length;
    // with nobody to count, as when it is cast on an enemy, the original still gives a buff, of nothing
    if (unit) applyModifier(r, unit, { type: 'Modifier', buffs: count > 0 ? { atk: count * effect.atk, maxHP: count * effect.maxHP } : {} });
  },
  healPerMinion({ r, player, unit, missed }, effect) {
    const count = allUnits(r).filter((u) => u.owner === player && !u.general).length;
    if (unit || missed) r.submit({ type: 'HealAction', player, target: unit, amount: count * effect.amount });
  },
  buffPerDamage({ r, unit }, effect) {
    const count = unit ? r.timesDamaged() : 0;
    if (count > 0) applyModifier(r, unit!, { type: 'Modifier', buffs: { atk: count * effect.atk, maxHP: count * effect.maxHP } });
  },
  strikePerSpell({ r, player, unit }, effect) {
    if (unit) r.submit({ type: unit.owner === player ? 'HealAction' : 'DamageAction', player, target: unit, amount: effect.amount * r.spellsPlayed() });
  },
  // A player whose general has no room left still rolls for a minion, once.
  summonHands({ r, player }) {
    const hands = ([player, opponentOf(player)] as const).map((owner) => ({
      owner,
      general: generalOf(r.state, owner),
      minions: r.state.players[owner].hand.flatMap((i) => (
        i !== null && cardAt(r.state, i).kind === 'unit' && !isLocked(r.state, cardAt(r.state, i)) ? [cardAt(r.state, i)] : [])),
      done: false,
    }));
    while (hands.some((hand) => !hand.done)) {
      for (const hand of hands.filter(({ done }) => !done)) {
        const [target] = hand.minions.length > 0 ? hand.minions.splice(r.randomInt(hand.minions.length), 1) : [];
        const [to] = target ? pickSome(r, freeTilesAround(r, hand.general), 1) : [];
        if (to) {
          r.randomInt(1); // the original picks from its one tile again
          r.submit({ type: 'PlayCardSilentlyAction', player: hand.owner, source: hand.general, target: target!, to });
        } else hand.done = true;
      }
    }
  },
  spreadLikeness({ r, player, at, unit }) {
    if (!unit) return;
    for (const tile of allTiles(r.ctx).filter((t) => isAdjacent(t, at))) {
      const neighbour = unitStillAt(r, tile);
      if (!neighbour || neighbour.general) continue;
      r.submit({ type: 'RemoveAction', player, target: neighbour });
      if (isBlocked(r, tile)) continue;
      const owner = ownerOf(neighbour);
      const copy = cloneUnit(r, unit, owner);
      const { exhausted, movesMade, attacksMade } = neighbour;
      copy.unattached.push({ type: 'ModifierTransformed', exhaustion: { exhausted, movesMade, attacksMade } });
      r.submit({ type: 'PlayCardAsTransformAction', player: owner, to: tile, target: copy });
    }
  },
  summonNext({ r, action, player, at }, effect) {
    const next = action.counted ?? 0;
    action.counted = next + 1;
    if (!isBlocked(r, at)) r.submit({ type: 'PlayCardAction', player, to: at, summon: effect.cards[next]! });
  },
  growAll({ r, action, player }, effect) {
    const mine = (unit: Card | undefined) => unit?.owner === player && !unit.general;
    for (const tile of boardCards(r.state).filter((c) => c.kind === 'tile' && c.id === effect.tile && c.owner === player)) {
      const unit = unitStillAt(r, tile);
      if (!unit || !mine(unit)) continue;
      for (const m of unit.modifiers.filter((one) => one.active)) BEHAVIOURS[m.type].grow?.(r, unit, m);
    }
    const source = cardAt(r.state, must(action.target));
    for (const { x, y } of allUnits(r).filter(mine)) r.submit({ type: 'PlayCardSilentlyAction', player, source, to: { x, y }, summon: effect.tile });
  },
  mirages({ r, player, unit }, effect) {
    if (!unit) return;
    for (const to of pickSome(r, freeTilesAround(r, unit), effect.count)) {
      const target = cloneUnit(r, unit, player);
      r.submit({ type: 'CloneEntityAction', player, source: unit, to, target });
      applyModifier(r, target, { type: 'ModifierMirage' });
    }
  },
  stealArtifact({ r, action, player }) {
    const enemy = generalOf(r.state, opponentOf(player));
    const worn = wornArtifacts(r.state, enemy);
    if (worn.length === 0) return;
    const taken = worn[r.randomInt(worn.length)]!;
    const { id, gives } = cardAt(r.state, must(taken[0]!.sourceCard));
    const { lists } = r.state;
    for (const modifier of [...taken].reverse()) removeModifier(r, enemy, modifier);
    const { x, y } = generalOf(r.state, player);
    const target = createCard(r, id, player, gives ? [FORGED] : []);
    // A relic is as strong as it was, and a Rage Reactor's eggs go on sharing their labels.
    const shared = taken.find((m) => m.listFrom !== undefined || m.index in lists);
    if (gives || shared) target.gives = (gives ?? artifactGives(r, id)).map((spec) => (
      spec.type === shared?.type ? { ...spec, copyOf: { ends: 0, starts: 0, sourceCard: null, list: shared.listFrom ?? shared.index } } : spec));
    r.submit({ type: 'PlayCardSilentlyAction', player, source: cardAt(r.state, must(action.target)), to: { x, y }, target });
  },
  drawIfInPlay({ r, player }, effect) {
    if (!unitsOnBoard(r).some((u) => u.owner === player && u.id === effect.card)) return;
    for (let i = 0; i < (effect.count ?? 1); i += 1) r.submit({ type: 'DrawCardAction', player });
  },
  callPet({ r, player, unit }) { if (unit) callPet(r, unit, player); },
  doubleStats({ r, unit }) { // the original leaves out a stat that is 0
    if (!unit) return;
    const { atk, hp } = statsOf(r.ctx, unit);
    applyModifier(r, unit, { type: 'Modifier', buffs: { ...(atk ? { atk } : {}), ...(hp ? { maxHP: hp } : {}) } });
  },
  hatch({ r, unit }) {
    const egg = unit?.modifiers.find((m) => m.type === 'ModifierEgg' && !m.removed);
    if (unit && egg) r.trigger(unit, egg, () => hatch(r, unit, egg));
  },
  extraTurn({ r, player }) { r.submit({ type: 'TakeAnotherTurnAction', player }); },
  ready({ r, player, unit }) { if (unit) r.submit({ type: 'RefreshExhaustionAction', player, target: unit }); },
  healFully({ r, player, unit }) { if (unit && unit.damage > 0) r.submit({ type: 'HealAction', player, target: unit, amount: unit.damage }); },
  damageByHand({ r, action, player, unit, missed }, effect) {
    const held = r.state.players[opponentOf(player)].hand.filter((i) => i !== null).length;
    if (effect.unlessNone && held === 0) return;
    if (unit || missed) r.submit({ type: 'DamageAction', player, source: effect.unlessNone ? spellOf(r, action) : null, target: unit, amount: held });
  },
  addHealthToAttack({ r, unit }) { if (unit) applyModifier(r, unit, { type: 'Modifier', buffs: { atk: statsOf(r.ctx, unit).hp } }); },
  swapStats({ r, unit }) {
    if (!unit) return;
    // The original leaves auras out of the attack only: its getHP takes no argument, so the `false` it passes is lost.
    const { atk } = statsOf(r.ctx, unit, false);
    const { hp } = statsOf(r.ctx, unit);
    applyModifier(r, unit, { type: 'Modifier', buffs: { atk: hp, maxHP: atk }, absolute: ['atk', 'maxHP'], heals: true, removable: false });
  },
  buffPerArtifact({ r, unit }, effect) {
    const worn = unit ? wornArtifacts(r.state, unit).length : 0;
    if (worn > 0) applyModifier(r, unit!, { type: 'Modifier', buffs: { atk: worn * effect.atk }, durationEndTurn: 1 });
  },
  toFrontOfGeneral({ r, player, unit }) {
    if (unit) r.submit({ type: 'TeleportAction', player, source: unit, to: inFrontOf(generalOf(r.state, player)) });
  },
  around({ r, action, player, at }, effect) {
    const near = allTiles(r.ctx).filter((tile) => isAdjacent(tile, at)).filter((tile) => {
      const neighbour = unitStillAt(r, tile);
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
    const source = unitStillAt(r, sourceOf(r, action));
    if (source && unit) r.submit({ type: 'SwapUnitsAction', player, source, target: unit });
  },
  teleportRandomly({ r, player, unit }, { oneStep }) {
    if (unit) r.submit({ type: 'RandomTeleportAction', player, source: unit, ...(oneStep ? { option: 'oneStep' } : {}) });
  },
  teleportToOtherHalf({ r, player, unit }) { if (unit) r.submit({ type: 'RandomTeleportAction', player, source: unit, option: otherHalf(unit) }); },
  // The wall's can't-move part is its own ability, which goes. The wall stays.
  freeWall({ r, unit }) {
    const wall = unit?.modifiers.find((m) => m.type === 'ModifierWall');
    for (const part of unit && wall ? unit.modifiers.filter((m) => m.parent === wall.index) : []) removeModifier(r, unit!, part);
  },
  teleportOwnGeneral({ r, player, at }) { r.submit({ type: 'TeleportAction', player, source: generalOf(r.state, player), to: at }); },
  revive({ r, player, at }) {
    const fallen = r.fallenMinions(player);
    if (fallen.length > 0) {
      r.submit({ type: 'PlayCardSilentlyAction', player, to: at, summon: fallen[r.randomInt(fallen.length)]!.id });
    }
  },
  applyToSource({ r, action }, effect) {
    const source = unitStillAt(r, sourceOf(r, action));
    if (source) for (const spec of effect.modifiers) applyModifier(r, source, spec);
  },
  summon({ r, player, at }, effect) {
    if (isBlocked(r, at) && definitionOf(r.ctx, effect.card).kind !== 'tile') return; // something summoned in reaction to the spell may have claimed it
    const type = effect.silent ? 'PlayCardSilentlyAction' : 'PlayCardAction';
    if (effect.neutral) {
      const target = createCard(r, effect.card, player, effect.with);
      target.owner = null;
      r.submit({ type, player, to: at, target });
    } else r.submit({ type, player, to: at, summon: effect.card, ...(effect.with ? { summonWith: effect.with } : {}) });
  },
  breakInto({ r, player, at, unit }, effect) {
    if (!unit) return;
    const { atk } = statsOf(r.ctx, unit);
    r.submit({ type: 'KillAction', player, target: unit });
    for (const to of pickSome(r, freeTilesAround(r, at), atk)) r.submit({ type: 'PlayCardSilentlyAction', player, to, summon: effect.card });
  },
  applyToAllOf({ r, player }, effect) {
    for (const minion of unitsOnBoard(r)) {
      if (minion.id !== effect.card || minion.owner !== player || minion.modifiers.some((m) => m.type === effect.modifier.type)) continue;
      applyModifier(r, minion, effect.modifier);
    }
  },
  buffThisTurnsSummons({ r, player }, effect) {
    // The original goes by what was played, not by what is there: also a unit that found no room, and twice one that was summoned twice.
    for (const summoned of r.state.summonedThisTurn.map((index) => cardAt(r.state, index))) {
      if (summoned.owner !== player) continue;
      for (const spec of effect.modifiers) applyModifier(r, summoned, spec);
    }
  },
  removeRandomArtifact({ r, player }, effect) {
    const enemy = generalOf(r.state, opponentOf(player));
    if (!effect.ifCrowded || freeTilesAround(r, enemy).length === 0) r.submit({ type: 'RemoveRandomArtifactAction', target: isHidden(enemy) ? null : enemy });
  },
  removeArtifacts({ r, unit, missed }) { if (unit || missed) r.submit({ type: 'RemoveArtifactsAction', target: unit }); },
  returnToHand({ r, player, unit }, effect) {
    if (!unit) return;
    r.submit({ type: 'RemoveAction', player, target: unit });
    r.submit({ type: 'PutCardInHandAction', player: ownerOf(unit), summon: unit.id, summonWith: [...identityOf(r, unit), ...(effect.with ?? []).map(gained)] });
  },
  summonFromEnemyDeck({ r, player, at }) {
    const [stolen] = pickFromDeck(r, opponentOf(player), 'unit', 1);
    if (!stolen) return;
    stolen.owner = player; // for now, even if it has to stay where it is
    if (!isBlocked(r, at)) r.submit({ type: 'PlayCardSilentlyAction', player, to: at, target: stolen });
  },
  drawUntilFull({ r, player }) { drawUntilFull(r, player); },
  drawPerMinion({ r, player }) {
    for (const minion of unitsOnBoard(r)) if (minion.owner === player && !minion.general) r.submit({ type: 'DrawCardAction', player });
  },
  drawKind({ r, player }, effect) {
    for (const card of pickFromDeck(r, player, effect.kind, effect.count, effect.race)) r.submit({ type: 'DrawCardAction', player, target: card });
  },
  giveOpponent({ r, player }, effect) { r.submit({ type: 'PutCardInHandAction', player: opponentOf(player), summon: effect.card }); },
  draw({ r, player }, effect) {
    const opponent = opponentOf(player);
    if (effect.who === 'opponentThenMe') r.submit({ type: 'DrawCardAction', player: opponent });
    r.submit({ type: 'DrawCardAction', player });
    if (effect.who === 'both') r.submit({ type: 'DrawCardAction', player: opponent });
  },
  swapDeckCards({ r, player }) {
    const opponent = opponentOf(player);
    const theirs = r.state.players[opponent].deck;
    const theirCard = theirs[r.randomInt(theirs.length)];
    const mine = r.state.players[player].deck;
    const myCard = mine[r.randomInt(mine.length)];
    // The same card changes hands, not a copy: the original finds it again by its index.
    for (const [index, to] of [[theirCard, player], [myCard, opponent]] as const) {
      if (index === undefined) continue;
      r.submit({ type: 'RemoveCardFromDeckAction', player, target: cardAt(r.state, index), option: 'changingHands' });
      r.submit({ type: 'PutCardInHandAction', player: to, target: cardAt(r.state, index) });
    }
  },
  damageGenerals({ r, player }, effect) {
    for (const owner of [opponentOf(player), player] as const) {
      r.submit({ type: 'DamageAction', player, target: generalOf(r.state, owner), amount: effect.amount });
    }
  },
  callAllPets({ r, player }) {
    for (const unit of unitsOnBoard(r).filter((u) => u.owner === player)) {
      if (!unit.general && unit.modifiers.some((m) => m.type === 'ModifierBattlePet')) callPet(r, unit, player);
      else if (belongsTo(r.ctx, unit, BATTLE_PET)) r.submit({ type: 'RefreshExhaustionAction', player, target: unit });
    }
  },
  applyToHand({ r, player }, effect) {
    const { hand, deck } = r.state.players[player];
    const carries = (m: Card['modifiers'][number]) => (
      effect.carrying === 'dyingWish' ? BEHAVIOURS[m.type].keyword === 'dyingWish' : m.type === effect.carrying);
    for (const i of [...hand, ...effect.alsoDeck ? deck : []]) {
      const held = i === null ? undefined : cardAt(r.state, i);
      if (held?.kind !== 'unit' || !held.modifiers.some(carries)) continue;
      for (const spec of effect.modifiers) applyModifier(r, held, spec);
    }
  },
  // The original rolls at the first tile, and from the second on also summons twice. The second finds the tile taken.
  summonSameFromPool({ r, action, player, at }, effect) {
    const summon = () => { if (!isBlocked(r, at)) r.submit({ type: 'PlayCardAction', player, to: at, summon: action.counted! }); };
    if (action.counted === undefined) action.counted = pickFromPool(r, effect.summonFrom);
    else summon();
    summon();
  },
  // The original counts and dispels the creep as it reaches the first enemy.
  damageByOwnCreep({ r, action, player, unit }, effect) {
    if (action.counted === undefined) {
      const creep = boardCards(r.state).filter((c) => c.kind === 'tile' && c.id === effect.creep && c.owner === player);
      for (const tile of creep) applyModifier(r, tile, { type: 'ModifierSilence' });
      action.counted = creep.length;
    }
    if (unit) r.submit({ type: 'DamageAction', player, target: unit, amount: action.counted });
  },
  cloneNearby({ r, player, unit }) {
    if (!unit) return;
    for (const to of pickSome(r, freeTilesAround(r, unit), 1)) {
      r.submit({ type: 'CloneEntityAction', player, source: unit, to, target: cloneUnit(r, unit, player) });
    }
  },
  // Hand first, slot by slot, then the deck. Each new card goes where the hand or deck has room.
  replaceMinionsHeld({ r, player }, effect) {
    const { hand, deck } = r.state.players[player];
    const minions = (list: (number | null)[]) => list.flatMap((i) => (i === null || cardAt(r.state, i).kind !== 'unit' ? [] : [cardAt(r.state, i)]));
    for (const card of minions(hand).filter((c) => !has(c, 'ModifierCannotBeRemovedFromHand'))) {
      r.submit({ type: 'RemoveCardFromHandAction', player, target: card });
      r.submit({ type: 'PutCardInHandAction', player, summon: effect.card, summonWith: effect.with?.map(gained) });
    }
    for (const card of minions(deck)) {
      r.submit({ type: 'RemoveCardFromDeckAction', player, target: card });
      r.submit({ type: 'PutCardInDeckAction', player, summon: effect.card, summonWith: effect.with?.map(gained) });
    }
  },
  randomFromPool({ r, player }, effect) { findCards(r, player, effect.summonFrom, effect.count ?? 1, effect.with); },
  newHand({ r, player }, effect) {
    const held = r.state.players[player].hand.flatMap((i) => (i === null ? [] : [cardAt(r.state, i)]));
    const leaving = held.filter((card) => !has(card, 'ModifierCannotBeRemovedFromHand'));
    for (const target of leaving) r.submit({ type: 'RemoveCardFromHandAction', player, target });
    findCards(r, player, effect.summonFrom, effect.count - (held.length - leaving.length), effect.with);
  },
  equipRandom({ r, action, player, at }, effect) {
    for (const summon of pickSome(r, effect.summonFrom.flatMap((filter) => poolOf(r.ctx, filter)), effect.count)) {
      r.submit({ type: 'PlayCardSilentlyAction', player, source: spellOf(r, action), to: at, summon });
    }
  },
  transformRandomly({ r, player, unit }, effect) {
    if (!unit) return;
    if (!effect.sameCost) return become(r, player, unit, pickFromPool(r, effect.summonFrom, effect.except), [asTiredAs(unit)]);
    const cost = costOf(r.ctx, unit);
    const options = effect.summonFrom.flatMap((filter) => poolOf(r.ctx, { ...filter, cost })).filter((id) => id !== unit.id);
    if (options.length > 0) become(r, player, unit, options[r.randomInt(options.length)]!, [asTiredAs(unit)]);
  },
  rebirth({ r, action, player, at }, effect) {
    const source = unitStillAt(r, sourceOf(r, action));
    if (!source) return;
    const cost = costOf(r.ctx, source) + 1;
    r.submit({ type: 'KillAction', player, target: source });
    const options = effect.summonFrom.flatMap((filter) => poolOf(r.ctx, { ...filter, cost }));
    if (options.length === 0) return;
    const summon = options[r.randomInt(options.length)]!;
    if (!isBlocked(r, at)) r.submit({ type: 'PlayCardSilentlyAction', player, to: at, summon });
  },
  eggsHolding({ r, action, player, at }, effect) {
    const nth = action.counted ?? 0;
    action.counted = nth + 1;
    const summon = pickFromPool(r, [effect.summonFrom[nth]!]);
    if (!isBlocked(r, at)) r.submit({ type: 'PlayCardAction', player, to: at, summon: EGG, summonWith: [{ type: 'ModifierEgg', summon }] });
  },
  summonBesideEach({ r, action }, effect) {
    const spell = cardAt(r.state, must(action.target));
    summonBesideEach(r, spell, effect.card, unitsOnBoard(r).filter((u) => u.owner === spell.owner && effect.beside.includes(u.id)));
  },
  reviveDyingWishes({ r, player }) {
    const dead = dyingWishesLost(r, player);
    revive(r, player, dead, allTiles(r.ctx).filter((at) => !isBlocked(r, at)), dead.length);
  },
  randomCard({ r, player }, effect) {
    r.submit({
      type: 'PutCardInHandAction', player, summon: effect.from[r.randomInt(effect.from.length)]!,
      ...(effect.with ? { summonWith: effect.with } : {}),
    });
  },

  // ---- Intensify ----
  intensify({ r, action, player, unit }, effect) {
    if (!unit) return;
    const amount = effect.amount * timesCast(r, spellOf(r, action));
    r.submit({ type: effect.as === 'heal' ? 'HealAction' : 'DamageAction', player, target: unit, amount });
  },
  intensifyHealth({ r, action, player }, { health }) {
    const maxHP = health * timesCast(r, spellOf(r, action));
    for (const unit of unitsOnBoard(r)) if (unit.owner === player && !unit.general) applyModifier(r, unit, { type: 'Modifier', buffs: { maxHP } });
  },
  intensifySummon({ r, action, player }, { card, count }) {
    const source = spellOf(r, action);
    for (const to of pickSome(r, freeTilesAround(r, generalOf(r.state, player)), count * timesCast(r, source))) {
      r.submit({ type: 'PlayCardSilentlyAction', player, source, to, summon: card });
    }
  },
  intensifyCreep({ r, action, player }, { card }) {
    const source = spellOf(r, action);
    const isMine = (at: Position) => { const tile = tileAt(r, at); return tile?.id === card && tile.owner === player; };
    const enemies = unitsOnBoard(r).filter((u) => !u.general && u.owner !== player && !isMine(u));
    const times = timesCast(r, source);
    const under = pickSome(r, enemies, times);
    for (const { x, y } of under) r.submit({ type: 'PlayCardSilentlyAction', player, to: { x, y }, summon: card });
    const free = times > under.length ? allTiles(r.ctx).filter((at) => !isOurTile(r, at, source)) : [];
    for (const to of pickSome(r, free, times - under.length)) r.submit({ type: 'PlayCardSilentlyAction', player, source, to, summon: card });
  },
  intensifyLure({ r, action, player }) {
    const enemies = unitsOnBoard(r).filter((u) => !u.general && u.owner !== player && !isOnHalf(r.ctx, u, player));
    for (const source of pickSome(r, enemies, timesCast(r, spellOf(r, action)))) {
      r.submit({ type: 'RandomTeleportAction', player, source, option: player === 0 ? 'left' : 'right' });
    }
  },

  // ---- Coreshatter: the rest ----
  summonFromDeck({ r, player, at }, { card }) {
    const target = r.findInDeck(player, card);
    if (target && !isBlocked(r, at)) r.submit({ type: 'PlayCardSilentlyAction', player, to: at, target });
  },
  copiesToDeck({ r, player, unit }, { count }) {
    for (let i = 0; unit && i < count; i += 1) r.submit({ type: 'PutCardInDeckAction', player, summon: unit.id, summonWith: identityOf(r, unit) });
  },
  copyLastSpell({ r, action, player }, { count }) {
    const { id } = spellOf(r, action);
    const last = r.state.spellsCast.map((i) => cardAt(r.state, i)).filter((spell) => spell.owner === player && spell.id !== id).at(-1);
    for (let i = 0; last && i < count; i += 1) r.submit({ type: 'PutCardInDeckAction', player, summon: last.id });
  },
  drawAnother({ r, player, unit }) {
    const target = deckOf(r.state, player).find(({ id }) => id === unit?.id);
    if (target) r.submit({ type: 'DrawCardAction', player, target });
  },
  // In the order the deck first has them. Which copy, then where it goes.
  summonEach({ r, action, player }, { cards }) {
    const deck = deckOf(r.state, player).filter(({ id }) => cards.includes(id));
    for (const each of new Set(deck.map(({ id }) => id))) {
      const [target] = pickSome(r, deck.filter(({ id }) => id === each), 1);
      for (const to of pickSome(r, allTiles(r.ctx).filter((at) => !isBlocked(r, at)), 1)) {
        r.submit({ type: 'PlayCardSilentlyAction', player, source: spellOf(r, action), to, target: target! });
      }
    }
  },
  cloneToHand({ r, unit }) {
    if (!unit) return;
    const target = cloneUnit(r, unit, ownerOf(unit));
    target.damage = 0;
    r.submit({ type: 'PutCardInHandAction', player: ownerOf(unit), target });
  },
  drawIfTiles({ r, player }, { tile, atLeast, count }) {
    for (let i = 0; tilesOf(r, player, tile) >= atLeast && i < count; i += 1) r.submit({ type: 'DrawCardAction', player });
  },
  damageAllButOne({ r, player, unit }) { if (unit) r.submit({ type: 'DamageAction', player, target: unit, amount: statsOf(r.ctx, unit).hp - 1 }); },
  // The same cards change hands, not copies. All are picked before any leaves. The original doesn't notice that the deck
  // has changed, so for a while its owner's events reach these cards as well: a stolen minion can strike back twice.
  stealDeck({ r, player }) {
    const opponent = opponentOf(player);
    const { deck } = r.state.players[opponent];
    const room = r.state.players[player].hand.filter((i) => i === null).length;
    const stolen: Card[] = [];
    if (room > 0 && deck.length > 0) r.state.players[opponent].deckBefore = { cards: [...deck], since: r.nextIndex() };
    while (stolen.length < room && deck.length > 0) stolen.push(cardAt(r.state, deck.splice(r.randomInt(deck.length), 1)[0]!));
    for (const target of stolen) {
      r.submit({ type: 'RemoveCardFromDeckAction', target, option: 'changingHands' });
      r.submit({ type: 'PutCardInHandAction', player, target });
    }
  },
  drain({ r, player, unit }, { tile }) {
    if (!unit) return;
    const amount = Math.min(tilesOf(r, player, tile), statsOf(r.ctx, unit).hp);
    if (amount <= 0) return;
    r.submit({ type: 'HealAction', player, target: generalOf(r.state, player), amount });
    r.submit({ type: 'DamageAction', player, target: unit, amount });
  },
  stealMinion({ r, player }, { buff }) {
    const opponent = opponentOf(player);
    for (const minion of pickFromDeck(r, opponent, 'unit', 1)) {
      const copy = cloneUnit(r, minion, player);
      copy.unattached.push(gained(buff));
      r.submit({ type: 'RemoveCardFromDeckAction', target: minion });
      r.submit({ type: 'PutCardInHandAction', player, target: copy });
    }
  },
  repeatMinion({ r, player, at }, effect) {
    const last = r.state.minionsPlayed.filter((one) => (one.player === player) === (effect.whose === 'mine')).at(-1);
    if (!last || isBlocked(r, at)) return;
    const minion = cardAt(r.state, last.card);
    const what = { summon: minion.id, summonWith: identityOf(r, minion) }; // only what is still on it: if it has left the board, nothing
    if (effect.asEgg) r.submit({ type: 'PlayCardSilentlyAction', player, to: at, summon: EGG, summonWith: [{ type: 'ModifierEgg', ...what }] });
    else r.submit({ type: 'PlayCardSilentlyAction', player, to: at, ...what, summonWith: [...what.summonWith, ...(effect.with ?? []).map(gained)] });
  },
  exchange({ r, unit }) {
    if (!unit) return;
    const { atk } = statsOf(r.ctx, unit);
    const weaker = neighbours(r, unit).filter((u) => u.owner !== unit.owner && !u.general && statsOf(r.ctx, u).atk < atk);
    for (const target of [unit, ...weaker]) r.submit({ type: 'SwapUnitAllegianceAction', target });
  },
  remakeArtifact({ r, action, player, at }) {
    const worn = wornArtifacts(r.state, generalOf(r.state, player)).map(([first]) => first!.sourceCard);
    const lost = Object.values(r.state.cards).filter((c) => c.kind === 'artifact' && c.owner === player && c.playedBy !== undefined && !worn.includes(c.index))
      .sort((a, b) => a.playedBy! - b.playedBy!);
    for (const { id } of pickSome(r, lost, 1)) r.submit({ type: 'PlayCardSilentlyAction', player, source: spellOf(r, action), to: at, summon: id });
  },
  putInHand({ r, player }, { card }) { r.submit({ type: 'PutCardInHandAction', player, summon: card }); },
  reviveWith({ r, player }, { ability, count }) {
    const dead = r.fallenMinions(player).filter(({ id }) => unitDefinition(r.ctx, id).abilities?.some(({ type }) => type === ability));
    revive(r, player, dead, freeTilesAround(r, generalOf(r.state, player)), Math.min(count, dead.length));
  },
  // Generals can catch it. One with nobody to pass it on to still uses up a random number.
  spreadStun({ r, player }) {
    const next = unitsOnBoard(r).filter((u) => u.owner !== player && !u.general && isStunned(u)).map((unit) => {
      const near = neighbours(r, unit, anyUnitStillAt).filter((u) => u.owner === unit.owner && !isStunned(u));
      return near[r.randomInt(near.length)];
    });
    for (const unit of next) if (unit) applyModifier(r, unit, { type: 'ModifierStunnedVanar' });
  },
};

/** Brings back some of the dead. Tiles are picked first, then which minion goes on each. */
function revive(r: Resolver, player: PlayerIndex, dead: Card[], tiles: Position[], count: number): void {
  for (const to of pickSome(r, tiles, count)) {
    const [card] = dead.splice(r.randomInt(dead.length), 1);
    r.submit({ type: 'PlayCardSilentlyAction', player, to, summon: card!.id });
  }
}

/**
 * Your minions that died this turn or in the opponent's turn before it and are still gone, in the order
 * they died, each straight after what killed it. A minion is there once for every Dying Wish it was made with.
 */
function dyingWishesLost(r: Resolver, player: PlayerIndex): Card[] {
  const { fallenByCause, turn } = r.state;
  return [...fallenByCause[turn] ?? [], ...fallenByCause[turn - 1] ?? []].map((i) => cardAt(r.state, i))
    .filter((card) => card.removed && card.owner === player)
    .flatMap((card) => (unitDefinition(r.ctx, card.id).abilities ?? []).filter((spec) => BEHAVIOURS[spec.type].keyword === 'dyingWish').map(() => card));
}

/** Looks up the entry for this kind of effect, with the effect typed to match. */
const isOwn = (effect: Effect): effect is OwnEffect => effect.type in EFFECTS;
const run = <T extends OwnEffect['type']>(type: T, spot: Spot, effect: EffectOf<T>): void => EFFECTS[type](spot, effect);

function applyEffect(r: Resolver, action: Action, effect: Effect, at: Position): void {
  if (!isOwn(effect)) throw new Error(`Only the Rust kernel has the effect ${effect.type}`);
  const { player } = action;
  const unit = unitStillAt(r, at);
  if (effect.when && !isFor(r, effect.when, at, player)) return;
  const missed = !unit && ([0, 1] as const).some((p) => isHidden(generalOf(r.state, p)) && samePlace(generalOf(r.state, p), at));
  run(effect.type, { r, action, player, at, unit, missed }, effect);
}
