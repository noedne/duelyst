//! Compares the model with the engine: random lines, and at each position on them every legal command with all that can
//! come of it. The model has to allow the same commands, and say the same of each. It is asked twice: from the position as
//! it is, and at the end of a model that goes through the whole line, which is how the solver uses it.

use crate::answers::solve_or_remember;
use crate::cards::printed_id;
use crate::coverage::{Coverage, Measure, Results};
use crate::cpsat::{Preparation, Settings, Status};
use crate::play::*;
use crate::position::{Position, UNTRIED, most_mana_now};
use crate::rules::{Game, Luck};
use duelyst_kernel::Engine;
use duelyst_kernel::queries::cost_of;
use duelyst_kernel::types::{GameState, Status as Over};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// The longest line to go through again in one model.
const LONGEST: usize = 8;
/// Then it isn't known whether anything is different.
const NO_TIME: &str = "no time to list all that the model allows";

#[derive(Default)]
pub struct Tally {
    pub lines: usize,
    /// Positions that were also reached within one model.
    pub reached: usize,
    /// Those of them where the model didn't know the place of everyone.
    pub unsure: usize,
    pub positions: usize,
    pub orders: usize,
    pub kinds: BTreeMap<String, usize>,
    /// Orders with more than one result.
    pub random: usize,
    /// Whether this was about what happens to the Generals as the turn ends.
    pub ends: usize,
    /// Orders after which the model doesn't know how it goes on.
    pub unknown: usize,
    /// Only if that is asked for.
    pub coverage: Coverage,
    pub wrong: Vec<String>,
    /// Why a line couldn't go on.
    pub refused: BTreeMap<String, usize>,
}

// Once chance has put a unit somewhere, one model leaves out what could depend on that. It also needs all cards of the start to allow
// that it goes on at all, while what is left of them can be plain. So then a line may end there: `can_stop`.

/// Plays random lines until there is no time left, or enough positions have been looked at. An error is a fault in the comparison itself.
pub fn random_lines(engine: &Engine, start: &GameState, seed: u64, time: Duration, positions: usize, measure: Measure) -> Result<Tally, String> {
    let began = Instant::now();
    let mut tally = Tally::default();
    let mut random = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut pick = |from: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        (random >> 20) as usize % from
    };
    while began.elapsed() < time && tally.positions < positions && tally.wrong.len() < 2 {
        tally.lines += 1;
        let (mut state, mut line, mut passed) = (start.clone(), Vec::new(), Vec::new());
        // Going through the line again takes longer, so each line does that at one place, soon or late.
        let again_at = 1 + pick(LONGEST);
        let (mut is_lost, mut can_stop) = (false, false);
        let first = Position::read(engine, start)?;
        while began.elapsed() < time && tally.positions < positions {
            let position = match Position::read(engine, &state) {
                Ok(position) => position,
                Err(why) => {
                    *tally.refused.entry(why).or_default() += 1;
                    break;
                }
            };
            let mut theirs = orders(engine, &state, position.knows_end)?;
            let ours = match after_line(&position, &[], &[]) {
                Ok((ours, _)) => ours,
                Err(why) if why == NO_TIME => {
                    *tally.refused.entry(why).or_default() += 1;
                    break;
                }
                Err(why) => return Err(why),
            };
            let unknown: BTreeSet<Order> =
                ours.iter().filter(|(_, outcomes)| outcomes.contains(&Outcome::Unknown)).map(|(order, _)| order.clone()).collect();
            let unsure: BTreeSet<Order> =
                ours.iter().filter(|(_, outcomes)| !outcomes.iter().all(Outcome::is_sure)).map(|(order, _)| order.clone()).collect();
            tally.positions += 1;
            if let Some(why) = difference(engine, &ours, &theirs, true, &mut tally) {
                tally.wrong.push(format!("after {line:?}\n  {why}"));
                break;
            }
            if measure != Measure::Nothing {
                // What the model can't read of the engine's results wasn't compared, and shows nothing.
                let is_read = |state: &GameState| outcome_of(engine, state).is_ok();
                let unread = theirs.iter().filter(|(order, states)| **order != Order::End && !states.iter().all(is_read));
                let unread: BTreeSet<&Order> = unread.map(|(order, _)| order).collect();
                let only_compared = |mut results: Results| {
                    results.retain(|order, _| !unread.contains(order));
                    results
                };
                tally
                    .coverage
                    .look(&position, measure, &only_compared(ours), |other| after_line(other, &[], &[]).map(|(ours, _)| only_compared(ours)));
            }
            if line.len() == again_at && !is_lost {
                if !first.knows_end {
                    theirs.remove(&Order::End); // what stood in the way has died since
                }
                let why = match after_line(&first, &line, &passed) {
                    Ok((ours, is_sure)) => {
                        tally.unsure += usize::from(!is_sure);
                        difference(engine, &ours, &theirs, is_sure, &mut tally)
                    }
                    Err(why) if why == NO_TIME => {
                        *tally.refused.entry(why).or_default() += 1;
                        None
                    }
                    Err(_) if can_stop => None,
                    Err(_) if gives_up(&first, &line, &passed) => None,
                    Err(why) => Some(why),
                };
                tally.reached += 1;
                if let Some(why) = why {
                    tally.wrong.push(format!("in one model, after {line:?}\n  {why}"));
                    break;
                }
            }
            theirs.remove(&Order::End);
            if theirs.is_empty() {
                break;
            }
            // Each kind of order as often as any other, or a line would be nearly all moves.
            let kind = |order: &Order| match order {
                Order::Move(..) => "move".to_string(),
                Order::Attack(..) => "attack".to_string(),
                Order::End => "end".to_string(),
                Order::Play(id, _) => engine.context.definition(printed_id(*id)).name.clone(),
            };
            let mut kinds: Vec<String> = theirs.keys().map(kind).collect();
            kinds.dedup();
            let wanted = kinds.swap_remove(pick(kinds.len()));
            let of_kind: Vec<&Order> = theirs.keys().filter(|order| kind(order) == wanted).collect();
            let order = of_kind[pick(of_kind.len())];
            *tally.kinds.entry(wanted).or_default() += 1;
            line.push(order.clone());
            is_lost |= unknown.contains(order);
            can_stop |= unsure.contains(order);
            let next = &theirs[order];
            state = next[pick(next.len())].clone();
            if state.status == Over::Over {
                break;
            }
            match outcome_of(engine, &state) {
                Ok(outcome) => passed.push(outcome),
                Err(why) => {
                    *tally.refused.entry(why).or_default() += 1;
                    break;
                }
            }
        }
    }
    Ok(tally)
}

/// Whether the model stops following a line on the way, while one made later on can go on: see `Position::gives_up`. Where a
/// unit jumps it can also be for a card in our hand that is played by then: see `Position::is_plain()`. And a unit that
/// couldn't be copied before can be once it is silenced.
fn gives_up(position: &Position, line: &[Order], passed: &[Outcome]) -> bool {
    let by_chance = !position.is_plain() && position.any_unit(|unit| unit.traits.jumps || unit.traits.stabs > 0);
    (position.gives_up || by_chance || position.can_become_unknown())
        && (0..line.len()).any(|step| {
            let known = after_line(position, &line[..step], &passed[..step]);
            match known {
                Ok((all, _)) => all.get(&line[step]).is_some_and(|outcomes| outcomes.contains(&Outcome::Unknown)),
                Err(why) => why == NO_TIME, // it could be so
            }
        })
}

/// Everything that the model allows after a line, and what it says comes of it. Where chance has played a part in the
/// line, it is the part that led to the last of these states. Also whether the model knows there where everyone is.
fn after_line(position: &Position, line: &[Order], passed: &[Outcome]) -> Result<(BTreeMap<Order, Vec<Outcome>>, bool), String> {
    let mut game = Game::new(position, line.len() + 1, Luck::Chosen, false);
    for (step, order) in line.iter().enumerate() {
        game.must_do(step, order);
    }
    let dies = position.knows_end.then(|| game.end_kills(line.len()));
    let settings = Settings { seconds: 60.0, threads: 1, seed: 1, log: false, all: true, preparation: Preparation::Usual };
    let answer = solve_or_remember(&game.model.bytes(), settings)?;
    if answer.status == Status::Unknown {
        return Err(NO_TIME.into());
    }
    if answer.status != Status::Solved {
        return Err(format!("{line:?} can't be played in one model: {:?}", answer.status));
    }
    let mut all: BTreeMap<Order, Vec<Outcome>> = BTreeMap::new();
    let (mut is_reached, mut is_sure) = (false, true);
    for values in &answer.solutions {
        if (0..passed.len()).any(|step| !passed[step].fits(&game.outcome(values, step + 1))) {
            continue;
        }
        is_reached = true;
        is_sure &= game.outcome(values, line.len()).is_sure();
        if let Some(dies) = dies {
            let outcomes = all.entry(Order::End).or_default();
            let outcome = Outcome::Over(true, !dies.value(values));
            if !outcomes.contains(&outcome) {
                outcomes.push(outcome);
            }
        }
        if let Some(order) = game.order(values, line.len()) {
            let outcomes = all.entry(order).or_default();
            let outcome = game.outcome(values, line.len() + 1);
            if !outcomes.contains(&outcome) {
                outcomes.push(outcome);
            }
        }
    }
    if !is_reached {
        return Err(format!("{line:?} leads elsewhere in one model"));
    }
    all.values_mut().for_each(|outcomes| outcomes.sort());
    Ok((all, is_sure))
}

/// What comes of each order of a line, after the start. `None` if one isn't possible, can go in several ways, or ends the game.
pub fn states_of(engine: &Engine, start: GameState, line: &[Order]) -> Option<Vec<GameState>> {
    let mut states = vec![start];
    for order in line {
        let state = states.last().expect("a start");
        let mut all = orders(engine, state, false).ok()?.remove(order)?;
        let next = all.pop()?;
        // Of two that are the same card, either can be played.
        if !all.is_empty() {
            let seen = outcome_of(engine, &next).ok()?;
            if !all.iter().all(|other| outcome_of(engine, other).is_ok_and(|other| other == seen)) {
                return None;
            }
        }
        if next.status == duelyst_kernel::types::Status::Over {
            return None;
        }
        states.push(next);
    }
    Some(states)
}

/// Compares at each place of one line, and at its end once more in one model if `at_once`, which takes longest. `states` has the start and what came of each order.
/// `Ok(None)` if nothing is different, and an error if something there can't be compared. That the model has no answer for a position that it
/// takes is a difference too.
pub fn along(engine: &Engine, line: &[Order], states: &[GameState], at_once: bool) -> Result<Option<String>, String> {
    let mut tally = Tally::default();
    let first = Position::read(engine, &states[0])?;
    let (mut passed, mut is_lost, mut can_stop) = (Vec::new(), false, false);
    for (place, state) in states.iter().enumerate() {
        if place > 0 {
            passed.push(outcome_of(engine, state)?);
        }
        let position = Position::read(engine, state)?;
        let mut theirs = orders(engine, state, position.knows_end)?;
        let ours = match after_line(&position, &[], &[]) {
            Ok((ours, _)) => ours,
            Err(why) if why == NO_TIME => return Err(why),
            Err(why) => return Ok(Some(format!("after {:?}\n  {why}", &line[..place]))),
        };
        if let Some(why) = difference(engine, &ours, &theirs, true, &mut tally) {
            return Ok(Some(format!("after {:?}\n  {why}", &line[..place])));
        }
        is_lost |= line.get(place).is_some_and(|order| ours.get(order).is_some_and(|outcomes| outcomes.contains(&Outcome::Unknown)));
        can_stop |= line.get(place).is_some_and(|order| ours.get(order).is_some_and(|outcomes| !outcomes.iter().all(Outcome::is_sure)));
        if at_once && place > 0 && place == line.len() && !is_lost {
            if !first.knows_end {
                theirs.remove(&Order::End);
            }
            let why = match after_line(&first, line, &passed) {
                Ok((ours, is_sure)) => difference(engine, &ours, &theirs, is_sure, &mut tally),
                Err(why) if why == NO_TIME => return Err(why),
                Err(_) if can_stop => None,
                Err(_) if gives_up(&first, line, &passed) => None,
                Err(why) => Some(why),
            };
            return Ok(why.map(|why| format!("in one model, after {line:?}\n  {why}")));
        }
    }
    if is_lost { Err("the model doesn't know what comes of an order on the line".into()) } else { Ok(None) }
}

/// Whether it is only refused for cards in hand that there will be no mana for. What came back to the hand can be one, which the start leaves out.
fn is_too_dear(engine: &Engine, state: &GameState) -> bool {
    let mut other = state.clone();
    let mana = most_mana_now(state, state.current);
    for place in &mut other.players[usize::from(state.current)].hand {
        if place.is_some_and(|card| cost_of(&engine.context, state.card(card)) as i64 > mana) {
            *place = None;
        }
    }
    Position::read(engine, &other).is_ok_and(|position| !position.can_make_cheaper())
}

/// Where the model doesn't know the place of everyone, it leaves out much that can be done. What it does allow has to be right.
fn difference(
    engine: &Engine,
    ours: &BTreeMap<Order, Vec<Outcome>>,
    theirs: &BTreeMap<Order, Vec<GameState>>,
    is_sure: bool,
    tally: &mut Tally,
) -> Option<String> {
    let extra: Vec<_> = ours.keys().filter(|order| !theirs.contains_key(order)).take(4).collect();
    let missing: Vec<_> = theirs.keys().filter(|order| is_sure && !ours.contains_key(order)).take(4).collect();
    if !extra.is_empty() || !missing.is_empty() {
        return Some(format!("ORDERS only in the model {extra:?}, only in the engine {missing:?}"));
    }
    for (order, states) in theirs.iter().filter(|(order, _)| ours.contains_key(order)) {
        let mut wanted = Vec::new();
        for state in states {
            let outcome = if *order == Order::End { Ok(outcome_of_end(state)) } else { outcome_of(engine, state) };
            match outcome {
                Ok(outcome) => wanted.push(outcome),
                // The start was taken, so `check_mixtures` has missed there how this can come.
                Err(why) if why.starts_with(UNTRIED) && !ours[order].contains(&Outcome::Unknown) && !is_too_dear(engine, state) => {
                    return Some(format!("REFUSED only after {order:?}: {why}"));
                }
                Err(why) => *tally.refused.entry(why).or_default() += 1,
            }
        }
        if wanted.len() < states.len() {
            continue; // it leads to something unknown
        }
        // The model doesn't know how the game goes on, or what comes of what it doesn't follow. Then it never says that there is
        // no win. That it knows a win by the command itself needs tests of its own.
        if ours[order] == [Outcome::Unknown] {
            tally.unknown += 1;
            continue;
        }
        wanted.sort();
        wanted.dedup();
        tally.orders += 1;
        tally.random += usize::from(wanted.len() > 1);
        // It can be up to chance whether it does. Then each result that it does know has to be there, unless some were left out.
        if ours[order].contains(&Outcome::Unknown) {
            tally.unknown += 1;
            if states.len() >= MOST_WAYS {
                continue;
            }
            if let Some(known) = ours[order].iter().find(|outcome| **outcome != Outcome::Unknown && !wanted.iter().any(|seen| seen.fits(outcome))) {
                return Some(format!("RESULT of {order:?}, where not all are known\n  model  [{known:?}]\n  engine {wanted:?}"));
            }
            continue;
        }
        let is_same = if ours[order].iter().all(Outcome::is_sure) {
            ours[order] == wanted
        } else {
            let is_said = |seen: &Outcome| ours[order].iter().any(|said| seen.fits(said));
            let is_seen = |said: &Outcome| states.len() >= MOST_WAYS || wanted.iter().any(|seen| seen.fits(said));
            wanted.iter().all(is_said) && ours[order].iter().all(is_seen)
        };
        if !is_same {
            return Some(format!("RESULT of {order:?}\n  model  {:?}\n  engine {:?}", ours[order], wanted));
        }
    }
    None
}
