//! Abilities that only Duelyst II has. As `duelyst2.ts`, for those that are there.

use crate::behaviour::*;
use crate::board::*;
use crate::lifecycle::apply;
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{R, Request, act};
use crate::rules::MANA_TILE_ID;
use crate::spawning::{pick_from_deck, plan_beside};
use crate::types::*;
use crate::what::{buff_self, damage_enemy_general, heal_my_general, t};
use crate::when::{damaged, dying, dying_wish, opening_gambit, start_of_turn};
use std::sync::Arc;

/// The unit a Shield Oracle takes damage for: a friend on the tile it faces.
fn in_front_of(r: &R, card: Ix) -> Option<Ix> {
    let here = r.at(card);
    let unit = unit_still_at(r, at(here.x + if r.owner(card) == Some(0) { 1 } else { -1 }, here.y))?;
    r.is_friend(unit, card).then_some(unit)
}

pub fn fill(table: &mut Table) {
    let single = || Behaviour::new().limit(1);
    table.set(T::ModifierImmuneToAttackIfNotDamaged, single()); // enforced by legality.rs
    table.set(T::ModifierImmuneToSpells, single()); // likewise
    table.marks(&[T::ModifierPreventAllHealing]); // enforced by the resolver
    when_hurt(table);
    deaths(table);
    gambits(table);
    mana(table);
}

fn when_hurt(table: &mut Table) {
    let rhythmweaver = damaged(|r, card, _, _| {
        let player = r.player_of(card);
        for spell in pick_from_deck(r, player, Kind::Spell, 1, None) {
            r.submit(act(A::DrawCardAction).by(player).on(spell).at_once());
        }
    });
    table.set(T::ModifierTakeDamageWatchDrawSpell, rhythmweaver);

    // Shield Oracle: the damage is worked out before anything can react to it, and dealt to the Oracle instead.
    let oracle = Behaviour::new().modify(|r, card, _, a| {
        let action = r.action(a);
        if !is_damage(action.ty) || action.ty == A::HurtingDamageAction || action.target.is_none() || in_front_of(r, card) != action.target {
            return;
        }
        let amount = damage_of(r, a);
        if amount != 0 {
            let action = r.action_mut(a);
            (action.redirected, action.multiplier) = (amount, 0);
        }
    });
    let oracle = oracle.before(|r, card, _, a| {
        let action = r.action(a);
        if action.redirected != 0 && in_front_of(r, card) == action.target {
            r.submit(act(A::DamageAction).by(action.player).from(action.source).on(card).amount(action.redirected));
        }
    });
    table.set(T::modifierRedirectDamageInfront, oracle);

    let decapotheosis = damaged(|r, card, m, _| {
        if r.stats(card).hp <= 0 {
            return;
        }
        for to in plan_beside(r, card, m) {
            if any_unit_still_at(r, to).is_none() {
                let copy = clone_unit(r, card, r.player_of(card));
                r.submit(act(A::CloneEntityAction).by(r.owner(card)).from(card).to(to).on(copy));
            }
        }
    });
    table.set(T::ModifierTakeDamageWatchCloneSelf, decapotheosis);
}

fn deaths(table: &mut Table) {
    let siren = dying_wish(t(
        |r, card, m| if Some(r.state.current) == r.owner(card) { heal_my_general(r, card, m) } else { damage_enemy_general(r, card, m) },
    ));
    table.set(T::ModifierDyingWishHealOrDealDamage, siren);
    let reaper = dying_wish(|r, card, _, _| r.submit(act(A::TeleportAction).by(r.owner(card)).from(r.enemy_general(card)).to(r.at(card))));
    table.set(T::ModifierDyingWishTeleportGeneral, reaper);
    let rebirth = dying(|r, card, m, _| {
        let here = r.at(card);
        if !is_blocked(r, here) {
            let egg = ModifierSpec { summon: Some(r.card(card).id), ..ModifierSpec::new(T::ModifierD2Egg) };
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).to(here).summon(m.summons()).with(vec![Arc::new(egg)]));
        }
    });
    table.set(T::ModifierD2Rebirth, rebirth);
}

fn gambits(table: &mut Table) {
    let moebius = opening_gambit(|r, card, m| {
        let mana = available_mana(&r.state, r.player_of(card));
        for _ in 0..mana {
            buff_self(r, card, m);
        }
        r.submit(Request { cost: mana, ..act(A::Action) });
    });
    table.set(T::ModifierOpeningGambitBuffBySpendingMana, moebius);
    let tethermancer = opening_gambit(|r, card, _| {
        let tiles: Vec<Position> = r.state.board_cards().filter(|(_, c)| c.id == MANA_TILE_ID).map(|(_, c)| c.at).collect();
        for to in tiles {
            let tile = create_tile(r, MANA_TILE_ID, ModifierSpec::new(T::ModifierCollectableBonusMana));
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).on(tile));
        }
    });
    table.set(T::ModifierOpeningGambitReplenishManaTiles, tethermancer);
}

fn mana(table: &mut Table) {
    // Worldcore Golem: dearer for each of your minions, and cheaper for each of theirs.
    let golem = Behaviour::new().limit(1).active_in(Works::In(&[Location::Hand, Location::Board])).counting(|r, card, m| {
        let minions = r.state.board_cards().filter(|(_, c)| c.kind == Kind::Unit && !c.general);
        let cost = minions.map(|(_, c)| if c.owner == r.owner(card) { 1 } else { -1 }).sum();
        if r.modifier(card, m.index).buff_of(Stat::ManaCost) != Some(cost) {
            Arc::make_mut(&mut r.modifier_mut(card, m.index).spec).buffs = Some(Buffs::of(&[(Stat::ManaCost, cost)]));
        }
    });
    table.set(T::ModifierAdjustManaCostByMinionsOnBoard, golem);
    let flash = start_of_turn(|r, card, m| {
        apply(r, card, ModifierSpec { bonus_mana: Some(m.amt()), duration_end_turn: Some(1), ..ModifierSpec::new(T::PlayerModifierManaModifier) });
    });
    table.set(T::PlayerModifierStartTurnGainBonusMana, flash.active_in(Works::Everywhere).lasting(true));
}
