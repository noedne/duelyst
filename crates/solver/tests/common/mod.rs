//! What the tests share. They need the cards: `npm run export-cards` first.
#![allow(dead_code)] // each test file uses some of it

use duelyst_kernel::Engine;
use duelyst_kernel::rules::next_random;
use duelyst_kernel::types::*;
use duelyst_solver::{Keys, Plan, Puzzle, read_puzzles, use_challenge_rules};
use serde::Deserialize;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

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
    use_challenge_rules(&mut engine);
    engine
}
/// With the rules of the original's challenges, and the puzzle's own cards.
pub fn engine_for(puzzle: &Puzzle) -> Engine {
    duelyst_solver::challenge_engine(&read("out/cards.json"), puzzle).unwrap_or_else(|why| panic!("{}: {why}", puzzle.name))
}
fn puzzles_in(file: &str) -> Vec<Puzzle> {
    read_puzzles(&[&read(&format!("packages/{file}"))]).unwrap()
}
pub fn puzzles() -> Vec<Puzzle> {
    puzzles_in("parity/puzzles.json")
}
/// The original's puzzles that its tests don't solve, so nothing says that they can be won.
pub fn unsolved_puzzles() -> Vec<Puzzle> {
    puzzles_in("parity/unsolved-puzzles.json")
}
/// Those of the original's that need older cards or another number on the board, with a line that wins.
pub fn changed_puzzles() -> Vec<Puzzle> {
    puzzles_in("parity/changed-puzzles.json")
}
/// Duelyst II's, those with a line that wins first.
pub fn second_puzzles() -> Vec<Puzzle> {
    [puzzles_in("duelyst2/puzzles.json"), puzzles_in("duelyst2/unsolved-puzzles.json")].concat()
}
/// Those of Duelyst II's that have another win than the one meant, without what allows it.
pub fn second_changed_puzzles() -> Vec<Puzzle> {
    puzzles_in("duelyst2/changed-puzzles.json")
}
pub fn second_engine(puzzle: &Puzzle) -> Engine {
    duelyst_solver::challenge_engine(&read("out/duelyst2.json"), puzzle).unwrap_or_else(|why| panic!("{}: {why}", puzzle.name))
}
pub fn all_puzzles() -> Vec<Puzzle> {
    [puzzles(), unsolved_puzzles(), changed_puzzles()].concat()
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
    each_result(engine, state, command, most, |after| found.push(after)).then_some(found)
}
/// The same one at a time, for when they are many. False if it stopped because there are more.
pub fn each_result(engine: &Engine, state: &GameState, command: &Command, most: usize, mut look: impl FnMut(GameState)) -> bool {
    let mut wanted = Vec::new();
    for tried in 1.. {
        let mut watch = Wanted { wanted, draws: Vec::new() };
        look(engine.step(state, command, Some(&mut watch)).expect("a legal command").0);
        let draws = watch.draws;
        let Some(last) = draws.iter().rposition(|&(drawn, max)| drawn + 1 < max) else { return true };
        if tried == most {
            return false;
        }
        wanted = draws[..=last].iter().map(|&(drawn, _)| drawn).collect();
        wanted[last] += 1;
    }
    unreachable!("it goes on until it returns")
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

/// Your general can't attack the other, because an Ironcliffe Guardian holds it back. You have one card, and there are so
/// many other minions far away.
pub fn held_back(engine: &Engine, hand: &str, others: usize) -> GameState {
    let hand = engine.context.cards.values().find(|card| card.name == hand).unwrap().id;
    let far = [r#", {"id": 14, "player": 2, "at": {"x": 8, "y": 0}}"#, r#", {"id": 14, "player": 2, "at": {"x": 8, "y": 4}}"#];
    let far = far[..others].concat();
    let position = format!(
        r#"{{"players": [{{"general": 101, "at": {{"x": 3, "y": 2}}, "mana": 3, "hand": [{hand}]}}, {{"general": 1, "at": {{"x": 4, "y": 2}}, "mana": 3, "health": 2}}],
        "board": [{{"id": 17, "player": 2, "at": {{"x": 3, "y": 1}}, "health": 2}}{far}]}}"#
    );
    engine.create_position(&serde_json::from_str(&position).unwrap(), None).unwrap()
}
