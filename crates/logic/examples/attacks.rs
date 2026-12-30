//! Compares pairs of abilities that change attacks with the engine, also on one unit where no card has both yet. Pairs that
//! `check_mixtures` refuses are only counted; let it accept one to see what is wrong with it:
//! `cargo run --release -p duelyst-logic --example attacks <1|2> <seconds> <seed> <threads> [<part of a pair's name>]`
//! A pair is on one unit ("same"), on two of ours ("apart"), on our General by two artifacts, or given by a card in hand.

use duelyst_kernel::Engine;
use duelyst_logic::compare::random_lines;
use duelyst_logic::coverage::Measure;
use duelyst_logic::play::{Order, Outcome, orders, outcome_of};
use duelyst_logic::position::{Position, TILES, Tile, xy};
use duelyst_logic::random::{Random, smaller};
use duelyst_solver::{Puzzle, use_challenge_rules};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

const FIRST: usize = 900_000;
fn abilities(game: &str) -> Vec<(&'static str, Value)> {
    let two = game == "2";
    let grows = json!({"type": "ModifierMyAttackWatchBuffSelf", "gives": [{"type": "Modifier", "buffs": {"atk": 1, "maxHP": 1}}]});
    let double =
        if two { json!({"type": "ModifierDoubleDamageToMinions", "duelyst2": true}) } else { json!({"type": "ModifierDoubleDamageToMinions"}) };
    let mut all = vec![
        ("backstab", json!({"type": "ModifierBackstab", "backstabBonus": 2})),
        ("frenzy", json!({"type": "ModifierFrenzy"})),
        ("blast", json!({"type": "ModifierBlastAttackStrong"})),
        ("double", double),
        ("ranged", json!({"type": "ModifierRanged", "buffs": {"reach": 13}})),
        ("deadly", json!({"type": "ModifierDealDamageWatchKillTarget"})),
        ("grows", grows),
    ];
    if two {
        all.push(("trample", json!({"type": "ModifierDealDamageWhileAttackingWatchTrampleGeneral"})));
        all.push(("joined", json!({"type": "ModifierMyAttackWatchDamageJoinedEnemiesAndSwapPositions"})));
    } else {
        all.push(("hushes", json!({"type": "ModifierDispelOnAttack"})));
    }
    all
}
/// The card with abilities a and b. With b = a it has one, and card 0 has none.
fn id(a: usize, b: usize) -> usize {
    FIRST + 1 + a.min(b) * 20 + a.max(b)
}
fn with_cards(game: &str, abilities: &[(&str, Value)]) -> String {
    let mut all: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("out/{}.json", if game == "2" { "duelyst2" } else { "cards" })).unwrap()).unwrap();
    let cards = all["cards"].as_array_mut().unwrap();
    let mut add = |id: usize, name: String, has: Vec<Value>| {
        cards.push(json!({"id": id, "name": name, "cost": 2, "atk": 2, "hp": 4, "speed": 2, "reach": 1, "abilities": has}));
    };
    add(FIRST, "plain".into(), vec![]);
    for a in 0..abilities.len() {
        add(id(a, a), abilities[a].0.into(), vec![abilities[a].1.clone()]);
        for b in a + 1..abilities.len() {
            add(id(a, b), format!("{}+{}", abilities[a].0, abilities[b].0), vec![abilities[a].1.clone(), abilities[b].1.clone()]);
        }
    }
    all.to_string()
}

#[derive(Default, Clone)]
struct Count {
    same: usize,
    wrong: usize,
    /// Attacks where both matter.
    both: usize,
    played: usize,
}

fn start_of(engine: &Engine, puzzle: &Value) -> Option<duelyst_kernel::types::GameState> {
    let puzzle: Puzzle = serde_json::from_value(puzzle.clone()).ok()?;
    engine.create_position(&puzzle.position, None).ok()
}
/// What comes of each attack, whatever the attackers are called.
fn attacks(engine: &Engine, puzzle: &Value, from: &[Tile]) -> BTreeMap<(Tile, Tile), String> {
    let Some(start) = start_of(engine, puzzle) else { return BTreeMap::new() };
    let Ok(all) = orders(engine, &start, false) else { return BTreeMap::new() };
    let mut found = BTreeMap::new();
    for (order, states) in all {
        let Order::Attack(a, b) = order else { continue };
        if !from.contains(&a) {
            continue;
        }
        let mut seen = BTreeSet::new();
        for state in &states {
            seen.insert(match outcome_of(engine, state) {
                Ok(Outcome::Goes(seen)) => {
                    let units: Vec<_> = seen.units.iter().map(|u| (u.at, u.mine, u.atk, u.hp, u.max_hp)).collect();
                    format!("{units:?} {:?} {:?}", seen.durability, seen.theirs)
                }
                other => format!("{other:?}"),
            });
        }
        found.insert((a, b), format!("{seen:?}"));
    }
    found
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let game = words[0].as_str();
    let (seconds, seed, threads): (u64, u64, u64) = (words[1].parse().unwrap(), words[2].parse().unwrap(), words[3].parse().unwrap());
    let only = words.get(4).cloned().unwrap_or_default();
    let abilities = abilities(game);
    let mut engine = Engine::from_json(&with_cards(game, &abilities)).unwrap();
    use_challenge_rules(&mut engine);
    let count = abilities.len();
    let name = |a: usize| abilities[a].0;
    // Backstab, Blast, healing for a kill, less attack.
    let artifacts: &[(&str, u32)] = if game == "2" {
        &[("Mask of Shadows", 30104), ("Wildfire Ankh", 30108), ("Spectral Blade", 30112), ("Hexblade", 30109), ("Coldbiter", 30117)]
    } else {
        &[("Mask of Shadows", 30007), ("Ankh", 30008), ("Spectral Blade", 30014), ("Hexblade", 30011), ("Frostbiter", 30016)]
    };
    let cards: &[(&str, u32)] = if game == "2" {
        &[("Syzygy", 20441), ("Divine Bond", 20416), ("Assassination Protocol", 20429), ("Boundless Courage", 20498)]
    } else {
        &[("Psionic Strike", 20179), ("Divine Bond", 20068), ("Elemental Fury", 20137)]
    };
    let mut cells: Vec<(String, usize, usize, u8)> = Vec::new();
    for a in 0..count {
        for b in a + 1..count {
            cells.push((format!("same {} + {}", name(a), name(b)), a, b, 0));
            cells.push((format!("apart {} + {}", name(a), name(b)), a, b, 1));
        }
        for (n, (card, _)) in cards.iter().enumerate() {
            cells.push((format!("given {} + {card}", name(a)), a, n, 2));
        }
    }
    for a in 0..artifacts.len() {
        for b in a + 1..artifacts.len() {
            cells.push((format!("general {} + {}", artifacts[a].0, artifacts[b].0), a, b, 3));
        }
        for b in 0..count {
            cells.push((format!("worn {} beside {}", artifacts[a].0, name(b)), a, b, 4));
        }
    }
    cells.retain(|cell| cell.0.contains(&only));
    let general = |random: &mut Random, id: u32, at: Value| json!({"general": id, "at": at, "health": ([2, 4, 8, 20][random.below(4)]), "maxHealth": 25, "mana": 9});
    let make = |random: &mut Random, &(_, a, b, how): &(String, usize, usize, u8)| -> (Value, Vec<Tile>) {
        let (x, y) = (1 + random.below(6) as i32, 1 + random.below(3) as i32);
        let mut near: Vec<Tile> = (0..TILES).filter(|&t| (0..4).contains(&(xy(t).0 - x + 1)) && (0..3).contains(&(xy(t).1 - y + 1))).collect();
        let place = |t: Tile| json!({"x": xy(t).0, "y": xy(t).1});
        let mut free = |random: &mut Random| near.swap_remove(random.below(near.len()));
        let (g, h) = (free(random), free(random));
        let (me_id, them_id) = if game == "2" { (60, 161) } else { (1, 101) };
        let mut me = general(random, me_id, place(g));
        let mut enemy = general(random, them_id, place(h));
        // Each hit wears it down.
        if random.below(3) == 0 {
            enemy["artifacts"] = json!([{"id": artifacts[2].1, "durability": 1 + random.below(3)}]);
        }
        let mut board = Vec::new();
        let mut ours = Vec::new();
        let mut unit = |random: &mut Random, id: usize, player: u8, ours: &mut Vec<Tile>| {
            let t = free(random);
            let more = random.below(4);
            let mut unit = json!({"id": id, "player": player, "at": place(t), "health": 1 + random.below(4 + more)});
            if more > 0 || random.below(2) == 0 {
                unit["buffs"] = json!({"atk": random.below(3), "health": more});
            }
            if player == 1 {
                ours.push(t);
            }
            board.push(unit);
        };
        match how {
            0 => unit(random, id(a, b), 1, &mut ours),
            1 => {
                unit(random, id(a, a), 1, &mut ours);
                unit(random, id(b, b), 1, &mut ours);
            }
            2 => {
                unit(random, id(a, a), 1, &mut ours);
                me["hand"] = json!([cards[b].1]);
                // Each of the three choices of Syzygy is another ally, and only the last gets Blast.
                if cards[b].0 == "Syzygy" {
                    unit(random, FIRST, 1, &mut ours);
                    unit(random, FIRST, 1, &mut ours);
                }
            }
            3 => {
                me["artifacts"] =
                    json!([{"id": artifacts[a].1, "durability": 1 + random.below(3)}, {"id": artifacts[b].1, "durability": 1 + random.below(3)}]);
                ours.push(g);
            }
            _ => {
                unit(random, id(b, b), 1, &mut ours);
                me["artifacts"] = json!([{"id": artifacts[a].1, "durability": 1 + random.below(3)}]);
                ours.push(g);
            }
        }
        for _ in 0..2 + random.below(3) {
            // Whoever is struck can have something to answer with.
            let id = if random.below(3) == 0 {
                let n = random.below(count);
                id(n, n)
            } else {
                FIRST
            };
            unit(random, id, 2, &mut ours);
        }
        // From behind, which chance seldom does: the attacker one tile to the right of an enemy, with health enough to live.
        if how == 0 && board[0]["id"].as_u64() < Some(id(1, 1) as u64) && random.below(2) == 0 {
            let first = board.iter().position(|unit| unit["player"] == 2).expect("an enemy");
            let (x, y) = (board[first]["at"]["x"].as_i64().unwrap() + 1, board[first]["at"]["y"].as_i64().unwrap());
            let here = json!({"x": x, "y": y});
            if x < 9 && me["at"] != here && enemy["at"] != here && board.iter().all(|unit| unit["at"] != here) {
                board[0]["at"] = here;
                board[0]["buffs"] = json!({"atk": random.below(2), "health": 5});
                board[0]["health"] = json!(6 + random.below(4));
                ours[0] = duelyst_logic::position::tile(x as i32, y as i32).unwrap();
            }
        }
        (json!({"name": "random", "position": {"players": [me, enemy], "board": board}}), ours)
    };
    let began = Instant::now();
    let engine = &engine;
    let (cells, make) = (&cells, &make);
    let lane = |lane: u64| {
        let mut found: BTreeMap<String, Count> = BTreeMap::new();
        let (mut wrong, mut unread) = (Vec::new(), BTreeMap::<String, usize>::new());
        let mut n = seed * 100_000_000 + lane * 1_000_000;
        while began.elapsed().as_secs() < seconds {
            n += 1;
            let cell = &cells[(n as usize) % cells.len()];
            let (_, a, b, how) = *cell;
            let mut random = Random::new(n);
            let (puzzle, ours) = make(&mut random, cell);
            let Some(start) = start_of(engine, &puzzle) else {
                *unread.entry("the engine refuses the start".into()).or_default() += 1;
                continue;
            };
            if let Err(why) = Position::read(engine, &start) {
                *unread.entry(why).or_default() += 1;
                continue;
            }
            let entry = found.entry(cell.0.clone()).or_default();
            // The same position with one ability or artifact less.
            let without = |second: bool| {
                let mut other = puzzle.clone();
                let board = &mut other["position"]["board"];
                match how {
                    0 => board[0]["id"] = json!(if second { id(a, a) } else { id(b, b) }),
                    1 => board[usize::from(second)]["id"] = json!(FIRST),
                    2 => board[0]["id"] = json!(FIRST),
                    3 => {
                        other["position"]["players"][0]["artifacts"].as_array_mut().unwrap().remove(usize::from(second));
                    }
                    _ if second => board[0]["id"] = json!(FIRST),
                    _ => other["position"]["players"][0]["artifacts"] = json!([]),
                }
                attacks(engine, &other, &ours)
            };
            let (all, one, other) = (attacks(engine, &puzzle, &ours), without(false), without(true));
            let differs = |by: &BTreeMap<(Tile, Tile), String>, order: &(Tile, Tile), what: &String| by.get(order) != Some(what);
            entry.both += if matches!(how, 0 | 3) {
                all.iter().filter(|(order, what)| differs(&one, order, what) && differs(&other, order, what)).count()
            } else {
                let count = |by| all.iter().filter(|(order, what)| differs(by, order, what)).count();
                count(&one).min(count(&other))
            };
            // The card on that unit already, as lines seldom do that and then attack.
            let mut start = start;
            if how == 2 && random.below(2) == 0 {
                let played = orders(engine, &start, false)
                    .unwrap()
                    .into_iter()
                    .find(|(order, _)| matches!(order, Order::Play(card, tiles) if *card == cards[b].1 && tiles.last() == Some(&ours[0])));
                if let Some((_, states)) = played
                    && Position::read(engine, &states[0]).is_ok()
                {
                    entry.played += 1;
                    start = states[0].clone();
                }
            }
            let compare = || random_lines(engine, &start, n, Duration::from_secs(60), 3, Measure::Nothing);
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(compare)).unwrap_or_else(|_| Err("it panicked".into())) {
                Ok(tally) if tally.wrong.is_empty() => entry.same += 1,
                Ok(tally) => {
                    entry.wrong += 1;
                    wrong.push((cell.0.clone(), puzzle, tally.wrong.join("\n")));
                }
                Err(why) => {
                    entry.wrong += 1;
                    wrong.push((cell.0.clone(), puzzle, why));
                }
            }
        }
        (found, wrong, unread)
    };
    let results: Vec<_> = std::thread::scope(|scope| {
        let lanes: Vec<_> = (0..threads).map(|n| scope.spawn(move || lane(n))).collect();
        lanes.into_iter().map(|lane| lane.join().unwrap()).collect()
    });
    let (mut found, mut wrong, mut unread) = (BTreeMap::<String, Count>::new(), Vec::new(), BTreeMap::<String, usize>::new());
    for (a, b, c) in results {
        for (name, count) in a {
            let all = found.entry(name).or_default();
            (all.same, all.wrong, all.both, all.played) =
                (all.same + count.same, all.wrong + count.wrong, all.both + count.both, all.played + count.played);
        }
        wrong.extend(b);
        c.into_iter().for_each(|(why, count)| *unread.entry(why).or_default() += count);
    }
    println!("not read: {unread:?}");
    let mut shown = BTreeSet::new();
    for (name, puzzle, why) in &wrong {
        if shown.len() < 40 && shown.insert(name) {
            let (puzzle, why) = smaller(engine, puzzle.clone(), why.clone());
            println!("WRONG {name}\n{puzzle}\n{}\n", why.chars().take(1800).collect::<String>());
        }
    }
    println!("{:52} {:>6} {:>6} {:>6} {:>6}", "pair", "same", "wrong", "both", "played");
    for (name, Count { same, wrong, both, played }) in &found {
        println!("{name:52} {same:6} {wrong:6} {both:6} {played:6}");
    }
    println!("RESULT {} the same, {} wrong", found.values().map(|count| count.same).sum::<usize>(), wrong.len());
}
