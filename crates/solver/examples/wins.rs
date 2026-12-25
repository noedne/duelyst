//! Measures how many commands practice needs to win puzzles, from many seeds.
//!
//! `cargo run --release -p duelyst-solver --example wins -- <commands> <seeds> [first seed] [name,name...]`
//!
//! Prints a JSON line for each run, with the lowest health of the enemy general at a point where the turn could stop.
//! `unchecked` says that a run which didn't win had a line that may, and no commands left to check all that can be drawn.
//! The name `benchmark` stands for all the puzzles of the benchmark. Without names it takes the puzzles that tell
//! versions of practice apart: the others are won at once, or never. A seed also says which setting comes first, so take
//! a multiple of four.

#[path = "../tests/common/mod.rs"]
mod common;

use common::{all_puzzles, engine_for, on_all_cores};
use duelyst_kernel::Engine;
use duelyst_kernel::queries::stats_of;
use duelyst_kernel::types::*;
use duelyst_solver::{Practice, Puzzle, Verdict, benchmark, practise};
use std::time::Duration;

const TELLING: &str = "BeginnerVetruvianChallenge4,BeginnerAbyssianChallenge6,BeginnerLyonarChallenge2,BeginnerVetruvianChallenge2,\
    BeginnerVanarChallenge2,BeginnerLyonarChallenge4,BeginnerMagmarChallenge2,BeginnerRangedChallenge1,MediumVetruvianChallenge2,\
    BeginnerVanarChallenge5,BeginnerMagmarChallenge3,BeginnerVanarChallenge3";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: u64| args.get(i).map_or(or, |arg| arg.parse().expect("a number"));
    let (commands, seeds, first) = (number(0, 100_000), number(1, 4) as u32, number(2, 1) as u32);
    let names: Vec<&str> = args.get(3).map_or(TELLING, String::as_str).split(',').collect();
    let all = all_puzzles();
    let find = |name: &&str| all.iter().find(|puzzle| puzzle.name == *name).unwrap_or_else(|| panic!("no puzzle is called {name}")).clone();
    let chosen: Vec<Puzzle> = if names == ["benchmark"] { benchmark(&all) } else { names.iter().map(find).collect() };
    let starts: Vec<(Puzzle, Engine, GameState)> = chosen
        .into_iter()
        .map(|puzzle| {
            let engine = engine_for(&puzzle);
            let start = engine.create_position(&puzzle.position, None).unwrap();
            (puzzle, engine, start)
        })
        .collect();
    let health = |engine: &Engine, state: &GameState| {
        let mut units = state.board.iter().map(|&card| state.card(card));
        let enemy = units.find(|card| card.kind == Kind::Unit && card.general && card.owner == Some(1))?;
        (state.status != Status::Over && state.follow_up.is_none()).then(|| stats_of(&engine.context, enemy).hp)
    };
    let jobs: Vec<(u32, usize)> = (first..first + seeds).flat_map(|seed| (0..starts.len()).map(move |i| (seed, i))).collect();
    on_all_cores(&jobs, |&(seed, i)| {
        let (Puzzle { name, ends_turn, .. }, engine, start) = &starts[i];
        let mut left = health(engine, start).unwrap();
        let mut reached = |state: &GameState| left = left.min(health(engine, state).unwrap_or(left));
        let limits =
            Practice { seed, commands, time: Duration::from_secs(3600), ends_turn: *ends_turn, reached: Some(&mut reached), ..Default::default() };
        let found = practise(engine, start, limits);
        let (won, took) = (found.result == Verdict::Win, found.took.as_secs_f64());
        let left = if won { 0 } else { left };
        println!(
            r#"{{"name":"{name}","seed":{seed},"won":{won},"steps":{},"took":{took:.2},"left":{left},"unchecked":{}}}"#,
            found.steps, found.unchecked
        );
    });
}
