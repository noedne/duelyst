mod common;

use common::{challenge_engine, engine, puzzle, wins};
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
    // Twin Strike picks two of the three minions at random. The first pick would do: it frees your general.
    let engine = engine();
    let attempt = |hand: &str| {
        let hand = engine.context.cards.values().find(|card| card.name == hand).unwrap().id;
        let position = format!(
            r#"{{"players": [{{"general": 101, "at": {{"x": 3, "y": 2}}, "mana": 3, "hand": [{hand}]}}, {{"general": 1, "at": {{"x": 4, "y": 2}}, "mana": 3, "health": 2}}],
            "board": [{{"id": 17, "player": 2, "at": {{"x": 3, "y": 1}}, "health": 2}}, {{"id": 14, "player": 2, "at": {{"x": 8, "y": 0}}}}, {{"id": 14, "player": 2, "at": {{"x": 8, "y": 4}}}}]}}"#
        );
        let start = engine.create_position(&serde_json::from_str(&position).unwrap(), None).unwrap();
        practise(&engine, &start, Practice { commands: 5000, ..Default::default() }).result
    };
    assert_eq!(attempt("TwinStrike"), Verdict::Unknown);
    assert_eq!(attempt("PhoenixFire"), Verdict::Win);
}
