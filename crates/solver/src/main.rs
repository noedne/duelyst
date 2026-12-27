//! `npm run solve`                     the puzzles of the benchmark, 20 seconds each
//! `npm run solve -- Magmar 60`        those with this in their name, a minute each
//! `npm run solve -- my-puzzle.json`   a position in a file
//! `npm run solve -- Magmar 2 --moves` whether there is a win after each first command, 2 seconds each
//! `npm run solve -- Magmar 20 --duelyst2`   Duelyst II's, or a position in a file with its cards
//!
//! Tries several ways at once, each on its own core, and stops at the first answer. Only the search can prove that there is no win.
//! Needs the cards, which `npm run solve` exports first.

use duelyst_kernel::Engine;
use duelyst_kernel::types::Command;
use duelyst_solver::{
    Limits, Novel, Plan, Practice, Puzzle, STYLES, Solution, Solver, Verdict, benchmark, challenge_engine, explore, practise, read_puzzles, solve,
    wait_for,
};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use std::{env, fs, process, thread};

const PUZZLES: [&str; 3] = ["packages/parity/puzzles.json", "packages/parity/unsolved-puzzles.json", "packages/parity/changed-puzzles.json"];
/// With `--duelyst2`.
const SECOND: [&str; 3] = ["packages/duelyst2/puzzles.json", "packages/duelyst2/unsolved-puzzles.json", "packages/duelyst2/changed-puzzles.json"];

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    process::exit(1)
}
fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|why| fail(&format!("{path}: {why}")))
}

enum Way {
    /// By its place in `STYLES`.
    Search(usize),
    /// From a seed.
    Practise(u32),
    /// From a seed, though that hardly matters.
    Explore(u32),
}
/// They are good at different puzzles, and practice from another seed wins others again. The first few matter most.
const WAYS: [Way; 8] =
    [Way::Search(0), Way::Practise(1), Way::Practise(2), Way::Practise(3), Way::Search(1), Way::Practise(4), Way::Explore(1), Way::Practise(5)];

/// The first answer of any way, or else that of the last to give up.
fn attempt(engine: &Engine, puzzle: &Puzzle, time: Duration) -> Result<Solution, String> {
    let ends_turn = puzzle.ends_turn;
    let start = engine.create_position(&puzzle.position, None)?;
    let (answered, checking) = (AtomicBool::new(false), AtomicUsize::new(0));
    let mut found: Vec<Solution> = thread::scope(|scope| {
        let cores = thread::available_parallelism().map_or(4, |n| n.get());
        let tries = WAYS.iter().take(cores.max(4)).map(|way| {
            let (start, answered, checking) = (&start, &answered, &checking);
            scope.spawn(move || {
                let mut watch = |_: &Command| answered.load(Ordering::Relaxed);
                let found = match *way {
                    Way::Search(style) => {
                        let mut watch = |command: &Command| {
                            wait_for(checking);
                            watch(command)
                        };
                        solve(engine, start, Limits { style: STYLES[style], time, ends_turn, watch: Some(&mut watch), ..Default::default() })
                    }
                    Way::Explore(seed) => explore(
                        engine,
                        start,
                        Novel { seed, time, ends_turn, checking: Some(checking), watch: Some(&mut watch), ..Default::default() },
                    ),
                    Way::Practise(seed) => practise(
                        engine,
                        start,
                        Practice { seed, time, ends_turn, cores, checking: Some(checking), watch: Some(&mut watch), ..Default::default() },
                    ),
                };
                answered.fetch_or(found.result != Verdict::Unknown, Ordering::Relaxed);
                found
            })
        });
        let tries: Vec<_> = tries.collect();
        tries.into_iter().map(|one| one.join().expect("a try that doesn't crash")).collect()
    });
    found.sort_by_key(|solution| (solution.result == Verdict::Unknown, !solution.unchecked, solution.took));
    Ok(found.swap_remove(0))
}

/// The steps up to the first that is random. What to do next then depends on how it goes.
fn show(mut plan: &Plan) {
    loop {
        match plan {
            Plan::Won => return,
            Plan::Then(command, next) => {
                println!("    {command:?}");
                plan = next;
            }
            Plan::Random(command, results) => {
                return println!("    {command:?}\n    then it depends on luck, with a way to win for each of {} results", results.len());
            }
        }
    }
}

/// What each first command leads to.
fn show_moves(engine: &Engine, puzzle: &Puzzle, time: Duration) -> Result<(), String> {
    let start = engine.create_position(&puzzle.position, None)?;
    let each = Solver::new(engine, start.current, Limits { time, ends_turn: puzzle.ends_turn, ..Default::default() }).solve_each(&start);
    let no_win = if puzzle.ends_turn { "don't" } else { "don't before the turn ends" };
    for (result, meaning) in [(Verdict::Win, "win"), (Verdict::None, no_win), (Verdict::Unknown, "had no answer in time")] {
        let commands: Vec<&Command> = each.iter().filter(|(_, solution)| solution.result == result).map(|(command, _)| command).collect();
        println!("  {} of {} first commands {meaning}", commands.len(), each.len());
        if result == Verdict::Win {
            commands.iter().for_each(|command| println!("    {command:?}"));
        }
    }
    Ok(())
}

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let wants_moves = args.iter().any(|arg| arg == "--moves");
    let is_second = args.iter().any(|arg| arg == "--duelyst2");
    args.retain(|arg| !arg.starts_with("--"));
    let name = args.first().map_or("", String::as_str);
    let seconds: f64 = args.get(1).map_or(Ok(20.0), |text| text.parse()).unwrap_or_else(|_| fail("Give a name or a file, then seconds"));
    let cards = read(if is_second { "out/duelyst2.json" } else { "out/cards.json" });
    let puzzles: Vec<Puzzle> = if Path::new(name).is_file() {
        // A position, or a puzzle with a name and all.
        let text = read(name);
        let is_puzzle = serde_json::from_str::<serde_json::Value>(&text).is_ok_and(|json| json.get("position").is_some());
        let puzzle = if is_puzzle {
            serde_json::from_str(&text)
        } else {
            let of = |position| Puzzle { name: name.into(), position, cards: Default::default(), ends_turn: false, solution: Vec::new() };
            serde_json::from_str(&text).map(of)
        };
        vec![puzzle.unwrap_or_else(|why| fail(&format!("{name}: {why}")))]
    } else {
        let files: Vec<String> = if is_second { &SECOND[..] } else { &PUZZLES }.iter().map(|path| read(path)).collect();
        let all = read_puzzles(&files.iter().map(String::as_str).collect::<Vec<_>>()).unwrap_or_else(|why| fail(&why));
        // The original of a changed one has to be asked for by its whole name.
        match all.iter().find(|puzzle| puzzle.name == name) {
            Some(puzzle) => vec![puzzle.clone()],
            None => benchmark(&all).into_iter().filter(|puzzle| puzzle.name.contains(name)).collect(),
        }
    };
    if puzzles.is_empty() {
        fail(&format!("No puzzle or file is called {name}"));
    }
    let mut won = 0;
    for puzzle in &puzzles {
        let name = &puzzle.name;
        let engine = challenge_engine(&cards, puzzle).unwrap_or_else(|why| fail(&format!("{name}: {why}")));
        if wants_moves {
            println!("{name}");
            show_moves(&engine, puzzle, Duration::from_secs_f64(seconds)).unwrap_or_else(|why| fail(&why));
            continue;
        }
        let Solution { result, plan, steps, positions, took, unchecked } =
            attempt(&engine, puzzle, Duration::from_secs_f64(seconds)).unwrap_or_else(|why| fail(&why));
        let answer = match result {
            Verdict::Win => "won",
            Verdict::None if puzzle.ends_turn => "there is no win that is certain",
            Verdict::None => "there is no win that is certain before the turn ends",
            Verdict::Unknown if unchecked => "no answer in time, but it was checking a line that may win",
            Verdict::Unknown => "no answer in time",
        };
        println!("{name}: {answer}, {:.2} s, {steps} commands tried, {positions} positions", took.as_secs_f64());
        won += usize::from(result == Verdict::Win);
        if let Some(plan) = plan.filter(|_| puzzles.len() < 5) {
            show(&plan);
        }
    }
    if puzzles.len() > 1 && !wants_moves {
        println!("{won} of {} won", puzzles.len());
    }
}
