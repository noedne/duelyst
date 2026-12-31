//! Every check that there is for a new card, at once: `cargo run --release -p duelyst-logic --example card <1|2> <id> [<id>...]`,
//! with the cards of the original game or those of Duelyst II.
//!
//! First it shows what the engine lets the card be played on, also if the model doesn't take it yet. `--look` does only that, which is
//! for before a rule is written. A choice that needs something special, such as an Egg, isn't shown. After that each check gets `--seconds=` (50) and starts from `--seed=` (1), and all of them run side by side.
//!
//! FAIL is a mistake, a crash or a check that compared nothing. LOOK is something that may be meant, such as a place where the card is
//! refused. Neither says anything about planted mistakes, or about cards that aren't taken any more: see CLAUDE.md.

use duelyst_kernel::Engine;
use duelyst_kernel::types::{Command, GameState, Kind};
use duelyst_logic::cpsat::{Preparation, Settings, solve};
use duelyst_logic::model::Model;
use duelyst_solver::{Puzzle, use_challenge_rules};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::process::{self, Command as Process};

/// How a check is called, what it is for, and its share of the threads.
const CHECKS: [(&str, &str, usize); 5] = [
    ("card", "taken, and tested often enough", 3),
    ("random", "random positions", 3),
    ("lines", "long lines and known wins", 3),
    ("pairs", "with each other card", 6),
    ("phases", "the order of deaths", 4),
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Verdict {
    Pass,
    Look,
    Fail,
}

/// Who is on a tile, in words.
fn who(state: &GameState, at: duelyst_kernel::types::Position) -> &'static str {
    let there = state.board_cards().find(|(_, card)| card.kind == Kind::Unit && card.at == at);
    match there.map(|(_, card)| (card.owner == Some(state.current), card.general)) {
        None => "a free tile",
        Some((true, true)) => "our General",
        Some((true, false)) => "our minion",
        Some((false, true)) => "the enemy General",
        Some((false, false)) => "an enemy minion",
    }
}
/// Everybody close together, some of them hurt or weak, and an artifact on each General.
fn small(second: bool, id: u32, weak: u32) -> Value {
    let (generals, plain, artifact) = if second { ([60, 161], 392, 30102) } else { ([1, 101], 10012, 30004) };
    let player = |place: usize, x: i32| json!({"general": generals[place], "at": {"x": x, "y": 2}, "health": 15, "maxHealth": 25, "mana": 9, "artifacts": [{"id": artifact, "durability": 3}]});
    let (mut me, enemy) = (player(0, 3), player(1, 5));
    me["hand"] = json!([id]);
    let unit = |id: u32, player: u8, x: i32, y: i32| json!({"id": id, "player": player, "at": {"x": x, "y": y}});
    let mut board = vec![unit(plain, 1, 3, 3), unit(plain, 2, 4, 2), unit(weak, 2, 5, 3), unit(weak, 1, 4, 1)];
    board[1]["health"] = json!(1);
    board[3]["health"] = json!(1);
    json!({"name": "small", "position": {"players": [me, enemy], "board": board}})
}
/// What each choice can be, one after the other.
fn choices(engine: &Engine, state: &GameState, place: usize, all: &mut Vec<BTreeSet<&'static str>>) {
    // What comes next can depend on the very tile. After that one of each kind has to do, or there would be too many.
    const EVERY: usize = 2;
    const MOST: usize = 4;
    for command in engine.legal_commands(state) {
        let at = match command {
            Command::Play { at, .. } if place == 0 => at,
            Command::Followup { at } if place > 0 => at,
            _ => continue,
        };
        if all.len() <= place {
            all.push(BTreeSet::new());
        }
        let is_new = all[place].insert(who(state, at));
        if (is_new || place < EVERY) && place < MOST {
            choices(engine, &engine.step_legal(state, &command, None).0, place + 1, all);
        }
    }
}
fn look(engine: &Engine, list: &Value, second: bool, id: u32) {
    let card = list["cards"].as_array().unwrap().iter().find(|card| card["id"] == id);
    println!("{}", card.unwrap_or_else(|| fail(format!("no card {id}"))));
    if engine.context.definition(id).kind == Kind::Tile {
        return println!("  a tile, which isn't played");
    }
    // Some cards are only for units with little attack.
    let is_plain = |card: &&Value| ["abilities", "followUp"].iter().all(|field| card[field].as_array().map_or(card[field].is_null(), Vec::is_empty));
    let weak = list["cards"].as_array().unwrap().iter().filter(|card| card["general"] != true && !card["atk"].is_null()).filter(is_plain);
    let weak = weak.filter(|card| card["atk"] == 1 || card["atk"] == 2).min_by_key(|card| card["id"].as_u64()).expect("a weak unit");
    let weak = weak["id"].as_u64().unwrap() as u32;
    let puzzle: Puzzle = serde_json::from_value(small(second, id, weak)).unwrap();
    let state = engine.create_position(&puzzle.position, None).unwrap_or_else(|why| fail(why));
    let mut all = Vec::new();
    choices(engine, &state, 0, &mut all);
    if all.is_empty() {
        println!("  can't be played in a small position with nothing special in it");
    }
    for (place, on) in all.iter().enumerate() {
        println!("  choice {}: {}", place + 1, on.iter().copied().collect::<Vec<_>>().join(", "));
    }
}

fn fail(why: impl std::fmt::Display) -> ! {
    eprintln!("{why}");
    process::exit(2)
}

/// The number before a word.
fn before(text: &str, word: &str) -> Option<usize> {
    text.lines().rev().find_map(|line| line[..line.find(word)?].split_whitespace().next_back()?.parse().ok())
}

/// What the output of a check comes to. Whatever isn't understood is a failure.
fn judge(check: &str, output: &str, is_ok: bool) -> (Verdict, String) {
    let result = output.lines().rev().find(|line| line.starts_with("RESULT")).unwrap_or("no result").trim_start_matches("RESULT ").to_string();
    let bad = |why: &str| (Verdict::Fail, format!("{why}: {result}"));
    if result == "no result" {
        let why = output.lines().rev().find(|line| line.contains("panicked") || !line.trim().is_empty()).unwrap_or("it said nothing");
        return (Verdict::Fail, format!("no result: {why}"));
    }
    match check {
        "card" => {
            // Everything but the last line of each card is what was found.
            let doubt = |word: &str| output.lines().any(|line| line.contains(word));
            let same = before(output, " places on random lines are the same").unwrap_or(0);
            if doubt("DIFFERENT") {
                return bad("different");
            }
            let refused: Vec<&str> =
                output.lines().filter(|line| line.contains(": REFUSED") || line.contains("HARDLY TESTED")).map(str::trim).collect();
            if same == 0 {
                return (Verdict::Fail, format!("never compared; {}", refused.join("; ")));
            }
            let text = format!("{same} places the same");
            match (is_ok, &refused[..]) {
                (true, []) => (Verdict::Pass, text),
                (_, []) => bad("it isn't good"),
                _ => (Verdict::Look, format!("{text}; {}", refused.join("; "))),
            }
        }
        "random" | "lines" => {
            let word = if check == "random" { " places on their lines" } else { " of them given to the model" };
            let Some(count) = before(output, word) else { return bad("not understood") };
            match () {
                () if !is_ok || !result.starts_with("0 differences") => bad("different"),
                () if count == 0 => bad("never compared"),
                () => (Verdict::Pass, format!("0 differences, {count} {}", if check == "random" { "places" } else { "lines" })),
            }
        }
        "pairs" | "phases" => {
            let (same, wrong) = if check == "pairs" { (" the same,", " wrong in") } else { (" positions the same,", " different,") };
            let (Some(same), Some(wrong)) = (before(&result, same), before(&result, wrong)) else { return bad("not understood") };
            match () {
                () if !is_ok || wrong > 0 => bad("different"),
                // Those are counted as refused by the check itself, so it is not a crash.
                () if same == 0 && check == "phases" => (Verdict::Look, format!("nothing to compare: {result}")),
                () if same == 0 => bad("never compared"),
                () => (Verdict::Pass, result),
            }
        }
        _ => bad("no such check"),
    }
}

fn main() {
    let (options, words): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|word| word.starts_with("--"));
    let (mut seconds, mut seed, mut only_look) = (50_u64, 1_u64, false);
    for option in &options {
        let number = |text: &str| text.parse().unwrap_or_else(|_| fail(format!("{option} isn't a number")));
        match option.split_once('=') {
            Some(("--seconds", text)) => seconds = number(text),
            Some(("--seed", text)) => seed = number(text),
            None if option == "--look" => only_look = true,
            _ => fail(format!("{option} isn't an option")),
        }
    }
    let usage = "card <1|2> <id> [<id>...] [--look] [--seconds=50] [--seed=1]";
    let Some((game, ids)) = words.split_first().filter(|(game, ids)| ["1", "2"].contains(&game.as_str()) && !ids.is_empty()) else { fail(usage) };
    let ids: Vec<u32> = ids.iter().map(|id| id.parse().unwrap_or_else(|_| fail(usage))).collect();
    let file = if game == "2" { "out/duelyst2.json" } else { "out/cards.json" };
    let text = std::fs::read_to_string(file).unwrap_or_else(|why| fail(format!("{file}: {why}")));
    let list: Value = serde_json::from_str(&text).unwrap_or_else(|why| fail(why));
    let mut engine = Engine::from_json(&text).unwrap_or_else(|why| fail(why));
    use_challenge_rules(&mut engine);
    ids.iter().for_each(|&id| look(&engine, &list, game == "2", id));
    if only_look {
        return;
    }
    // Without OR-Tools every check would fail, as if the card were wrong.
    let settings = Settings { seconds: 1.0, threads: 1, seed: 1, log: false, all: false, preparation: Preparation::Usual };
    if let Err(why) = solve(&Model::default().bytes(), settings) {
        fail(why);
    }
    // The others are programs of their own, and nothing else sees to it that they are of the code as it is now.
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let built = Process::new(cargo).args(["build", "--release", "--quiet", "-p", "duelyst-logic", "--bins", "--examples"]).status();
    if !built.is_ok_and(|status| status.success()) {
        fail("the checks can't be built");
    }
    let here = std::env::current_exe().unwrap_or_else(|why| fail(why)).parent().unwrap().to_path_buf();
    let cores = std::thread::available_parallelism().map_or(4, usize::from);
    let shares: usize = CHECKS.iter().map(|check| check.2).sum();
    let mut worst = Verdict::Pass;
    for id in ids {
        println!("\n{id} {}", engine.context.definition(id).name);
        let is_tile = engine.context.definition(id).kind == Kind::Tile;
        let run = |&(check, about, share): &(&'static str, &'static str, usize)| {
            let path = format!("target/card-{game}-{id}-{check}.txt");
            if is_tile && ["pairs", "phases"].contains(&check) {
                let text = "it doesn't look at tiles".to_string();
                std::fs::write(&path, &text).unwrap_or_else(|why| fail(format!("{path}: {why}")));
                return (check, about, path, Verdict::Look, text);
            }
            let threads = (cores * share / shares).max(1).to_string();
            let [id, seconds, seed] = [u64::from(id), seconds, seed].map(|number| number.to_string());
            let options = [format!("--seconds={seconds}"), format!("--threads={threads}"), format!("--seed={seed}")];
            let mut process = Process::new(match check {
                "pairs" | "phases" => here.join(check),
                _ => here.parent().unwrap().join("logic"),
            });
            match check {
                "card" => process.args(["card", file, &id]).args(options),
                "pairs" => process.args([game, &seconds, &seed, &threads, &id]),
                "phases" => process.args(["cards", game, &seconds, &seed, &threads, &id]),
                _ => process.args([check, file, &format!("--with={id}")]).args(options),
            };
            let done = process.output().unwrap_or_else(|why| fail(format!("{check}: {why}")));
            let output = format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
            std::fs::write(&path, &output).unwrap_or_else(|why| fail(format!("{path}: {why}")));
            let (verdict, text) = judge(check, &output, done.status.success());
            (check, about, path, verdict, text)
        };
        let results: Vec<_> = std::thread::scope(|scope| {
            let each: Vec<_> = CHECKS.iter().map(|check| scope.spawn(move || run(check))).collect();
            each.into_iter().map(|one| one.join().unwrap()).collect()
        });
        for (check, about, path, verdict, text) in results {
            let word = format!("{verdict:?}").to_uppercase();
            println!("  {word} {check} ({about}): {}", text.chars().take(600).collect::<String>());
            if verdict != Verdict::Pass {
                println!("       {path}");
            }
            worst = worst.max(verdict);
        }
    }
    println!("RESULT {}", format!("{worst:?}").to_uppercase());
    if worst == Verdict::Fail {
        process::exit(1);
    }
}
