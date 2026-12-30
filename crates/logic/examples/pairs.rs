//! Puts a card together with each other card that the model takes, and compares lines on which both do something:
//! `cargo run --release -p duelyst-logic --example pairs <1|2> <seconds> <seed> <threads> <card>[,<card>...] [<partner>,...]`
//! `all` in place of the cards takes every pair. The engine first looks for a line on which one card changes what comes of the
//! other, by playing it again without either of them. If there is none, one on which both do something has to do. Only those
//! lines go to the model.

use duelyst_kernel::Engine;
use duelyst_kernel::types::{GameState, Kind, Status};
use duelyst_logic::compare::along;
use duelyst_logic::play::{Order, Outcome, orders, outcome_of};
use duelyst_logic::position::{Position, TILES, Tile, xy};
use duelyst_logic::random::{Accepted, Random};
use duelyst_solver::{Puzzle, use_challenge_rules};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// The same unit without any ability has this added to its id.
const PLAIN: u32 = 5_000_000;
/// How many positions the engine looks at for one that goes to the model.
const TRIES: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Hand,
    Ours,
    Theirs,
}
struct Card {
    id: u32,
    name: String,
    is_unit: bool,
    hp: i64,
    places: Vec<Place>,
}
struct Cards {
    all: Vec<Card>,
    /// By what they do, so that a rare ability comes as often as a common one.
    alike: Vec<Vec<usize>>,
    /// What each card is among.
    kinds: Vec<Vec<usize>>,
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
            // An artifact on the enemy General isn't put next to other cards here.
            _ => None,
        };
        let places: Vec<Place> = taken.filter_map(|(name, _)| place(name)).collect();
        if !places.is_empty() {
            let mut does = BTreeSet::new();
            abilities(card, &mut does);
            does.into_iter().for_each(|ability| by.entry(ability).or_default().push(all.len()));
            all.push(Card {
                id,
                name: engine.context.definition(id).name.clone(),
                is_unit: kind == Kind::Unit,
                hp: card["hp"].as_i64().unwrap_or(0),
                places,
            });
        }
    }
    let alike: Vec<Vec<usize>> = by.into_values().collect();
    let kinds = (0..all.len()).map(|n| (0..alike.len()).filter(|&kind| alike[kind].contains(&n)).collect()).collect();
    Cards { all, alike, kinds }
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
        if cards.all[card].places.contains(&place) {
            return card;
        }
        // Not everything can be everywhere.
        if random.below(20) == 0 {
            let any: Vec<usize> = (0..cards.all.len()).filter(|&n| cards.all[n].places.contains(&place)).collect();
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
    let enemy = json!({"general": generals.1, "at": free(random), "health": health(random), "maxHealth": 25, "mana": 9});
    let (mut board, mut hand) = (Vec::new(), Vec::new());
    let mut unit = |random: &mut Random, card: &Card, id: u32, player: u8| {
        // Full health as often as not.
        let health = if random.below(2) == 0 { card.hp } else { 1 + random.below(card.hp.max(1) as usize) as i64 };
        board.push(json!({"id": id, "player": player, "at": free(random), "health": health}));
    };
    for card in [&cards.all[a], &cards.all[b]] {
        match *one(random, &card.places) {
            Place::Hand => hand.push(card.id),
            Place::Ours => unit(random, card, card.id, 1),
            Place::Theirs => unit(random, card, card.id, 2),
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
        let found = if state.status == Status::Over { None } else { orders(engine, &state, false).ok()?.remove(&order) };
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
    /// One changes what comes of the other.
    Together,
}

/// The orders, the start and what came of each, and all that each could change.
type Line = (Vec<Order>, Vec<GameState>, Vec<BTreeSet<String>>);

/// A line that plays what is in the hand and otherwise mostly has those two act or be attacked.
fn line_of(engine: &Engine, random: &mut Random, start: GameState, pair: [u32; 2]) -> Option<Line> {
    let (mut line, mut states, mut does) = (Vec::new(), vec![start], Vec::new());
    let mut wanted: BTreeSet<u32> = pair.into();
    for _ in 0..2 + random.below(3) {
        let state = states.last().unwrap();
        let mut found = orders(engine, state, false).ok()?;
        found.remove(&Order::End);
        let Outcome::Goes(seen) = outcome_of(engine, state).ok()? else { break };
        let is_one = |tile: Tile| seen.units.iter().any(|unit| unit.at == tile && pair.contains(&unit.id));
        let plays: Vec<&Order> =
            found.keys().filter(|order| matches!(order, Order::Play(id, _) if wanted.contains(id) || random.below(3) == 0)).collect();
        let attacks: Vec<&Order> = found.keys().filter(|order| matches!(order, Order::Attack(..))).collect();
        let theirs: Vec<&Order> = attacks.iter().copied().filter(|order| matches!(order, Order::Attack(a, b) if is_one(*a) || is_one(*b))).collect();
        let moves: Vec<&Order> = found.keys().filter(|order| matches!(order, Order::Move(a, _) if is_one(*a))).collect();
        let all: Vec<&Order> = found.keys().collect();
        let of = [&plays, &plays, &plays, &theirs, &theirs, &attacks, &moves, &all][random.below(8)];
        let of = if of.is_empty() { &all } else { of };
        if of.is_empty() {
            break;
        }
        let order = (*one(random, of)).clone();
        if let Order::Play(id, _) = order {
            wanted.remove(&id);
        }
        does.push(changes(engine, state, &found[&order])?);
        let next = one(random, &found[&order]).clone();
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

#[derive(Default)]
struct Count {
    together: usize,
    both: usize,
    wrong: usize,
    unread: usize,
    /// Positions that the model takes, whatever they showed.
    taken: usize,
    refused: BTreeMap<String, usize>,
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let list = std::fs::read_to_string(if words[0] == "2" { "out/duelyst2.json" } else { "out/cards.json" }).unwrap();
    let (seconds, seed, threads): (u64, u64, usize) = (words[1].parse().unwrap(), words[2].parse().unwrap(), words[3].parse().unwrap());
    let mut plain = Engine::from_json(&list).unwrap();
    use_challenge_rules(&mut plain);
    let cards = read_cards(&plain, &list);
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
    let partners = ids(words.get(5).map_or("all", |word| word));
    let mut pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
    for a in ids(&words[4]) {
        pairs.extend(partners.iter().filter(|&&b| a != b).map(|&b| (a.min(b), a.max(b))));
    }
    // Not all of one card first, as the time may not be enough for all.
    let mut pairs: Vec<(usize, usize)> = pairs.into_iter().collect();
    let mut random = Random::new(seed);
    for n in (1..pairs.len()).rev() {
        pairs.swap(n, random.below(n + 1));
    }
    let (began, next) = (Instant::now(), AtomicUsize::new(0));
    let (engine, cards, pairs, next) = (&engine, &cards, &pairs, &next);
    let lane = || {
        let (mut counts, mut wrong) = (BTreeMap::<(usize, usize), Count>::new(), Vec::new());
        while began.elapsed().as_secs() < seconds {
            let n = next.fetch_add(1, Ordering::Relaxed);
            let pair = pairs[n % pairs.len()];
            let mut random = Random::new(seed * 1_000_000_000 + n as u64);
            let count = counts.entry(pair).or_default();
            // Should the engine or the reading of a position crash, that is a mistake as well.
            let found = catch_unwind(AssertUnwindSafe(|| look(engine, &mut random, cards, pair, generals, count)));
            let Ok(found) = found else {
                count.wrong += 1;
                wrong.push((pair, json!({"seed": seed * 1_000_000_000 + n as u64}), "it crashed before the comparison".into()));
                continue;
            };
            let Some((shows, tried)) = found else { continue };
            let compared =
                catch_unwind(AssertUnwindSafe(|| along(engine, &tried.line, &tried.states))).unwrap_or_else(|_| Ok(Some("it crashed".into())));
            match compared {
                Err(_) => count.unread += 1,
                Ok(None) if shows == Shows::Together => count.together += 1,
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
            count.refused.into_iter().for_each(|(why, count)| *one.refused.entry(why).or_default() += count);
        }
        wrong.extend(more);
    }
    let name = |(a, b): (usize, usize)| format!("{} {} + {} {}", cards.all[a].id, cards.all[a].name, cards.all[b].id, cards.all[b].name);
    let mut shown = BTreeSet::new();
    for (pair, puzzle, why) in &wrong {
        if shown.len() < 25 && shown.insert(*pair) {
            println!("WRONG {}\n{puzzle}\n{}\n", name(*pair), why.chars().take(3500).collect::<String>());
        }
    }
    let of = |is: &dyn Fn(&Count) -> bool| all.values().filter(|count| is(count)).count();
    println!("{} of {} pairs looked at", all.len(), pairs.len());
    println!("  one changed what came of the other: {}", of(&|c| c.together > 0));
    println!("  only each by itself: {}", of(&|c| c.together == 0 && c.both > 0));
    let seen = |c: &Count| c.together + c.both + c.wrong > 0;
    println!("  always refused: {}", of(&|c| c.taken == 0 && c.wrong == 0 && !c.refused.is_empty()));
    println!("  NOT SHOWN: {}", of(&|c| !seen(c) && (c.taken > 0 || c.refused.is_empty())));
    let sum = |of: &dyn Fn(&Count) -> usize| all.values().map(of).sum::<usize>();
    println!(
        "RESULT {} the same, {} not read, {} wrong in {} pairs",
        sum(&|c| c.together + c.both),
        sum(&|c| c.unread),
        wrong.len(),
        of(&|c| c.wrong > 0)
    );
}
