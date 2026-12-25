//! Abilities that work for as long as they are in play, and marks that other files read. As `ongoing.ts`.

use crate::behaviour::*;
use crate::board::{is_doomed, units_on_board};
use crate::lifecycle::{apply, apply_from, remove_given_to_self, remove_modifier};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, act};
use crate::rules::MECH;
use crate::spawning::*;
use crate::types::*;
use crate::what::*;
use crate::when::*;

/// What a minion had from its general's emblem, and loses as it becomes the general.
const FROM_EMBLEMS: [T; 3] = [T::ModifierQuestBuffAbyssian, T::ModifierQuestBuffNeutral, T::ModifierQuestBuffVanar];
const ARCANYST: u32 = 2;

fn make_free(r: &mut R, card: Ix) {
    let free = ModifierSpec { absolute: vec![Stat::ManaCost], ..ModifierSpec::buff(Buffs::of(&[(Stat::ManaCost, 0)])) };
    apply(r, card, ModifierSpec { ty: T::ModifierManaCostChange, ..free });
}
/// Whether this has just come true. It stays true once it is.
fn wishes_granted(r: &mut R, card: Ix, m: &M) -> bool {
    if r.modifier(card, m.index).used {
        return false;
    }
    let mine = || r.state.spells_cast.iter().filter(|&&spell| r.is_friend(spell, card)).map(|&spell| r.card(spell).id);
    let granted = m.cards.iter().all(|&id| mine().any(|cast| cast == id));
    if granted {
        r.modifier_mut(card, m.index).used = true;
    }
    granted
}
fn take_back_from(r: &mut R, on: Ix, m: &M) {
    for given in r.given_to_self(on, m.index).into_iter().rev() {
        remove_modifier(r, on, given);
    }
}

pub fn fill(table: &mut Table) {
    costs(table);
    places(table);
    bonds(table);
    marks(table);
    own_rules(table);
}

/// Costs, and how many cards are drawn or replaced.
fn costs(table: &mut Table) {
    // Gives the generals something for as long as it is in play.
    let control = Behaviour::new().activated(|r, card, m| {
        for general in affected(r, card, m) {
            for spec in &m.gives {
                apply_from(r, general, spec.clone(), m);
            }
        }
    });
    let control = control.deactivated(|r, card, m| {
        for general in affected(r, card, m) {
            take_back_from(r, general, m);
        }
    });
    table.set(T::ModifierCardControlledPlayerModifiers, control);
    // Both read by replaces_allowed().
    for ty in [T::PlayerModifierReplaceCardModifier, T::PlayerModifierCannotReplace] {
        table.set(ty, Behaviour::new().active_in(Works::Everywhere).lasting(true));
    }
    let from_hand_beside = |r: &R, card: Ix, m: &M, a: Act| from_hand(r, card, m, a) && r.at(card) != r.at(r.hit(a));
    let reduce = summoning_if(from_hand_beside, |r, card, m, a| r.damage(card, r.hit(a), m.amt()));
    let reduce = reduce.activated(|r, card, m| {
        for spec in &m.gives {
            apply_from(r, r.my_general(card), spec.clone(), m);
        }
    });
    table.set(T::ModifierReduceCostOfMinionsAndDamageThem, reduce);
    let change = my_general_damaged(|r, card, m, _| {
        if Some(r.state.current) != r.owner(card) && r.given_to_self(card, m.index).is_empty() {
            buff_self(r, card, m);
        }
    });
    table.set(T::ModifierCostChangeIfMyGeneralDamagedLastTurn, change.active_in(Works::In(&[Location::Hand, Location::Deck])));
    // Free once its owner has played all three Scion's Wishes, before it was made or since.
    let pantheran = Behaviour::new().active_in(Works::In(&[Location::Hand, Location::Deck, Location::Board]));
    let pantheran = pantheran.activated(|r, card, m| {
        if wishes_granted(r, card, m) {
            make_free(r, card);
        }
    });
    let pantheran = pantheran.action(|r, card, m, a| {
        if is_casting(r, r.action(a)) && r.is_mine(a, card) && wishes_granted(r, card, m) {
            make_free(r, card);
        }
    });
    table.set(T::ModifierPantheran, pantheran);
}

/// Standing in the right place: Zeal, Infiltrate and others.
fn places(table: &mut Table) {
    // Moro
    let beside_spriggin = while_there(|r, _, m| units_on_board(r).into_iter().any(|unit| Some(r.card(unit).id) == m.card && !is_doomed(r, unit)));
    table.set(T::ModifierSituationalBuffSelfIfSpriggin, beside_spriggin);
    let zeal = || while_there(|r, card, _| beside_my_general(r, card));
    for ty in [
        T::ModifierBandingAttack,
        T::ModifierBandingApplyModifiers,
        T::ModifierBandingRanged,
        T::ModifierBandingHealSelfAndGeneral,
        T::ModifierBandingDealDamageWatchDrawCard,
    ] {
        table.set(ty, zeal());
    }
    table.marks(&[T::ModifierBanded]);
    table.set(T::ModifierBandingHeal, zeal().limit(1));
    // Too late if it starts working once the turn has ended, unlike the next one.
    let heal = Behaviour::new().end_turn(|r, card, _| {
        let hurt = r.card(card).damage;
        if Some(r.state.current) == r.owner(card) && hurt > 0 {
            r.heal_self(card, hurt);
        }
    });
    table.set(T::ModifierBandedHeal, heal);
    let heal_both = end_of_turn(|r, card, m| {
        r.heal_self(card, m.amt());
        heal_my_general(r, card, m);
    });
    table.set(T::ModifierEndTurnWatchHealSelfAndGeneral, heal_both);
    // The opponent's half, without the middle column. Denadoro's ability does as well, even one that doesn't work.
    let infiltrate = while_there(|r, card, _| {
        let c = r.card(card);
        carries(c, T::ModifierAlwaysInfiltrated)
            || friends_of(r, card).into_iter().any(|unit| has(r.card(unit), T::ModifierProvidesAlwaysInfiltrated))
            || (c.at.x >= 0 && is_on_half(r.ctx, c.at, opponent_of(c.owner)))
    });
    table.set(T::ModifierInfiltrate, infiltrate);
    // The original makes what it gives afresh when the unit changes sides.
    let card_draw = zeal().owner_changed(|r, card, m| {
        take_back_from(r, card, m);
        buff_self(r, card, m);
    });
    table.set(T::ModifierBandingChangeCardDraw, card_draw);
    let has_mech = while_there(|r, card, _| friends_of(r, card).into_iter().any(|unit| belongs_to(r.ctx, r.card(unit), MECH)));
    table.set(T::ModifierSituationalBuffSelfIfHaveMech, has_mech);
    let is_unhurt = while_there(|r, card, _| {
        let stats = r.stats(card);
        stats.hp == stats.max_hp
    });
    table.set(T::ModifierSituationalBuffSelfIfFullHealth, is_unhurt);
    // Denadoro, read by ModifierInfiltrate.
    table.marks(&[T::ModifierProvidesAlwaysInfiltrated, T::ModifierAlwaysInfiltrated]);
}

fn bonds(table: &mut Table) {
    table.set(T::ModifierBelongsToAllRaces, Behaviour::new().active_in(Works::Everywhere)); // read by belongs_to(), working or not
    let share = bond(|r, card, m| {
        for unit in covered_by(r, card, m.reaching.as_ref().expect("whom it reaches")) {
            r.give(unit, &m.gives);
        }
    });
    table.set(T::ModifierBondApplyModifiers, share);
    table.set(T::ModifierBondDrawCards, bond(draw_for_me));
    table.set(T::ModifierBondHealMyGeneral, bond(heal_my_general));
    // Healing and damage happen even when there are none.
    let nightshroud = bond(|r, card, _| {
        let others = r.state.board_cards().filter(|&(ix, c)| ix != card && c.owner == r.owner(card));
        let arcanysts = others.filter(|(_, c)| belongs_to(r.ctx, c, ARCANYST)).count() as i32;
        r.heal(card, r.my_general(card), arcanysts);
        r.damage(card, r.enemy_general(card), arcanysts);
    });
    table.set(T::ModifierBondNightshroud, nightshroud);
    // The original takes the cards out of the ability's own list, so it gives them only once. A copy
    // of the unit starts again with the full list, which the original kept aside.
    let put_in_hand = bond(|r, card, m| {
        let mut left = r.modifier_mut(card, m.index).rare_mut().cards_left.replace(Vec::new()).unwrap_or_else(|| m.cards.clone());
        while !left.is_empty() {
            let id = left.remove(r.random_int(left.len()));
            r.put_in_hand(card, id);
        }
    });
    table.set(T::ModifierBondPutCardsInHand, put_in_hand);
    // Not planned with other summons.
    let spawn = bond(|r, card, m| {
        for to in pick_some(r, free_tiles_around(r, r.at(card)), m.count.unwrap_or(1) as usize) {
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).summon(m.summons()));
        }
    });
    table.set(T::ModifierBondSpawnEntity, spawn);

    // ---- Random abilities, never the same one twice ----
    table.set(T::ModifierRook, end_of_turn(gain_ability).shares_list(true));
    table.set(T::ModifierSpiritScribe, summoning(t(gain_ability)).shares_list(true));
    let elkowl = opening_gambit(|r, card, m| {
        gain_ability(r, card, m);
        gain_ability(r, card, m);
    });
    table.set(T::ModifierElkowl, elkowl.shares_list(true));
}

/// Read elsewhere, or only an aura.
fn marks(table: &mut Table) {
    table.marks(&[
        T::ModifierCannotCastSpellsByCost,     // enforced by legality.rs, for Magesworn
        T::ModifierHallowedGroundBuff,         // an aura that marks the unit on it
        T::ModifierPrimalTile,                 // Primal Flourish: an aura that gives Grow
        T::ModifierPrimalProtection,           // marks the minion on it
        T::ModifierFeralu,                     // an aura, for units of some tribe
        T::ModifierTamedBattlePet,             // read by is_uncontrollable
        T::ModifierStackingShadowsBonusDamage, // read by creep_damage()
        T::ModifierInvalidateRush,             // see Resolver::is_rush_prevented
        T::ModifierRangedProvoked,
        T::ModifierAuraAboveAndBelow, // Sunbond Pavise: an aura
    ]);
    // An aura. (The original's spelling)
    table.set(T::PlayerModiferCanSummonAnywhere, Behaviour::new().active_in(Works::Everywhere).lasting(true));
    table.set(T::ModifierStackingShadowsBonusDamageEqualNumberTiles, Behaviour::new().limit(1)); // read by creep_damage()
    table.set(T::ModifierBattlePet, Behaviour::new().limit(1).lasting(true)); // see pets.rs
    table.set(T::ModifierImmuneToSpellsByEnemy, Behaviour::new().limit(1)); // enforced by legality.rs
    table.set(T::ModifierRangedProvoke, Behaviour::new().limit(1)); // an aura; legality.rs enforces it
    table.set(T::ModifierForgedArtifactDescription, Behaviour::new().limit(1).lasting(true)); // only says what the relic does
}

fn own_rules(table: &mut Table) {
    // The Releaser's: however it comes off, picks a tile beside its unit first, then one of your dead minions.
    let releaser = Behaviour::new().removing(|r, card, _| {
        let tiles = free_tiles_around(r, r.at(card));
        if tiles.is_empty() {
            return;
        }
        let to = r.pick(&tiles);
        let dead = r.fallen_minions(r.player_of(card));
        if !dead.is_empty() {
            let minion = r.pick(&dead);
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).summon(r.card(minion).id));
        }
    });
    // The original's cards remove their modifiers when it throws them away, and this one draws
    // as if it were breaking. Its summon is blocked.
    let releaser = releaser.thrown_away(|r, card, _, gone| {
        let tiles = free_tiles_around_without(r, r.at(card), gone).len();
        if tiles > 0 {
            r.random_int(tiles);
            let dead = r.fallen_minions(r.player_of(card)).len();
            if dead > 0 {
                r.random_int(dead);
            }
        }
    });
    table.set(T::ModifierOnRemoveSpawnRandomDeadEntity, releaser);
    let backup = Behaviour::new().general_lost(|r, card, _| {
        let general = r.my_general(card);
        if !r.card(general).removed {
            return; // the other player's, or another one has taken over by now
        }
        let mut heirs = units_on_board(r);
        heirs.retain(|&unit| r.is_friend(unit, card) && has(r.card(unit), T::ModifierBackupGeneral));
        if heirs.is_empty() {
            return;
        }
        let heir = r.pick(&heirs);
        let abilities = r.those(heir, |m| m.ty == T::ModifierBackupGeneral);
        r.trigger_by(heir, abilities[0], T::ModifierBackupGeneral, |r| {
            for ability in abilities {
                remove_modifier(r, heir, ability);
            }
            for gift in r.those(heir, |m| FROM_EMBLEMS.contains(&m.ty)) {
                remove_modifier(r, heir, gift);
            }
            r.submit(act(A::SwapGeneralAction).from(general).on(heir));
        });
    });
    table.set(T::ModifierBackupGeneral, backup);

    let tiles = as_many_as(|r, card, m| r.state.board_cards().filter(|(_, c)| Some(c.id) == m.card && c.owner == r.owner(card)).count());
    table.set(T::ModifierDynamicCountModifySelfByShadowTilesOnBoard, tiles);
}

/// Its own card gets what this gives as many times as there are of something. Counts when active states are refreshed,
/// then catches up as auras are.
pub fn as_many_as(count: impl Fn(&R, Ix, &M) -> usize + S) -> Behaviour {
    fn counts(r: &R, card: Ix, m: &M) -> (i32, i32) {
        let rare = r.modifier(card, m.index).rare.as_ref();
        rare.map_or((0, 0), |rare| (rare.counted_before.unwrap_or(0), rare.counted.unwrap_or(0)))
    }
    fn set_counts(r: &mut R, card: Ix, m: &M, before: i32, now: i32) {
        let rare = r.modifier_mut(card, m.index).rare_mut();
        (rare.counted_before, rare.counted) = (Some(before), Some(now));
    }
    let copies = Behaviour::new().counting(move |r, card, m| {
        let (_, before) = counts(r, card, m);
        let now = count(r, card, m);
        set_counts(r, card, m, before, now as i32);
    });
    let copies = copies.aura_shrinks(|r, card, m| {
        let (before, now) = counts(r, card, m);
        for buff in r.given_to_self(card, m.index).into_iter().rev().take((before - now).max(0) as usize) {
            remove_modifier(r, card, buff);
        }
    });
    let copies = copies.aura_grows(|r, card, m| {
        let (before, now) = counts(r, card, m);
        for _ in before..now {
            buff_self(r, card, m);
        }
    });
    copies.deactivated(|r, card, m| {
        set_counts(r, card, m, 0, 0);
        remove_given_to_self(r, m);
    })
}
