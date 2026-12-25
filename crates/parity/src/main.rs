//! `cargo run --release -p duelyst-parity`                   replay every recorded game
//! `cargo run --release -p duelyst-parity -- minions costs`  only those files, or any path that ends in .jsonl
//! `cargo run --release -p duelyst-parity -- --show minions 12 3`
//!     print everything a comparison looks at for one command of one game
//!
//! `cargo run --release -p duelyst-parity -- --bench themes`
//!     time the kernel on one core, without watching what it does
//!
//! `cargo run --release -p duelyst-parity -- --played some-file.jsonl`
//!     count how often each card was played from hand
//!
//! Needs the cards: `npm run export-cards` first.

use duelyst_kernel::Engine;
use duelyst_kernel::types::{Command, PositionSetup};
use duelyst_parity::{Difference, Recording, play, replay};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;
use std::{env, fs, process};

const FOLDER: &str = "packages/parity/recorded";
const SHOWN: usize = 20;

fn games_in(name: &str) -> Vec<Recording> {
    let path = if name.ends_with(".jsonl") { PathBuf::from(name) } else { PathBuf::from(FOLDER).join(format!("{name}.jsonl")) };
    let text = fs::read_to_string(&path).unwrap_or_else(|why| fail(&format!("{}: {why}", path.display())));
    let games = text.lines().filter(|line| !line.is_empty()).enumerate();
    games.map(|(i, line)| serde_json::from_str(line).unwrap_or_else(|why| fail(&format!("{name}, line {}: {why}", i + 1)))).collect()
}
fn fail(why: &str) -> ! {
    eprintln!("{why}");
    process::exit(1)
}
fn engine() -> Engine {
    let path = env::var("CARDS").unwrap_or_else(|_| "out/cards.json".into());
    let cards = fs::read_to_string(&path).unwrap_or_else(|why| fail(&format!("{path}: {why}. `npm run export-cards` makes it.")));
    Engine::from_json(&cards).unwrap_or_else(|why| fail(&format!("{path}: {why}")))
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let [flag, name, line, command] = &args[..]
        && flag == "--show"
    {
        let number = |text: &str| text.parse::<usize>().unwrap_or_else(|_| fail("--show wants a file, a line and a command"));
        return show(&games_in(name)[number(line) - 1], number(command));
    }
    if let [flag, names @ ..] = &args[..]
        && flag == "--played"
    {
        return played(names);
    }
    let is_timing = args.first().is_some_and(|flag| flag == "--bench");
    let mut names: Vec<String> = args.into_iter().filter(|arg| arg != "--bench").collect();
    if names.is_empty() {
        let files = fs::read_dir(FOLDER).unwrap_or_else(|why| fail(&format!("{FOLDER}: {why}")));
        names = files.filter_map(|file| Some(file.ok()?.file_name().to_str()?.strip_suffix(".jsonl")?.to_string())).collect();
        names.sort_unstable();
    }
    if is_timing { bench(&names) } else { compare(&names) }
}

/// How often each card was played from hand, to see what a set of games really tests.
fn played(names: &[String]) {
    let mut engine = engine();
    let usual = engine.context.rules.starting_mana;
    let mut times: BTreeMap<u32, usize> = BTreeMap::new();
    for game in names.iter().flat_map(|name| games_in(name)) {
        engine.context.rules.starting_mana = game.starting_mana.unwrap_or(usual);
        let mut state = engine.create_game(game.decks.as_ref().unwrap_or_else(|| fail("no decks")), game.seed, None).unwrap_or_else(|why| fail(&why));
        for command in &game.commands {
            if let Command::Play { hand, .. } = command
                && let Some(card) = state.player(state.current).hand[*hand]
            {
                *times.entry(state.card(card).id).or_default() += 1;
            }
            state = engine.step(&state, command, None).unwrap_or_else(|why| fail(why)).0;
        }
    }
    for (id, count) in times {
        println!("{id} {count}");
    }
}

fn bench(names: &[String]) {
    let mut engine = engine();
    let usual = engine.context.rules.starting_mana;
    let (mut listing, mut stepping) = (Vec::new(), Vec::new());
    let time = |times: &mut Vec<f64>, since: Instant| times.push(since.elapsed().as_secs_f64() * 1e6);
    for game in names.iter().flat_map(|name| games_in(name)) {
        engine.context.rules.starting_mana = game.starting_mana.unwrap_or(usual);
        let started = match &game.position {
            Some(position) => engine.create_position(&PositionSetup { seed: game.seed, ..position.clone() }, None),
            None => engine.create_game(game.decks.as_ref().unwrap_or_else(|| fail("no decks")), game.seed, None),
        };
        let mut state = started.unwrap_or_else(|why| fail(&why));
        for command in &game.commands {
            let since = Instant::now();
            black_box(engine.legal_commands(&state));
            time(&mut listing, since);
            let since = Instant::now();
            let next = engine.step(&state, command, None).unwrap_or_else(|why| fail(why)).0;
            time(&mut stepping, since);
            state = next;
        }
    }
    println!("{} commands. Microseconds each:", stepping.len());
    for (what, times) in [("legal_commands", &mut listing), ("step", &mut stepping)] {
        times.sort_unstable_by(f64::total_cmp);
        let at = |part: f64| times[(part * (times.len() - 1) as f64) as usize];
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        println!("  {what:14} mean {mean:.1}   median {:.1}   99th percentile {:.1}", at(0.5), at(0.99));
    }
}

fn show(game: &Recording, command: usize) {
    let mut at = 0;
    let played = play(&mut engine(), game, |seen| {
        if at == command {
            println!("{seen}");
        }
        at += 1;
        at <= command
    });
    if let Err(why) = played {
        fail(&why);
    }
}

fn compare(names: &[String]) {
    let games: Vec<(String, Recording)> = names
        .iter()
        .flat_map(|name| games_in(name).into_iter().enumerate().map(move |(i, game)| (format!("{name}, line {}", i + 1), game)))
        .collect();
    let found = replay(engine, &games);
    if found.is_empty() {
        let commands: usize = games.iter().map(|(_, game)| game.commands.len()).sum();
        println!("{} recorded games are the same, with {commands} commands", games.len());
        return;
    }
    eprintln!("{} of {} recorded games differ:", found.len(), games.len());
    for Difference { command, game, why } in found.iter().take(SHOWN) {
        eprintln!("  {game}, at command {command}: {why}");
    }
    process::exit(1);
}
