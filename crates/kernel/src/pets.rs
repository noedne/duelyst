//! Units that act by themselves at the start of their owner's turn. As `pets.ts`. Each move or attack is a step of
//! its own, so everything it causes is over before the next one is decided.

use crate::board::units_on_board;
use crate::legality::{why_cant_attack, why_cant_move};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{R, act};
use crate::types::*;

fn steps_between(a: Position, b: Position) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

/// All that score lowest. One that was listed twice is twice as likely to be picked.
fn closest<X>(mut options: Vec<X>, distance: impl Fn(&X) -> i32) -> Vec<X> {
    let best = options.iter().map(&distance).min();
    options.retain(|option| Some(distance(option)) == best);
    options
}

/// A unit with no health left can be still on the board, such as once the game is over.
fn is_target(r: &R, pet: Ix, unit: Ix) -> bool {
    !r.is_friend(pet, unit)
        && r.stats(unit).hp > 0
        && !has_kind(r.card(unit), T::ModifierImmuneToAttacks)
        && !(r.is_general(unit) && has(r.card(pet), T::ModifierCannotAttackGeneral))
}

fn units_around(r: &R, place: Position) -> Vec<Ix> {
    let units = r.ctx.all_tiles().filter(|&tile| is_adjacent(tile, place)).filter_map(|tile| r.state.unit_at(tile));
    units.filter(|&unit| !is_hidden(r.card(unit))).collect()
}

/// The nearest units it could attack from a tile. Units that provoke come first.
fn targets_from(r: &R, pet: Ix, place: Position, melee_only: bool) -> Vec<Ix> {
    let ranged = has_kind(r.card(pet), T::ModifierRanged);
    let units = units_on_board(r);
    let mut in_sight = if ranged { units.clone() } else { units_around(r, place) };
    if has_blast(r.card(pet)) {
        in_sight.extend(units.iter().filter(|&&unit| r.at(unit).y == place.y));
        in_sight.extend(units.iter().filter(|&&unit| r.at(unit).x == place.x));
    }
    let near = |unit: Ix| is_adjacent(r.at(unit), place) || r.at(unit) == place;
    let mut seen: Vec<Ix> = Vec::new();
    let mut options: Vec<Ix> = Vec::new();
    let (mut provoked, mut ranged_provoked) = (false, false);
    for unit in in_sight {
        if seen.contains(&unit) || !is_target(r, pet, unit) {
            continue;
        }
        seen.push(unit);
        // The first of each kind makes it forget everything so far.
        let found = if ranged && has(r.card(unit), T::ModifierRangedProvoke) {
            &mut ranged_provoked
        } else if near(unit) && has_kind(r.card(unit), T::ModifierProvoke) {
            &mut provoked
        } else {
            if !provoked && !ranged_provoked && (!melee_only || near(unit)) {
                options.push(unit);
            }
            continue;
        };
        if !std::mem::replace(found, true) {
            options.clear();
        }
        options.push(unit);
    }
    closest(options, |&unit| steps_between(r.at(unit), place))
}

const NOWHERE: Position = at(-1, -1);

/// The nearest tile beside an enemy, or failing that, the tile nearest to one.
fn where_to_go(r: &mut R, pet: Ix) -> Option<Position> {
    // It takes the tile of a unit that can't be targeted for a free one, if it could walk on past it. Then its move fails.
    let tiles = reachable_tiles(r.ctx, &r.state, r.card(pet), is_hidden);
    let mut beside = Vec::new();
    for &tile in &tiles {
        beside.extend(units_around(r, tile).into_iter().filter(|&unit| is_target(r, pet, unit)).map(|_| tile));
    }
    if !beside.is_empty() {
        let here = r.at(pet);
        return Some(r.pick(&closest(beside, |&tile| steps_between(here, tile))));
    }
    let enemies: Vec<Position> = units_on_board(r).into_iter().filter(|&unit| !r.is_friend(unit, pet)).map(|unit| r.at(unit)).collect();
    let pairs: Vec<_> = tiles.iter().flat_map(|&tile| enemies.iter().map(move |&enemy| (tile, steps_between(enemy, tile)))).collect();
    if pairs.is_empty() {
        // Only once the game is over is no enemy left. The original still rolls, plans a move to
        // nowhere, and lets no other pet act after that move fails.
        if tiles.is_empty() {
            return None;
        }
        r.random_int(0);
        return Some(NOWHERE);
    }
    Some(r.pick(&closest(pairs, |&(_, steps)| steps)).0)
}

/// Attack what is next to it. If there is nothing, move first.
fn decide(r: &mut R, pet: Ix) -> Vec<PetAction> {
    let card = r.card(pet);
    if carries(card, T::ModifierStunned) || carries(card, T::ModifierStunnedVanar) {
        return Vec::new();
    }
    let (here, provoked) = (card.at, has(card, T::ModifierProvoked));
    let stats = r.stats(pet);
    let can_attack = stats.atk > 0 && stats.reach > 0;
    let attack = |r: &mut R, targets: Vec<Ix>| {
        (!targets.is_empty()).then(|| {
            let target = r.pick(&targets);
            PetAction { attack: true, source: pet, target, to: r.at(target) }
        })
    };
    let adjacent = if can_attack { targets_from(r, pet, here, true) } else { Vec::new() };
    if !adjacent.is_empty() {
        return attack(r, adjacent).into_iter().collect();
    }
    if provoked {
        return Vec::new();
    }
    let to = if can_move(r.card(pet)) && stats.speed > 0 { where_to_go(r, pet) } else { None };
    let mut plan: Vec<PetAction> = to.map(|to| PetAction { attack: false, source: pet, target: pet, to }).into_iter().collect();
    if can_attack {
        let targets = targets_from(r, pet, to.unwrap_or(here), false);
        plan.extend(attack(r, targets));
    }
    plan
}

/// Does the next thing planned. Should one turn out to be impossible, it goes on to the one after.
fn carry_on(r: &mut R, mut pets: Pets) -> Pets {
    while !pets.to_act.is_empty() && pets.plan.is_empty() {
        let pet = pets.to_act.remove(0);
        if is_active(r.card(pet)) && is_uncontrollable(r.card(pet)) {
            pets.plan = decide(r, pet);
        }
    }
    while !pets.plan.is_empty() {
        let PetAction { attack, source, target, to } = pets.plan.remove(0);
        let why = if attack { why_cant_attack(r.ctx, &r.state, source, target, to) } else { why_cant_move(r.ctx, &r.state, source, to) };
        if is_active(r.card(source)) && why.is_none() {
            let ty = if attack { A::AttackAction } else { A::MoveAction };
            r.add_step(act(ty).from(source).on(target).to(to));
            break;
        }
    }
    pets
}

/// Units that act at once, outside the start of a turn. A tame one is readied instead.
pub fn call_pet(r: &mut R, pet: Ix, player: Player) {
    if !is_uncontrollable(r.card(pet)) {
        return r.submit(act(A::RefreshExhaustionAction).by(player).on(pet));
    }
    let general = r.my_general(pet);
    if let Some(manager) = r.find(general, T::PlayerModifierBattlePetManager) {
        r.modifier_mut(general, manager.index).rare_mut().pets_called.push(pet);
    }
}

/// After each step. A pet whose last plan came to nothing keeps any turn it has left, and
/// takes it after the next step nobody chose, which can be in the opponent's turn. Pets that
/// were called act after the next step that leaves nothing held back, and their owner's
/// turn starting brings only them.
pub fn let_pets_act(r: &mut R, general: Ix, manager: u32, step: A, player: Player, chosen: bool) {
    let rare = r.modifier(general, manager).rare.as_ref();
    let called = rare.map(|rare| rare.pets_called.clone()).unwrap_or_default();
    let pets = if (step == A::StartTurnAction && Some(player) == r.owner(general)) || (!r.state.buffering && !called.is_empty()) {
        // Celerity counts for a called pet even when it isn't working, but not for the others.
        let acts = |pet: Ix, twice: bool| std::iter::repeat_n(pet, if twice { 2 } else { 1 });
        let to_act: Vec<Ix> = if called.is_empty() {
            let mine = units_on_board(r).into_iter().filter(|&unit| r.is_friend(unit, general) && is_uncontrollable(r.card(unit)));
            mine.flat_map(|unit| acts(unit, has(r.card(unit), T::ModifierTranscendance))).collect()
        } else {
            called.into_iter().flat_map(|unit| acts(unit, carries(r.card(unit), T::ModifierTranscendance))).collect()
        };
        if r.modifier(general, manager).rare.is_some() {
            let rare = r.modifier_mut(general, manager).rare_mut();
            rare.pets_called.clear();
            rare.pets = None;
        }
        if to_act.is_empty() {
            return;
        }
        Pets { to_act, plan: Vec::new() }
    } else {
        let Some(pets) = rare.filter(|_| !chosen).and_then(|rare| rare.pets.clone()) else { return };
        if pets.to_act.is_empty() && pets.plan.is_empty() {
            return;
        }
        pets
    };
    let pets = carry_on(r, pets);
    r.modifier_mut(general, manager).rare_mut().pets = Some(pets);
}
