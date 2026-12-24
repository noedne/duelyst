//! Compares the search with the one in `packages/solver`, by recordings that `npm run record:rust` makes.
//! Needs the cards: `npm run export-cards` first.

use duelyst_kernel::Engine;
use duelyst_kernel::types::*;
use duelyst_solver::{Keys, Limits, Plan, STYLES, Verdict, solve};
use serde::Deserialize;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

#[derive(Deserialize)]
struct Recorded {
    name: String,
    commands: u64,
    position: PositionSetup,
    runs: Vec<Run>,
}
#[derive(Deserialize, PartialEq, Debug)]
struct Run {
    result: String,
    steps: u64,
    positions: usize,
    /// One number for every command tried, in order.
    trail: u32,
}

fn read(path: &str) -> String {
    let path = format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&path).unwrap_or_else(|why| panic!("{path}: {why}. `npm run export-cards` makes the cards"))
}
fn engine() -> Engine {
    let mut engine = Engine::from_json(&read("out/cards.json")).unwrap();
    engine.context.rules.friendly_fire = false; // the game itself never offers it
    engine
}
fn recorded() -> Vec<Recorded> {
    read("crates/solver/recorded/searches.jsonl").lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

fn in_words(command: &Command) -> String {
    let tile = |at: &Position| format!("{},{}", at.x, at.y);
    match command {
        Command::Mulligan { .. } => "mulligan  ;".into(),
        Command::Move { from, to } => format!("move  {} {};", tile(from), tile(to)),
        Command::Attack { from, to } => format!("attack  {} {};", tile(from), tile(to)),
        Command::Play { hand, at } => format!("play {hand}  {};", tile(at)),
        Command::Spell { at } => format!("spell   {};", tile(at)),
        Command::Followup { at } => format!("followup   {};", tile(at)),
        Command::CancelFollowup => "cancelFollowup   ;".into(),
        Command::Replace { hand } => format!("replace {hand}  ;"),
        Command::EndTurn => "endTurn   ;".into(),
    }
}

/// Runs a job for each of these, on every core.
fn on_all_cores<T: Sync>(jobs: &[T], run: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    run(job);
                }
            });
        }
    });
}

/// Whether a plan wins, whatever is drawn.
fn wins(engine: &Engine, keys: &mut Keys, state: &GameState, plan: &Plan) -> bool {
    match plan {
        Plan::Won => state.status == Status::Over && state.players[0].winner,
        Plan::Then(command, next) => {
            let (after, _) = engine.step(state, command, None).unwrap();
            wins(engine, keys, &after, next)
        }
        Plan::Random(command, results) => (1..=20).all(|seed| {
            let (after, _) = engine.step(&GameState { rng: seed, ..state.clone() }, command, None).unwrap();
            let key = keys.of(&after);
            results.iter().find(|(other, _)| *other == key).is_some_and(|(_, next)| wins(engine, keys, &after, next))
        }),
    }
}

#[test]
fn tries_the_same_commands_as_the_typescript_solver() {
    let engine = engine();
    let (searches, won, proven) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let different = std::sync::Mutex::new(Vec::new());
    on_all_cores(&recorded(), |Recorded { name, commands, position, runs }| {
        let start = engine.create_position(position, None).unwrap();
        assert_eq!(runs.len(), STYLES.len());
        for (i, (style, run)) in STYLES.into_iter().zip(runs).enumerate() {
            let mut trail: u32 = 0x811c_9dc5; // FNV-1a
            let mut watch = |command: &Command| {
                trail = in_words(command).bytes().fold(trail, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193));
                false
            };
            let found =
                solve(&engine, &start, Limits { style, commands: *commands, time: Duration::MAX, watch: Some(&mut watch), ..Default::default() });
            let result = match found.result {
                Verdict::Win => "win",
                Verdict::None => "none",
                Verdict::Unknown => "unknown",
            };
            let ours = Run { result: result.into(), steps: found.steps, positions: found.positions, trail };
            if ours != *run {
                different.lock().unwrap().push(format!("{name}, style {i}: {ours:?}, not {run:?}"));
            }
            if let Some(plan) = &found.plan {
                assert!(wins(&engine, &mut Keys::default(), &start, plan), "{name}, style {i}: the plan doesn't win");
                won.fetch_add(1, Ordering::Relaxed);
            }
            proven.fetch_add(usize::from(found.result == Verdict::None), Ordering::Relaxed);
            searches.fetch_add(1, Ordering::Relaxed);
        }
    });
    let different = different.into_inner().unwrap();
    println!("{searches:?} searches, {won:?} won, {proven:?} proven to have no win");
    assert!(different.is_empty(), "{} different:\n{}", different.len(), different.join("\n"));
}
