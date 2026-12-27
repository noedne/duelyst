mod common;

use common::*;
use duelyst_kernel::Engine;
use duelyst_kernel::types::*;
use duelyst_solver::{Key, Keys, Limits, Practice, Puzzle, Verdict, benchmark, practise, solve};
use std::collections::HashMap;
use std::sync::Mutex;

/// Every state these commands can lead to, whatever is drawn. Each command has to be legal in all of them.
fn all_after(engine: &Engine, puzzle: &Puzzle, commands: &[Command]) -> Vec<GameState> {
    let mut states = vec![engine.create_position(&puzzle.position, None).unwrap()];
    for (i, command) in commands.iter().enumerate() {
        let next = Mutex::new(HashMap::new());
        on_all_cores(&states, |state| {
            let mut keys = Keys::default();
            assert!(engine.step(state, command, None).is_ok(), "{}: command {} isn't always legal", puzzle.name, i + 1);
            let mut all: HashMap<Key, GameState> = HashMap::new();
            let is_all = each_result(engine, state, command, 10_000, |after| {
                all.entry(keys.of(&after)).or_insert(after);
            });
            assert!(is_all, "{}: command {} has too many results", puzzle.name, i + 1);
            next.lock().unwrap().extend(all);
        });
        states = next.into_inner().unwrap().into_values().collect();
    }
    states
}

#[test]
fn the_changed_puzzles_are_won_whatever_is_drawn() {
    let changed = changed_puzzles();
    assert_eq!(changed.len(), 14);
    for puzzle in &changed {
        // Chaos Control has three million results to look at, so the cores share those.
        let engine = engine_for(puzzle);
        let ends = all_after(&engine, puzzle, &puzzle.solution);
        assert!(ends.iter().all(|end| end.status == Status::Over && end.players[0].winner), "{}", puzzle.name);
        let ends_turn = puzzle.solution.contains(&Command::EndTurn);
        assert_eq!(ends_turn, puzzle.ends_turn, "{}", puzzle.name);
    }
}

#[test]
fn duelyst2s_puzzles_are_won_whatever_is_drawn() {
    let (all, changed) = (second_puzzles(), second_changed_puzzles());
    assert_eq!((all.len(), changed.len()), (30, 1));
    assert_eq!(benchmark(&[all.clone(), changed.clone()].concat()).len(), 30);
    for puzzle in all.iter().chain(&changed) {
        let engine = second_engine(puzzle);
        let ends = all_after(&engine, puzzle, &puzzle.solution);
        assert!(ends.iter().all(|end| end.status == Status::Over && end.players[0].winner), "{}", puzzle.name);
    }
}

#[test]
fn the_benchmark_has_the_changed_version_of_a_puzzle_instead_of_the_original() {
    let names: Vec<String> = benchmark(&all_puzzles()).into_iter().map(|puzzle| puzzle.name).collect();
    assert_eq!(names.len(), 46);
    assert!(names.iter().any(|name| name == "BeginnerSonghaiChallenge3Changed"));
    assert!(names.iter().all(|name| name != "BeginnerSonghaiChallenge3"));
    // The original says where ending the turn counts.
    for original in unsolved_puzzles() {
        let changed = changed_puzzles().into_iter().find(|puzzle| puzzle.name == format!("{}Changed", original.name));
        assert!(changed.is_none_or(|changed| changed.ends_turn == original.ends_turn), "{}", original.name);
    }
}

#[test]
fn says_when_it_had_no_time_to_check_a_line() {
    let puzzle = changed_puzzles().into_iter().find(|puzzle| puzzle.name == "BeginnerSonghaiChallenge3Changed").unwrap();
    let engine = engine_for(&puzzle);
    let start = engine.create_position(&puzzle.position, None).unwrap();
    // The check takes over four million.
    let found = practise(&engine, &start, Practice { commands: 100_000, cores: 4, ..Default::default() });
    assert!(found.result == Verdict::Unknown && found.unchecked);
}

#[test]
fn ends_the_turn_only_where_that_can_win() {
    for puzzle in changed_puzzles().iter().filter(|puzzle| puzzle.solution.last() == Some(&Command::EndTurn)) {
        let engine = engine_for(puzzle);
        // Everything is done but ending the turn.
        let [ready] = &all_after(&engine, puzzle, &puzzle.solution[..puzzle.solution.len() - 1])[..] else { panic!("nothing is random") };
        for (ends_turn, expected) in [(true, Verdict::Win), (false, Verdict::Unknown)] {
            let practised = practise(&engine, ready, Practice { ends_turn, commands: 2000, ..Default::default() });
            assert_eq!(practised.result, expected, "{}", puzzle.name);
            let found = solve(&engine, ready, Limits { ends_turn, commands: 20_000, ..Default::default() });
            assert_eq!(found.result == Verdict::Win, ends_turn, "{}", puzzle.name);
            for plan in [practised.plan, found.plan].into_iter().flatten() {
                assert!(wins(&engine, ready, &plan), "{}", puzzle.name);
            }
        }
    }
}

#[test]
fn practice_replaces_a_card_when_the_next_one_is_known() {
    let id = |engine: &Engine, name: &str| engine.context.cards.values().find(|card| card.name == name).unwrap().id;
    for (engine, expected) in [(challenge_engine(), Verdict::Win), (engine(), Verdict::Unknown)] {
        let (useless, fire) = (id(&engine, "SkyrockGolem"), id(&engine, "PhoenixFire"));
        let position = format!(
            r#"{{"players": [{{"general": 101, "at": {{"x": 0, "y": 0}}, "mana": 2, "hand": [{useless}], "deck": [{useless}, {fire}]}},
            {{"general": 1, "at": {{"x": 8, "y": 4}}, "mana": 3, "health": 3}}], "board": []}}"#
        );
        let start = engine.create_position(&serde_json::from_str(&position).unwrap(), None).unwrap();
        assert_eq!(practise(&engine, &start, Practice { commands: 3000, ..Default::default() }).result, expected);
    }
}
