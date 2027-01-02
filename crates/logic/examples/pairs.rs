//! Puts a card together with each other card that the model takes, and compares lines on which both do something:
//! `cargo run --release -p duelyst-logic --example pairs <1|2> <seconds> <seed> <threads> <card>[,<card>...] [<partner>,...]`
//! `all` in place of the cards takes every pair. The engine first looks for a line on which one card changes what comes of the
//! other, by playing it again without either of them. If there is none, one on which both do something has to do. Only those
//! lines go to the model.
//!
//! Every pair gets as many turns as any other. More of them for pairs that have met found fewer known mistakes.
//!
//! `--least=<n>` (5 if it isn't there) is how often the two of a pair should matter in the same step.
//! Pairs that stay below that when the time is over are named: a comparison finds no mistakes in what hardly ever happens.
//!
//! `--ours=<card>[,<card>...]`, `--theirs=` and `--held=` put one of these on our side, on theirs or in our hand in every position.
//! A pair hardly tests a rule that needs two cards to do anything, such as Snow Elemental (519) and a Vespyr (518, 512). With
//! `519 --ours=519 --held=518,512` every other card is the third, and with `--theirs=518,512` for what copies or takes one.
//!
//! `--first` stops at the first mistake and says how long that took, to measure the check with a mistake that is known.
//!
//! `idle:` before the cards is for those that the model takes to do nothing wherever it takes them. Then only the engine is asked:
//! in every position that the model takes, each order must be there and do the same if the card has no abilities.
//! Where that isn't so, the model is asked after all, as such a card can have a keyword too. Those count as not read if it is right.

use duelyst_kernel::Engine;
use duelyst_kernel::types::{Command, GameState, Kind, Status};
use duelyst_logic::cards::held_id;
use duelyst_logic::compare::along;
use duelyst_logic::play::{Order, Outcome, on, orders, orders_by, outcome_of};
use duelyst_logic::position::{Position, TILES, Tile, xy};
use duelyst_logic::random::{Accepted, Random};
use duelyst_solver::{Puzzle, use_challenge_rules};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

/// The same unit without any ability has this added to its id.
const PLAIN: u32 = 5_000_000;
/// The enemy General wears an artifact in one of so many positions, also where neither of the two is one.
const WEARS: usize = 5;
/// How many of the pairs that hardly met are named.
const NAMED: usize = 40;
/// How many positions the engine looks at for one that goes to the model. Few, as most pairs have nothing to do with each other.
const TRIES: usize = 4;
/// The same for cards that do nothing.
const IDLE_TRIES: usize = 12;
/// A pair that takes the engine longer than this for one turn gets no more: chance has too many ways to go there.
const LONG: f64 = 1.0;
/// One of so many lines is also compared in one model, which takes longest.
const AT_ONCE: usize = 4;
/// Any of many units, or several of them on any tile.
const SLOW: [&str; 6] = [
    "ModifierTakeDamageWatchSpawnRandomToken",
    "ModifierDyingWishSpawnEntityAnywhere",
    "ModifierDyingWishSpawnTileAnywhere",
    "ModifierDyingWishSpawnTribal",
    "ModifierMyAttackWatchGamble",
    "ModifierTakeDamageWatchJuggernaut",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Hand,
    Ours,
    Theirs,
    /// By the enemy General.
    Worn,
}
struct Card {
    id: u32,
    name: String,
    is_unit: bool,
    hp: i64,
    places: Vec<Place>,
    /// Chance has so many ways to go that the engine takes long for all of them. Only looked at in pairs of its own.
    is_slow: bool,
}
struct Cards {
    all: Vec<Card>,
    /// By what they do, so that a rare ability comes as often as a common one.
    alike: Vec<Vec<usize>>,
    /// What each card is among.
    kinds: Vec<Vec<usize>>,
    /// One of each of these is in every position, there.
    always: Vec<(Place, Vec<usize>)>,
}

fn with_plain_ones(cards: &str) -> String {
    let mut all: Value = serde_json::from_str(cards).unwrap();
    let list = all["cards"].as_array_mut().unwrap();
    let units: Vec<Value> = list.iter().filter(|card| !card["atk"].is_null() && card["general"] != true).cloned().collect();
    for mut card in units {
        card["id"] = json!(card["id"].as_u64().unwrap() as u32 + PLAIN);
        for field in ["abilities", "followUp"] {
            card.as_object_mut().unwrap().remove(field);
        }
        card["abilities"] = json!([]);
        list.push(card);
    }
    let pool = all["pool"].as_array_mut().unwrap();
    for mut entry in pool.clone() {
        entry["id"] = json!(entry["id"].as_u64().unwrap() as u32 + PLAIN);
        entry["neverRandom"] = json!(true);
        pool.push(entry);
    }
    all.to_string()
}

/// Every "type" in what the card list says of a card.
fn abilities(card: &Value, found: &mut BTreeSet<String>) {
    match card {
        Value::Object(fields) => {
            found.extend(fields.get("type").and_then(Value::as_str).map(String::from));
            fields.values().for_each(|value| abilities(value, found));
        }
        Value::Array(values) => values.iter().for_each(|value| abilities(value, found)),
        _ => {}
    }
}

fn read_cards(engine: &Engine, cards: &str) -> Cards {
    let accepted = Accepted::read(engine, cards).unwrap();
    let list: Value = serde_json::from_str(cards).unwrap();
    let (mut all, mut by) = (Vec::new(), BTreeMap::<String, Vec<usize>>::new());
    for card in list["cards"].as_array().unwrap().iter().filter(|card| card["general"] != true) {
        let id = card["id"].as_u64().unwrap() as u32;
        let kind = engine.context.definition(id).kind;
        if kind == Kind::Tile || !accepted.has(id) {
            continue;
        }
        let taken = accepted.places_of(engine, id).into_iter().filter(|(_, position)| position.is_ok());
        let place = |name: &str| match name {
            "in hand" => Some(Place::Hand),
            "on our side" => Some(Place::Ours),
            "on theirs" => Some(Place::Theirs),
            "worn by them" => Some(Place::Worn),
            _ => None,
        };
        let places: Vec<Place> = taken.filter_map(|(name, _)| place(name)).collect();
        if !places.is_empty() {
            let mut does = BTreeSet::new();
            abilities(card, &mut does);
            let is_slow = SLOW.iter().any(|&ability| does.contains(ability));
            does.into_iter().for_each(|ability| by.entry(ability).or_default().push(all.len()));
            all.push(Card {
                id,
                name: engine.context.definition(id).name.clone(),
                is_unit: kind == Kind::Unit,
                hp: card["hp"].as_i64().unwrap_or(0),
                places,
                is_slow,
            });
        }
    }
    let alike: Vec<Vec<usize>> = by.into_values().collect();
    let kinds = (0..all.len()).map(|n| (0..alike.len()).filter(|&kind| alike[kind].contains(&n)).collect()).collect();
    Cards { all, alike, kinds, always: Vec::new() }
}

struct Try {
    puzzle: Value,
    line: Vec<Order>,
    states: Vec<GameState>,
}

fn one<'a, T>(random: &mut Random, of: &'a [T]) -> &'a T {
    &of[random.below(of.len())]
}

/// Another card there: often one like the two, as many mistakes need the same on both sides, else of any kind.
fn another(random: &mut Random, cards: &Cards, pair: [usize; 2], place: Place) -> usize {
    loop {
        let of = one(random, &pair);
        let kinds = &cards.kinds[*of];
        let alike = if random.below(3) == 0 && !kinds.is_empty() { &cards.alike[*one(random, kinds)] } else { one(random, &cards.alike) };
        let card = *one(random, alike);
        if cards.all[card].places.contains(&place) && !cards.all[card].is_slow {
            return card;
        }
        // Not everything can be everywhere.
        if random.below(20) == 0 {
            let any: Vec<usize> = (0..cards.all.len()).filter(|&n| cards.all[n].places.contains(&place) && !cards.all[n].is_slow).collect();
            return *one(random, &any);
        }
    }
}

/// Both cards close to each other, with one to three others and little health.
fn position(random: &mut Random, cards: &Cards, a: usize, b: usize, generals: (u32, u32)) -> Value {
    let (x, y) = (1 + random.below(6) as i32, 1 + random.below(3) as i32);
    let mut near: Vec<Tile> = (0..TILES).filter(|&t| (0..4).contains(&(xy(t).0 - x + 1)) && (0..3).contains(&(xy(t).1 - y + 1))).collect();
    let mut free = |random: &mut Random| {
        let (x, y) = xy(near.swap_remove(random.below(near.len())));
        json!({"x": x, "y": y})
    };
    let health = |random: &mut Random| *one(random, &[1, 3, 5, 9, 20, 23, 25]);
    let mut me = json!({"general": generals.0, "at": free(random), "health": health(random), "maxHealth": 25, "mana": 9});
    let mut enemy = json!({"general": generals.1, "at": free(random), "health": health(random), "maxHealth": 25, "mana": 9});
    let (mut board, mut hand, mut worn) = (Vec::new(), Vec::new(), Vec::new());
    let mut unit = |random: &mut Random, card: &Card, id: u32, player: u8| {
        // Full health as often as not.
        let health = if random.below(2) == 0 { card.hp } else { 1 + random.below(card.hp.max(1) as usize) as i64 };
        board.push(json!({"id": id, "player": player, "at": free(random), "health": health}));
    };
    // One of the pair can be what is always there.
    let mut missing: Vec<&(Place, Vec<usize>)> = cards.always.iter().collect();
    for n in [a, b] {
        let card = &cards.all[n];
        let place = match missing.iter().position(|(_, of)| of.contains(&n)) {
            Some(which) => missing.remove(which).0,
            None => *one(random, &card.places),
        };
        match place {
            Place::Hand => hand.push(card.id),
            Place::Ours => unit(random, card, card.id, 1),
            Place::Theirs => unit(random, card, card.id, 2),
            Place::Worn => worn.push(card.id),
        }
    }
    for (place, of) in missing {
        let card = &cards.all[*one(random, of)];
        match place {
            Place::Hand => hand.push(card.id),
            Place::Ours => unit(random, card, card.id, 1),
            Place::Theirs => unit(random, card, card.id, 2),
            Place::Worn => worn.push(card.id),
        }
    }
    let others: Vec<u8> = one(random, &[vec![2], vec![1, 2], vec![2, 2], vec![1, 2, 2]]).clone();
    for player in others {
        let place = if player == 1 { Place::Ours } else { Place::Theirs };
        let card = &cards.all[another(random, cards, [a, b], place)];
        let id = if random.below(4) == 0 { card.id + PLAIN } else { card.id };
        unit(random, card, id, player);
    }
    if random.below(2) == 0 {
        hand.push(cards.all[another(random, cards, [a, b], Place::Hand)].id);
    }
    if worn.is_empty() && random.below(WEARS) == 0 && cards.all.iter().any(|card| card.places.contains(&Place::Worn)) {
        worn.push(cards.all[another(random, cards, [a, b], Place::Worn)].id);
    }
    let worn: Vec<Value> = worn.into_iter().map(|id| json!({"id": id, "durability": 1 + random.below(3)})).collect();
    enemy["artifacts"] = json!(worn);
    let vanilla = cards.all.iter().find(|card| card.is_unit).unwrap().id + PLAIN;
    (me["hand"], me["deck"]) = (json!(hand), json!([vanilla, vanilla]));
    json!({"name": "pair", "position": {"players": [me, enemy], "board": board}})
}

fn start_of(engine: &Engine, puzzle: &Value) -> Option<GameState> {
    let puzzle: Puzzle = serde_json::from_value(puzzle.clone()).ok()?;
    engine.create_position(&puzzle.position, None).ok()
}

/// The same position without what the card does: a unit loses its abilities, anything else isn't there.
fn without(puzzle: &Value, card: &Card) -> Value {
    let mut other = puzzle.clone();
    for unit in other["position"]["board"].as_array_mut().unwrap().iter_mut().filter(|unit| unit["id"] == card.id) {
        unit["id"] = json!(card.id + PLAIN);
    }
    let hand = other["position"]["players"][0]["hand"].as_array_mut().unwrap();
    if card.is_unit {
        hand.iter_mut().filter(|id| **id == card.id).for_each(|id| *id = json!(card.id + PLAIN));
    } else {
        hand.retain(|id| *id != card.id);
        other["position"]["players"][1]["artifacts"].as_array_mut().unwrap().retain(|one| one["id"] != card.id);
    }
    other
}

/// What an order has changed, whatever the units are called.
fn change(before: &Outcome, after: &Outcome) -> String {
    let (Outcome::Goes(before), Outcome::Goes(after)) = (before, after) else { return format!("{after:?}") };
    let mut all = Vec::new();
    let tiles: BTreeSet<Tile> = before.units.iter().chain(&after.units).map(|unit| unit.at).collect();
    for tile in tiles {
        let (was, is) = (before.units.iter().find(|unit| unit.at == tile), after.units.iter().find(|unit| unit.at == tile));
        all.push(match (was, is) {
            (Some(was), Some(is)) if was.id % PLAIN == is.id % PLAIN => {
                let given: Vec<i8> = was.given.iter().zip(&is.given).map(|(&a, &b)| b as i8 - a as i8).collect();
                let more = (is.atk - was.atk, is.hp - was.hp, is.max_hp - was.max_hp, is.mine != was.mine);
                if more == (0, 0, 0, false) && given.iter().all(|&g| g == 0) && was.can_attack == is.can_attack {
                    continue;
                }
                format!("{tile}: {more:?} {given:?} {} {}", was.can_attack, is.can_attack)
            }
            (_, Some(is)) => format!("{tile}: {} {} {} {}", is.id % PLAIN, is.mine, is.atk, is.hp),
            (_, None) => format!("{tile}: nobody"),
        });
    }
    let hand = |hand: &[(u32, i64)]| -> BTreeMap<u32, i64> { hand.iter().map(|&(id, count)| (id % PLAIN, count)).collect() };
    let (was, is) = (hand(&before.hand), hand(&after.hand));
    for id in was.keys().chain(is.keys()).collect::<BTreeSet<_>>() {
        let more = is.get(id).unwrap_or(&0) - was.get(id).unwrap_or(&0);
        if more != 0 {
            all.push(format!("hand {id}: {more}"));
        }
    }
    if before.creep != after.creep {
        all.push(format!("creep {:?}", after.creep));
    }
    all.push(format!("{} {:?} {:?}", after.mana - before.mana, after.durability, after.theirs));
    all.join("; ")
}

/// All that an order can change, by chance or not.
fn changes(engine: &Engine, before: &GameState, after: &[GameState]) -> Option<BTreeSet<String>> {
    let before = outcome_of(engine, before).ok()?;
    after.iter().map(|state| Some(change(&before, &outcome_of(engine, state).ok()?))).collect()
}

/// What each order of a line can change in a position without one of the cards. Nothing for those that can't be done there.
/// Chance goes the way that it went on the line, if it can: `went` has what each order changed there.
fn again(engine: &Engine, puzzle: &Value, line: &[Order], went: &[String], card: &Card) -> Option<Vec<Option<BTreeSet<String>>>> {
    let mut state = start_of(engine, &without(puzzle, card))?;
    let mut all = Vec::new();
    for (order, went) in line.iter().zip(went) {
        let order = match order {
            Order::Play(id, tiles) if *id == card.id && card.is_unit => Order::Play(id + PLAIN, tiles[..1.min(tiles.len())].to_vec()),
            other => other.clone(),
        };
        let found = if state.status == Status::Over { None } else { only(engine, &state, &order) };
        let Some(next) = found else {
            all.push(None);
            continue;
        };
        all.push(Some(changes(engine, &state, &next)?));
        let before = outcome_of(engine, &state).ok()?;
        let same = next.iter().position(|state| outcome_of(engine, state).is_ok_and(|after| change(&before, &after) == *went));
        state = next[same.unwrap_or(0)].clone();
    }
    Some(all)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Shows {
    Nothing,
    /// Each does something on the line.
    Both,
    /// Without either of them, the same step would have gone another way.
    Together,
}

/// The orders, the start and what came of each, and all that each could change.
type Line = (Vec<Order>, Vec<GameState>, Vec<BTreeSet<String>>);

/// The card that a command plays.
fn card_of(state: &GameState, command: &Command) -> Option<u32> {
    let us = state.player(state.current);
    let card = match command {
        Command::Play { hand, .. } => us.hand[*hand],
        Command::Spell { .. } => us.spell,
        _ => None,
    };
    card.map(|card| held_id(state.card(card)))
}
/// What comes of one order, without working out the others.
fn only(engine: &Engine, state: &GameState, order: &Order) -> Option<Vec<GameState>> {
    let is_it = |command: &Command, sure: bool| match (command, order) {
        (Command::Move { from, to }, Order::Move(a, b)) | (Command::Attack { from, to }, Order::Attack(a, b)) => (on(*from), on(*to)) == (*a, *b),
        (Command::Play { at, .. } | Command::Spell { at }, Order::Play(id, tiles)) => {
            card_of(state, command) == Some(*id) && (!sure || tiles.contains(&on(*at)))
        }
        _ => false,
    };
    let commands = engine.legal_commands(state);
    // The tile of a card without a target isn't in its order.
    [true, false].into_iter().find_map(|sure| {
        let some: Vec<Command> = commands.iter().filter(|command| is_it(command, sure)).cloned().collect();
        orders_by(engine, state, some, false).ok()?.remove(order)
    })
}

/// A line that plays what is in the hand and otherwise mostly has those two act or be attacked.
fn line_of(engine: &Engine, random: &mut Random, start: GameState, pair: [u32; 2]) -> Option<Line> {
    let (mut line, mut states, mut does) = (Vec::new(), vec![start], Vec::new());
    let mut wanted: BTreeSet<u32> = pair.into();
    for _ in 0..2 + random.below(3) {
        let state = states.last().unwrap();
        let mut found = engine.legal_commands(state);
        found.retain(|command| matches!(command, Command::Move { .. } | Command::Attack { .. } | Command::Play { .. } | Command::Spell { .. }));
        let Outcome::Goes(seen) = outcome_of(engine, state).ok()? else { break };
        let is_one = |at: &duelyst_kernel::types::Position| seen.units.iter().any(|unit| unit.at == on(*at) && pair.contains(&unit.id));
        let plays: Vec<&Command> =
            found.iter().filter(|command| card_of(state, command).is_some_and(|id| wanted.contains(&id) || random.below(3) == 0)).collect();
        let attacks: Vec<&Command> = found.iter().filter(|command| matches!(command, Command::Attack { .. })).collect();
        let theirs: Vec<&Command> =
            attacks.iter().copied().filter(|command| matches!(command, Command::Attack { from, to } if is_one(from) || is_one(to))).collect();
        let moves: Vec<&Command> = found.iter().filter(|command| matches!(command, Command::Move { from, .. } if is_one(from))).collect();
        let all: Vec<&Command> = found.iter().collect();
        let of = [&plays, &plays, &plays, &theirs, &theirs, &attacks, &moves, &all][random.below(8)];
        let of = if of.is_empty() { &all } else { of };
        if of.is_empty() {
            break;
        }
        let mut found = orders_by(engine, state, vec![(*one(random, of)).clone()], false).ok()?;
        let all: Vec<Order> = found.keys().cloned().collect();
        if all.is_empty() {
            break;
        }
        let order = one(random, &all).clone();
        if let Order::Play(id, _) = order {
            wanted.remove(&id);
        }
        let after = found.remove(&order).unwrap();
        does.push(changes(engine, state, &after)?);
        let next = one(random, &after).clone();
        let is_over = next.status == Status::Over;
        line.push(order);
        states.push(next);
        if is_over {
            break;
        }
    }
    (!line.is_empty()).then_some((line, states, does))
}

fn look(
    engine: &Engine,
    random: &mut Random,
    cards: &Cards,
    (a, b): (usize, usize),
    generals: (u32, u32),
    count: &mut Count,
) -> Option<(Shows, Try)> {
    let mut best: Option<(Shows, Try)> = None;
    for _ in 0..TRIES {
        let puzzle = position(random, cards, a, b, generals);
        let Some(start) = start_of(engine, &puzzle) else { continue };
        if let Err(why) = Position::read(engine, &start) {
            *count.refused.entry(why).or_default() += 1;
            continue;
        }
        count.taken += 1;
        let Some((mut line, mut states, does)) = line_of(engine, random, start, [cards.all[a].id, cards.all[b].id]) else { continue };
        let shows = (|| {
            let outcomes: Vec<Outcome> = states.iter().map(|state| outcome_of(engine, state)).collect::<Result<_, _>>().ok()?;
            let went: Vec<String> = outcomes.windows(2).map(|two| change(&two[0], &two[1])).collect();
            let (no_a, no_b) = (again(engine, &puzzle, &line, &went, &cards.all[a])?, again(engine, &puzzle, &line, &went, &cards.all[b])?);
            let matters = |other: &[Option<BTreeSet<String>>], n: usize| other[n].as_ref() != Some(&does[n]);
            let steps = 0..line.len();
            Some(if steps.clone().any(|n| matters(&no_a, n) && matters(&no_b, n)) {
                Shows::Together
            } else if steps.clone().any(|n| matters(&no_a, n)) && steps.clone().any(|n| matters(&no_b, n)) {
                Shows::Both
            } else {
                Shows::Nothing
            })
        })()
        .unwrap_or(Shows::Nothing);
        // Nothing can be compared once the game is over.
        if states.last().unwrap().status == Status::Over {
            line.pop();
            states.pop();
        }
        if shows > best.as_ref().map_or(Shows::Nothing, |best| best.0) {
            best = Some((shows, Try { puzzle, line, states }));
            if shows == Shows::Together {
                break;
            }
        }
    }
    best
}

/// An order whatever the units are called.
fn plainly(order: &Order) -> String {
    match order {
        Order::Play(id, tiles) => format!("{:?}", Order::Play(id % PLAIN, tiles.clone())),
        other => format!("{other:?}"),
    }
}

/// What the model has wrong on a line. Nothing if it is right, or knows that it can't tell.
fn mistake(engine: &Engine, line: &[Order], states: &[GameState]) -> Option<String> {
    catch_unwind(AssertUnwindSafe(|| along(engine, line, states, true))).map_or(Some("it crashed".into()), |found| found.ok().flatten())
}

/// Whether a card does nothing on some lines from positions with both that the model takes. If it does, says where.
fn idles(
    engine: &Engine,
    random: &mut Random,
    cards: &Cards,
    (idle, other): (usize, usize),
    generals: (u32, u32),
    count: &mut Count,
) -> Option<(Value, String)> {
    for _ in 0..IDLE_TRIES {
        let puzzle = position(random, cards, idle, other, generals);
        let Some(start) = start_of(engine, &puzzle) else { continue };
        if let Err(why) = Position::read(engine, &start) {
            *count.refused.entry(why).or_default() += 1;
            continue;
        }
        let Some(mut plain) = start_of(engine, &without(&puzzle, &cards.all[idle])) else { continue };
        let Some((line, states, does)) = line_of(engine, random, start, [cards.all[idle].id, cards.all[other].id]) else { continue };
        count.taken += 1;
        for (n, order) in line.iter().enumerate() {
            // What it leads to can be more than the model takes.
            if Position::read(engine, &states[n]).is_err() {
                break;
            }
            let (Ok(ours), Ok(mut theirs)) = (orders(engine, &states[n], false), orders(engine, &plain, false)) else {
                count.unread += 1;
                break;
            };
            let names = |all: Vec<&Order>| -> BTreeSet<String> { all.into_iter().map(plainly).collect() };
            let (with, without) = (names(ours.keys().collect()), names(theirs.keys().collect()));
            if with != without {
                let differ: Vec<&String> = with.symmetric_difference(&without).take(4).collect();
                let Some(why) = mistake(engine, &line[..n], &states[..=n]) else {
                    count.unread += 1;
                    break;
                };
                return Some((puzzle, format!("after {:?}\n  only with or only without it: {differ:?}\n  {why}", &line[..n])));
            }
            let same = theirs.keys().find(|other| plainly(other) == plainly(order)).cloned();
            let next = theirs.remove(&same.expect("the same orders")).expect("it is there");
            // Nothing if that can't be read, which is a difference too.
            let without = changes(engine, &plain, &next);
            if without.as_ref() != Some(&does[n]) {
                let Some(why) = mistake(engine, &line[..=n], &states[..=n + 1]) else {
                    count.unread += 1;
                    break;
                };
                return Some((puzzle, format!("{order:?} after {:?}\n  with it {:?}\n  without {without:?}\n  {why}", &line[..n], does[n])));
            }
            let seen = |before: &GameState, after: &GameState| Some(change(&outcome_of(engine, before).ok()?, &outcome_of(engine, after).ok()?));
            let went = seen(&states[n], &states[n + 1]);
            plain = next[next.iter().position(|after| seen(&plain, after) == went).unwrap_or(0)].clone();
            count.both += 1;
            if plain.status == Status::Over {
                break;
            }
        }
    }
    None
}

#[derive(Default)]
struct Count {
    together: usize,
    both: usize,
    wrong: usize,
    unread: usize,
    /// Of those, where both mattered in one step.
    untold: usize,
    /// Positions that the model takes, whatever they showed.
    taken: usize,
    refused: BTreeMap<String, usize>,
}

fn main() {
    let (options, words): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|word| word.starts_with("--"));
    let (first, options): (Vec<String>, Vec<String>) = options.into_iter().partition(|option| option == "--first");
    let (only_first, found) = (!first.is_empty(), AtomicBool::new(false));
    let mut least = 5;
    let mut wanted: Vec<(Place, String)> = Vec::new();
    for option in &options {
        match option.split_once('=') {
            Some(("--least", count)) => least = count.parse().unwrap(),
            Some(("--ours", of)) => wanted.push((Place::Ours, of.into())),
            Some(("--theirs", of)) => wanted.push((Place::Theirs, of.into())),
            Some(("--held", of)) => wanted.push((Place::Hand, of.into())),
            _ => panic!("{option} isn't an option"),
        }
    }
    let list = std::fs::read_to_string(if words[0] == "2" { "out/duelyst2.json" } else { "out/cards.json" }).unwrap();
    let (seconds, seed, threads): (u64, u64, usize) = (words[1].parse().unwrap(), words[2].parse().unwrap(), words[3].parse().unwrap());
    let mut plain = Engine::from_json(&list).unwrap();
    use_challenge_rules(&mut plain);
    let mut cards = read_cards(&plain, &list);
    let mut engine = Engine::from_json(&with_plain_ones(&list)).unwrap();
    use_challenge_rules(&mut engine);
    let generals = if words[0] == "2" { (60, 161) } else { (1, 101) };
    let ids = |word: &str| -> Vec<usize> {
        if word == "all" {
            return (0..cards.all.len()).collect();
        }
        let find = |id: &str| cards.all.iter().position(|card| id.parse() == Ok(card.id)).unwrap_or_else(|| panic!("{id} isn't taken"));
        word.split(',').map(find).collect()
    };
    let always: Vec<(Place, Vec<usize>)> = wanted.iter().map(|(place, of)| (*place, ids(of))).collect();
    for (place, of) in &always {
        let elsewhere = of.iter().find(|&&n| !cards.all[n].places.contains(place));
        assert!(elsewhere.is_none(), "{} can't be there", cards.all[*elsewhere.unwrap()].name);
    }
    let partners = ids(words.get(5).map_or("all", |word| word));
    let mut pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
    let idle: BTreeSet<usize> = words[4].strip_prefix("idle:").map(ids).unwrap_or_default().into_iter().collect();
    for a in ids(words[4].trim_start_matches("idle:")) {
        pairs.extend(partners.iter().filter(|&&b| a != b).map(|&b| (a.min(b), a.max(b))));
    }
    cards.always = always;
    // Not all of one card first, as the time may not be enough for all.
    let mut pairs: Vec<(usize, usize)> = pairs.into_iter().collect();
    let mut random = Random::new(seed);
    for n in (1..pairs.len()).rev() {
        pairs.swap(n, random.below(n + 1));
    }
    let (began, next) = (Instant::now(), AtomicUsize::new(0));
    let long: Vec<AtomicBool> = pairs.iter().map(|_| AtomicBool::new(false)).collect();
    let (engine, cards, pairs, next, idle, long) = (&engine, &cards, &pairs, &next, &idle, &long);
    let lane = || {
        let (mut counts, mut wrong) = (BTreeMap::<(usize, usize), Count>::new(), Vec::new());
        while began.elapsed().as_secs() < seconds && !found.load(Ordering::Relaxed) {
            if only_first && !wrong.is_empty() {
                found.store(true, Ordering::Relaxed);
                break;
            }
            let n = next.fetch_add(1, Ordering::Relaxed);
            let pair = pairs[n % pairs.len()];
            let is_long = &long[n % pairs.len()];
            if is_long.load(Ordering::Relaxed) {
                continue;
            }
            let mut random = Random::new(seed * 1_000_000_000 + n as u64);
            let count = counts.entry(pair).or_default();
            if !idle.is_empty() {
                let (a, b) = pair;
                // Both of them can be such cards.
                for (one, other) in [(a, b), (b, a)].into_iter().filter(|(one, _)| idle.contains(one)) {
                    let found = catch_unwind(AssertUnwindSafe(|| idles(engine, &mut random, cards, (one, other), generals, count)));
                    let crash = || Some((json!({"seed": seed * 1_000_000_000 + n as u64}), "it crashed before the comparison".into()));
                    if let Some((puzzle, why)) = found.unwrap_or_else(|_| crash()) {
                        count.wrong += 1;
                        wrong.push((pair, puzzle, format!("{} isn't idle: {why}", cards.all[one].name)));
                    }
                }
                continue;
            }
            // Should the engine or the reading of a position crash, that is a mistake as well.
            let since = Instant::now();
            let found = catch_unwind(AssertUnwindSafe(|| look(engine, &mut random, cards, pair, generals, count)));
            if since.elapsed().as_secs_f64() > LONG {
                is_long.store(true, Ordering::Relaxed);
            }
            let Ok(found) = found else {
                count.wrong += 1;
                wrong.push((pair, json!({"seed": seed * 1_000_000_000 + n as u64}), "it crashed before the comparison".into()));
                continue;
            };
            let Some((shows, tried)) = found else { continue };
            let at_once = random.below(AT_ONCE) == 0;
            let compared = catch_unwind(AssertUnwindSafe(|| along(engine, &tried.line, &tried.states, at_once)))
                .unwrap_or_else(|_| Ok(Some("it crashed".into())));
            match compared {
                Err(_) => {
                    count.unread += 1;
                    if shows == Shows::Together {
                        count.untold += 1;
                    }
                }
                Ok(None) if shows == Shows::Together => {
                    count.together += 1;
                }
                Ok(None) => count.both += 1,
                Ok(Some(why)) => {
                    count.wrong += 1;
                    wrong.push((pair, tried.puzzle, why));
                }
            }
        }
        (counts, wrong)
    };
    let results: Vec<_> = std::thread::scope(|scope| {
        let lanes: Vec<_> = (0..threads).map(|_| scope.spawn(lane)).collect();
        lanes.into_iter().map(|lane| lane.join().unwrap()).collect()
    });
    let (mut all, mut wrong) = (BTreeMap::<(usize, usize), Count>::new(), Vec::new());
    for (counts, more) in results {
        for (pair, count) in counts {
            let one = all.entry(pair).or_default();
            (one.together, one.both, one.wrong, one.unread) =
                (one.together + count.together, one.both + count.both, one.wrong + count.wrong, one.unread + count.unread);
            one.taken += count.taken;
            one.untold += count.untold;
            count.refused.into_iter().for_each(|(why, count)| *one.refused.entry(why).or_default() += count);
        }
        wrong.extend(more);
    }
    let name = |(a, b): (usize, usize)| format!("{} {} + {} {}", cards.all[a].id, cards.all[a].name, cards.all[b].id, cards.all[b].name);
    if only_first {
        let took = began.elapsed().as_secs_f64();
        println!("FIRST {} after {took:.1} s, {} turns", if wrong.is_empty() { "nothing" } else { "mistake" }, next.load(Ordering::Relaxed));
    }
    let mut shown = BTreeSet::new();
    for (pair, puzzle, why) in &wrong {
        if shown.len() < 25 && shown.insert(*pair) {
            println!("WRONG {}\n{puzzle}\n{}\n", name(*pair), why.chars().take(3500).collect::<String>());
        }
    }
    let of = |is: &dyn Fn(&Count) -> bool| all.values().filter(|count| is(count)).count();
    println!("{} of {} pairs looked at", all.len(), pairs.len());
    println!("  both mattered in one step: {}", of(&|c| c.together > 0));
    if idle.is_empty() {
        println!("    at least {least} times: {}", of(&|c| c.together >= least.max(1)));
    }
    println!("  only each by itself: {}", of(&|c| c.together == 0 && c.both > 0));
    let seen = |c: &Count| c.together + c.both + c.wrong > 0;
    println!("  always refused: {}", of(&|c| c.taken == 0 && c.wrong == 0 && !c.refused.is_empty()));
    println!("  only where the model can't tell: {}", of(&|c| !seen(c) && c.untold > 0));
    println!("  NOT SHOWN: {}", of(&|c| !seen(c) && c.untold == 0 && (c.taken > 0 || c.refused.is_empty())));
    let longest = long.iter().filter(|is| is.load(Ordering::Relaxed)).count();
    if longest > 0 {
        println!("  no more turns, as one took too long: {longest}");
    }
    if idle.is_empty() {
        // A pair that is always refused can't be wrong, and one with a mistake is shown above.
        let is_thin = |c: &Count| c.together < least && c.wrong == 0 && !(c.taken == 0 && !c.refused.is_empty());
        let mut few: Vec<_> = pairs.iter().map(|pair| (all.get(pair), pair)).filter(|(count, _)| count.is_none_or(&is_thin)).collect();
        few.sort_by_key(|(count, pair)| (count.map_or(0, |count| count.together), count.map_or(0, |count| count.both), **pair));
        println!("  THIN, fewer than {least} times: {}", few.len());
        for (count, pair) in few.iter().take(NAMED) {
            let of = |of: fn(&Count) -> usize| count.map_or(0, of);
            let (together, untold, both, taken) = (of(|c| c.together), of(|c| c.untold), of(|c| c.both), of(|c| c.taken));
            println!("    {}: {together} in one step, {untold} where the model can't tell, {both} each by itself, {taken} positions", name(**pair));
        }
        if few.len() > NAMED {
            println!("    and {} more", few.len() - NAMED);
        }
    }
    let sum = |of: &dyn Fn(&Count) -> usize| all.values().map(of).sum::<usize>();
    println!(
        "RESULT {} the same, {} not read, {} wrong in {} pairs",
        sum(&|c| c.together + c.both),
        sum(&|c| c.unread),
        wrong.len(),
        of(&|c| c.wrong > 0)
    );
}
