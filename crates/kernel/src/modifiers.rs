//! What each modifier does that isn't a plain *when* and *what*. As `modifiers.ts`.
//!
//! Which phase an ability uses is part of the rules, not a detail. A Dying Wish fires on
//! the death itself, a dispel-on-attack before the attack, and a hidden card before the
//! enemy minion has even arrived.

use crate::behaviour::*;
use crate::board::*;
use crate::counter::counter;
use crate::keywords;
use crate::lifecycle::*;
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, Request, act, is_from_hand, plays};
use crate::spawning::summon_beside;
use crate::types::*;
use crate::what::{buff_self, egg_of};
use crate::when::acting_as_turn_ends;
use std::sync::Arc;

/// Whether a player has just played a card that this made cheaper or dearer.
pub fn changed_cost_of(r: &R, m: &M, action: Act) -> bool {
    let a = r.action(action);
    let card = a.played_as.or(a.target).filter(|_| is_from_hand(a.ty) && a.target.is_some());
    card.is_some_and(|card| r.card(card).modifiers.iter().any(|on| on.ty == T::ModifierManaCostChange && on.parent == Some(m.index)))
}

/// Holds a stat at 0 on the board, whatever else changes it. A copy doesn't get this from what it copies.
fn stopped(stat: Stat) -> ModifierSpec {
    ModifierSpec {
        absolute: vec![stat],
        fixed: vec![stat],
        works_in: vec![Location::Board],
        cloneable: Some(false),
        ..ModifierSpec::buff(Buffs::of(&[(stat, 0)]))
    }
}
fn stop_structure(r: &mut R, card: Ix, portal: &M) {
    for stat in [Stat::Speed, Stat::Atk] {
        apply_from(r, card, stopped(stat), portal);
    }
}

fn set_end(r: &mut R, card: Ix, m: &M, turns: i32) {
    if r.modifier(card, m.index).duration_end_turn != Some(turns) {
        Arc::make_mut(&mut r.modifier_mut(card, m.index).spec).duration_end_turn = Some(turns);
    }
}

/// Stuns last until the end of the owner's next turn.
fn stun() -> Behaviour {
    Behaviour::new().limit(1).attaching(|r, card, m| {
        let turns = if Some(r.state.current) == r.owner(card) { 3 } else { 2 };
        set_end(r, card, m, turns);
    })
}

/// Blast: a chosen attack along a row or column hits every enemy in that direction.
fn blast() -> Behaviour {
    Behaviour::new().limit(1).before(|r, card, _, a| {
        let Some(target) = r.target_of(a).filter(|_| is_chosen_attack(r.action(a), card)) else { return };
        let here = r.at(card);
        let direction = |r: &R, unit: Ix| ((r.at(unit).x - here.x).signum(), (r.at(unit).y - here.y).signum());
        let along = direction(r, target);
        if along.0 != 0 && along.1 != 0 {
            return;
        }
        for unit in units_on_board(r) {
            if direction(r, unit) == along && unit != target && !r.is_friend(unit, card) {
                r.submit(act(A::AttackAction).from(card).on(unit));
            }
        }
    })
}

fn egg(turns: i32) -> Behaviour {
    let set_hatching = move |r: &mut R, card: Ix, m: &M| {
        let turns = r.modifier(card, m.index).ends + turns + i32::from(Some(r.state.current) == r.owner(card));
        set_end(r, card, m, turns);
    };
    let egg = Behaviour::new().limit(1).identity(Identity::Yes).shares_list(true);
    egg.attaching(set_hatching).activated(set_hatching).owner_changed(set_hatching).expired(hatch)
}

/// Replaces an egg with what is in it.
pub fn hatch(r: &mut R, card: Ix, m: &M) {
    let player = r.player_of(card);
    r.submit(act(A::RemoveAction).by(player).on(card));
    // Copies of one egg share a list of labels for what hatches, and each adds one to it. Only
    // the first label on a unit works, so the rest just show that the list was shared.
    let label = Arc::new(ModifierSpec::new(T::ModifierSpawnedFromEgg));
    let hatchling = create_from_list(r, m, label, |r, labels| create_card(r, m.summons(), player, [m.summon_with.clone(), labels].concat()));
    r.submit(act(A::PlayCardAsTransformAction).by(player).to(r.at(card)).on(hatchling));
}

/// The player's Bloodbound Spell is made again, as it is now. The original asks whoever is the
/// player's general at the time, so while a new general takes over it asks the new one.
fn new_spell(r: &mut R, card: Ix, _: &M) {
    let spell = spell_of(r.ctx, r.card(r.my_general(card)));
    if spell.is_some() && r.running {
        r.submit(Request { spell, ..act(A::GenerateSignatureCardAction).by(r.owner(card)) }); // else see create_position()
    }
}

/// What a card has gained since it was made, other than changes to its cost, for what is played in its place.
pub fn gained_in_hand(r: &mut R, card: Ix) -> Vec<Spec> {
    let gained = r.those(card, |m| !m.inherent && m.ty != T::ModifierManaCostChange);
    gained.into_iter().map(|index| clone_of(r, card, index)).collect()
}

/// Works wherever the card is, and nothing takes it off.
fn anywhere() -> Behaviour {
    Behaviour::new().active_in(Works::Everywhere).lasting(true)
}
/// Only one of them works at once.
fn single() -> Behaviour {
    Behaviour::new().limit(1)
}
fn on_death(r: &R, card: Ix, a: Act) -> bool {
    r.action(a).ty == A::DieAction && r.target_of(a) == Some(card) && r.card(card).removed
}
fn target_is_general(r: &R, a: Act) -> bool {
    r.target_of(a).is_some_and(|target| r.is_general(target))
}

pub fn fill(table: &mut Table) {
    basics(table);
    keyword_abilities(table);
    from_spells(table);
    artifacts(table);
    structures(table);
    costs(table);
    hidden_cards(table);
}

fn basics(table: &mut Table) {
    table.set(T::Modifier, Behaviour::new().active_in(Works::Everywhere)); // plain buffs and auras
    table.set(T::PlayerModifierBattlePetManager, anywhere()); // see pets.rs
    table.set(T::PlayerModifierManaModifier, anywhere()); // extra mana, or an aura on cards' costs
    // A new Bloodbound Spell, read by spell_of(). Starting or stopping makes a fresh one.
    let change = Behaviour::new().lasting(true).not_copied(true).activated(new_spell).deactivated(new_spell);
    table.set(T::PlayerModifierChangeSignatureCard, change);

    // Counterattacks look simultaneous because they are queued just before the attack runs,
    // so they come ahead of the defender's death. Their damage is read when they execute.
    let strikeback = Behaviour::new().lasting(true).not_copied(true).before(|r, card, _, a| {
        let action = r.action(a);
        if !is_attack(action.ty) || action.target != Some(card) || action.no_strikeback {
            return;
        }
        let is_blast = matches!(action.trigger, Some(T::ModifierBlastAttack | T::ModifierBlastAttackStrong));
        if action.parent.is_some() && action.ty != A::ForcedAttackAction && !is_blast {
            return;
        }
        let Some(attacker) = action.source.filter(|&attacker| attacker != card && is_active(r.card(attacker))) else { return };
        let stats = r.stats(card);
        let near = || is_adjacent(r.at(card), r.at(attacker)) && unit_still_at(r, r.at(attacker)) == Some(attacker);
        if stats.atk > 0 && (stats.reach > 1 || (stats.reach == 1 && near())) {
            r.submit(act(A::AttackAction).from(card).on(attacker));
        }
    });
    table.set(T::ModifierStrikeback, strikeback);

    let mana = Behaviour::new().refreshed(|r, card, m| {
        let modifier = r.modifier(card, m.index);
        if !modifier.active || modifier.depleted {
            return;
        }
        if let Some(unit) = unit_still_at(r, r.at(card)) {
            r.modifier_mut(card, m.index).depleted = true;
            r.submit(act(A::BonusManaAction).from(card).on(unit));
            remove_modifier(r, card, m.index); // the spent tile itself stays on the board
        }
    });
    table.set(T::ModifierCollectableBonusMana, mana);

    let skittish = Behaviour::new().action(|r, card, _, a| {
        if r.target_of(a) == Some(card) && r.action(a).damage.is_some_and(|damage| damage != 0) {
            r.submit(act(A::RandomTeleportAction).by(r.owner(card)).from(card));
        }
    });
    table.set(T::ModifierTakeDamageWatchRandomTeleport, skittish);

    let double = Behaviour::new().modify(|r, card, m, a| {
        let ty = r.action(a).ty;
        // Duelyst II's doubles any damage it does.
        if (is_attack(ty) || m.duelyst2 && is_damage(ty)) && r.source_of(a) == Some(card) && !target_is_general(r, a) {
            r.action_mut(a).multiplier *= 2;
        }
    });
    table.set(T::ModifierDoubleDamageToMinions, double);

    let dispel = single().before(|r, card, _, a| {
        if is_attack(r.action(a).ty)
            && r.source_of(a) == Some(card)
            && let Some(target) = r.target_of(a)
        {
            apply(r, target, ModifierSpec::new(T::ModifierSilence));
        }
    });
    table.set(T::ModifierDispelOnAttack, dispel);

    let silence = Behaviour::new().active_in(Works::Everywhere).attaching(|r, card, silence| {
        if is_hidden(r.card(card)) {
            return remove_modifier(r, card, silence.index); // it shrugs it off
        }
        if r.card(card).kind == Kind::Tile {
            return r.submit(act(A::DieAction).on(card)); // dispelling a tile destroys it
        }
        for index in r.those(card, |_| true).into_iter().rev() {
            let m = r.modifier(card, index);
            let removable = m.removable.unwrap_or(!of(m.ty).lasting);
            // The silence itself is already on the card. What an aura grants goes with the aura.
            if removable && m.parent.is_none() && r.card(card).modifiers.last().is_none_or(|last| last.index != index) {
                remove_modifier(r, card, index);
            }
        }
    });
    table.set(T::ModifierSilence, silence);
}

fn keyword_abilities(table: &mut Table) {
    table.set(T::ModifierProvoke, single()); // an aura; legality.rs enforces what it grants
    table.marks(&[T::ModifierProvoked]);
    // Banded Ranged is built on Ranged in the original.
    for ty in [T::ModifierFlying, T::ModifierRanged, T::ModifierBandedRanged, T::ModifierAirdrop] {
        table.set(ty, single().active_in(Works::Everywhere));
    }
    table.set(T::ModifierTranscendance, single());

    // Rush: ready on the turn it arrives. Losing Rush that turn takes it back.
    let rush = single().activated(|r, card, _| {
        let c = r.card(card);
        if arrived_this_turn(r, card) && c.moves_made <= 0 && c.attacks_made <= 0 {
            r.submit(act(A::RefreshExhaustionAction).from(card).on(card));
        }
    });
    let rush = rush.deactivated(|r, card, _| {
        if arrived_this_turn(r, card) {
            r.submit(act(A::ApplyExhaustionAction).from(card).on(card));
        }
    });
    table.set(T::ModifierFirstBlood, rush);

    // The shield is a separate modifier, replaced at the start of every turn if it is gone.
    fn shield(r: &mut R, card: Ix, m: &M) {
        apply_from(r, card, ModifierSpec::new(T::ModifierForcefieldAbsorb), m);
    }
    let forcefield = single().activated(shield).start_turn(|r, card, m| {
        if r.given_to_self(card, m.index).is_empty() {
            shield(r, card, m);
        }
    });
    table.set(T::ModifierForcefield, forcefield);
    fn absorbed(r: &R, card: Ix, m: &M) -> Option<i32> {
        r.modifier(card, m.index).rare.as_ref()?.absorbed
    }
    let absorb = single().not_copied(true).modify(|r, card, m, a| {
        if is_damage(r.action(a).ty) && r.target_of(a) == Some(card) && absorbed(r, card, m).is_none() {
            r.action_mut(a).multiplier = 0;
            let index = r.action(a).index;
            r.modifier_mut(card, m.index).rare_mut().absorbed = Some(index);
        }
    });
    let absorb = absorb.after_cleanup(|r, card, m, a| {
        if absorbed(r, card, m) == Some(r.action(a).index) {
            remove_modifier(r, card, m.index);
        }
    });
    table.set(T::ModifierForcefieldAbsorb, absorb);

    // Frenzy: a chosen attack on a neighbour also hits every other neighbouring enemy.
    let frenzy = single().before(|r, card, _, a| {
        let action = r.action(a);
        let Some(target) = action.target.filter(|_| is_chosen_attack(action, card) || is_forced_attack(action, card)) else { return };
        let here = r.at(card);
        if !is_adjacent(here, r.at(target)) && here != r.at(target) {
            return; // a unit forced to attack itself strikes around it
        }
        for tile in r.ctx.all_tiles().filter(|&tile| is_adjacent(here, tile)) {
            if let Some(unit) = unit_still_at(r, tile).filter(|&unit| unit != target && !r.is_friend(unit, card)) {
                r.submit(act(A::AttackAction).from(card).on(unit));
            }
        }
    });
    table.set(T::ModifierFrenzy, frenzy);
    table.set(T::ModifierBlastAttack, blast());
    table.set(T::ModifierBlastAttackStrong, blast()); // the same, but a unit can have one of each

    // Backstab: bonus damage, and no counterattack, when attacking from directly behind.
    let backstab = Behaviour::new().modify(|r, card, m, a| {
        let Some(target) = r.target_of(a).filter(|_| is_attack(r.action(a).ty) && r.source_of(a) == Some(card)) else { return };
        let target = r.card(target);
        if is_behind(r.at(card), target) || has(target, T::ModifierAlwaysBackstabbed) {
            let action = r.action_mut(a);
            action.bonus += m.backstab_bonus;
            action.no_strikeback = true;
        }
    });
    table.set(T::ModifierBackstab, backstab);

    // Zeal: Provoke. The Provoke is always attached, but works only next to your general.
    let zeal = Behaviour::new().met(|r, card, _| crate::when::beside_my_general(r, card)).attaching(|r, card, m| {
        apply_from(r, card, ModifierSpec { ty: T::ModifierBandedProvoke, ..ModifierSpec::clone(&keywords::provoke()) }, m);
    });
    table.set(T::ModifierBandingProvoke, zeal);
    table.set(T::ModifierBandedProvoke, single());
}

/// Spells, and what they summon.
fn from_spells(table: &mut Table) {
    table.set(T::ModifierStunned, stun());
    table.set(T::ModifierStunnedVanar, stun());
    table.marks(&[T::ModifierCantMove]); // its card data fixes speed at 0
    table.set(T::ModifierWraithlingFury, Behaviour::new().active_in(Works::Everywhere));
    table.set(T::ModifierCannotBeReplaced, Behaviour::new().active_in(Works::In(&[Location::Hand, Location::Board])));
    table.set(T::PlayerModifierCardDrawModifier, anywhere());

    let immune = single().modify(|r, card, _, a| {
        if is_damage(r.action(a).ty) && r.target_of(a) == Some(card) {
            r.action_mut(a).multiplier = 0;
        }
    });
    table.set(T::ModifierImmuneToDamage, immune);

    let watch = anywhere().action(|r, card, m, a| {
        let action = r.action(a);
        let Some(unit) = action.target.filter(|_| is_play(action.ty) && r.is_mine(a, card)) else { return };
        if r.is_unit(unit) && unit != card && Some(unit) != r.modifier(card, m.index).source_card {
            r.give(unit, &m.gives);
        }
    });
    table.set(T::PlayerModifierSummonWatchApplyModifiers, watch);

    // Eggs hatch at the end of the opponent's next turn.
    table.set(T::ModifierEgg, egg(1));
    table.set(T::ModifierD2Egg, egg(2)); // Duelyst II's take a turn longer
    // For units that turn into something else for a while. A temporary transform's is part of the card.
    // Thumping Wave's is applied like a buff.
    let replace = single().lasting(true).identity(Identity::IfOriginalCard).expired(|r, card, m| {
        let player = r.player_of(card);
        r.submit(act(A::RemoveAction).by(player).on(card));
        r.submit(act(A::PlayCardAsTransformAction).by(player).to(r.at(card)).summon(m.summons()).with(m.summon_with.clone()));
    });
    table.set(T::ModifierRemoveAndReplaceEntity, replace);
    let transformed = single().lasting(true).not_copied(true).activated(|r, card, m| {
        r.submit(Request { exhaustion: m.exhaustion, ..act(A::SetExhaustionAction).from(card).on(card) });
    });
    table.set(T::ModifierTransformed, transformed);
    // Hatched units can act at once.
    let hatched = single().lasting(true).not_copied(true);
    let hatched = hatched.activated(|r, card, _| r.submit(act(A::SetExhaustionAction).from(card).on(card)));
    table.set(T::ModifierSpawnedFromEgg, hatched);
    let rebirth = Behaviour::new().action(|r, card, m, a| {
        if on_death(r, card, a) && !is_blocked(r, r.at(card)) {
            let egg = egg_of(r.card(card).id, Vec::new());
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).to(r.at(card)).summon(m.summons()).with(vec![egg]));
        }
    });
    table.set(T::ModifierRebirth, rebirth);

    // Abyssal Scar: leaves the caster's shadow creep behind if it dies in time.
    let scar = Behaviour::new().action(|r, card, m, a| {
        if on_death(r, card, a) {
            r.submit(act(A::PlayCardSilentlyAction).by(m.summon_for).from(card).to(r.at(card)).summon(m.summons()));
        }
    });
    table.set(T::ModifierShadowScar, scar);

    // Shadow creep: hurts an enemy standing on it at the end of its owner's turn.
    let creep = Behaviour::new().attaching(|r, card, _| {
        let general = r.my_general(card);
        if !has(r.card(general), T::ModifierCounterShadowCreep) {
            apply(r, general, ModifierSpec::new(T::ModifierCounterShadowCreep));
        }
    });
    let creep = creep.end_turn(|r, card, _| {
        let Some(unit) = unit_still_at(r, r.at(card)) else { return };
        if Some(r.state.current) == r.owner(card) && !r.is_friend(unit, card) {
            r.submit(act(A::DamageAction).from(card).on(unit).amount(creep_damage(&r.state, r.card(card))));
        }
    });
    table.set(T::ModifierStackingShadows, creep);
    table.marks(&[T::ModifierStackingShadowsDebuff]); // marks units standing on it

    // Only for display, but they are part of the state.
    let count = counter(T::ModifierCounterShadowCreepDescriptionProgressDescription, |r, card| {
        let mine = r.state.board_cards().filter(|(_, c)| c.owner == r.owner(card));
        mine.map(|(_, c)| c.modifiers.iter().filter(|m| m.ty == T::ModifierStackingShadows).count() as i32).sum()
    });
    table.set(T::ModifierCounterShadowCreep, count);
    table.set(T::ModifierCounterShadowCreepDescriptionProgressDescription, single().active_in(Works::Everywhere));
}

fn artifacts(table: &mut Table) {
    // Absorbs some of the first damage each turn. Used up even if there was none to absorb.
    let absorb = Behaviour::new().modify(|r, card, m, a| {
        // Duelyst II's can be for damage from minions only, that of their second choices included.
        let is_minion = |r: &R| {
            let mut sources = std::iter::successors(r.source_of(a), |&source| r.card(source).follow_up_of);
            sources.find(|&source| r.is_unit(source)).is_some_and(|unit| !r.is_general(unit))
        };
        let counts = m.kind.is_none() || is_minion(r);
        if !r.modifier(card, m.index).used && is_damage(r.action(a).ty) && r.target_of(a) == Some(card) && counts {
            r.action_mut(a).absorbed += m.amount.unwrap_or(0);
            r.modifier_mut(card, m.index).used = !m.every_time;
        }
    });
    let absorb = absorb.start_turn(|r, card, m| {
        if r.modifier(card, m.index).used {
            r.modifier_mut(card, m.index).used = false;
        }
    });
    table.set(T::ModifierAbsorbDamage, absorb);

    let mark = Behaviour::new().action(|r, card, m, a| {
        let Some(unit) = r.target_of(a).filter(|_| dealt_by(r.action(a), card)) else { return };
        if !r.is_friend(unit, card) {
            // Duelyst II's can be for generals too.
            let gives: Vec<Spec> = m.gives.iter().filter(|given| !r.is_general(unit) || given.also_generals).cloned().collect();
            r.give(unit, &gives);
        }
    });
    table.set(T::ModifierDealDamageWatchModifyTarget, mark);

    let summon = Behaviour::new().action(|r, card, m, a| {
        if dealt_by(r.action(a), card) {
            summon_beside(r, card, m, true);
        }
    });
    table.set(T::ModifierDealDamageWatchSpawnEntity, summon);

    let death_watch = Behaviour::new().after_cleanup(|r, card, m, a| {
        if r.action(a).ty == A::DieAction && r.target_is(a, Kind::Unit) && r.target_of(a) != Some(card) {
            buff_self(r, card, m);
        }
    });
    table.set(T::ModifierDeathWatchBuffSelf, death_watch);

    let damage_watch = Behaviour::new().after_cleanup(|r, card, m, a| {
        if hurts(r.action(a)) && r.target_of(a).and_then(|target| r.owner(target)) == r.owner(card) {
            buff_self(r, card, m);
        }
    });
    table.set(T::ModifierMyMinionOrGeneralDamagedWatchBuffSelf, damage_watch);

    let spell_watch = Behaviour::new().before(|r, card, m, a| {
        if is_from_hand(r.action(a).ty) && r.is_mine(a, card) && r.target_is(a, Kind::Spell) {
            r.damage(card, r.enemy_general(card), m.amt());
        }
    });
    table.set(T::ModifierSpellWatchDamageGeneral, spell_watch);

    let kill_watch = Behaviour::new().action(|r, card, m, a| {
        let Some(dead) = r.target_of(a).filter(|_| r.action(a).ty == A::DieAction && r.source_of(a) == Some(card)) else { return };
        if r.is_unit(dead) && !r.is_friend(dead, card) {
            r.heal_self(card, m.amt());
        }
    });
    table.set(T::ModifierKillWatchHealSelf, kill_watch);

    // ---- MECHAZ0R ----

    // Each part played leaves one of these on your general. Building one uses up five.
    let part = anywhere().attaching(|r, card, _| {
        if !has(r.card(card), T::ModifierCounterMechazorBuildProgress) {
            apply(r, card, ModifierSpec::new(T::ModifierCounterMechazorBuildProgress));
        }
    });
    table.set(T::PlayerModifierMechazorBuildProgress, part);
    table.set(T::PlayerModifierMechazorSummoned, anywhere());
    let progress = counter(T::ModifierCounterMechazorBuildProgressDescription, |r, card| mechaz0r_progress(r.card(card), true));
    table.set(T::ModifierCounterMechazorBuildProgress, progress);
    table.set(T::ModifierCounterMechazorBuildProgressDescription, single().active_in(Works::Everywhere));
}

fn structures(table: &mut Table) {
    // ---- Obelysks and Dervishes ----

    // Structures can't move or attack, whatever else happens to them.
    table.set(T::ModifierPortal, anywhere().limit(1).activated(stop_structure));
    // Lets a structure move and attack while it lasts, by taking away what its ModifierPortal gave it.
    let toggle = Behaviour::new().activated(|r, card, _| {
        let Some(portal) = r.find(card, T::ModifierPortal) else { return };
        let parts = r.given_to_self(card, portal.index);
        for stat in [Stat::Speed, Stat::Atk] {
            for &part in &parts {
                if r.modifier(card, part).buff_of(stat).is_some() {
                    remove_modifier(r, card, part);
                }
            }
        }
    });
    let toggle = toggle.deactivated(|r, card, _| {
        if let Some(portal) = r.find(card, T::ModifierPortal) {
            stop_structure(r, card, &portal);
        }
    });
    table.set(T::ModifierToggleStructure, toggle);
    // Spirit of Valknu: the health its general has left replaces its own, and it gets copies of the
    // general's abilities and artifacts. Copied artifacts can't break, and can be dispelled.
    let valknu = Behaviour::new().attaching(|r, card, _| {
        let general = r.my_general(card);
        let c = r.card(general);
        let health = c.base_hp.unwrap_or(r.ctx.unit(c.id).hp) - c.damage;
        r.card_mut(card).base_hp = Some(health);
        for spec in copies_of(r, general) {
            if is_identity(&spec) || spec.ty == T::ModifierSilence {
                continue;
            }
            if spec.durability.is_none() {
                apply(r, card, spec);
            } else {
                apply(r, card, ModifierSpec { durability: None, removable: Some(true), ..ModifierSpec::clone(&spec) });
            }
        }
    });
    table.set(T::ModifierOnSpawnCopyMyGeneral, valknu);
    // Each adds as much as the unit has when it arrives, worked out afresh on every copy. Life Coil does so with health.
    fn double(r: &mut R, card: Ix, m: &M, stat: Stat, by: i32) {
        Arc::make_mut(&mut r.modifier_mut(card, m.index).spec).buffs = Some(Buffs::of(&[(stat, by)]));
    }
    let attack = Behaviour::new().attaching(|r, card, m| double(r, card, m, Stat::Atk, r.stats(card).atk));
    table.set(T::ModifierDoubleAttackStat, attack);
    let health = Behaviour::new().attaching(|r, card, m| double(r, card, m, Stat::MaxHp, r.stats(card).hp));
    table.set(T::ModifierDoubleHealthStat, health);
    // Gone when either player's turn ends. In Duelyst II only when its owner's does, or at once if it comes as that is ending.
    fn vanish(r: &mut R, card: Ix) {
        r.submit(act(A::RemoveAction).from(card).on(card));
    }
    let ephemeral = acting_as_turn_ends(|r, card, m| {
        if m.duelyst2 {
            vanish(r, card);
        }
    });
    let ephemeral = ephemeral.limit(1).lasting(true).end_turn(|r, card, m| {
        if !m.duelyst2 || Some(r.state.current) == r.owner(card) {
            vanish(r, card);
        }
    });
    table.set(T::ModifierEphemeral, ephemeral);

    // ---- Walls ----

    // Can't move. Dispelling one removes it.
    let wall = single().active_in(Works::Everywhere).activated(|r, card, m| apply_from(r, card, stopped(Stat::Speed), m));
    let wall = wall.removing(|r, card, _| r.submit(act(A::RemoveAction).by(r.owner(card)).from(card).on(card)));
    table.set(T::ModifierWall, wall);
    let freeze = single().action(|r, card, _, a| {
        let action = r.action(a);
        let is_hit = action.ty == A::AttackAction && action.parent.is_none() && action.target == Some(card);
        let Some(attacker) = action.source.filter(|&attacker| is_hit && !r.is_general(attacker)) else { return };
        if is_adjacent(r.at(card), r.at(attacker)) && unit_still_at(r, r.at(attacker)) == Some(attacker) {
            apply(r, attacker, ModifierSpec::new(T::ModifierStunnedVanar));
        }
    });
    table.set(T::ModifierStunWhenAttacked, freeze);
}

/// What cards cost.
fn costs(table: &mut Table) {
    // A card keeps this until it has been played.
    let change = Behaviour::new().active_in(Works::Everywhere).after(|r, card, m, a| {
        let c = r.card(card);
        if c.played && c.played_by.is_none_or(|played_by| played_by == r.action(a).index) {
            remove_modifier(r, card, m.index);
        }
    });
    table.set(T::ModifierManaCostChange, change);

    // Once a turn. It stops as soon as it has made a card cheaper, until either turn ends.
    let once = anywhere().action(|r, card, m, a| {
        if changed_cost_of(r, m, a) {
            r.modifier_mut(card, m.index).triggered = true;
        }
    });
    let once = once.turn_ended(|r, card, m| {
        if r.modifier(card, m.index).triggered {
            r.modifier_mut(card, m.index).triggered = false;
        }
    });
    table.set(T::PlayerModifierManaModifierOncePerTurn, once);
    let single_use = anywhere().action(|r, card, m, a| {
        if changed_cost_of(r, m, a) {
            remove_modifier(r, card, m.index);
        }
    });
    table.set(T::PlayerModifierManaModifierSingleUse, single_use);

    // Flash Reincarnation ends with the next card from hand, minion or not. A minion is hurt, by the spell that was
    // cast or, if a new general inherited this outside of a card's play, by that general.
    let flash = anywhere().attaching(|r, card, m| {
        let brought_by = r.root_card().or(Some(card));
        r.modifier_mut(card, m.index).rare_mut().brought_by = brought_by;
    });
    let flash = flash.action(|r, card, m, a| {
        let (action, modifier) = (r.action(a), r.modifier(card, m.index));
        if action.ty != A::PlayCardFromHandAction || !r.is_mine(a, card) || action.index <= modifier.applied_by {
            return;
        }
        if r.target_is(a, Kind::Unit) {
            let brought_by = modifier.rare.as_ref().and_then(|rare| rare.brought_by);
            r.submit(act(A::DamageAction).by(r.owner(card)).from(brought_by).on(r.target_of(a)).amount(m.amt()));
        }
        remove_modifier(r, card, m.index);
    });
    table.set(T::PlayerModifierFlashReincarnation, flash);

    // Blood Taura. The cost is only looked up when abilities are refreshed, so it can lag behind.
    let taura = single().active_in(Works::In(&[Location::Hand, Location::Board])).recount(|r, card, m| {
        let cost = Some(r.stats(r.my_general(card)).hp);
        if r.modifier(card, m.index).rare.as_ref().and_then(|rare| rare.cost) != cost {
            r.modifier_mut(card, m.index).rare_mut().cost = cost;
        }
    });
    table.set(T::ModifierCostEqualGeneralHealth, taura);
}

fn hidden_cards(table: &mut Table) {
    // A hidden card is swapped for an anonymous token as it leaves the hand. What it gained in hand,
    // other than changes to its cost, goes to what the token turns into.
    let hide = Behaviour::new().active_in(Works::In(&[Location::Hand])).lasting(true).modify(|r, card, m, a| {
        if r.action(a).ty != A::PlayCardFromHandAction || r.target_of(a) != Some(card) {
            return;
        }
        let sentinel = m.sentinel.as_ref().expect("a hidden card");
        let gained = gained_in_hand(r, card);
        let mut ability = ModifierSpec::clone(&sentinel.ability);
        ability.reveal.as_mut().expect("something to reveal").with.extend(gained);
        let replacement = create_card(r, sentinel.token, r.player_of(card), vec![Arc::new(ability)]);
        let action = r.action_mut(a);
        (action.played_as, action.target) = (Some(card), Some(replacement));
    });
    table.set(T::ModifierSentinelSetup, hide);

    let damage_it = sentinel(opponent_summons, |r, card, m, a, _| {
        if let Some(arriving) = r.target_of(a) {
            r.damage(card, arriving, m.reveal.as_ref().and_then(|reveal| reveal.damage).expect("an amount"));
        }
    });
    table.set(T::ModifierSentinelOpponentSummonDamageIt, damage_it);
    // Bound Tormentor: a copy of the minion goes to your hand, costing 2 less.
    let copy_it = sentinel(opponent_summons, |r, card, _, a, _| {
        let Some(arriving) = r.target_of(a) else { return };
        let mut with = identity_of(r, arriving);
        let cheaper = ModifierSpec::buff(Buffs::of(&[(Stat::ManaCost, -2)]));
        with.push(Arc::new(ModifierSpec { ty: T::ModifierManaCostChange, ..cheaper }));
        r.submit(act(A::PutCardInHandAction).by(r.owner(card)).summon(r.card(arriving).id).with(with));
    });
    table.set(T::ModifierSentinelOpponentSummonCopyIt, copy_it);
    // Freeblade swaps places with the minion, once that has arrived.
    let swap = sentinel(opponent_summons, |r, card, _, a, revealed| {
        let (Some(arriving), Some(revealed)) = (r.target_of(a), revealed) else { return };
        if is_active(r.card(revealed)) && !is_doomed(r, revealed) {
            r.submit(act(A::SwapUnitsAction).by(r.owner(card)).from(revealed).on(arriving));
        }
    });
    table.set(T::ModifierSentinelOpponentSummonSwapPlaces, swap);
    // The attack goes on, against what the token became if it was the target.
    let intercept = sentinel(opponent_general_attacks, |r, card, _, a, revealed| {
        if revealed.is_some() && r.target_of(a) == Some(card) {
            r.action_mut(a).target = revealed;
        }
    });
    table.set(T::ModifierSentinelOpponentGeneralAttack, intercept);
    table.set(T::ModifierSentinelOpponentSpellCast, sentinel(opponent_casts_spell, |_, _, _, _, _| {}));
}

/// Any minion the opponent summons, unless the token is on its way out. Transforms don't count.
fn opponent_summons(r: &R, card: Ix, a: Act) -> bool {
    let is_arriving = is_play(r.action(a).ty) && !r.is_mine(a, card) && r.target_is(a, Kind::Unit) && r.target_of(a) != Some(card);
    is_arriving && is_active(r.card(card)) && !is_doomed(r, card)
}
/// Any attack the opponent's general makes, a counterattack included.
fn opponent_general_attacks(r: &R, card: Ix, a: Act) -> bool {
    is_attack(r.action(a).ty) && r.source_of(a) == Some(r.enemy_general(card))
}
/// A spell, its own second choice included, but not the second choice of a minion.
fn opponent_casts_spell(r: &R, card: Ix, a: Act) -> bool {
    let Some(target) = r.target_of(a).filter(|_| plays(r.action(a).ty) && !r.is_mine(a, card)) else { return false };
    r.card(first_played(&r.state, target)).kind == Kind::Spell
}

/// A hidden ability: on the opponent's turn, when it wakes, the token is revealed, turns into the
/// real card, and the ability does what it does and goes.
fn sentinel(wakes: fn(&R, Ix, Act) -> bool, then: impl Fn(&mut R, Ix, &M, Act, Option<Ix>) + S) -> Behaviour {
    Behaviour::new().lasting(true).hidden(true).overwatch(move |r, card, m, a| {
        if Some(r.state.current) == r.owner(card) || !wakes(r, card, a) {
            return;
        }
        let player = r.player_of(card);
        let here = r.at(card);
        let Reveal { card: id, with, .. } = m.reveal.as_ref().expect("something to reveal");

        let shown = r.modifier(card, m.index).source_card.unwrap_or(card);
        r.submit(act(A::RevealHiddenCardAction).by(player).on(shown));
        r.submit(act(A::RemoveAction).by(player).on(card).at_once());
        r.submit(act(A::PlayCardAsTransformAction).by(player).to(here).summon(*id).with(with.clone()).at_once());
        // The token is still on the board until the step is cleaned up.
        let revealed = units_on_board(r).into_iter().find(|&unit| unit != card && r.at(unit) == here);
        then(r, card, m, a, revealed);
        remove_modifier(r, card, m.index);
        r.submit(act(A::StopBufferingEventsAction));
    })
}
