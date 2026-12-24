//! Compares the search with the one in `packages/solver`, by recordings that `npm run record:rust` makes.
//! Needs the cards: `npm run export-cards` first.

use duelyst_kernel::Engine;
use duelyst_kernel::types::*;
use duelyst_solver::{Keys, Limits, Plan, STYLES, Solver, Verdict, solve};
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

/// Searches that were recorded as finished, with the answer.
fn finished() -> Vec<(Recorded, Verdict)> {
    let answer = |recorded: &Recorded| match recorded.runs[0].result.as_str() {
        "win" => Some(Verdict::Win),
        "none" => Some(Verdict::None),
        _ => None,
    };
    recorded().into_iter().filter_map(|recorded| answer(&recorded).map(|answer| (recorded, answer))).collect()
}

#[test]
fn forgetting_does_not_change_an_answer() {
    let engine = engine();
    on_all_cores(&finished(), |(Recorded { name, position, .. }, answer)| {
        let start = engine.create_position(position, None).unwrap();
        let found = solve(&engine, &start, Limits { room: 30, commands: 200_000, ..Default::default() });
        assert_eq!(found.result, *answer, "{name}");
    });
}

#[test]
fn there_is_a_win_exactly_when_some_first_command_leads_to_one() {
    let engine = engine();
    let begun = AtomicUsize::new(0);
    on_all_cores(&finished(), |(Recorded { name, position, .. }, answer)| {
        let start = engine.create_position(position, None).unwrap();
        let mut solver = Solver::new(&engine, 0, Limits { commands: 500, ..Default::default() });
        let each = solver.solve_each(&start);
        for (command, solution) in &each {
            // What it learnt from the others must not matter.
            let alone = Solver::new(&engine, 0, Limits { commands: 500, ..Default::default() }).solve_after(&start, command);
            assert!([alone.result, solution.result].contains(&Verdict::Unknown) || alone.result == solution.result, "{name}, {command:?}");
            if let Some(plan) = &solution.plan {
                assert!(wins(&engine, &mut Keys::default(), &start, plan), "{name}, {command:?}: the plan doesn't win");
                begun.fetch_add(1, Ordering::Relaxed);
            }
        }
        let all = |result| each.iter().all(|(_, solution)| solution.result == result);
        match answer {
            Verdict::Win => assert!(!all(Verdict::None), "{name}"),
            _ => assert!(each.iter().all(|(_, solution)| solution.result != Verdict::Win), "{name}"),
        }
        assert_eq!(solver.solve(&start).result, *answer, "{name}, asked last");
    });
    assert!(begun.into_inner() > 100);
}

#[test]
fn leaving_something_out_is_not_a_proof_whatever_is_asked_later() {
    // Two of the three minions are hit at random. That makes for more results than are looked at here.
    let engine = engine();
    let position = r#"{"players": [{"general": 101, "at": {"x": 3, "y": 2}, "mana": 3, "hand": [HAND]}, {"general": 1, "at": {"x": 4, "y": 2}, "mana": 3, "health": 9}],
        "board": [{"id": 17, "player": 2, "at": {"x": 3, "y": 1}}, {"id": 14, "player": 2, "at": {"x": 8, "y": 0}}, {"id": 14, "player": 2, "at": {"x": 8, "y": 4}}]}"#;
    let twin_strike = engine.context.cards.values().find(|card| card.name == "TwinStrike").unwrap().id;
    let start = engine.create_position(&serde_json::from_str(&position.replace("HAND", &twin_strike.to_string())).unwrap(), None).unwrap();
    let mut solver = Solver::new(&engine, 0, Limits { outcomes: 1, ..Default::default() });
    for _ in 0..3 {
        assert_eq!(solver.solve(&start).result, Verdict::Unknown);
    }
    assert_eq!(solve(&engine, &start, Limits::default()).result, Verdict::None);
}
