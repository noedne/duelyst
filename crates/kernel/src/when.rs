//! The *when* of abilities: each of these takes what to do, and does it when something happens. As `when.ts`.

use crate::behaviour::*;
use crate::events::start_buffering;
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R};
use crate::types::*;
use crate::what::buff_self;
use std::sync::Arc;

pub fn after(phase: Phase, test: impl Fn(&R, Ix, &M, Act) -> bool + S, run: impl Fn(&mut R, Ix, &M, Act) + S) -> Behaviour {
    let hook = move |r: &mut R, card: Ix, m: &M, action: Act| {
        if test(r, card, m, action) {
            run(r, card, m, action);
        }
    };
    match phase {
        Phase::Before => Behaviour::new().before(hook),
        Phase::Action => Behaviour::new().action(hook),
        Phase::AfterCleanup => Behaviour::new().after_cleanup(hook),
        _ => panic!("nothing happens then"),
    }
}

/// Only if the card is played, not summoned silently, and only once. Holds back other reactions.
pub fn when_played(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    Behaviour::new().activated(move |r, card, m| {
        if r.modifier(card, m.index).triggered || !r.card(card).played {
            return;
        }
        r.modifier_mut(card, m.index).triggered = true;
        if r.card_being_played() == Some(card) {
            start_buffering(r);
            run(r, card, m);
        }
    })
}
pub fn opening_gambit(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    when_played(run).keyword(Some(Keyword::OpeningGambit))
}

/// Defines a *when* that is a phase and a test.
macro_rules! whens {
    ($($(#[$doc:meta])* $name:ident($phase:ident) = |$r:ident, $card:ident, $m:ident, $a:ident| $test:expr;)*) => {
        $($(#[$doc])* pub fn $name(run: impl Fn(&mut R, Ix, &M, Act) + S) -> Behaviour {
            #[allow(unused_variables)]
            after(Phase::$phase, |r: &R, card: Ix, m: &M, act: Act| {
                let ($r, $card, $m, $a) = (r, card, m, r.action(act));
                $test
            }, run)
        })*
    };
}

fn owner_of(r: &R, card: Option<Ix>) -> Option<Player> {
    card.and_then(|card| r.owner(card))
}
fn target_kind(r: &R, a: &Action) -> Option<Kind> {
    a.target.map(|target| r.card(target).kind)
}
fn is_first_attack(a: &Action) -> bool {
    a.ty == A::AttackAction && a.parent.is_none()
}
/// Its owner's attacker, for an attack that a player chose.
fn my_attacker<'r>(r: &'r R, card: Ix, a: &Action) -> Option<&'r Card> {
    let source = a.source.filter(|&source| is_first_attack(a) && r.is_friend(source, card))?;
    Some(r.card(source))
}

whens! {
    dying(Action) = |r, card, m, a| a.ty == A::DieAction && a.target == Some(card) && r.card(card).removed;
    dealing_damage(Action) = |r, card, m, a| dealt_by(a, card);
    /// A unit other than itself died of something this card did. Generals don't count.
    killing(Action) = |r, card, m, a| a.ty == A::DieAction && a.source == Some(card) && a.target != Some(card)
        && a.target.map(|dead| r.card(dead)).is_some_and(|dead| dead.kind == Kind::Unit
            && (m.also_generals || !dead.general) && (m.also_allies || dead.owner != r.owner(card)));
    damaged(Action) = |r, card, m, a| hurts(a) && a.target == Some(card);
    /// Damage that hits nobody counts: the original asks only that the target's owner isn't this card's.
    enemy_damaged(Action) = |r, card, m, a| hurts(a) && a.target.is_none_or(|target| !r.is_friend(target, card));
    /// Unlike `damaged`, once everything else has happened and only if it is still there.
    surviving_damage(AfterCleanup) = |r, card, m, a| hurts(a) && a.target == Some(card);
    /// The original asks whether the target was ever a general, so a general that has just been replaced counts.
    my_general_damaged(AfterCleanup) = |r, card, m, a| hurts(a)
        && a.target.map(|target| r.card(target)).is_some_and(|t| (t.general || t.was_general) && t.owner == r.owner(card));

    attacking(Action) = |r, card, m, a| is_chosen_attack(a, card) || is_forced_attack(a, card);
    attacking_or_striking_back(Action) = |r, card, m, a| is_chosen_attack(a, card) || is_forced_attack(a, card)
        || (a.ty == A::AttackAction && a.source == Some(card) && a.trigger == Some(T::ModifierStrikeback));
    my_minion_attacking(Action) = |r, card, m, a| my_attacker(r, card, a).is_some_and(|unit| !unit.general);
    my_general_attacking(Action) = |r, card, m, a| my_attacker(r, card, a).is_some_and(|unit| unit.general);
    enemy_attacking(Action) = |r, card, m, a| is_first_attack(a) && owner_of(r, a.source) != r.owner(card);
    attacking_or_attacked(Action) = |r, card, m, a| is_attack(a.ty) && (a.parent.is_none() || a.ty == A::ForcedAttackAction)
        && (a.source == Some(card) || a.target == Some(card));
    moving(Action) = |r, card, m, a| a.ty == A::MoveAction && a.source == Some(card);
    anyone_drawing(Action) = |r, card, m, a| a.ty == A::DrawCardAction;
    my_unit_dying(AfterCleanup) = |r, card, m, a| a.ty == A::DieAction && a.target != Some(card)
        && target_kind(r, a) == Some(Kind::Unit) && owner_of(r, a.target) == r.owner(card);
    /// Blood Surge: after its owner casts their Bloodbound Spell.
    blood_surge(AfterCleanup) = |r, card, m, a| a.ty == A::PlaySignatureCardAction && Some(a.player) == r.owner(card)
        && target_kind(r, a) == Some(Kind::Spell);

    unit_dying(AfterCleanup) = |r, card, m, a| a.ty == A::DieAction && target_kind(r, a) == Some(Kind::Unit) && a.target != Some(card);
    healing(AfterCleanup) = |r, card, m, a| a.ty == A::HealAction && a.healed > 0;
    replacing(Action) = |r, card, m, a| a.ty == A::ReplaceCardFromHandAction && Some(a.player) == r.owner(card);
    opponent_drawing(Action) = |r, card, m, a| a.ty == A::DrawCardAction && Some(a.player) != r.owner(card);
    casting_spell(Before) = |r, card, m, a| is_casting(r, a) && Some(a.player) == r.owner(card);
    enemy_casting_spell(Before) = |r, card, m, a| is_casting(r, a) && Some(a.player) != r.owner(card);
    opponent_summoning(AfterCleanup) = |r, card, m, a| is_summon(r, card, a) && Some(a.player) != r.owner(card);
    /// An attack from behind by a unit with Backstab, whether or not that is working. Anything at all it does to
    /// a unit that Massacre Artist has marked counts too, Backstab or not.
    backstabbing(Action) = |r, card, m, a| a.source == Some(card) && a.target.map(|target| r.card(target)).is_some_and(|target| {
        has(target, T::ModifierAlwaysBackstabbed)
            || (is_attack(a.ty) && is_behind(r.at(card), target) && carries(r.card(card), T::ModifierBackstab))
    });
}
pub fn dying_wish(run: impl Fn(&mut R, Ix, &M, Act) + S) -> Behaviour {
    dying(run).keyword(Some(Keyword::DyingWish))
}

/// The same thing to do, for two hooks.
pub fn twice(run: impl Fn(&mut R, Ix, &M) + S) -> [impl Fn(&mut R, Ix, &M) + S; 2] {
    let run = Arc::new(run);
    [run.clone(), run].map(|run| move |r: &mut R, card: Ix, m: &M| run(r, card, m))
}
/// An ability that starts working once the turn has ended, whoever's turn it was, acts at once.
pub fn end_of_turn(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    let [first, second] = twice(run);
    let ending = move |r: &mut R, card: Ix, m: &M| {
        if Some(r.state.current) == r.owner(card) {
            first(r, card, m);
        }
    };
    acting_as_turn_ends(second).end_turn(ending)
}
/// As `end_of_turn`, on the opponent's turns too.
pub fn end_of_every_turn(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    let [first, second] = twice(run);
    acting_as_turn_ends(second).end_turn(first)
}
pub fn acting_as_turn_ends(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    Behaviour::new().activated(move |r, card, m| {
        if r.is_ending_turn(card) {
            run(r, card, m);
        }
    })
}
pub fn start_of_turn(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    Behaviour::new().start_turn(move |r, card, m| {
        if Some(r.state.current) == r.owner(card) {
            run(r, card, m);
        }
    })
}
/// At the start of its owner's turns, and of the opponent's too once it has learnt to.
pub fn growing(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    let [first, second] = twice(run);
    let starting = move |r: &mut R, card: Ix, m: &M| {
        if Some(r.state.current) == r.owner(card) || carries(r.card(card), T::ModifierGrowOnBothTurns) {
            first(r, card, m);
        }
    };
    Behaviour::new().start_turn(starting).grow(second)
}

/// Your minions that moved, were teleported somewhere else, or swapped places.
pub fn my_minions_moved(r: &R, card: Ix, action: Act) -> Vec<Ix> {
    units_moved(r, action).filter(|&unit| r.is_friend(unit, card) && !r.is_general(unit)).collect()
}
pub fn units_moved(r: &R, action: Act) -> impl Iterator<Item = Ix> + use<> {
    let a = r.action(action);
    let several: Vec<Ix> = a.moved.iter().map(|&(unit, _)| unit).collect();
    let moved = match a.ty {
        A::MoveAction => [a.source, None],
        A::TeleportAction | A::RandomTeleportAction | A::TeleportInFrontOfUnitAction | A::TeleportBehindUnitAction => {
            let has_moved = a.to.is_some() && a.from.is_some() && a.to != a.from;
            [a.source.filter(|_| has_moved), None]
        }
        A::SwapUnitsAction => [a.source, a.target],
        _ => [None, None],
    };
    moved.into_iter().flatten().chain(several)
}
pub fn is_casting(r: &R, a: &Action) -> bool {
    matches!(a.ty, A::PlayCardFromHandAction | A::PlaySignatureCardAction) && target_kind(r, a) == Some(Kind::Spell)
}

fn is_summon(r: &R, card: Ix, a: &Action) -> bool {
    is_play(a.ty) && target_kind(r, a) == Some(Kind::Unit) && a.target != Some(card)
}
pub fn summoning(run: impl Fn(&mut R, Ix, &M, Act) + S) -> Behaviour {
    summoning_if(|_, _, _, _| true, run)
}
pub fn summoning_if(test: impl Fn(&R, Ix, &M, Act) -> bool + S, run: impl Fn(&mut R, Ix, &M, Act) + S) -> Behaviour {
    let is_mine = |r: &R, card: Ix, act: Act| is_summon(r, card, r.action(act)) && r.is_mine(act, card);
    after(Phase::AfterCleanup, move |r, card, m, act| is_mine(r, card, act) && test(r, card, m, act), run)
}
pub fn of_race(r: &R, _card: Ix, m: &M, act: Act) -> bool {
    belongs_to(r.ctx, r.card(r.hit(act)), m.race.expect("a tribe"))
}
pub fn of_card(r: &R, _card: Ix, m: &M, act: Act) -> bool {
    Some(r.card(r.hit(act)).id) == m.card
}
pub fn from_hand(r: &R, _card: Ix, _m: &M, act: Act) -> bool {
    r.action(act).ty == A::PlayCardFromHandAction
}
/// Duelyst II looks at where it was summoned, even if it has moved since.
pub fn nearby(r: &R, card: Ix, m: &M, act: Act) -> bool {
    if m.duelyst2 {
        return r.action(act).to.is_some_and(|to| is_adjacent(r.at(card), to));
    }
    is_near(r, card, r.hit(act))
}
/// Next to it, or on the same tile.
pub fn is_near(r: &R, card: Ix, other: Ix) -> bool {
    is_adjacent(r.at(card), r.at(other)) || r.at(card) == r.at(other)
}

/// Grants abilities to its own card that work only while `met` holds.
pub fn while_there(met: impl Fn(&mut R, Ix, &M) -> bool + S) -> Behaviour {
    Behaviour::new().attaching(buff_self).met(met)
}
pub fn beside_my_general(r: &R, card: Ix) -> bool {
    is_near(r, card, r.my_general(card))
}

/// Bond acts each time the ability starts working, if another of your cards on the board shares
/// the unit's own tribe. A unit of no tribe would bond with your general.
pub fn bond(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    Behaviour::new().activated(move |r, card, m| {
        let race = r.ctx.definition(r.card(card).id).race.unwrap_or(0);
        if r.state.board_cards().any(|(ix, c)| ix != card && c.owner == r.owner(card) && belongs_to(r.ctx, c, race)) {
            run(r, card, m);
        }
    })
}
