//! Choosing random tiles to summon on. As `spawning.ts`.

use crate::board::*;
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, act};
use crate::types::*;
use std::sync::Arc;

/// The order the original lists the tiles around a unit in.
const AROUND: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)];

pub fn corners(ctx: &Context) -> Vec<Position> {
    let (right, top) = (ctx.rules.board.columns - 1, ctx.rules.board.rows - 1);
    vec![at(0, 0), at(0, top), at(right, 0), at(right, top)]
}

fn tiles_around(r: &R, centre: Position) -> impl Iterator<Item = Position> + use<> {
    let board = r.ctx.rules.board;
    let tiles = AROUND.into_iter().map(move |(dx, dy)| at(centre.x + dx, centre.y + dy));
    tiles.filter(move |t| t.x >= 0 && t.y >= 0 && t.x < board.columns && t.y < board.rows)
}
/// The units on them.
pub fn units_beside(r: &R, centre: Position) -> Vec<Ix> {
    tiles_around(r, centre).filter_map(|tile| any_unit_still_at(r, tile)).collect()
}
pub fn free_tiles_around(r: &R, centre: Position) -> Vec<Position> {
    tiles_around(r, centre).filter(|&tile| !is_blocked(r, tile)).collect()
}
/// As `free_tiles_around`, but these units are no longer there.
pub fn free_tiles_around_without(r: &R, centre: Position, gone: &[Ix]) -> Vec<Position> {
    tiles_around(r, centre).filter(|&tile| is_free_without(r, tile, gone)).collect()
}
pub fn is_free_without(r: &R, tile: Position, gone: &[Ix]) -> bool {
    !is_blocked(r, tile) || unit_still_at(r, tile).is_some_and(|unit| gone.contains(&unit))
}

/// Picks up to this many at random, never the same one twice.
pub fn pick_some<X>(r: &mut R, mut from: Vec<X>, count: usize) -> Vec<X> {
    let mut chosen = Vec::new();
    while chosen.len() < count && !from.is_empty() {
        chosen.push(from.remove(r.random_int(from.len())));
    }
    chosen
}

/// Random cards of one kind from a player's deck. They stay there for now.
pub fn pick_from_deck(r: &mut R, player: Player, kind: Kind, count: usize, race: Option<u32>) -> Vec<Ix> {
    let mut cards = r.state.player(player).deck.clone();
    cards.retain(|&card| r.card(card).kind == kind && race.is_none_or(|race| belongs_to(r.ctx, r.card(card), race)));
    pick_some(r, cards, count)
}

// ---- Summoning beside a unit ----

#[derive(PartialEq)]
enum PlansAs {
    EndTurn,
    Damaged,
    Itself(T),
}
/// Some abilities plan together with others, not only with their own kind.
fn plans_as(ty: T) -> PlansAs {
    match ty {
        T::ModifierEndTurnWatchSpawnEgg
        | T::ModifierEndTurnWatchSpawnRandomEntity
        | T::ModifierEndTurnWatchSpawnTile
        | T::ModifierEndTurnWatchSpawnD2Egg => PlansAs::EndTurn,
        T::ModifierTakeDamageWatchSpawnRandomToken | T::ModifierTakeDamageWatchSpawnRandomBattlePet | T::ModifierTakeDamageWatchSpawnEntity => {
            PlansAs::Damaged
        }
        T::ModifierGateway => PlansAs::Itself(T::ModifierStartTurnWatchSpawnEntity),
        T::ModifierDyingWishDagona | T::ModifierDyingWishSpawnRandomEntity => PlansAs::Itself(T::ModifierDyingWishSpawnEntity),
        other => PlansAs::Itself(other),
    }
}

/// One of the original's cards with these details, at random.
pub fn pick_from_pool(r: &mut R, filters: &[PoolFilter], except: Option<u32>) -> u32 {
    let ids: Vec<u32> = filters.iter().flat_map(|filter| r.ctx.pool_of(filter)).filter(|&id| Some(id) != except).collect();
    assert!(!ids.is_empty(), "No card in the pool matches {filters:?}");
    r.pick(&ids)
}

pub fn costing(ctx: &Context, filters: &[PoolFilter], cost: i32) -> Vec<u32> {
    let costing: Vec<PoolFilter> = filters.iter().map(|filter| PoolFilter { cost: Some(cost), ..filter.clone() }).collect();
    costing.iter().flat_map(|filter| ctx.pool_of(filter)).collect()
}

/// Cards that cost this much, or if there are none, the nearest cost below. The original leaves the Mythrons out only then.
pub fn minions_costing(ctx: &Context, filters: &[PoolFilter], most: i32, except: Option<u32>) -> Vec<u32> {
    for cost in (0..=most).rev() {
        let mut found = costing(ctx, filters, cost);
        found.retain(|&id| Some(id) != except);
        if !found.is_empty() {
            found.retain(|&id| !ctx.pool.iter().any(|entry| entry.mythron && entry.id == id));
            return found;
        }
    }
    Vec::new()
}

/// The card an ability summons. If that is random, every look is a new roll.
fn card_for(r: &mut R, m: &ModifierSpec) -> u32 {
    if !m.summon_from.is_empty() {
        pick_from_pool(r, &m.summon_from, None)
    } else if !m.summon_one_of.is_empty() {
        r.pick(&m.summon_one_of)
    } else {
        m.summons()
    }
}

/// Tiles an ability could summon on. A Dying Wish summons where its unit died, unless it summons nearby.
fn candidates(r: &R, card: Ix, m: &ModifierSpec, summon: u32) -> Vec<Position> {
    let here = r.at(card);
    if !m.tiles.is_empty() {
        let is_tile = r.ctx.definition(summon).kind == Kind::Tile;
        let forwards = if m.ty == T::ModifierEndTurnWatchSpawnD2Egg && r.owner(card) == Some(1) { -1 } else { 1 };
        let tiles = m.tiles.iter().map(|offset| at(here.x + forwards * offset.x, here.y + offset.y)).filter(|&tile| r.ctx.on_board(tile));
        return tiles.filter(|&tile| if is_tile { !is_our_tile(r, tile, card) } else { !is_blocked(r, tile) }).collect();
    }
    if plans_as(m.ty) == PlansAs::Itself(T::ModifierDyingWishSpawnEntity) && !m.nearby {
        // A unit doesn't get in the way of a tile.
        let is_taken = if r.ctx.definition(summon).kind == Kind::Tile { is_our_tile(r, here, card) } else { is_blocked(r, here) };
        return if is_taken { Vec::new() } else { vec![here] };
    }
    if r.ctx.definition(summon).kind != Kind::Tile {
        return free_tiles_around(r, here);
    }
    tiles_around(r, here).filter(|&tile| !is_our_tile(r, tile, card)).collect() // tiles and units don't get in each other's way
}

/// Some of the tiles an ability names, at random, without a thought for what else is about to summon.
pub fn some_tiles(r: &mut R, card: Ix, m: &M) -> Vec<Position> {
    let tiles = candidates(r, card, m, m.summons());
    pick_some(r, tiles, m.count.unwrap_or(1) as usize)
}

/// One that is on its way counts only if there is none yet. The original never replaces its own tiles at random.
pub fn is_our_tile(r: &R, place: Position, card: Ix) -> bool {
    let owner = r.owner(card);
    tile_at(r, place).map_or_else(|| is_tile_coming(r, place, owner), |tile| r.owner(tile) == owner)
}

/// What plans a summon: an ability, or a unit. The earlier arrival goes first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Ranked {
    applied_by: i32,
    /// Counts only among those that nothing applied.
    index: u32,
}
impl Ranked {
    fn new(applied_by: i32, index: u32) -> Ranked {
        Ranked { applied_by, index: if applied_by == -1 { index } else { 0 } }
    }
}
struct Plan {
    source: Ranked,
    count: usize,
    tiles: Vec<Position>,
    /// Tiles that other plans want too, with which those are.
    contested: Vec<(Position, Vec<usize>)>,
    free: usize,
}
impl Plan {
    fn new(source: Ranked, count: usize, tiles: Vec<Position>) -> Plan {
        Plan { source, count, tiles, contested: Vec::new(), free: 0 }
    }
}
fn make_plans(mut plans: Vec<Plan>) -> Vec<Plan> {
    plans.sort_by_key(|plan| plan.source);
    if plans.len() > 1 {
        settle(&mut plans);
    }
    plans
}

/// Where to summon something next to a card for one of its abilities.
///
/// If other copies of the ability are about to do the same, the original plans for all of
/// them together so that they don't fight over tiles, then keeps only the first one's. The
/// rest plan again in their turn. Each plan uses up random values for everyone in it.
/// It never plans for fewer than one, even for a relic forged from a minion with no Attack.
pub fn plan_beside(r: &mut R, card: Ix, m: &M) -> Vec<Position> {
    let rank = |modifier: &Modifier| Ranked::new(modifier.applied_by, modifier.index);
    let mine = rank(r.modifier(card, m.index));
    let owner = r.owner(card);
    let mut all = vec![(card, m.spec.clone(), mine)];
    for tiles in [false, true] {
        for (ix, c) in r.state.board_cards().filter(|(_, c)| c.owner == owner && (c.kind == Kind::Tile) == tiles) {
            let same = c.modifiers.iter().filter(|other| other.active && other.index != m.index && plans_as(other.ty) == plans_as(m.ty));
            all.extend(same.filter(|other| mine < rank(other)).map(|other| (ix, other.spec.clone(), rank(other))));
        }
    }
    let summons: Vec<u32> = all.iter().map(|(_, spec, _)| card_for(r, spec)).collect();
    let plans = all.iter().zip(summons);
    let plans = plans.map(|((ix, spec, rank), summon)| Plan::new(*rank, spec.count.unwrap_or(1).max(1) as usize, candidates(r, *ix, spec, summon)));
    let plans = make_plans(plans.collect());

    // Every plan picks its tiles, though only the first is used.
    let mut picked = plans.into_iter().map(|plan| pick_some(r, plan.tiles, plan.count)).collect::<Vec<_>>().into_iter();
    picked.next().unwrap_or_default()
}

/// Does so.
pub fn summon_beside(r: &mut R, card: Ix, m: &M, silent: bool) {
    let owner = r.owner(card);
    let tiles = plan_beside(r, card, m);
    let with = if m.ty == T::ModifierEndTurnWatchSpawnEgg {
        vec![Arc::new(ModifierSpec { summon: Some(r.card(card).id), ..ModifierSpec::new(T::ModifierEgg) })]
    } else if m.ty == T::ModifierEndTurnWatchSpawnD2Egg {
        vec![Arc::new(ModifierSpec { summon: Some(r.card(card).id), ..ModifierSpec::new(T::ModifierD2Egg) })]
    } else {
        m.summon_with.clone()
    };
    for to in tiles {
        let ty = if silent { A::PlayCardSilentlyAction } else { A::PlayCardAction };
        let summon = card_for(r, m);
        r.submit(act(ty).by(m.summon_for.or(owner)).from(card).to(to).summon(summon).with(with.clone()));
    }
}

/// Silently summons one of a card beside each of these units, sharing out the tiles they all want.
pub fn summon_beside_each(r: &mut R, source: Ix, summon: u32, units: &[Ix]) {
    let plan = |&unit: &Ix| {
        let c = r.card(unit);
        Plan::new(Ranked::new(c.played_by.unwrap_or(-1), c.index), 1, free_tiles_around(r, c.at))
    };
    let plans = make_plans(units.iter().map(plan).collect());
    let picked: Vec<_> = plans.into_iter().flat_map(|plan| pick_some(r, plan.tiles, 1)).collect();
    for to in picked {
        r.submit(act(A::PlayCardSilentlyAction).by(r.owner(source)).from(source).to(to).summon(summon));
    }
}

/// Shares out tiles that several plans want. Only a plan with no tile to itself argues.
fn settle(plans: &mut [Plan]) {
    let mut disputes = 0;
    for me in 0..plans.len() {
        for tile in plans[me].tiles.clone() {
            let rivals: Vec<usize> = (0..plans.len()).filter(|&other| other != me && plans[other].tiles.contains(&tile)).collect();
            if rivals.is_empty() { plans[me].free += 1 } else { insert_by_rivals(&mut plans[me].contested, (tile, rivals)) }
        }
        if plans[me].free == 0 {
            disputes += plans[me].contested.len();
        }
    }
    let mut i = 0;
    while disputes > 0 {
        let me = i;
        i = (i + 1) % plans.len();
        let dispute = if plans[me].free == 0 { plans[me].contested.pop() } else { None };
        let Some((tile, rivals)) = dispute else { continue };
        disputes -= 1;
        if !plans[me].tiles.contains(&tile) {
            i = if i == 0 { plans.len() - 1 } else { i - 1 }; // already lost to someone else, so try again
            continue;
        }
        let mut won = false;
        for rival in rivals {
            let other = &plans[rival];
            won = other.tiles.len() > 1 || (!other.tiles.is_empty() && plans[me].source < other.source);
            if !won {
                break;
            }
            plans[rival].tiles.retain(|&t| t != tile);
        }
        if !won {
            plans[me].tiles.retain(|&t| t != tile);
        }
    }
}

/// Roughly by number of rivals, most first. The original's sort is imperfect, so this is too.
fn insert_by_rivals(list: &mut Vec<(Position, Vec<usize>)>, item: (Position, Vec<usize>)) {
    let count = item.1.len();
    if list.first().is_none_or(|first| count >= first.1.len()) {
        return list.insert(0, item);
    }
    for i in (1..list.len()).rev() {
        if count >= list[i].1.len() {
            return list.insert(i + 1, item);
        }
    }
    list.push(item);
}

// ---- Summoning anywhere ----

/// Silently summons copies of a card on random tiles out of these.
pub fn summon_among(r: &mut R, card: Ix, summon: u32, count: usize, mut tiles: Vec<Position>) {
    tiles.retain(|&tile| !is_blocked(r, tile));
    summon_on(r, card, summon, count, tiles);
}
/// Silently summons copies of a tile card on random tiles out of these, but not over its own kind.
pub fn summon_tiles_among(r: &mut R, card: Ix, summon: u32, count: usize, mut tiles: Vec<Position>) {
    tiles.retain(|&tile| !is_our_tile(r, tile, card));
    summon_on(r, card, summon, count, tiles);
}
fn summon_on(r: &mut R, card: Ix, summon: u32, count: usize, tiles: Vec<Position>) {
    for to in pick_some(r, tiles, count) {
        r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).summon(summon));
    }
}

pub fn everywhere_else(r: &R, card: Ix) -> Vec<Position> {
    let here = r.at(card);
    r.ctx.all_tiles().filter(|&tile| tile != here).collect()
}
pub fn around_general(r: &R, card: Ix) -> Vec<Position> {
    tiles_around(r, r.state.general(r.player_of(card)).at).collect()
}
