//! The Mythrons: cards that start in hand and stay locked there until their owner has passed a trial, and
//! the emblems they give their general when they are played. As `trials.ts`.

use crate::behaviour::*;
use crate::board::{is_blocked, unit_still_at, units_on_board};
use crate::lifecycle::{apply, apply_from, identity_of, remove_modifier};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, act, is_from_hand, plays, transforms};
use crate::spawning::{everywhere_else, minions_costing, pick_some};
use crate::types::*;
use crate::what::as_tired_as;
use crate::when::*;
use std::sync::Arc;

// ---- Trials ----

/// Works while the card waits in a hand or deck. Nothing takes it off.
fn waiting() -> Behaviour {
    Behaviour::new().active_in(Works::In(&[Location::Hand, Location::Deck])).lasting(true)
}

fn is_showing(r: &R, card: Ix, status: T) -> bool {
    has(r.card(r.my_general(card)), status)
}
/// The label on the general that says how the trial is going. Two cards with the same trial share it.
fn show(r: &mut R, card: Ix, status: T, completed: bool, amount: Option<i32>) {
    apply(r, r.my_general(card), ModifierSpec { amount, completed, ..ModifierSpec::new(status) });
}
fn hide(r: &mut R, card: Ix, status: T) {
    if is_showing(r, card, status) {
        let general = r.my_general(card);
        for label in r.those(general, |m| m.ty == status) {
            remove_modifier(r, general, label);
        }
    }
}
fn is_over(r: &R, card: Ix, m: &M) -> bool {
    r.modifier(card, m.index).fulfilled()
}
fn finish(r: &mut R, card: Ix, m: &M) {
    r.modifier_mut(card, m.index).rare_mut().fulfilled = true;
}

/// Three trials look at everything a player has done. After a cancelled choice the original has forgotten which card
/// each action was about, and as it looks that up again, it gives a card back to the player whose hand or deck it was
/// put in. So a stolen minion can change sides without an action, while its old owner's events still reach it.
fn look_back(r: &mut R, player: Player) {
    let (mine, others) = std::mem::take(&mut r.state.forgotten).into_iter().partition(|one| one.player == player);
    r.state.forgotten = others;
    for By { card, .. } in mine {
        r.card_mut(card).owner = Some(player);
    }
}

type Past = Box<dyn Fn(&R, Ix) -> Vec<i32> + Send + Sync>;
type Counts = Box<dyn Fn(&R, Ix, Act) -> Option<i32> + Send + Sync>;
struct Tally {
    status: T,
    /// What everything so far adds to the count, the action running now included.
    past: Past,
    /// What an action adds to the count, if anything. The same thing twice counts once.
    counts: Counts,
    /// It looks at the target of everything its owner has done, whatever kind of action it was.
    asks_all: bool,
    /// The label is made again even for something that was counted already.
    eager: bool,
}
impl Tally {
    fn past(&self, r: &mut R, card: Ix) -> Vec<Option<i32>> {
        if self.asks_all {
            look_back(r, r.player_of(card));
        }
        (self.past)(r, card).into_iter().map(Some).collect()
    }
    fn tally<'r>(&self, r: &'r mut R, card: Ix, m: &M) -> &'r mut Vec<i32> {
        if r.modifier(card, m.index).rare.as_ref().is_none_or(|rare| rare.tally.is_none()) {
            r.modifier_mut(card, m.index).rare_mut().tally = Some(Vec::new());
            let past = self.past(r, card);
            self.check(r, card, m, past);
        }
        r.modifier_mut(card, m.index).rare_mut().tally.as_mut().expect("just made")
    }
    /// The original doesn't stop once there are enough, so the label can be made over and over.
    fn check(&self, r: &mut R, card: Ix, m: &M, found: Vec<Option<i32>>) {
        if is_over(r, card, m) {
            return;
        }
        let enough = m.amt() as usize;
        for one in found {
            if let Some(one) = one {
                let tally = self.tally(r, card, m);
                let is_new = !tally.contains(&one);
                if is_new {
                    tally.push(one);
                }
                let count = tally.len();
                if (is_new || self.eager) && count < enough {
                    hide(r, card, self.status);
                    show(r, card, self.status, false, Some(count as i32));
                }
            }
            let count = self.tally(r, card, m).len();
            if count >= enough {
                finish(r, card, m);
                hide(r, card, self.status);
                show(r, card, self.status, true, Some(count as i32));
            }
        }
    }
}

/// A trial that counts things until there are enough. It looks up the past the first time it needs the count, and again
/// after a cancelled choice, when the original has forgotten the count and that the trial was over.
fn tallying(tally: Tally) -> Behaviour {
    let tally = Arc::new(tally);
    let same = tally.clone();
    let starting = waiting().activated(move |r, card, m| {
        let past = tally.past(r, card);
        tally.check(r, card, m, past);
        if !is_showing(r, card, tally.status) {
            let count = tally.tally(r, card, m).len();
            show(r, card, tally.status, false, Some(count as i32));
        }
    });
    starting.action(move |r, card, m, a| {
        let found = (same.counts)(r, card, a);
        same.check(r, card, m, vec![found]);
    })
}

struct Watch {
    status: T,
    /// The emblem its card gives. With that, any other copy is unlocked from the start.
    emblem: T,
    met: fn(&R, Ix, &M) -> bool,
    /// Actions after which it looks again.
    looks_after: fn(&R, Ix, Act) -> bool,
    /// Progress to show on the label.
    progress: Option<fn(&R, Ix, &M) -> i32>,
}

/// A trial that is over as soon as something is so. After a cancelled choice it has to be so again.
fn watching(Watch { status, emblem, met, looks_after, progress }: Watch) -> Behaviour {
    let label = move |r: &mut R, card: Ix, m: &M| {
        let progress = progress.map(|progress| progress(r, card, m));
        show(r, card, status, is_over(r, card, m), progress);
    };
    let starting = waiting().activated(move |r, card, m| {
        if has(r.card(r.my_general(card)), emblem) || met(r, card, m) {
            finish(r, card, m);
        }
        if !is_showing(r, card, status) {
            label(r, card, m);
        }
    });
    starting.action(move |r, card, m, a| {
        if is_over(r, card, m) || !looks_after(r, card, a) {
            return;
        }
        if met(r, card, m) {
            finish(r, card, m);
        } else if progress.is_none() {
            return;
        }
        hide(r, card, status);
        label(r, card, m);
    })
}

const fn is_summon(ty: A) -> bool {
    plays(ty) && !transforms(ty)
}
fn is_small(r: &R, unit: Ix) -> bool {
    r.is_unit(unit) && base_atk_of(r.ctx, r.card(unit)) <= 1
}
fn printed_cost(r: &R, unit: Ix) -> i32 {
    r.ctx.unit(r.card(unit).id).cost
}

/// Counts spells, by something they did.
fn counting_spells(status: T, asks_all: bool, eager: bool, test: fn(&R, Ix, &Done) -> bool) -> Behaviour {
    let relevant = move |r: &R, card: Ix, done: &Done| Some(done.player) == r.owner(card) && test(r, card, done);
    let past = move |r: &R, card: Ix| r.state.done_by_spells.iter().filter(|done| relevant(r, card, done)).map(|done| done.spell).collect();
    let counts = move |r: &R, card: Ix, a: Act| {
        let done = r.state.done_by_spells.iter().find(|done| done.action == r.action(a).index)?;
        relevant(r, card, done).then_some(done.spell)
    };
    tallying(Tally { status, past: Box::new(past), counts: Box::new(counts), asks_all, eager })
}

const fn moves(ty: A) -> bool {
    use A::*;
    matches!(
        ty,
        MoveAction
            | TeleportAction
            | RandomTeleportAction
            | TeleportInFrontOfUnitAction
            | TeleportBehindUnitAction
            | SwapGeneralAction
            | SwapUnitsAction
    )
}
/// The ways to put a card in a hand or deck that know which card it is.
const fn hands_over(ty: A) -> bool {
    matches!(ty, A::DrawCardAction | A::ReplaceCardFromHandAction | A::PutCardInHandAction | A::PutCardInDeckAction)
}

fn is_token(r: &R, unit: Ix) -> bool {
    r.is_unit(unit) && r.ctx.unit(r.card(unit).id).token
}
fn my_minions(r: &R, card: Ix) -> Vec<Ix> {
    units_on_board(r).into_iter().filter(|&unit| r.is_friend(unit, card) && !r.is_general(unit)).collect()
}
/// Different tokens in play. All buildings together count as one.
fn kinds_of_token(r: &R, card: Ix, m: &M) -> i32 {
    let tokens = my_minions(r, card).into_iter().filter(|&unit| is_token(r, unit)).map(|unit| r.card(unit).id);
    let mut kinds: Vec<Option<u32>> = tokens.map(|id| Some(id).filter(|id| !m.cards.contains(id))).collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds.len() as i32
}

// ---- Emblems ----

/// What a general gets from a Mythron. It outlasts everything, and a second one adds nothing.
fn emblem(does: Behaviour) -> Behaviour {
    does.active_in(Works::Everywhere).lasting(true).not_copied(true).limit(1)
}

/// Minions have something for as long as they are its owner's: those in play, and any gained since.
fn favouring(gift: T, test: fn(&R, Ix) -> bool, spares_its_card: bool) -> Behaviour {
    let starting = emblem(Behaviour::new()).activated(move |r, card, m| {
        for unit in my_minions(r, card) {
            if test(r, unit) && !(spares_its_card && Some(unit) == r.modifier(card, m.index).source_card) {
                r.give(unit, &m.gives);
            }
        }
    });
    starting.action(move |r, card, m, a| {
        let Some(unit) = r.target_of(a).filter(|&unit| r.is_unit(unit)) else { return };
        let swapped = r.action(a).ty == A::SwapUnitAllegianceAction;
        if (plays(r.action(a).ty) && r.is_mine(a, card)) || (swapped && r.is_friend(unit, card)) {
            if test(r, unit) {
                r.give(unit, &m.gives);
            }
        } else if swapped {
            for given in r.those(unit, |m| m.ty == gift) {
                remove_modifier(r, unit, given);
            }
        }
    })
}

/// Each of your minions turns into one that costs a mana more, if there is one. The original rolls even if not.
fn promote(r: &mut R, card: Ix, m: &M) {
    let units = r.ctx.all_tiles().filter_map(|tile| unit_still_at(r, tile));
    let units: Vec<Ix> = units.filter(|&unit| r.is_friend(unit, card) && !r.is_general(unit) && Some(r.card(unit).id) != m.card).collect();
    for unit in units {
        let cost = cost_of(r.ctx, r.card(unit));
        let wanted = PoolFilter {
            faction: Some(r.ctx.faction_of(r.card(card))),
            kind: Some(Kind::Unit),
            hidden: Some(false),
            token: Some(false),
            general: Some(false),
            ..PoolFilter::default()
        };
        let options = minions_costing(r.ctx, &[wanted], cost + 1, m.card);
        if options.is_empty() {
            continue;
        }
        let summon = r.pick(&options);
        if r.ctx.unit(summon).cost > cost {
            let tired = as_tired_as(r.card(unit));
            r.submit(act(A::RemoveAction).by(r.owner(card)).on(unit));
            r.submit(act(A::PlayCardAsTransformAction).by(r.owner(card)).to(r.at(unit)).summon(summon).with(vec![tired]));
        }
    }
}

pub fn fill(table: &mut Table) {
    // ---- What every Mythron has ----
    table.set(T::ModifierStartsInHand, Behaviour::new().active_in(Works::Everywhere)); // see create_game(). Only the first in a deck does
    let stuck = Behaviour::new().active_in(Works::In(&[Location::Hand, Location::Board]));
    table.set(T::ModifierCannotBeRemovedFromHand, stuck); // see is_stuck_in_hand()
    table.set(T::ModifierOnSummonFromHandApplyEmblems, when_played(|r, card, m| r.give(r.my_general(card), &m.gives)));

    trials(table);

    // What a label says is part of what it is to the original, so one that says the trial is done works beside one that
    // doesn't. With its translations loaded, that goes for two different counts too, but no rule asks more than whether
    // one works.
    for ty in [
        T::ModifierQuestStatusLyonar,
        T::ModifierQuestStatusSonghai,
        T::ModifierQuestStatusVetruvian,
        T::ModifierQuestStatusAbyssian,
        T::ModifierQuestStatusMagmar,
        T::ModifierQuestStatusVanar,
        T::ModifierQuestStatusNeutral,
    ] {
        table.set(ty, Behaviour::new().active_in(Works::Everywhere).lasting(true).limit(1).apart_if_completed(true));
    }

    // ---- Emblems ----
    let promoting = emblem(end_of_turn(promote)).active_in(Works::OnBoard);
    table.set(T::PlayerModifierEmblemEndTurnWatchLyonarSmallMinionQuest, promoting);
    let is_mine = |r: &R, card: Ix, _: &M, a: Act| is_summon(r.action(a).ty) && r.is_mine(a, card) && r.target_is(a, Kind::Unit);
    let meltdown = after(Phase::Action, is_mine, |r, card, _, a| {
        let unit = r.hit(a);
        let amount = cost_of(r.ctx, r.card(unit));
        if amount > 0 {
            r.submit(act(A::RandomDamageAction).by(r.owner(card)).from(unit).amount(amount).option(Opt::Generals));
        }
    });
    table.set(T::PlayerModifierEmblemSummonWatchSonghaiMeltdownQuest, emblem(meltdown));
    for ty in [
        T::PlayerModifierEmblemSituationalVetQuestFrenzy,
        T::PlayerModifierEmblemSituationalVetQuestFlying,
        T::PlayerModifierEmblemSituationalVetQuestCelerity,
    ] {
        let wearing = while_there(|r, card, m| worn_artifacts(&r.state, r.card(card)).len() >= m.count.expect("a number") as usize);
        table.set(ty, emblem(wearing).active_in(Works::OnBoard));
    }
    let undying = favouring(T::ModifierQuestBuffAbyssian, |_, _| true, true);
    table.set(T::PlayerModifierEmblemSummonWatchAbyssUndyingQuest, undying);
    table.set(T::PlayerModifierEmblemSummonWatchVanarTokenQuest, favouring(T::ModifierQuestBuffVanar, is_token, false));
    table.set(T::PlayerModifierEmblemSummonWatchSingletonQuest, favouring(T::ModifierQuestBuffNeutral, |_, _| true, true));
    // Those it gives go with it, unlike what the other emblems give.
    let is_from_my_hand =
        |r: &R, card: Ix, _: &M, a: Act| r.action(a).ty == A::PlayCardFromHandAction && r.is_mine(a, card) && r.target_is(a, Kind::Unit);
    let magmar = after(Phase::Action, is_from_my_hand, |r, _, m, a| {
        for gift in &m.gives {
            apply_from(r, r.hit(a), gift.clone(), m);
        }
    });
    table.set(T::PlayerModifierEmblemSummonWatchFromHandMagmarBuffQuest, emblem(magmar));

    // ---- What minions get from them ----
    table.set(T::ModifierQuestBuffVanar, Behaviour::new().active_in(Works::Everywhere).limit(1));
    table.set(T::ModifierQuestBuffNeutral, Behaviour::new().active_in(Works::Everywhere).limit(1));
    // Comes back, on a random tile other than where it died.
    let again = dying(|r, card, _, _| {
        let mut tiles = everywhere_else(r, card);
        tiles.retain(|&tile| !is_blocked(r, tile));
        for to in pick_some(r, tiles, 1) {
            let with = identity_of(r, card);
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).summon(r.card(card).id).with(with));
        }
    });
    table.set(T::ModifierQuestBuffAbyssian, again.limit(1));
}

fn trials(table: &mut Table) {
    // Summon minions with at most 1 Attack.
    let small = Tally {
        status: T::ModifierQuestStatusLyonar,
        asks_all: true,
        eager: true,
        past: Box::new(|r, card| {
            let mine = r.state.put_on_board.iter().filter(|put| Some(put.player) == r.owner(card) && is_summon(put.ty));
            mine.filter(|put| is_small(r, put.card)).map(|put| put.card.0 as i32).collect()
        }),
        counts: Box::new(|r, card, a| {
            let is_mine = r.is_mine(a, card) && is_summon(r.action(a).ty);
            r.target_of(a).filter(|&unit| is_mine && is_small(r, unit)).map(|unit| unit.0 as i32)
        }),
    };
    table.set(T::ModifierFateLyonarSmallMinionQuest, tallying(small));
    // Play minions of different costs from your hand.
    let costs = Tally {
        status: T::ModifierQuestStatusSonghai,
        asks_all: true,
        eager: false,
        past: Box::new(|r, card| {
            let mine = r.state.minions_played.iter().filter(|played| Some(played.player) == r.owner(card));
            mine.map(|played| printed_cost(r, played.card)).collect()
        }),
        counts: Box::new(|r, card, a| {
            let is_mine = r.action(a).ty == A::PlayCardFromHandAction && r.is_mine(a, card);
            r.target_of(a).filter(|&unit| is_mine && r.is_unit(unit)).map(|unit| printed_cost(r, unit))
        }),
    };
    table.set(T::ModifierFateSonghaiMinionQuest, tallying(costs));
    // Cast spells that destroy your own minions, or your general.
    let dying = counting_spells(T::ModifierQuestStatusAbyssian, true, true, |r, card, done| done.ty == A::DieAction && r.is_friend(done.card, card));
    table.set(T::ModifierFateAbyssianDyingQuest, dying);
    // Cast spells that give a minion Attack, other than one the spell itself summoned.
    let buffing = counting_spells(T::ModifierQuestStatusMagmar, false, false, |r, _, done| {
        let unit = r.card(done.card);
        done.ty == A::ApplyModifierAction && !unit.general && unit.played_in != Some(done.spell)
    });
    table.set(T::ModifierFateMagmarBuffQuest, buffing);
    // Your general reaches the far column wearing an artifact.
    let reaching = Watch {
        status: T::ModifierQuestStatusVetruvian,
        emblem: T::PlayerModifierEmblemSituationalVetQuestFrenzy,
        met: |r, card, _| {
            let general = r.card(r.my_general(card));
            let far = if r.owner(card) == Some(0) { r.ctx.rules.board.columns - 1 } else { 0 };
            general.at.x == far && !worn_artifacts(&r.state, general).is_empty()
        },
        looks_after: |r, _, a| plays(r.action(a).ty) || moves(r.action(a).ty),
        progress: None,
    };
    table.set(T::ModifierFateVetruvianMovementQuest, watching(reaching));
    // Have different tokens in play at once.
    let tokens = Watch {
        status: T::ModifierQuestStatusVanar,
        emblem: T::PlayerModifierEmblemSummonWatchVanarTokenQuest,
        met: |r, card, m| kinds_of_token(r, card, m) >= m.amt(),
        looks_after: |r, _, a| {
            let ty = r.action(a).ty;
            plays(ty) || matches!(ty, A::SwapUnitAllegianceAction | A::RemoveAction | A::DieAction)
        },
        progress: Some(kinds_of_token),
    };
    table.set(T::ModifierFateVanarTokenQuest, watching(tokens));
    // Bring a deck without two cards alike. See is_locked(): a cancelled choice can't undo this one.
    let singleton = Watch {
        status: T::ModifierQuestStatusNeutral,
        emblem: T::PlayerModifierEmblemSummonWatchSingletonQuest,
        met: |r, card, _| r.state.player(r.player_of(card)).no_two_alike,
        looks_after: |r, card, a| {
            let ty = r.action(a).ty;
            r.is_mine(a, card) && (hands_over(ty) || matches!(ty, A::BurnCardAction | A::RemoveCardFromDeckAction))
        },
        progress: None,
    };
    table.set(T::ModifierFateSingleton, watching(singleton));
}

/// Whether a card can't be taken out of a hand. A Mythron can't, but the original compares only the slot, not whose
/// hand it is in. So a Mythron also keeps the card in the same slot of the other hand where it is.
pub fn is_stuck_in_hand(r: &R, card: Ix) -> bool {
    let Some(slot) = r.state.player(r.player_of(card)).hand.iter().position(|&held| held == Some(card)) else { return false };
    let mut held = r.state.players.iter().filter_map(|player| player.hand[slot]);
    held.any(|held| has(r.card(held), T::ModifierCannotBeRemovedFromHand))
}

/// Keeps what a trial could ask about later, such as what a spell did. `step` is what the player did.
pub fn record_for_trials(r: &mut R, step: Act, act: Act) {
    let Action { index, ty, player, ref modifier, target, .. } = *r.action(act);
    let Some(card) = target else { return };
    if hands_over(ty) {
        r.state.handed_to.push(By { card, player });
        return;
    }
    let step = r.action(step);
    let is_spell = || is_from_hand(step.ty) && step.target.is_some_and(|spell| r.card(spell).kind == Kind::Spell);
    let is_noted = match ty {
        A::DieAction => is_spell() && r.is_unit(card),
        A::ApplyModifierAction => {
            let modifier = modifier.as_ref().expect("a modifier");
            let strengthens =
                |m: &Modifier| m.buff_of(Stat::Atk).is_some_and(|by| by > 0) && !m.rebased.contains(&Stat::Atk) && !m.absolute.contains(&Stat::Atk);
            // Nothing was attached if the card is gone.
            is_spell() && strengthens(modifier.new.as_deref().unwrap_or_else(|| r.modifier(card, modifier.index)))
        }
        _ => false,
    };
    if is_noted {
        let spell = step.index;
        r.state.done_by_spells.push(Done { action: index, ty, player, card, spell });
    }
}
