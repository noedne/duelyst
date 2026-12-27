mod common;

use common::{challenge_engine, engine, held_back, puzzle, wins};
use duelyst_solver::{Practice, Verdict, practise};

#[test]
fn learns_to_win() {
    let engine = challenge_engine();
    // Won from each of 32 seeds within these commands, so none depends on a lucky one. The search needs a million for the second.
    for name in ["BeginnerVetruvianChallenge4", "MediumVetruvianChallenge2", "BeginnerSonghaiChallenge4"] {
        let start = engine.create_position(&puzzle(name), None).unwrap();
        let found = practise(&engine, &start, Practice { commands: 200_000, ..Default::default() });
        assert_eq!(found.result, Verdict::Win, "{name}");
        assert!(wins(&engine, &start, &found.plan.unwrap()), "{name}");
    }
}

#[test]
fn a_lucky_win_does_not_count_and_no_win_is_not_claimed() {
    // Twin Strike picks two of the three minions at random, and it takes the right one to free your general.
    let engine = engine();
    for seed in 1..=8 {
        let attempt = |hand| practise(&engine, &held_back(&engine, hand, 2), Practice { seed, commands: 5000, ..Default::default() }).result;
        assert_eq!(attempt("TwinStrike"), Verdict::Unknown);
        assert_eq!(attempt("PhoenixFire"), Verdict::Win);
    }
}

#[test]
fn a_win_with_random_steps_counts_when_it_is_certain() {
    // With two minions Twin Strike hits both, in either order.
    let engine = engine();
    let start = held_back(&engine, "TwinStrike", 1);
    let plan = practise(&engine, &start, Practice { commands: 5000, ..Default::default() }).plan.expect("a win");
    assert!(wins(&engine, &start, &plan));
    // Deaths here summon minions on random tiles, which are in the way of some lines.
    let engine = challenge_engine();
    let start = engine.create_position(&puzzle("BeginnerAbyssianChallenge3"), None).unwrap();
    let attempt = |seed, cores| practise(&engine, &start, Practice { seed, commands: 300_000, cores, ..Default::default() });
    let (seed, found) = (1..=8).map(|seed| (seed, attempt(seed, 1))).find(|(_, found)| found.plan.is_some()).expect("a win");
    assert!(wins(&engine, &start, &found.plan.unwrap()));
    // More cores only make it faster.
    let shared = attempt(seed, 4);
    assert_eq!(shared.steps, found.steps);
    assert!(wins(&engine, &start, &shared.plan.expect("a win")));
}
