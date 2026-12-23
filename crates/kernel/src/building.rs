//! Build: a card played as a structure, which turns into the real card some turns later. As `building.ts`.

use crate::behaviour::*;
use crate::board::{create_card, unit_still_at, units_on_board};
use crate::counter::{counter, show_count};
use crate::lifecycle::{apply, apply_from, create_from_list, listed};
use crate::modifiers::gained_in_hand;
use crate::names::{ActionType as A, ModifierType as T};
use crate::resolver::{M, R, act};
use crate::spawning::{free_tiles_around, pick_some};
use crate::types::*;
use crate::what::friends_around;
use crate::when::twice;
use std::sync::Arc;

const DERVISH: u32 = 217;

/// Abilities that finish a building. All are kinds of ModifierBuilding in the original.
const fn is_building(ty: T) -> bool {
    matches!(
        ty,
        T::ModifierBuilding
            | T::ModifierBuildCompleteApplyModifiersToNearbyAllies
            | T::ModifierBuildCompleteGainTempMana
            | T::ModifierBuildCompleteHealGeneral
            | T::ModifierBuildCompleteReplicateAndSummonDervish
            | T::ModifierBuildingSlowEnemies
    )
}
fn building_on<'r>(r: &'r R, card: Ix) -> Option<&'r Modifier> {
    r.card(card).modifiers.iter().find(|m| m.active && is_building(m.ty))
}
fn turns_left(m: &Modifier) -> Option<i32> {
    m.rare.as_ref()?.turns_left
}

/// The structure goes, and what it was building takes its place, ready to act. Copies of a structure share a list of
/// what their cards will have, as copies of an egg do.
fn finish(r: &mut R, card: Ix, m: &M) {
    let player = r.player_of(card);
    let here = r.at(card);
    let builds = m.builds.as_ref().expect("something to build");
    let ready = ModifierSpec { exhaustion: Some(Exhaustion::default()), ..ModifierSpec::new(T::ModifierTransformed) };
    let target = create_from_list(r, m, Arc::new(ready), |r, mut list| {
        list.retain(|spec| !is_building(spec.ty));
        create_card(r, builds.card, player, list)
    });
    if let Some(standing) = unit_still_at(r, here) {
        r.submit(act(A::RemoveAction).by(player).on(standing));
    }
    r.submit(act(A::PlayCardAsTransformAction).by(player).to(here).on(target));
}

fn building(then: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    let [first, second] = twice(move |r, card, m| {
        let Some(left) = turns_left(r.modifier(card, m.index)).filter(|&left| left > 0) else { return };
        r.modifier_mut(card, m.index).rare_mut().turns_left = Some(left - 1);
        if left == 1 {
            finish(r, card, m);
            then(r, card, m);
        }
    });
    let starting = move |r: &mut R, card: Ix, m: &M| {
        if Some(r.state.current) == r.owner(card) {
            first(r, card, m);
        }
    };
    Behaviour::new()
        .lasting(true)
        .limit(1)
        .identity(Identity::Yes)
        .shares_list(true)
        .attaching(|r, card, _| apply(r, card, ModifierSpec::new(T::ModifierCounterBuildProgress)))
        .activated(start_building)
        .start_turn(starting)
        .progress(second)
}
fn start_building(r: &mut R, card: Ix, m: &M) {
    let modifier = r.modifier_mut(card, m.index);
    modifier.rare_mut().turns_left = m.builds.as_ref().map(|builds| builds.turns);
    modifier.ends = 0;
}

/// Slowed for good, whatever else happens.
fn slows_enemies() -> ModifierSpec {
    let slowed = ModifierSpec {
        absolute: vec![Stat::Speed],
        fixed: vec![Stat::Speed],
        works_in: vec![Location::Board],
        ..ModifierSpec::buff(Buffs::of(&[(Stat::Speed, 1)]))
    };
    let aura = Aura { to: Side::Enemy, radius: 9, generals: true, grants: vec![Arc::new(slowed)], ..Aura::default() };
    ModifierSpec { removable: Some(false), works_in: vec![Location::Board], aura: Some(Box::new(aura)), ..ModifierSpec::default() }
}

const PROGRESS: T = T::ModifierCounterBuildProgressDescription;
fn turns_to_go(r: &R, card: Ix) -> i32 {
    building_on(r, card).and_then(turns_left).unwrap_or(0)
}

pub fn fill(table: &mut Table) {
    // The structure that leaves the hand passes on what the card gained there, other than changes to its cost.
    let build = Behaviour::new().active_in(Works::In(&[Location::Hand])).lasting(true).limit(1).modify(|r, card, m, action| {
        if r.action(action).ty != A::PlayCardFromHandAction || r.target_of(action) != Some(card) {
            return;
        }
        let Token { token, ability } = m.build.as_ref().expect("something to build");
        let mut ability = ModifierSpec::clone(ability);
        let builds = ability.builds.as_mut().expect("something to build");
        let gained = gained_in_hand(r, card);
        if !gained.is_empty() {
            builds.with = gained;
        }
        let structure = create_card(r, *token, r.player_of(card), vec![Arc::new(ability)]);
        let a = r.action_mut(action);
        (a.played_as, a.target) = (Some(card), Some(structure));
    });
    table.set(T::ModifierBuild, build);
    table.set(T::ModifierBuilding, building(|_, _, _| {}));
    let buff_nearby = |r: &mut R, card: Ix, m: &M| {
        for unit in friends_around(r, card) {
            if !r.is_general(unit) {
                r.give(unit, &m.gives);
            }
        }
    };
    table.set(T::ModifierBuildCompleteApplyModifiersToNearbyAllies, building(buff_nearby));
    let gain_mana = |r: &mut R, card: Ix, m: &M| r.submit(act(A::BonusManaAction).from(card).on(r.my_general(card)).amount(m.amt()));
    table.set(T::ModifierBuildCompleteGainTempMana, building(gain_mana));
    table.set(T::ModifierBuildCompleteHealGeneral, building(crate::what::heal_my_general));
    table.set(T::ModifierBuildCompleteReplicateAndSummonDervish, building(replicate));
    let slowing = building(|_, _, _| {}).activated(|r, card, m| {
        start_building(r, card, m);
        apply_from(r, card, slows_enemies(), m);
    });
    table.set(T::ModifierBuildingSlowEnemies, slowing);
    let countdown = counter(PROGRESS, turns_to_go).after(|r, card, m, action| {
        if r.action(action).ty == A::StartTurnAction {
            r.trigger(m, |r| show_count(r, card, m, PROGRESS, &turns_to_go));
        }
    });
    table.set(T::ModifierCounterBuildProgress, countdown);
    table.set(PROGRESS, Behaviour::new().active_in(Works::Everywhere).limit(1));
    // Architect-T2K5: something of its owner's has just been built.
    let watch = Behaviour::new().after_cleanup(|r, card, m, action| {
        let a = r.action(action);
        let is_built = a.trigger.is_some_and(|ty| is_building(ty) || ty == T::ModifierOpeningGambitProgressBuild);
        if a.ty == A::PlayCardAsTransformAction && r.is_mine(action, card) && is_built {
            for _ in 0..m.count.expect("a number of cards") {
                r.draw(r.owner(card));
            }
        }
    });
    table.set(T::ModifierMyBuildWatchDrawCards, watch);
}

/// Simulacra Obelysk: another building like it, then a Wind Dervish, on two tiles around it. Its list holds two things:
/// labels for the obelysk, and what each building like it will build.
fn replicate(r: &mut R, card: Ix, m: &M) {
    let player = r.player_of(card);
    let mut tiles = free_tiles_around(r, r.at(card));
    let Some(&first) = pick_some(r, tiles.clone(), 1).first() else { return };
    let Builds { card: id, turns, .. } = *m.builds.as_ref().expect("something to build");
    let like_it = ModifierSpec { builds: Some(Builds { card: id, turns, with: Vec::new() }), ..ModifierSpec::new(m.ty) };
    let added = listed(r, m, &like_it);
    let another = create_from_list(r, m, added, |r, mut list| {
        list.retain(|spec| is_building(spec.ty));
        create_card(r, r.card(card).id, player, list)
    });
    r.submit(act(A::PlayCardSilentlyAction).by(player).from(card).to(first).on(another));
    tiles.retain(|&tile| tile != first);
    for to in pick_some(r, tiles, 1) {
        r.submit(act(A::PlayCardSilentlyAction).by(player).from(card).to(to).summon(DERVISH));
    }
}

/// Timekeeper: each of its owner's buildings is a turn closer.
pub fn progress_buildings(r: &mut R, card: Ix) {
    for unit in units_on_board(r) {
        if unit != card
            && r.is_friend(unit, card)
            && let Some(m) = building_on(r, unit).map(|m| m.index)
        {
            let m = r.m(unit, m);
            of(m.ty).progress.as_ref().expect("a building")(r, unit, &m);
        }
    }
}
