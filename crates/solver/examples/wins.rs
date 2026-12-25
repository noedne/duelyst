//! Measures how many commands practice needs to win puzzles, from many seeds.
//!
//! `cargo run --release -p duelyst-solver --example wins -- <commands> <seeds> [first seed] [name,name...]`
//!
//! Prints a JSON line for each run. Without names it takes the puzzles that tell versions of practice apart: the others
//! are won at once, or never. A seed also says which setting comes first, so take a multiple of four.

#[path = "../tests/common/mod.rs"]
mod common;

use common::{challenge_engine, on_all_cores, puzzles};
use duelyst_solver::{Practice, Verdict, practise};
use std::time::Duration;

const TELLING: &str = "BeginnerVetruvianChallenge4,BeginnerAbyssianChallenge6,BeginnerLyonarChallenge2,BeginnerVetruvianChallenge2,\
    BeginnerVanarChallenge2,BeginnerLyonarChallenge4,BeginnerMagmarChallenge2,BeginnerRangedChallenge1,MediumVetruvianChallenge2,\
    BeginnerVanarChallenge5,BeginnerMagmarChallenge3,BeginnerVanarChallenge3";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: u64| args.get(i).map_or(or, |arg| arg.parse().expect("a number"));
    let (commands, seeds, first) = (number(0, 100_000), number(1, 4) as u32, number(2, 1) as u32);
    let names: Vec<&str> = args.get(3).map_or(TELLING, String::as_str).split(',').collect();
    let engine = challenge_engine();
    let mut starts = Vec::new();
    for name in names {
        let puzzle = puzzles().into_iter().find(|puzzle| puzzle.name == name).unwrap_or_else(|| panic!("no puzzle is called {name}"));
        starts.push((puzzle.name, engine.create_position(&puzzle.position, None).unwrap()));
    }
    let jobs: Vec<(u32, usize)> = (first..first + seeds).flat_map(|seed| (0..starts.len()).map(move |i| (seed, i))).collect();
    on_all_cores(&jobs, |&(seed, i)| {
        let (name, start) = &starts[i];
        let found = practise(&engine, start, Practice { seed, commands, time: Duration::from_secs(3600), ..Default::default() });
        let (won, took) = (found.result == Verdict::Win, found.took.as_secs_f64());
        println!(r#"{{"name":"{name}","seed":{seed},"won":{won},"steps":{},"took":{took:.2}}}"#, found.steps);
    });
}
