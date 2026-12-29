// Read-only questions about a game: stats, positions, reach and targets.

import type {
  Card, CardDefinition, GameState, Modifier, ModifierType, PlayerIndex, PoolEntry, PoolFilter, Position, Ruleset, SpellDefinition,
  Stat, Targets,
  UnitDefinition, UnitFilter,
} from './types.ts';

export interface Context {
  rules: Ruleset;
  cards: ReadonlyMap<number, CardDefinition>;
  /** In the order of the original's card cache. */
  pool: readonly PoolEntry[];
}

/** For something an action can't do without. */
export const must = <T>(value: T | null | undefined): T => {
  if (value == null) throw new Error('Action is missing something it needs');
  return value;
};

export const MECHAZ0R_PARTS = 5;
export const EGG = 411;

const ORTHOGONAL: Position[] = [{ x: -1, y: 0 }, { x: 1, y: 0 }, { x: 0, y: -1 }, { x: 0, y: 1 }];

export const samePlace = (a: Position, b: Position): boolean => a.x === b.x && a.y === b.y;

export const isAdjacent = (a: Position, b: Position): boolean => !samePlace(a, b)
  && Math.abs(a.x - b.x) <= 1 && Math.abs(a.y - b.y) <= 1;

export const onBoard = ({ rules }: Context, p: Position): boolean => Number.isInteger(p.x)
  && Number.isInteger(p.y) && p.x >= 0 && p.y >= 0
  && p.x < rules.board.columns && p.y < rules.board.rows;

/** Every tile, column by column, which is also the order random choices use. */
export function allTiles({ rules }: Context): Position[] {
  const tiles: Position[] = [];
  for (let x = 0; x < rules.board.columns; x += 1) {
    for (let y = 0; y < rules.board.rows; y += 1) tiles.push({ x, y });
  }
  return tiles;
}

export function cardAt(state: GameState, index: number): Card {
  const card = state.cards[index];
  if (!card) throw new Error(`No card with index ${index}`);
  return card;
}

/** IDs of the cards in the pool with these details, in the pool's order. A detail set to false must be missing. */
export const poolOf = ({ pool }: Pick<Context, 'pool'>, filter: PoolFilter): number[] => pool.filter((entry) => (
  Object.entries(filter).every(([detail, value]) => (entry[detail as keyof PoolEntry] ?? false) === value)
)).map(({ id }) => id);

/** A card's faction, as the original's card cache records it. */
export function factionOf({ pool }: Context, card: Card): number {
  const entry = pool.find(({ id }) => id === card.id);
  if (!entry) throw new Error(`Card ${card.id} is not in the pool`);
  return entry.faction;
}

export function definitionOf(ctx: Context, id: number): CardDefinition {
  const definition = ctx.cards.get(id);
  if (!definition) throw new Error(`Unknown card: ${id}`);
  return definition;
}

export function unitDefinition(ctx: Context, id: number): UnitDefinition {
  const definition = definitionOf(ctx, id);
  if (definition.kind && definition.kind !== 'unit') throw new Error(`${definition.name} is not a unit`);
  return definition;
}

/** Played and not yet removed. */
export const isActive = (card: Card): boolean => card.played && !card.removed;

export const boardCards = (state: GameState): Card[] => state.board.map((i) => cardAt(state, i));

/** A player's deck, in order. */
export const deckOf = (state: GameState, player: PlayerIndex): Card[] => state.players[player].deck.map((i) => cardAt(state, i));

/** The other player. For a card of nobody's, the first. */
export const opponentOf = (player: PlayerIndex | null): PlayerIndex => (player === 0 ? 1 : 0);

export const unitAt = (state: GameState, at: Position): Card | undefined => boardCards(state)
  .find((c) => c.kind === 'unit' && samePlace(c, at));

export function generalOf(state: GameState, player: PlayerIndex): Card {
  // Asked all the time, and generals are nearly always among the first cards made.
  for (let index = 1; index < state.nextIndex; index += 1) {
    const card = state.cards[index];
    if (card?.general && card.owner === player) return card;
  }
  throw new Error(`Player ${player + 1} has no general`);
}

// ---- Stats ----

export interface Stats {
  atk: number; maxHp: number; hp: number; speed: number; reach: number;
  attacks: number; moves: number;
}

/** Latest replacement first, then additions in the order applied. */
function applyBuffs(base: number, stat: Stat, modifiers: Modifier[]): number {
  const relevant = modifiers.filter((m) => m.buffs?.[stat] !== undefined);
  const rebase = relevant.filter((m) => m.rebased?.includes(stat)).at(-1);
  return relevant.filter((m) => !m.rebased?.includes(stat))
    .reduce((value, m) => (m.absolute?.includes(stat) ? 0 : value) + m.buffs![stat]!, rebase ? rebase.buffs![stat]! : base);
}

/** The first modifier that fixes a stat is the last one that counts, within its group. */
function upToFixed(modifiers: Modifier[], stat: Stat): Modifier[] {
  const first = modifiers.findIndex((m) => m.fixed?.includes(stat));
  return first === -1 ? modifiers : modifiers.slice(0, first + 1);
}

/** Shadow creep's damage, which is also shown as its Attack. */
export function creepDamage(state: GameState, card: Card): number {
  if (!has(card, 'ModifierStackingShadows')) return 0;
  const active = card.modifiers.filter((m) => m.active);
  // As many as its owner has, itself included. Abyssal Tormentors add to each other.
  const owned = boardCards(state).filter((c) => c.id === card.id && c.owner === card.owner).length;
  const more = active.filter((m) => m.type === 'ModifierStackingShadowsBonusDamageEqualNumberTiles').length * Math.max(0, owned - 1);
  return active.reduce((total, m) => (m.type === 'ModifierStackingShadowsBonusDamage' ? total * m.amount! : total), 1 + more);
}

/**
 * A unit's Attack as its card or the latest thing to replace it says. The original leaves out buffs that
 * only add, but not consistently: with an aura of any kind on the unit, buffs count alongside a replaced
 * printed Attack, and an aura that sets Attack brings the auras before it along.
 */
export function baseAtkOf(ctx: Context, card: Card): number { return baseOf(ctx, card, 'atk'); }

function baseOf(ctx: Context, card: Card, stat: 'atk' | 'maxHP'): number {
  const active = card.modifiers.filter((m) => m.active);
  const upToBase = (group: Modifier[]): Modifier[] | null => {
    const buffs = group.filter((m) => m.buffs?.[stat] !== undefined);
    let last: Modifier | undefined;
    for (const m of buffs) {
      if (!last && m.fixed?.includes(stat)) last = m;
      else if (m.rebased?.includes(stat) || m.absolute?.includes(stat)) last = m;
    }
    return last ? buffs.slice(0, buffs.indexOf(last) + 1) : null;
  };
  const definition = unitDefinition(ctx, card.id);
  const printed = stat === 'atk' ? definition.atk : card.baseHp ?? definition.hp;
  const own = active.filter((m) => !m.fromAura);
  const auras = active.filter((m) => m.fromAura);
  const base = upToBase(own);
  const last = base?.at(-1);
  if (base && last && !last.rebased?.includes(stat)) return Math.max(0, applyBuffs(printed, stat, base));
  const replaced = !last ? printed : auras.length === 0 ? last.buffs![stat]! : applyBuffs(printed, stat, own);
  const granted = upToBase(auras);
  return Math.max(0, granted ? applyBuffs(replaced, stat, granted) : replaced);
}

/** As `baseAtkOf`, for health. */
export function baseMaxHpOf(ctx: Context, card: Card): number { return baseOf(ctx, card, 'maxHP'); }

export function statsOf(ctx: Context, card: Card, withAuras = true): Stats {
  if (card.kind !== 'unit') return { atk: 0, maxHp: 0, hp: 0, speed: 0, reach: 0, attacks: 1, moves: 1 };
  const { atk, hp: printedHp, speed, reach } = unitDefinition(ctx, card.id);
  const hp = card.baseHp ?? printedHp;
  const active = card.modifiers.filter((m) => m.active);
  const own = active.filter((m) => !m.fromAura);
  const granted = active.filter((m) => withAuras && m.fromAura); // auras always come last
  const stat = (name: Stat, base: number) => {
    const fixedHere = own.some((m) => m.fixed?.includes(name)); // then auras don't count
    const value = fixedHere ? applyBuffs(base, name, upToFixed(own, name)) : applyBuffs(applyBuffs(base, name, own), name, upToFixed(granted, name));
    return Math.max(0, value);
  };
  const maxHp = stat('maxHP', hp);
  return {
    atk: stat('atk', atk),
    maxHp,
    hp: Math.max(0, maxHp - card.damage),
    speed: stat('speed', speed),
    reach: stat('reach', reach),
    attacks: stat('attacks', 1),
    moves: stat('moves', 1),
  };
}

/** What a card costs to play right now. Zero for anything that isn't in a deck. */
export function costOf(ctx: Context, card: Card): number {
  const definition = definitionOf(ctx, card.id);
  const active = card.modifiers.filter((m) => m.active);
  const fixed = active.find((m) => m.type === 'ModifierCostEqualGeneralHealth'); // nothing else counts
  if (fixed) return fixed.cost ?? 0;
  const own = active.filter((m) => !m.fromAura);
  const printed = definition.kind === 'tile' ? 0 : definition.cost;
  if (own.some((m) => m.fixed?.includes('manaCost'))) return Math.max(0, applyBuffs(printed, 'manaCost', upToFixed(own, 'manaCost')));
  return Math.max(0, applyBuffs(applyBuffs(printed, 'manaCost', own), 'manaCost', upToFixed(active.filter((m) => m.fromAura), 'manaCost')));
}

export function replacesAllowed(ctx: Context, state: GameState, player: PlayerIndex): number {
  const { modifiers } = generalOf(state, player);
  if (modifiers.some((m) => m.type === 'PlayerModifierCannotReplace')) return 0;
  return ctx.rules.replacesPerTurn + modifiers.reduce((sum, m) => sum + (m.active ? m.extraReplaces ?? 0 : 0), 0);
}

export const has = (card: Card, type: ModifierType): boolean => card.modifiers.some((m) => m.active && m.type === type);

const TRIALS: ReadonlySet<ModifierType> = new Set([
  'ModifierFateLyonarSmallMinionQuest', 'ModifierFateSonghaiMinionQuest', 'ModifierFateVetruvianMovementQuest', 'ModifierFateAbyssianDyingQuest',
  'ModifierFateMagmarBuffQuest', 'ModifierFateVanarTokenQuest', 'ModifierFateSingleton',
]);
/** A Mythron whose owner has yet to pass its trial. */
export const isLocked = (state: GameState, card: Card): boolean => card.modifiers.some((m) => m.active && TRIALS.has(m.type)
  && !(m.type === 'ModifierFateSingleton' ? state.players[card.owner!].noTwoAlike : m.fulfilled));

/**
 * An invulnerable unit. It takes up its tile, but the original leaves it out when it looks for units, for a
 * target or for anything else, except in the few places that ask for it.
 */
export const isHidden = (card: Card): boolean => has(card, 'ModifierInvulnerable');

/** Abilities that are subclasses of another in the original. Only some of its checks count them. */
const BUILT_ON: Partial<Record<ModifierType, ModifierType[]>> = {
  ModifierRanged: ['ModifierBandedRanged'],
  ModifierFlying: ['ModifierBandedFlying'],
  ModifierProvoke: ['ModifierBandedProvoke'],
  ModifierImmuneToAttacks: ['ModifierImmuneToAttacksByMinions'],
  ModifierStunned: ['ModifierStunnedVanar'],
  ModifierBlastAttack: ['ModifierBlastAttackStrong'],
  ModifierGrow: ['ModifierGrowPermanent'],
};
/** The original's hasActiveModifierClass: this ability, or one built on it. */
export const hasKind = (card: Card, type: ModifierType): boolean => has(card, type) || (BUILT_ON[type] ?? []).some((t) => has(card, t));

/** A general's Bloodbound Spell. Not every general in the original has one. The last card still changing it wins. */
export function spellOf(ctx: Context, general: Card): number | undefined {
  const changed = general.modifiers.filter((m) => m.active && m.type === 'PlayerModifierChangeSignatureCard').at(-1);
  return changed ? changed.card : baseSpellOf(ctx, general);
}

/** A general's own Bloodbound Spell, whatever cards in play make of it. */
export function baseSpellOf(ctx: Context, general: Card): number | undefined {
  const definition = definitionOf(ctx, general.id);
  return general.spell ?? ('spell' in definition ? definition.spell : undefined);
}

const bonusMana = (state: GameState, player: PlayerIndex): number => generalOf(state, player).modifiers
  .reduce((sum, m) => sum + (m.active ? m.bonusMana ?? 0 : 0), 0);

/** Mana available to spend, including active bonuses such as mana tiles. */
export const availableMana = (state: GameState, player: PlayerIndex): number => (
  Math.max(0, state.players[player].mana + bonusMana(state, player)));

/** Mana crystals, as gaining or losing one counts them: a mana tile's is one too, for the turn it lasts. */
export const manaCrystals = (state: GameState, player: PlayerIndex): number => state.players[player].maxMana + bonusMana(state, player);

// ---- Movement, reach and targets ----

/**
 * Acts by itself at the start of its owner's turn, and takes no orders: a Battle Pet, unless tamed.
 * A general that has become one can't be tamed.
 */
export const isUncontrollable = (card: Card): boolean => card.modifiers.some((m) => m.type === 'ModifierBattlePet')
  && (card.general || !card.modifiers.some((m) => m.type === 'ModifierTamedBattlePet'));

/** A Battle Pet never tires. */
export const isReady = (ctx: Context, card: Card): boolean => isUncontrollable(card)
  || (!card.exhausted && card.attacksMade < statsOf(ctx, card).attacks);

export const canMove = (ctx: Context, card: Card): boolean => isUncontrollable(card)
  || (isReady(ctx, card) && card.movesMade < statsOf(ctx, card).moves);

/**
 * Tiles a unit can go to. Only flyers can pass over enemies, and nothing can stop on a unit.
 * With `through`, also units on the way to one of those tiles that it is true for.
 */
export function reachableTiles(ctx: Context, state: GameState, unit: Card, through?: (blocker: Card) => boolean): Position[] {
  const { speed } = statsOf(ctx, unit);
  const flying = hasKind(unit, 'ModifierFlying');
  const seen = new Set<string>();
  const result: Position[] = [];
  /** Units on the way to each tile. */
  const passed = new Map<Position, Position[]>([[unit, []]]);
  let frontier: Position[] = [unit];
  for (let distance = 1; distance <= speed; distance += 1) {
    const next: Position[] = [];
    for (const node of frontier) {
      for (const step of ORTHOGONAL) {
        const at = { x: node.x + step.x, y: node.y + step.y };
        const key = `${at.x},${at.y}`;
        if (seen.has(key) || !onBoard(ctx, at)) continue;
        seen.add(key);
        const blocker = unitAt(state, at);
        const onTheWay = must(passed.get(node));
        passed.set(at, blocker && through?.(blocker) ? [...onTheWay, at] : onTheWay);
        if (!blocker) result.push(...onTheWay.filter((tile) => !result.includes(tile)), at);
        if (!blocker || blocker.owner === unit.owner || flying) next.push(at);
      }
    }
    frontier = next;
  }
  return result;
}

export const hasBlast = (card: Card): boolean => has(card, 'ModifierBlastAttack') || has(card, 'ModifierBlastAttackStrong');

export const inReach = (ctx: Context, unit: Card, at: Position): boolean => {
  // Its own tile is in reach too. That matters only when another unit shares it.
  const { reach } = statsOf(ctx, unit);
  if (hasBlast(unit) && (unit.x === at.x || unit.y === at.y)) return true;
  return Math.abs(unit.x - at.x) <= reach && Math.abs(unit.y - at.y) <= reach;
};

const PROVOKING: ModifierType[] = ['ModifierProvoke', 'ModifierBandedProvoke'];

export const isStunned = (card: Card): boolean => has(card, 'ModifierStunned') || has(card, 'ModifierStunnedVanar');

const provokes = (target: Card, unit: Card, types = PROVOKING): boolean => (
  target.modifiers.some((m) => m.active && types.includes(m.type) && m.coverage?.cards.includes(unit.index)));

/**
 * A provoked unit can only attack enemies that are provoking it. Ranged Provoke holds ranged
 * units in the same way, from anywhere. A unit held by both can attack either.
 */
export function mustAttackElsewhere(state: GameState, unit: Card, target: Card): boolean {
  const provokedByIt = has(unit, 'ModifierProvoked') && provokes(target, unit);
  if (has(unit, 'ModifierProvoked') && target.owner !== unit.owner && !provokedByIt
    && !(has(unit, 'ModifierRangedProvoked') && has(target, 'ModifierRangedProvoke'))) return true;
  return !provokedByIt && !target.modifiers.some((m) => m.type === 'ModifierRangedProvoke')
    && boardCards(state).some((card) => card.owner !== unit.owner && provokes(card, unit, ['ModifierRangedProvoke']));
}

/** One tile directly behind, as seen from the side the unit's owner started on. */
export const isBehind = (at: Position, unit: Card): boolean => at.y === unit.y
  && at.x === unit.x + (unit.owner === 0 ? -1 : 1);

const isNextToAlly = (state: GameState, player: PlayerIndex | null, at: Position): boolean => (
  boardCards(state).some((c) => c.kind === 'unit' && c.owner === player && isAdjacent(c, at)));

/** New units arrive next to any friendly unit, unless they have Airdrop. Dagona lands on another minion instead. */
export function canSummonAt(ctx: Context, state: GameState, card: Card, at: Position): boolean {
  const there = unitAt(state, at);
  if (has(card, 'ModifierAirdrop')) return onBoard(ctx, at) && !there;
  if (has(card, 'ModifierCustomSpawnOnOtherUnit')) return there !== undefined && !there.general && !isHidden(there);
  return onBoard(ctx, at) && !there && isNextToAlly(state, card.owner, at);
}

export const matches = (ctx: Context, unit: Card, filter: UnitFilter, player: PlayerIndex): boolean => unit.kind === 'unit' && !isHidden(unit)
  && (!unit.general || filter.generals === true)
  && (filter.side === 'any' || (filter.side === 'ally') === (unit.owner === player))
  && (!filter.only || filter.only.includes(unit.id))
  && (!filter.except || !filter.except.includes(unit.id))
  && (filter.maxAtk === undefined || statsOf(ctx, unit).atk <= filter.maxAtk)
  && (filter.maxCost === undefined || costOf(ctx, unit) <= filter.maxCost)
  && (filter.race === undefined || belongsTo(ctx, unit, filter.race))
  && (!filter.carrying || unit.modifiers.some((m) => filter.carrying!.includes(m.type)))
  && (!filter.having || has(unit, filter.having))
  && (!filter.havingKind || hasKind(unit, filter.havingKind))
  && (filter.damaged === undefined || (statsOf(ctx, unit).hp < statsOf(ctx, unit).maxHp) === filter.damaged)
  && (!filter.notBattlePet || !unit.modifiers.some((m) => m.type === 'ModifierBattlePet'))
  && (!filter.onEnemyHalf || isOnEnemyHalf(ctx, unit, player));

const isOnEnemyHalf = ({ rules }: Context, { x }: Position, player: PlayerIndex): boolean => (
  player === 0 ? x >= Math.floor(rules.board.columns / 2 + 1) : x <= Math.floor(rules.board.columns / 2 - 1));

/** The 2x2 square starting at a tile, or null if it doesn't fit. */
export function squareFrom(ctx: Context, { x, y }: Position): Position[] | null {
  const tiles = [{ x, y }, { x, y: y + 1 }, { x: x + 1, y }, { x: x + 1, y: y + 1 }];
  return tiles.every((tile) => onBoard(ctx, tile)) ? tiles : null;
}

const BLOCK = [[-1, 0], [1, 0], [0, -1], [0, 0], [0, 1], [-1, -1], [1, 1], [1, -1], [-1, 1]] as const;
/** A tile and its neighbours, or null if any of them is off the board. */
export function blockAround(ctx: Context, { x, y }: Position): Position[] | null {
  const tiles = BLOCK.map(([dx, dy]) => ({ x: x + dx, y: y + dy }));
  return tiles.every((tile) => onBoard(ctx, tile)) ? tiles : null;
}

/** The next tile towards the side the unit's owner plays against. */
export const inFrontOf = (unit: Card, { x, y }: Position = unit): Position => ({ x: x + (unit.owner === 0 ? 1 : -1), y });

const isOwnTile = (state: GameState, player: PlayerIndex, tile: number, at: Position): boolean => (
  boardCards(state).some((c) => c.kind === 'tile' && c.id === tile && c.owner === player && samePlace(c, at)));

/** Whether there is a unit here that can be targeted. */
const isSeen = (state: GameState, at: Position): boolean => boardCards(state).some((c) => c.kind === 'unit' && samePlace(c, at) && !isHidden(c));

/** Whether a spell, or the follow-up of `source`, can be aimed at a tile. */
export function canTarget(
  ctx: Context, state: GameState, player: PlayerIndex, targets: Targets, at: Position, source?: Card,
): boolean {
  if (!onBoard(ctx, at)) return false;
  const aroundEnemy = typeof targets === 'object' && 'near' in targets && targets.near === 'enemyGeneral'; // even where the card was aimed
  // Nor where the cards that led to this choice were aimed.
  for (let card = source; card && !aroundEnemy; card = card.followUpOf === undefined ? undefined : cardAt(state, card.followUpOf)) if (samePlace(card, at)) return false;
  if (targets === 'anywhere') return true;
  const unit = unitAt(state, at);
  if (targets === 'bargain') throw new Error('Only the Rust kernel has Dark Bargain');
  if (targets === 'square') return squareFrom(ctx, at) !== null;
  if (targets === 'middle') return blockAround(ctx, at) !== null;
  if (targets === 'notTopOrBottom') return at.y > 0 && at.y < ctx.rules.board.rows - 1;
  const those = (filter: UnitFilter) => boardCards(state).filter((c) => matches(ctx, c, filter, player));
  if ('ifTwo' in targets) return those(targets.ifTwo).length >= 2;
  if ('occupied' in targets) return boardCards(state).some((c) => samePlace(c, at));
  if ('intoFrontOfGeneral' in targets) {
    const front = inFrontOf(generalOf(state, player));
    return onBoard(ctx, front) && !isSeen(state, front) && unit !== undefined && matches(ctx, unit, targets, player);
  }
  const centre = targets.near === 'general' ? generalOf(state, player)
    : targets.near === 'enemyGeneral' ? generalOf(state, opponentOf(player)) : source;
  if (targets.near === 'allies') {
    if (!isNextToAlly(state, player, at)) return false;
  } else if (targets.near && !(centre && isAdjacent(centre, at))) return false;
  if ('anyTile' in targets) return true;
  if ('empty' in targets) {
    // Where the original looks for a unit in the way, rather than for an obstacle, it misses one that can't be targeted.
    const overlooks = targets.movesSource || targets.within !== undefined || targets.on !== undefined;
    if ((unit && !(overlooks && isHidden(unit))) || (targets.movesSource && !(source && unitAt(state, source)))) return false;

    if (targets.on !== undefined && !isOwnTile(state, player, targets.on, at)) return false;
    if (targets.behindEnemies && !boardCards(state).some((c) => c.kind === 'unit' && c.owner !== player && !isHidden(c) && isBehind(at, c))) return false;
    if (targets.ifFallen && fallenMinions(ctx, state, player).length === 0) return false;
    const start = targets.from === 'general' ? generalOf(state, player) : source;
    return targets.within === undefined
      || (start !== undefined && Math.abs(start.x - at.x) + Math.abs(start.y - at.y) <= targets.within);
  }
  if (targets.pair && those(targets).length < 2) return false;
  if (targets.notSpentEggs && unit?.id === EGG && !unit.modifiers.some((m) => m.type === 'ModifierEgg')) return false;
  if (targets.behindGeneral && !isBehind(at, generalOf(state, player))) return false;
  if (targets.spent && unit && isReady(ctx, unit)) return false;
  if (targets.awayFromGenerals && ([0, 1] as const).some((p) => isAdjacent(generalOf(state, p), at))) return false;
  if (targets.on !== undefined && !isOwnTile(state, player, targets.on, at)) return false;
  if (targets.attackedLastTurn && !(unit && state.turn > 1 && state.attackers[state.turn - 1]?.includes(unit.index))) return false;
  if (targets.ifTileFree !== undefined
    && !allTiles(ctx).some((t) => !isSeen(state, t) && isOwnTile(state, player, targets.ifTileFree!, t))) return false;
  if (targets.weakest && unit && those(targets).some((c) => statsOf(ctx, c).atk < statsOf(ctx, unit).atk)) return false;
  return unit !== undefined && matches(ctx, unit, targets, player);
}

/** Whether the unit on a tile can't be the target of this spell, or of a second choice it offers. */
export function shrugsOff(ctx: Context, state: GameState, spell: number, player: PlayerIndex, at: Position): boolean {
  const definition = definitionOf(ctx, spell);
  const unit = unitAt(state, at);
  return definition.kind === 'spell' && definition.direct === true
    && unit !== undefined && (has(unit, 'ModifierImmuneToSpells') || (unit.owner !== player && has(unit, 'ModifierImmuneToSpellsByEnemy')));
}

/** How far a player's MECHAZ0R is, in parts. */
export const mechaz0rProgress = (general: Card, counts: (m: Modifier) => boolean = () => true): number => general.modifiers.filter(counts)
  .reduce((sum, m) => sum + (m.type === 'PlayerModifierMechazorBuildProgress' ? m.amount! : 0)
    - (m.type === 'PlayerModifierMechazorSummoned' ? MECHAZ0R_PARTS : 0), 0);

/** What a general is wearing, oldest first: for each artifact, everything it gives. */
export function wornArtifacts(state: GameState, general: Card): Modifier[][] {
  const bySource = new Map<number | null, Modifier[]>();
  for (const m of general.modifiers) {
    if (m.durability !== undefined) bySource.set(m.sourceCard, [...bySource.get(m.sourceCard) ?? [], m]);
  }
  const playedBy = (source: number | null) => (source === null ? -1 : cardAt(state, source).playedBy ?? -1);
  return [...bySource].sort(([a], [b]) => playedBy(a) - playedBy(b)).map(([, modifiers]) => modifiers);
}

/** Those that something can destroy at random. */
export const destructibleArtifacts = ({ rules }: Context, state: GameState, general: Card): Modifier[][] => wornArtifacts(state, general)
  .filter((given) => rules.brokenArtifactsCount || given.some((m) => m.durability! > 0));

/** A player's dead minions, latest turn first, with any that have died in a step not yet over. */
export function fallenMinions({ rules }: Context, state: GameState, player: PlayerIndex, step?: { turn: number; deaths: number[] }): Card[] {
  const turns = state.fallen.map((list) => [...list]);
  if (step) {
    while (turns.length <= step.turn) turns.push([]);
    turns[step.turn]!.push(...step.deaths);
  }
  // Once a turn has ended and until the next one starts, the original lists it twice: as the
  // turn being played and as the latest finished one.
  if (state.turnEnded) turns.splice(state.turn, 0, [...turns[state.turn - 1] ?? []]);
  if (rules.latestDeathFirst) for (const turn of turns) turn.reverse();
  return turns.reverse().flat().map((i) => cardAt(state, i)).filter((card) => card.removed && card.owner === player);
}

/** The choice the current player has to make before doing anything else, if any. */
export function pendingChoice(state: GameState) {
  const index = state.followUp?.card;
  if (index == null) return null;
  const card = cardAt(state, index);
  return { card, followUp: state.followUp!.choice };
}

/** The current player's Bloodbound Spell. */
export function bloodboundSpell(ctx: Context, state: GameState): { card: Card; definition: SpellDefinition } | null {
  const { spell } = state.players[state.current];
  if (spell === null) return null;
  const card = cardAt(state, spell);
  const definition = definitionOf(ctx, card.id);
  return definition.kind === 'spell' ? { card, definition } : null;
}

export const raceOf = (ctx: Context, card: Card): number | undefined => {
  const definition = definitionOf(ctx, card.id);
  return 'race' in definition ? definition.race : undefined;
};

/**
 * Whether a card counts as one of a tribe, as the original asks it almost everywhere. Ghoulie's
 * ability makes it every tribe, working or not, and the original's "no tribe" is a tribe too.
 */
export const belongsTo = (ctx: Context, card: Card, race: number): boolean => (raceOf(ctx, card) ?? NO_TRIBE) === race
  || inEveryTribe(card);
/** Not of the original's "no tribe", as Feralu asks. */
export const hasTribe = (ctx: Context, card: Card): boolean => (raceOf(ctx, card) ?? NO_TRIBE) !== NO_TRIBE || inEveryTribe(card);
const inEveryTribe = (card: Card) => [...card.modifiers, ...card.unattached].some((m) => m.type === 'ModifierBelongsToAllRaces');
const NO_TRIBE = 0;
