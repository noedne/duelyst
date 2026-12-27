mod common;

use common::{engine, held_back, second_engine, second_puzzles, wins};
use duelyst_solver::{Novel, Verdict, explore};

#[test]
fn wins_a_puzzle_that_practice_and_the_search_do_not() {
    let puzzle = second_puzzles().into_iter().find(|puzzle| puzzle.name == "BeginnerVanarChallenge3").unwrap();
    let engine = second_engine(&puzzle);
    let start = engine.create_position(&puzzle.position, None).unwrap();
    let found = explore(&engine, &start, Novel { commands: 200_000, ..Default::default() });
    assert_eq!(found.result, Verdict::Win);
    assert!(wins(&engine, &start, &found.plan.unwrap()));
}

#[test]
fn a_lucky_win_does_not_count_and_a_certain_one_does() {
    let engine = engine();
    let attempt = |hand, others, seed| {
        let start = held_back(&engine, hand, others);
        let found = explore(&engine, &start, Novel { seed, commands: 5000, ..Default::default() });
        assert!(found.plan.is_none_or(|plan| wins(&engine, &start, &plan)));
        found.result
    };
    for seed in 1..=8 {
        // Twin Strike picks two of the three minions at random. With two it hits both, in either order.
        assert_eq!(attempt("TwinStrike", 2, seed), Verdict::Unknown);
        assert_eq!(attempt("TwinStrike", 1, seed), Verdict::Win);
        assert_eq!(attempt("PhoenixFire", 2, seed), Verdict::Win);
    }
}

#[test]
fn stops_at_its_limit_of_commands_or_when_told_to() {
    let puzzle = second_puzzles().into_iter().find(|puzzle| puzzle.name == "BeginnerVanarChallenge3").unwrap();
    let engine = second_engine(&puzzle);
    let start = engine.create_position(&puzzle.position, None).unwrap();
    let found = explore(&engine, &start, Novel { commands: 1000, ..Default::default() });
    assert_eq!((found.result, found.steps), (Verdict::Unknown, 1000));
    let mut left = 10;
    let mut watch = |_: &_| {
        left -= 1;
        left == 0
    };
    let found = explore(&engine, &start, Novel { watch: Some(&mut watch), ..Default::default() });
    assert_eq!((found.result, found.steps), (Verdict::Unknown, 9));
}
