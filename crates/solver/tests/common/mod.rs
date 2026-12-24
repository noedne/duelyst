//! What the tests share. They need the cards: `npm run export-cards` first.
#![allow(dead_code)] // each test file uses some of it

use duelyst_kernel::Engine;
use duelyst_kernel::rules::next_random;
use duelyst_kernel::types::*;
use duelyst_solver::{Keys, Plan};
use serde::Deserialize;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Deserialize)]
pub struct Puzzle {
    pub name: String,
    pub position: PositionSetup,
    /// What the original's tests play to win it.
    pub solution: Vec<Command>,
}
/// A position whose answer is known.
#[derive(Deserialize)]
pub struct Answered {
    pub name: String,
    pub wins: bool,
    pub position: PositionSetup,
}

fn read(path: &str) -> String {
    let path = format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&path).unwrap_or_else(|why| panic!("{path}: {why}. `npm run export-cards` makes the cards"))
}
pub fn engine() -> Engine {
    let mut engine = Engine::from_json(&read("out/cards.json")).unwrap();
    engine.context.rules.friendly_fire = false; // the game itself never offers it
    engine
}
/// With the rules of the original's challenges, which its puzzles are.
pub fn challenge_engine() -> Engine {
    let mut engine = engine();
    engine.context.rules.decks_in_order = true;
    engine
}
pub fn puzzles() -> Vec<Puzzle> {
    serde_json::from_str(&read("packages/parity/puzzles.json")).unwrap()
}
pub fn puzzle(name: &str) -> PositionSetup {
    puzzles().into_iter().find(|puzzle| puzzle.name == name).expect("a puzzle of that name").position
}
/// Small positions with cards of every kind, each searched to the end when it was written down, with shuffled decks.
pub fn answered() -> Vec<Answered> {
    read("crates/solver/tests/answers.jsonl").lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

/// Runs a job for each of these, on every core.
pub fn on_all_cores<T: Sync>(jobs: &[T], run: impl Fn(&T) + Sync) {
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

pub struct Dice(pub u32);
impl Dice {
    pub fn below(&mut self, n: usize) -> usize {
        let (state, value) = next_random(self.0);
        self.0 = state;
        (value * n as f64) as usize
    }
    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}

/// Gives the results wanted for the first draws, and the first possible one for the rest.
struct Wanted {
    wanted: Vec<usize>,
    draws: Vec<(usize, usize)>,
}
impl Observer for Wanted {
    fn wants_events(&self) -> bool {
        false
    }
    fn choose(&mut self, max: usize) -> Option<usize> {
        let drawn = self.wanted.get(self.draws.len()).copied().unwrap_or(0);
        self.draws.push((drawn, max));
        Some(drawn)
    }
}
/// The state after each possible draw, or None if there are more than so many.
pub fn results(engine: &Engine, state: &GameState, command: &Command, most: usize) -> Option<Vec<GameState>> {
    let mut found = Vec::new();
    let mut wanted = Vec::new();
    loop {
        let mut watch = Wanted { wanted, draws: Vec::new() };
        found.push(engine.step(state, command, Some(&mut watch)).expect("a legal command").0);
        let draws = watch.draws;
        let Some(last) = draws.iter().rposition(|&(drawn, max)| drawn + 1 < max) else { return Some(found) };
        if found.len() == most {
            return None;
        }
        wanted = draws[..=last].iter().map(|&(drawn, _)| drawn).collect();
        wanted[last] += 1;
    }
}

/// Whether a plan wins, whatever is drawn.
pub fn wins(engine: &Engine, state: &GameState, plan: &Plan) -> bool {
    match plan {
        Plan::Won => state.status == Status::Over && state.players[0].winner,
        Plan::Then(command, next) => {
            let (after, _) = engine.step(state, command, None).unwrap();
            wins(engine, &after, next)
        }
        Plan::Random(command, planned) => (1..=20).all(|seed| {
            let (after, _) = engine.step(&GameState { rng: seed, ..state.clone() }, command, None).unwrap();
            let key = Keys::default().of(&after);
            planned.iter().find(|(other, _)| *other == key).is_some_and(|(_, next)| wins(engine, &after, next))
        }),
    }
}
