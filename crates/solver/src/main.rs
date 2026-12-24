//! `npm run solve`                     the original's puzzles, 20 seconds each
//! `npm run solve -- Magmar 60`        those with this in their name, a minute each
//! `npm run solve -- my-puzzle.json`   a position in a file
//! `npm run solve -- Magmar 2 --moves` whether there is a win after each first command, 2 seconds each
//!
//! Tries several ways at once, each on its own core, and stops at the first answer. Only the search can prove that there is no win.
//! Needs the cards, which `npm run solve` exports first.

use duelyst_kernel::Engine;
use duelyst_kernel::types::{Command, PositionSetup};
use duelyst_solver::{Limits, Plan, Practice, STYLES, Solution, Solver, Verdict, practise, solve};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use std::{env, fs, process, thread};

const PUZZLES: &str = "packages/parity/puzzles.json";

#[derive(serde::Deserialize)]
struct Puzzle {
    name: String,
    position: PositionSetup,
}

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
}
/// They are good at different puzzles, and practice from another seed wins others again. The first few matter most.
const WAYS: [Way; 8] =
    [Way::Search(0), Way::Practise(1), Way::Practise(2), Way::Practise(3), Way::Search(1), Way::Practise(4), Way::Search(2), Way::Practise(5)];

/// The first answer of any way, or else that of the last to give up.
fn attempt(engine: &Engine, position: &PositionSetup, time: Duration) -> Result<Solution, String> {
    let start = engine.create_position(position, None)?;
    let answered = AtomicBool::new(false);
    let mut found: Vec<Solution> = thread::scope(|scope| {
        let cores = thread::available_parallelism().map_or(4, |n| n.get());
        let tries = WAYS.iter().take(cores.max(4)).map(|way| {
            let (start, answered) = (&start, &answered);
            scope.spawn(move || {
                let mut watch = |_: &Command| answered.load(Ordering::Relaxed);
                let found = match *way {
                    Way::Search(style) => solve(engine, start, Limits { style: STYLES[style], time, watch: Some(&mut watch), ..Default::default() }),
                    Way::Practise(seed) => practise(engine, start, Practice { seed, time, watch: Some(&mut watch), ..Default::default() }),
                };
                answered.fetch_or(found.result != Verdict::Unknown, Ordering::Relaxed);
                found
            })
        });
        let tries: Vec<_> = tries.collect();
        tries.into_iter().map(|one| one.join().expect("a try that doesn't crash")).collect()
    });
    found.sort_by_key(|solution| (solution.result == Verdict::Unknown, solution.took));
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
fn show_moves(engine: &Engine, position: &PositionSetup, time: Duration) -> Result<(), String> {
    let start = engine.create_position(position, None)?;
    let each = Solver::new(engine, start.current, Limits { time, ..Default::default() }).solve_each(&start);
    for (result, meaning) in [(Verdict::Win, "win"), (Verdict::None, "don't"), (Verdict::Unknown, "had no answer in time")] {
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
    args.retain(|arg| arg != "--moves");
    let name = args.first().map_or("", String::as_str);
    let seconds: f64 = args.get(1).map_or(Ok(20.0), |text| text.parse()).unwrap_or_else(|_| fail("Give a name or a file, then seconds"));
    let mut engine = Engine::from_json(&read("out/cards.json")).unwrap_or_else(|why| fail(&format!("out/cards.json: {why}")));
    engine.context.rules.friendly_fire = false; // the game itself never offers it
    engine.context.rules.decks_in_order = true; // as in the original's challenges
    let puzzles: Vec<Puzzle> = if Path::new(name).is_file() {
        let position = serde_json::from_str(&read(name)).unwrap_or_else(|why| fail(&format!("{name}: {why}")));
        vec![Puzzle { name: name.into(), position }]
    } else {
        let all: Vec<Puzzle> = serde_json::from_str(&read(PUZZLES)).unwrap_or_else(|why| fail(&format!("{PUZZLES}: {why}")));
        all.into_iter().filter(|puzzle| puzzle.name.contains(name)).collect()
    };
    if puzzles.is_empty() {
        fail(&format!("No puzzle or file is called {name}"));
    }
    let mut won = 0;
    for Puzzle { name, position } in &puzzles {
        if wants_moves {
            println!("{name}");
            show_moves(&engine, position, Duration::from_secs_f64(seconds)).unwrap_or_else(|why| fail(&why));
            continue;
        }
        let Solution { result, plan, steps, positions, took } =
            attempt(&engine, position, Duration::from_secs_f64(seconds)).unwrap_or_else(|why| fail(&why));
        let answer = match result {
            Verdict::Win => "won",
            Verdict::None => "there is no win that is certain",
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
