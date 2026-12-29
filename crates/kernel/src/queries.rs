//! Read-only questions about a game: stats, positions, reach and targets. As `queries.ts`.

use crate::names::ModifierType as T;
use crate::rules::{D2_EGG, EGG, MECHAZ0R_PARTS};
use crate::types::*;
use std::collections::HashMap;
use std::sync::Arc;

pub struct Context {
    pub rules: Ruleset,
    pub cards: HashMap<u32, Definition>,
    /// In the order of the original's card cache.
    pub pool: Vec<PoolEntry>,
}
impl Context {
    pub fn definition(&self, id: u32) -> &Definition {
        self.cards.get(&id).unwrap_or_else(|| panic!("Unknown card: {id}"))
    }
    pub fn unit(&self, id: u32) -> &Definition {
        let definition = self.definition(id);
        assert!(definition.kind == Kind::Unit, "{} is not a unit", definition.name);
        definition
    }
    /// IDs of the cards in the pool with these details, in the pool's order.
    pub fn pool_of(&self, filter: &PoolFilter) -> impl Iterator<Item = u32> {
        self.pool.iter().filter(|entry| !entry.never_random && filter.matches(entry)).map(|entry| entry.id)
    }
    /// A card's faction, as the original's card cache records it.
    pub fn faction_of(&self, card: &Card) -> u32 {
        self.pool.iter().find(|entry| entry.id == card.id).unwrap_or_else(|| panic!("Card {} is not in the pool", card.id)).faction
    }
    pub fn on_board(&self, p: Position) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.rules.board.columns && p.y < self.rules.board.rows
    }
    /// Every tile, column by column, which is also the order random choices use.
    pub fn all_tiles(&self) -> impl Iterator<Item = Position> + use<> {
        let Board { columns, rows } = self.rules.board;
        (0..columns).flat_map(move |x| (0..rows).map(move |y| at(x, y)))
    }
}

impl GameState {
    pub fn card(&self, ix: Ix) -> &Card {
        &self.cards[ix.0 as usize]
    }
    pub fn card_mut(&mut self, ix: Ix) -> &mut Card {
        Arc::make_mut(&mut self.cards[ix.0 as usize])
    }
    pub fn all_cards(&self) -> impl Iterator<Item = Ix> + use<> {
        (0..self.cards.len() as u32).map(Ix)
    }
    pub fn board_cards(&self) -> impl Iterator<Item = (Ix, &Card)> {
        self.board.iter().map(|&ix| (ix, self.card(ix)))
    }
    pub fn player(&self, player: Player) -> &PlayerState {
        &self.players[player as usize]
    }
    pub fn player_mut(&mut self, player: Player) -> &mut PlayerState {
        &mut self.players[player as usize]
    }
    /// Cards in a hand, by slot, without the free ones.
    pub fn hand_of(&self, player: Player) -> Vec<Ix> {
        self.player(player).hand.iter().flatten().copied().collect()
    }
    pub fn general_of(&self, player: Player) -> Ix {
        // Asked all the time, and generals are nearly always among the first cards made.
        let found = self.cards.iter().position(|card| card.general && card.owner == Some(player));
        Ix(found.unwrap_or_else(|| panic!("Player {} has no general", player + 1)) as u32)
    }
    pub fn general(&self, player: Player) -> &Card {
        self.card(self.general_of(player))
    }
    pub fn unit_at(&self, at: Position) -> Option<Ix> {
        self.board_cards().find(|(_, c)| c.kind == Kind::Unit && c.at == at).map(|(ix, _)| ix)
    }
}

pub fn is_adjacent(a: Position, b: Position) -> bool {
    a != b && (a.x - b.x).abs() <= 1 && (a.y - b.y).abs() <= 1
}

/// The other player. For a card of nobody's, the first.
pub fn opponent_of(player: impl Into<Option<Player>>) -> Player {
    if player.into() == Some(0) { 1 } else { 0 }
}

/// Played and not yet removed.
pub fn is_active(card: &Card) -> bool {
    card.played && !card.removed
}

// ---- Stats ----

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub atk: i32,
    pub max_hp: i32,
    pub hp: i32,
    pub speed: i32,
    pub reach: i32,
    pub attacks: i32,
    pub moves: i32,
}

/// Latest replacement first, then additions in the order applied. With `up_to_fixed`, the first modifier that fixes
/// the stat is the last one that counts.
fn apply_buffs<'a>(base: i32, stat: Stat, modifiers: impl Iterator<Item = &'a Modifier>, up_to_fixed: bool) -> i32 {
    let (mut base, mut added, mut replaced) = (base, 0, false);
    for m in modifiers {
        // Krazed's, once its owner has enough mana. Like any other, an aura still changes it.
        let krazed = || if stat == Stat::ManaCost && m.ty == T::ModifierCostBasedOnAvailableMana { m.rare.as_ref()?.cost } else { None };
        if let Some(by) = m.buff_of(stat).or_else(krazed) {
            if m.rebased.contains(&stat) {
                base = by;
            } else if m.absolute.contains(&stat) {
                (added, replaced) = (by, true);
            } else {
                added += by;
            }
        }
        if up_to_fixed && m.fixed.contains(&stat) {
            break;
        }
    }
    if replaced { added } else { base + added }
}

/// Shadow creep's damage, which is also shown as its Attack.
pub fn creep_damage(state: &GameState, card: &Card) -> i32 {
    if !has(card, T::ModifierStackingShadows) {
        return 0;
    }
    // As many as its owner has, itself included. Abyssal Tormentors add to each other.
    let owned = state.board_cards().filter(|(_, c)| c.id == card.id && c.owner == card.owner).count() as i32;
    let base = card.modifiers.iter().find(|m| m.ty == T::ModifierStackingShadows).and_then(|m| m.amount).unwrap_or(1);
    let active = || card.modifiers.iter().filter(|m| m.active);
    let more = active().filter(|m| m.ty == T::ModifierStackingShadowsBonusDamageEqualNumberTiles).count() as i32 * (owned - 1).max(0);
    // The original's multiply, and Duelyst II's add.
    let bonuses = || active().filter(|m| m.ty == T::ModifierStackingShadowsBonusDamage);
    let added: i32 = bonuses().filter(|m| m.duelyst2).map(|m| m.amt()).sum();
    bonuses().filter(|m| !m.duelyst2).fold(base + more + added, |total, m| total * m.amt())
}

/// A unit's Attack or health as its card or the latest thing to replace it says. The original leaves out buffs that
/// only add, but not consistently: with an aura of any kind on the unit, buffs count alongside a replaced
/// printed Attack, and an aura that sets Attack brings the auras before it along.
fn base_of(ctx: &Context, card: &Card, stat: Stat) -> i32 {
    let up_to_base = |from_aura: bool| -> Option<Vec<&Modifier>> {
        let mut buffs: Vec<_> = card.modifiers.iter().filter(|m| m.active && m.from_aura == from_aura && m.buff_of(stat).is_some()).collect();
        let mut last = None;
        for (i, m) in buffs.iter().enumerate() {
            if (last.is_none() && m.fixed.contains(&stat)) || m.rebased.contains(&stat) || m.absolute.contains(&stat) {
                last = Some(i);
            }
        }
        buffs.truncate(last? + 1);
        Some(buffs)
    };
    let definition = ctx.unit(card.id);
    let printed = if stat == Stat::Atk { definition.atk } else { card.base_hp.unwrap_or(definition.hp) };
    let replaced = match up_to_base(false) {
        None => printed,
        Some(base) => {
            let last = base[base.len() - 1];
            if !last.rebased.contains(&stat) {
                return apply_buffs(printed, stat, base.into_iter(), false).max(0);
            }
            if card.modifiers.iter().any(|m| m.active && m.from_aura) {
                apply_buffs(printed, stat, card.modifiers.iter().filter(|m| m.active && !m.from_aura), false)
            } else {
                last.buff_of(stat).unwrap_or(0)
            }
        }
    };
    up_to_base(true).map_or(replaced, |granted| apply_buffs(replaced, stat, granted.into_iter(), false)).max(0)
}
pub fn base_atk_of(ctx: &Context, card: &Card) -> i32 {
    base_of(ctx, card, Stat::Atk)
}
pub fn base_max_hp_of(ctx: &Context, card: &Card) -> i32 {
    base_of(ctx, card, Stat::MaxHp)
}

fn stat_of(card: &Card, stat: Stat, base: i32, with_auras: bool) -> i32 {
    let own = || card.modifiers.iter().filter(|m| m.active && !m.from_aura);
    let fixed_here = own().any(|m| m.fixed.contains(&stat)); // then auras don't count
    let value = apply_buffs(base, stat, own(), fixed_here);
    if fixed_here || !with_auras {
        return value.max(0);
    }
    apply_buffs(value, stat, card.modifiers.iter().filter(|m| m.active && m.from_aura), true).max(0) // auras always come last
}

pub fn stats_of(ctx: &Context, card: &Card) -> Stats {
    all_stats(ctx, card, true)
}
pub fn stats_without_auras(ctx: &Context, card: &Card) -> Stats {
    all_stats(ctx, card, false)
}
fn all_stats(ctx: &Context, card: &Card, with_auras: bool) -> Stats {
    if card.kind != Kind::Unit {
        return Stats { attacks: 1, moves: 1, ..Stats::default() };
    }
    let definition = ctx.unit(card.id);
    let stat = |stat, base| stat_of(card, stat, base, with_auras);
    let max_hp = stat(Stat::MaxHp, card.base_hp.unwrap_or(definition.hp));
    Stats {
        atk: stat(Stat::Atk, definition.atk),
        max_hp,
        hp: (max_hp - card.damage).max(0),
        speed: stat(Stat::Speed, definition.speed),
        reach: stat(Stat::Reach, definition.reach),
        attacks: stat(Stat::Attacks, 1),
        moves: stat(Stat::Moves, 1),
    }
}

/// What a card costs to play right now. Zero for anything that isn't in a deck.
pub fn cost_of(ctx: &Context, card: &Card) -> i32 {
    let fixed = card.modifiers.iter().find(|m| m.active && m.ty == T::ModifierCostEqualGeneralHealth); // nothing else counts
    if let Some(fixed) = fixed {
        return fixed.rare.as_ref().and_then(|r| r.cost).unwrap_or(0);
    }
    stat_of(card, Stat::ManaCost, ctx.definition(card.id).cost, true)
}

/// Whose deck a player replaces from: the opponent's while there is a Mindwarper.
pub fn replaces_from(state: &GameState, player: Player) -> Player {
    if has(state.general(player), T::PlayerModifierReplaceRedirection) { 1 - player } else { player }
}
pub fn replaces_allowed(ctx: &Context, state: &GameState, player: Player) -> i32 {
    let modifiers = &state.general(player).modifiers;
    if modifiers.iter().any(|m| m.ty == T::PlayerModifierCannotReplace) {
        return 0;
    }
    ctx.rules.replaces_per_turn + modifiers.iter().filter(|m| m.active).map(|m| m.extra_replaces).sum::<i32>()
}

pub fn has(card: &Card, ty: T) -> bool {
    card.modifiers.iter().any(|m| m.ty == ty && m.active)
}
/// Whether it is there, working or not.
pub fn carries(card: &Card, ty: T) -> bool {
    card.modifiers.iter().any(|m| m.ty == ty)
}

/// A Mythron whose owner has yet to pass its trial. `owner` is whoever holds it.
pub fn is_locked(state: &GameState, card: &Card, owner: Option<Player>) -> bool {
    card.modifiers.iter().any(|m| {
        m.active
            && match m.ty {
                T::ModifierFateSingleton => !state.player(owner.expect("an owner")).no_two_alike,
                T::ModifierFateLyonarSmallMinionQuest
                | T::ModifierFateSonghaiMinionQuest
                | T::ModifierFateVetruvianMovementQuest
                | T::ModifierFateAbyssianDyingQuest
                | T::ModifierFateMagmarBuffQuest
                | T::ModifierFateVanarTokenQuest => !m.fulfilled(),
                _ => false,
            }
    })
}

/// An invulnerable unit. It takes up its tile, but the original leaves it out when it looks for units, for a
/// target or for anything else, except in the few places that ask for it.
pub fn is_hidden(card: &Card) -> bool {
    has(card, T::ModifierInvulnerable)
}

/// The original's hasActiveModifierClass: this ability, or one that is a subclass of it. Only some of its checks count those.
pub fn has_kind(card: &Card, ty: T) -> bool {
    let built_on = match ty {
        T::ModifierRanged => Some(T::ModifierBandedRanged),
        T::ModifierFlying => Some(T::ModifierBandedFlying),
        T::ModifierProvoke => Some(T::ModifierBandedProvoke),
        T::ModifierImmuneToAttacks => Some(T::ModifierImmuneToAttacksByMinions),
        T::ModifierStunned => Some(T::ModifierStunnedVanar),
        T::ModifierBlastAttack => Some(T::ModifierBlastAttackStrong),
        T::ModifierGrow => Some(T::ModifierGrowPermanent),
        _ => None,
    };
    has(card, ty) || built_on.is_some_and(|other| has(card, other))
}

/// A general's Bloodbound Spell. Not every general in the original has one. The last card still changing it wins.
pub fn spell_of(ctx: &Context, general: &Card) -> Option<u32> {
    match general.modifiers.iter().rfind(|m| m.active && m.ty == T::PlayerModifierChangeSignatureCard) {
        Some(changed) => changed.card,
        None => base_spell_of(ctx, general),
    }
}
/// A general's own Bloodbound Spell, whatever cards in play make of it.
pub fn base_spell_of(ctx: &Context, general: &Card) -> Option<u32> {
    general.spell.or(ctx.definition(general.id).spell)
}

fn bonus_mana(state: &GameState, player: Player) -> i32 {
    state.general(player).modifiers.iter().filter(|m| m.active).map(|m| m.bonus_mana.unwrap_or(0)).sum()
}
/// Mana available to spend, including active bonuses such as mana tiles.
pub fn available_mana(state: &GameState, player: Player) -> i32 {
    (state.player(player).mana + bonus_mana(state, player)).max(0)
}
/// Mana crystals, as gaining or losing one counts them: a mana tile's is one too, for the turn it lasts.
pub fn mana_crystals(state: &GameState, player: Player) -> i32 {
    state.player(player).max_mana + bonus_mana(state, player)
}

/// The most mana crystals a player can have.
pub fn mana_limit(ctx: &Context, state: &GameState, player: Player) -> i32 {
    ctx.rules.max_mana + state.general(player).modifiers.iter().filter(|m| m.active).map(|m| m.bonus_mana_limit).sum::<i32>()
}

// ---- Movement, reach and targets ----

/// Acts by itself at the start of its owner's turn, and takes no orders: a Battle Pet, unless tamed.
/// A general that has become one can't be tamed.
pub fn is_uncontrollable(card: &Card) -> bool {
    carries(card, T::ModifierBattlePet) && (card.general || !carries(card, T::ModifierTamedBattlePet))
}

/// A Battle Pet never tires.
pub fn is_ready(card: &Card) -> bool {
    is_uncontrollable(card) || (!card.exhausted && card.attacks_made < attacks_of(card))
}
/// A card that isn't a unit has one of each, as in `stats_of`.
fn attacks_of(card: &Card) -> i32 {
    if card.kind == Kind::Unit { stat_of(card, Stat::Attacks, 1, true) } else { 1 }
}
pub fn can_move(card: &Card) -> bool {
    let moves = || if card.kind == Kind::Unit { stat_of(card, Stat::Moves, 1, true) } else { 1 };
    is_uncontrollable(card) || (is_ready(card) && card.moves_made < moves())
}

const ORTHOGONAL: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// Tiles a unit can go to. Only flyers can pass over enemies, and nothing can stop on a unit.
/// With `through`, also units on the way to one of those tiles that it is true for.
pub fn reachable_tiles(ctx: &Context, state: &GameState, unit: &Card, through: impl Fn(&Card) -> bool) -> Vec<Position> {
    let speed = stats_of(ctx, unit).speed;
    let flying = has_kind(unit, T::ModifierFlying);
    let (columns, rows) = (ctx.rules.board.columns, ctx.rules.board.rows);
    let slot = |p: Position| (p.x * rows + p.y) as usize;
    let mut blockers: Vec<Option<Ix>> = vec![None; (columns * rows) as usize];
    for (ix, card) in state.board_cards() {
        if card.kind == Kind::Unit && ctx.on_board(card.at) && blockers[slot(card.at)].is_none() {
            blockers[slot(card.at)] = Some(ix);
        }
    }
    // Marrowgrinder
    let eats =
        |blocker: &Card| has(unit, T::ModifierConsumeDrawAndHealGeneral) && blocker.owner == unit.owner && !blocker.general && blocker.at != unit.at;
    let mut seen = vec![false; blockers.len()];
    let mut result: Vec<Position> = Vec::new();
    // With each tile, the units on the way to it.
    let mut frontier: Vec<(Position, Vec<Position>)> = vec![(unit.at, Vec::new())];
    for _ in 0..speed {
        let mut next = Vec::new();
        for (node, on_the_way) in &frontier {
            for (dx, dy) in ORTHOGONAL {
                let tile = at(node.x + dx, node.y + dy);
                if !ctx.on_board(tile) || std::mem::replace(&mut seen[slot(tile)], true) {
                    continue;
                }
                let blocker = blockers[slot(tile)].map(|ix| state.card(ix));
                let mut passed = on_the_way.clone();
                match blocker {
                    Some(blocker) if eats(blocker) => result.push(tile),
                    Some(blocker) if through(blocker) => passed.push(tile),
                    Some(_) => {}
                    None => {
                        for &way in on_the_way {
                            if !result.contains(&way) {
                                result.push(way);
                            }
                        }
                        result.push(tile);
                    }
                }
                if blocker.is_none_or(|b| b.owner == unit.owner || flying) {
                    next.push((tile, passed));
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    result
}

pub fn has_blast(card: &Card) -> bool {
    has(card, T::ModifierBlastAttack) || has(card, T::ModifierBlastAttackStrong)
}

/// Its own tile is in reach too. That matters only when another unit shares it.
pub fn in_reach(ctx: &Context, unit: &Card, tile: Position) -> bool {
    if has_blast(unit) && (unit.at.x == tile.x || unit.at.y == tile.y) {
        return true;
    }
    let reach = stats_of(ctx, unit).reach;
    (unit.at.x - tile.x).abs() <= reach && (unit.at.y - tile.y).abs() <= reach
}

pub fn is_stunned(card: &Card) -> bool {
    has(card, T::ModifierStunned) || has(card, T::ModifierStunnedVanar)
}

fn provokes(target: &Card, unit: Ix, types: &[T]) -> bool {
    target.modifiers.iter().any(|m| m.active && types.contains(&m.ty) && m.coverage.as_ref().is_some_and(|c| c.cards.contains(&unit)))
}

/// A provoked unit can only attack enemies that are provoking it. Ranged Provoke holds ranged
/// units in the same way, from anywhere. A unit held by both can attack either.
pub fn must_attack_elsewhere(state: &GameState, unit_ix: Ix, target: &Card) -> bool {
    let unit = state.card(unit_ix);
    let provoked = has(unit, T::ModifierProvoked);
    let provoked_by_it = provoked && provokes(target, unit_ix, &[T::ModifierProvoke, T::ModifierBandedProvoke]);
    let ranged_too = || has(unit, T::ModifierRangedProvoked) && has(target, T::ModifierRangedProvoke);
    if provoked && target.owner != unit.owner && !provoked_by_it && !ranged_too() {
        return true;
    }
    !provoked_by_it
        && !carries(target, T::ModifierRangedProvoke)
        && state.board_cards().any(|(_, card)| card.owner != unit.owner && provokes(card, unit_ix, &[T::ModifierRangedProvoke]))
}

/// One tile directly behind, as seen from the side the unit's owner started on.
pub fn is_behind(tile: Position, unit: &Card) -> bool {
    tile.y == unit.at.y && tile.x == unit.at.x + if unit.owner == Some(0) { -1 } else { 1 }
}
pub fn behind(unit: &Card) -> Position {
    at(unit.at.x + if unit.owner == Some(0) { -1 } else { 1 }, unit.at.y)
}
/// The next tile towards the side the unit's owner plays against.
pub fn in_front_of(unit: &Card, tile: Position) -> Position {
    at(tile.x + if unit.owner == Some(0) { 1 } else { -1 }, tile.y)
}

fn is_next_to_ally(state: &GameState, player: Option<Player>, tile: Position) -> bool {
    state.board_cards().any(|(_, c)| c.kind == Kind::Unit && c.owner == player && is_adjacent(c.at, tile))
}

/// New units arrive next to any friendly unit, unless they have Airdrop. Dagona lands on another minion instead.
pub fn can_summon_at(ctx: &Context, state: &GameState, card: &Card, owner: Player, tile: Position) -> bool {
    // Battlefield Warden: not in the row or the column of the minion that gave the card this.
    let is_blocked = |m: &Modifier| {
        let giver = m.parent.and_then(|parent| state.board_cards().find(|(_, c)| c.modifiers.iter().any(|m| m.index == parent)));
        giver.is_some_and(|(_, c)| if m.ty == T::ModifierCustomSpawnBlockRow { c.at.y == tile.y } else { c.at.x == tile.x })
    };
    let blocks = card.modifiers.iter().filter(|m| m.active && matches!(m.ty, T::ModifierCustomSpawnBlockRow | T::ModifierCustomSpawnBlockColumn));
    if blocks.into_iter().any(is_blocked) {
        return false;
    }
    let there = state.unit_at(tile).map(|ix| state.card(ix));
    if has(card, T::ModifierAirdrop) {
        return ctx.on_board(tile) && there.is_none();
    }
    if has(card, T::ModifierAugment) && there.is_some_and(|unit| !unit.general && !is_hidden(unit)) {
        return true;
    }
    if has(card, T::ModifierCustomSpawnOnOtherUnit) {
        return there.is_some_and(|unit| !unit.general && !is_hidden(unit));
    }
    ctx.on_board(tile) && there.is_none() && is_next_to_ally(state, Some(owner), tile)
}

pub fn matches(ctx: &Context, unit: &Card, filter: &UnitFilter, player: Player) -> bool {
    let is_ally = unit.owner == Some(player);
    let hurt = || {
        let stats = stats_of(ctx, unit);
        stats.hp < stats.max_hp
    };
    unit.kind == Kind::Unit
        && !is_hidden(unit)
        && (!unit.general || filter.generals)
        && (filter.side == Side::Any || (filter.side == Side::Ally) == is_ally)
        && filter.only.as_ref().is_none_or(|only| only.contains(&unit.id))
        && filter.except.as_ref().is_none_or(|except| !except.contains(&unit.id))
        && filter.max_atk.is_none_or(|most| stats_of(ctx, unit).atk <= most)
        && filter.max_cost.is_none_or(|most| cost_of(ctx, unit) <= most)
        && filter.race.is_none_or(|race| belongs_to(ctx, unit, race))
        && filter.carrying.as_ref().is_none_or(|types| unit.modifiers.iter().any(|m| types.contains(&m.ty)))
        && filter.having.is_none_or(|ty| has(unit, ty))
        && filter.having_kind.is_none_or(|ty| has_kind(unit, ty))
        && filter.damaged.is_none_or(|wanted| hurt() == wanted)
        && (!filter.not_battle_pet || !carries(unit, T::ModifierBattlePet))
        && filter.not_race.is_none_or(|race| !belongs_to(ctx, unit, race))
        && filter.token_or.is_none_or(|ty| is_token(ctx, unit) || carries(unit, ty))
        && (!filter.on_enemy_half || is_on_half(ctx, unit.at, opponent_of(player)))
}

/// Which half of the board a player starts on. The middle column is nobody's.
pub fn is_on_half(ctx: &Context, tile: Position, player: Player) -> bool {
    let columns = ctx.rules.board.columns;
    if player == 0 { tile.x < columns / 2 } else { tile.x > columns / 2 }
}

/// The 2x2 square starting at a tile, or none if it doesn't fit.
pub fn square_from(ctx: &Context, Position { x, y }: Position) -> Option<Vec<Position>> {
    let tiles = vec![at(x, y), at(x, y + 1), at(x + 1, y), at(x + 1, y + 1)];
    tiles.iter().all(|&tile| ctx.on_board(tile)).then_some(tiles)
}
const BLOCK: [(i32, i32); 9] = [(-1, 0), (1, 0), (0, -1), (0, 0), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)];
/// A tile and its neighbours, or none if any of them is off the board.
pub fn block_around(ctx: &Context, Position { x, y }: Position) -> Option<Vec<Position>> {
    let tiles: Vec<_> = BLOCK.iter().map(|&(dx, dy)| at(x + dx, y + dy)).collect();
    tiles.iter().all(|&tile| ctx.on_board(tile)).then_some(tiles)
}

fn is_own_tile(state: &GameState, player: Player, tile: u32, place: Position) -> bool {
    state.board_cards().any(|(_, c)| c.kind == Kind::Tile && c.id == tile && c.owner == Some(player) && c.at == place)
}
/// Whether there is a unit here that can be targeted.
fn is_seen(state: &GameState, place: Position) -> bool {
    state.board_cards().any(|(_, c)| c.kind == Kind::Unit && c.at == place && !is_hidden(c))
}

/// Whether a spell, or the follow-up of `source`, can be aimed at a tile.
pub fn can_target(ctx: &Context, state: &GameState, player: Player, targets: &Targets, tile: Position, source: Option<Ix>) -> bool {
    if !ctx.on_board(tile) {
        return false;
    }
    let source = source.map(|ix| state.card(ix));
    let near = match targets {
        Targets::Tile(t) => t.near,
        Targets::Unit(_, t) => t.near,
        _ => None,
    };
    // Nor where the cards that led to this choice were aimed. Only Rasha's Curse can be, and Duelyst II's Counterpoise.
    let again = matches!(targets, Targets::Unit(_, t) if t.again) || near == Some(Near::EnemyGeneral);
    let again = again || matches!(targets, Targets::Bargain);
    if !again && std::iter::successors(source, |s| Some(state.card(s.follow_up_of?))).any(|s| s.at == tile) {
        return false;
    }
    let those = |filter: &UnitFilter| state.board_cards().filter(|(_, c)| matches(ctx, c, filter, player)).count();
    let is_near = || match near {
        None => true,
        Some(Near::Allies) => is_next_to_ally(state, Some(player), tile),
        Some(Near::General) => is_adjacent(state.general(player).at, tile),
        Some(Near::EnemyGeneral) => is_adjacent(state.general(opponent_of(player)).at, tile),
        Some(Near::Source) => source.is_some_and(|s| is_adjacent(s.at, tile)),
    };
    let unit = state.unit_at(tile).map(|ix| (ix, state.card(ix)));
    match targets {
        Targets::Anywhere => true,
        Targets::Square => square_from(ctx, tile).is_some(),
        Targets::Middle => block_around(ctx, tile).is_some(),
        Targets::NotTopOrBottom => tile.y > 0 && tile.y < ctx.rules.board.rows - 1,
        Targets::IfTwo(filter) => those(filter) >= 2,
        // It costs another card in hand. Each of its spells is there once.
        Targets::Bargain => {
            let others = state.hand_of(player).len() - usize::from(source.is_none());
            let mut before = std::iter::successors(source, |s| Some(state.card(s.follow_up_of?)));
            others > 0 && bargain_at(ctx, state, player, tile).is_some_and(|which| before.all(|s| s.bargain != Some(which)))
        }
        Targets::Occupied => state.board_cards().any(|(_, c)| c.at == tile),
        Targets::Tile(targets) => {
            if !is_near() {
                return false;
            }
            if targets.any_tile {
                return !targets.not_chosen || !state.follow_up.as_ref().is_some_and(|pending| pending.chosen.contains(&tile));
            }
            // Where the original looks for a unit in the way, rather than for an obstacle, it misses one that can't be targeted.
            let overlooks = targets.moves_source || targets.within.is_some() || targets.on.is_some();
            if unit.is_some_and(|(_, unit)| !(overlooks && is_hidden(unit))) {
                return false;
            }
            if targets.moves_source && !source.is_some_and(|s| state.unit_at(s.at).is_some()) {
                return false;
            }
            if targets.on.is_some_and(|on| !is_own_tile(state, player, on, tile)) {
                return false;
            }
            let is_enemy = |c: &Card| c.kind == Kind::Unit && c.owner != Some(player) && !is_hidden(c);
            if targets.behind_enemies && !state.board_cards().any(|(_, c)| is_enemy(c) && is_behind(tile, c)) {
                return false;
            }
            if targets.if_fallen && fallen_minions(ctx, state, player, None).is_empty() {
                return false;
            }
            let start = if targets.from == Some(Near::General) { Some(state.general(player)) } else { source };
            targets.within.is_none_or(|most| start.is_some_and(|s| (s.at.x - tile.x).abs() + (s.at.y - tile.y).abs() <= most))
        }
        Targets::Unit(filter, targets) => {
            let fits = unit.is_some_and(|(_, unit)| matches(ctx, unit, filter, player));
            if targets.into_front_of_general {
                let general = state.general(player);
                let front = in_front_of(general, general.at);
                return ctx.on_board(front) && !is_seen(state, front) && fits;
            }
            if !is_near() || !fits || (targets.pair && those(filter) < 2) {
                return false;
            }
            let Some((ix, unit)) = unit else { return false };
            if targets.not_spent_eggs && unit.id == EGG && !carries(unit, T::ModifierEgg) {
                return false;
            }
            if targets.not_spent_d2_eggs && unit.id == D2_EGG && !carries(unit, T::ModifierD2Egg) {
                return false;
            }
            if targets.pair_of_side {
                let same =
                    state.board_cards().filter(|(_, c)| matches(ctx, c, filter, player) && (c.owner == Some(player)) == (unit.owner == Some(player)));
                if same.count() < 2 {
                    return false;
                }
            }
            if targets.side_of_source {
                let first = source.and_then(|s| state.unit_at(s.at)).map(|ix| state.card(ix).owner);
                if first.is_none_or(|owner| (owner == Some(player)) != (unit.owner == Some(player))) {
                    return false;
                }
            }
            if targets.behind_general && !is_behind(tile, state.general(player)) {
                return false;
            }
            if targets.spent && is_ready(unit) {
                return false;
            }
            if targets.away_from_generals && [0, 1].into_iter().any(|p| is_adjacent(state.general(p).at, tile)) {
                return false;
            }
            if targets.on.is_some_and(|on| !is_own_tile(state, player, on, tile)) {
                return false;
            }
            let attacked = || state.turn > 1 && state.attackers.get(state.turn as usize - 1).is_some_and(|list| list.contains(&ix));
            if targets.attacked_last_turn && !attacked() {
                return false;
            }
            if targets.if_tile_free.is_some_and(|kind| !ctx.all_tiles().any(|t| !is_seen(state, t) && is_own_tile(state, player, kind, t))) {
                return false;
            }
            let atk = |c: &Card| stats_of(ctx, c).atk;
            !targets.weakest || !state.board_cards().any(|(_, c)| matches(ctx, c, filter, player) && atk(c) < atk(unit))
        }
    }
}

/// Which of Dark Bargain's spells a tile stands for: the free ones above and below your general, an enemy minion's, or your general's.
pub fn bargain_at(ctx: &Context, state: &GameState, player: Player, tile: Position) -> Option<usize> {
    let general = state.general(player);
    let Some(unit) = state.unit_at(tile).map(|ix| state.card(ix)) else {
        return (ctx.on_board(tile) && tile.x == general.at.x && (tile.y - general.at.y).abs() == 1).then_some(0);
    };
    if is_hidden(unit) {
        return None;
    }
    match (unit.owner == Some(player), unit.general) {
        (false, false) => Some(1),
        (true, true) => Some(2),
        _ => None,
    }
}

/// Whether the unit on a tile can't be the target of this spell, or of a second choice it offers.
pub fn shrugs_off(ctx: &Context, state: &GameState, spell: u32, player: Player, tile: Position) -> bool {
    let definition = ctx.definition(spell);
    definition.kind == Kind::Spell
        && definition.direct
        && state
            .unit_at(tile)
            .map(|ix| state.card(ix))
            .is_some_and(|unit| has(unit, T::ModifierImmuneToSpells) || (unit.owner != Some(player) && has(unit, T::ModifierImmuneToSpellsByEnemy)))
}

/// How far a player's MECHAZ0R is, in parts.
pub fn mechaz0r_progress(general: &Card, only_active: bool) -> i32 {
    let counted = general.modifiers.iter().filter(|m| m.active || !only_active);
    counted
        .map(|m| match m.ty {
            T::PlayerModifierMechazorBuildProgress => m.amt(),
            T::PlayerModifierMechazorSummoned => -MECHAZ0R_PARTS,
            _ => 0,
        })
        .sum()
}

/// What a general is wearing, oldest first: for each artifact, its card and the indices of everything it gives.
pub fn worn_artifacts(state: &GameState, general: &Card) -> Vec<(Option<Ix>, Vec<u32>)> {
    let mut worn: Vec<(Option<Ix>, Vec<u32>)> = Vec::new();
    for m in general.modifiers.iter().filter(|m| m.durability.is_some()) {
        match worn.iter_mut().find(|(source, _)| *source == m.source_card) {
            Some((_, given)) => given.push(m.index),
            None => worn.push((m.source_card, vec![m.index])),
        }
    }
    worn.sort_by_key(|(source, _)| source.and_then(|ix| state.card(ix).played_by).unwrap_or(-1));
    worn
}

/// Those that something can destroy at random.
pub fn destructible_artifacts(ctx: &Context, state: &GameState, general: &Card) -> Vec<(Option<Ix>, Vec<u32>)> {
    let mut worn = worn_artifacts(state, general);
    if !ctx.rules.broken_artifacts_count {
        worn.retain(|(_, given)| general.modifiers.iter().any(|m| given.contains(&m.index) && m.durability.is_some_and(|left| left > 0)));
    }
    worn
}

/// A player's dead minions, latest turn first, with any that have died in a step not yet over.
pub fn fallen_minions(ctx: &Context, state: &GameState, player: Player, step: Option<(i32, Vec<Ix>)>) -> Vec<Ix> {
    let mut turns = state.fallen.clone();
    if let Some((turn, deaths)) = step {
        if turns.len() <= turn as usize {
            turns.resize(turn as usize + 1, Vec::new());
        }
        turns[turn as usize].extend(deaths);
    }
    // Once a turn has ended and until the next one starts, the original lists it twice: as the
    // turn being played and as the latest finished one.
    if state.turn_ended {
        let again = turns.get(state.turn as usize - 1).cloned().unwrap_or_default();
        turns.insert(turns.len().min(state.turn as usize), again);
    }
    if ctx.rules.latest_death_first {
        turns.iter_mut().for_each(|turn| turn.reverse());
    }
    let is_gone = |ix: &Ix| state.card(*ix).removed && state.card(*ix).owner == Some(player) && !is_token(ctx, state.card(*ix));
    turns.into_iter().rev().flatten().filter(is_gone).collect()
}

pub fn is_token(ctx: &Context, card: &Card) -> bool {
    card.kind == Kind::Unit && ctx.unit(card.id).token
}

/// The choice the current player has to make before doing anything else, if any.
pub fn pending_choice(state: &GameState) -> Option<(Ix, &Arc<FollowUp>)> {
    let pending = state.follow_up.as_ref()?;
    Some((pending.card?, &pending.choice))
}

/// The card a chain of second choices started from.
pub fn first_played(state: &GameState, mut card: Ix) -> Ix {
    while let Some(before) = state.card(card).follow_up_of {
        card = before;
    }
    card
}

/// Whether a card counts as one of a tribe, as the original asks it almost everywhere. Ghoulie's
/// ability makes it every tribe, working or not, and the original's "no tribe" is a tribe too.
pub fn belongs_to(ctx: &Context, card: &Card, race: u32) -> bool {
    ctx.definition(card.id).race.unwrap_or(NO_TRIBE) == race || in_every_tribe(card)
}
/// Not of the original's "no tribe", as Feralu asks.
pub fn has_tribe(ctx: &Context, card: &Card) -> bool {
    ctx.definition(card.id).race.unwrap_or(NO_TRIBE) != NO_TRIBE || in_every_tribe(card)
}
fn in_every_tribe(card: &Card) -> bool {
    carries(card, T::ModifierBelongsToAllRaces) || card.unattached.iter().any(|m| m.ty == T::ModifierBelongsToAllRaces)
}
const NO_TRIBE: u32 = 0;
