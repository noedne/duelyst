//! Checks the rules against the engine, on random lines from puzzles that between them use every rule, and that the solver
//! finds what is known of them. Needs the cards (`npm run export-cards`). Does nothing without OR-Tools: see main.rs.

use duelyst_kernel::Engine;
use duelyst_kernel::types::{Command, GameState, Kind};
use duelyst_logic::answers::solve_or_remember;
use duelyst_logic::check::{End, Part, Verdict, check, parts_of, read_line, write_line};
use duelyst_logic::compare::{along, random_lines, states_of};
use duelyst_logic::coverage::{Measure, abilities_of};
use duelyst_logic::cpsat::{Preparation, Settings, Status, solve};
use duelyst_logic::lines;
use duelyst_logic::model::Model;
use duelyst_logic::play::{MOST_WAYS, Order, Outcome as Seen, TOO_MANY, orders, orders_of, outcome_of_end, results, wins, wins_each_time};
use duelyst_logic::position::{Position, UNTRIED};
use duelyst_logic::random::{Accepted, Outcome, Random, compare_one};
use duelyst_logic::rules::{Game, Luck};
use duelyst_solver::{Puzzle, challenge_engine, read_puzzles, use_challenge_rules};
use serde_json::json;
use std::time::Duration;

const FIRST: &str = "out/cards.json";
const SECOND: &str = "out/duelyst2.json";

fn read(path: &str) -> String {
    let path = format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{path}: {why}. `npm run export-cards` makes the cards"))
}
fn set_up(puzzle: &Puzzle, cards: &str) -> (Engine, GameState) {
    let engine = challenge_engine(&read(cards), puzzle).unwrap();
    let start = engine.create_position(&puzzle.position, None).unwrap();
    (engine, start)
}
fn ours(name: &str) -> Puzzle {
    serde_json::from_str(&read(&format!("crates/logic/puzzles/{name}.json"))).unwrap()
}
fn known(file: &str, name: &str) -> Puzzle {
    let all = read_puzzles(&[&read(&format!("packages/{file}"))]).unwrap();
    all.into_iter().find(|puzzle| puzzle.name == name).unwrap_or_else(|| panic!("no puzzle {name}"))
}
fn is_missing() -> bool {
    let settings = Settings { seconds: 1.0, threads: 1, seed: 1, log: false, all: false, preparation: Preparation::Usual };
    let why = solve(&Model::default().bytes(), settings).err();
    assert!(why.is_none() || std::env::var_os("ORTOOLS").is_none(), "{why:?}"); // where it should be, nothing is skipped
    why.inspect(|why| eprintln!("skipped: {why}")).is_some()
}

fn same_as_the_engine(puzzle: &Puzzle, cards: &str) {
    if is_missing() {
        return;
    }
    let (engine, start) = set_up(puzzle, cards);
    let tally = random_lines(&engine, &start, 1, Duration::from_secs(120), 150, Measure::Nothing).unwrap();
    assert!(tally.wrong.is_empty(), "{}", tally.wrong.join("\n"));
    assert!(tally.refused.is_empty(), "{:?}", tally.refused);
    assert_eq!(tally.positions, 150);
}
/// The same where the model stops following some lines. What those lead to can be more than it takes.
fn same_until_unknown(puzzle: &Puzzle, cards: &str) {
    if is_missing() {
        return;
    }
    let (engine, start) = set_up(puzzle, cards);
    let tally = random_lines(&engine, &start, 1, Duration::from_secs(120), 150, Measure::Nothing).unwrap();
    assert!(tally.wrong.is_empty(), "{}", tally.wrong.join("\n"));
    // Something that it can't read either is counted as refused.
    let stops = tally.unknown > 0 || !tally.refused.is_empty();
    assert!(tally.positions == 150 && stops, "{} {}", tally.positions, tally.unknown);
}
#[test]
fn a_songhai_puzzle_is_the_same() {
    same_as_the_engine(&ours("songhai"), SECOND);
}
#[test]
fn a_lyonar_puzzle_is_the_same() {
    same_as_the_engine(&ours("lyonar"), SECOND);
}
#[test]
fn a_vetruvian_puzzle_is_the_same() {
    same_as_the_engine(&ours("vetruvian"), SECOND);
}
#[test]
fn an_abyssian_puzzle_is_the_same() {
    same_as_the_engine(&known("duelyst2/puzzles.json", "BeginnerAbyssianChallenge3"), SECOND);
}
#[test]
fn a_puzzle_with_many_units_is_the_same() {
    same_as_the_engine(&known("parity/changed-puzzles.json", "MediumVetruvianChallenge1Changed"), FIRST);
}
#[test]
fn units_that_die_together_are_the_same() {
    same_as_the_engine(&ours("dying-together"), FIRST);
}
#[test]
fn zeal_is_the_same() {
    same_as_the_engine(&ours("zeal"), SECOND);
}
#[test]
fn units_that_change_sides_twice_are_the_same() {
    same_as_the_engine(&ours("changing-sides"), SECOND);
}
#[test]
fn copies_and_flying_units_are_the_same() {
    same_as_the_engine(&ours("flights"), FIRST);
}
#[test]
fn martyrs_and_units_made_ready_are_the_same() {
    same_as_the_engine(&ours("martyrs"), FIRST);
}
/// Celestial Phantom, whose attack is gone with its health when it strikes back.
#[test]
fn a_strike_for_nothing_doesnt_kill() {
    same_as_the_engine(&ours("bonded-phantom"), SECOND);
}
#[test]
fn whoever_follows_our_general_is_the_same() {
    same_as_the_engine(&ours("dominion"), SECOND);
}
#[test]
fn small_puzzles_are_the_same() {
    std::thread::scope(|scope| {
        for name in ["AbyssianChallenge4", "FlyingChallenge1", "LyonarChallenge2", "MagmarChallenge3", "SonghaiChallenge5"] {
            scope.spawn(move || same_as_the_engine(&known("duelyst2/puzzles.json", &format!("Beginner{name}")), SECOND));
        }
        for name in ["AbyssianChallenge4", "LyonarChallenge2", "LyonarChallenge4", "MagmarChallenge1", "SonghaiChallenge4"] {
            scope.spawn(move || same_as_the_engine(&known("parity/puzzles.json", &format!("Beginner{name}")), FIRST));
        }
    });
}

/// What the solver says, with more health for the enemy General.
fn answer(puzzle: &Puzzle, cards: &str, health: i32, luck: Luck) -> (Status, bool) {
    let mut puzzle = puzzle.clone();
    let enemy = &mut puzzle.position.players[1];
    enemy.health = enemy.health.map(|now| now + health);
    let (engine, start) = set_up(&puzzle, cards);
    let position = Position::read(&engine, &start).unwrap();
    let steps = position.most_steps();
    let mut game = Game::new(&position, steps, luck, true);
    if puzzle.ends_turn {
        assert!(position.knows_end);
        game.must_win_by_the_end();
    } else {
        game.must_win();
    }
    // It stops as soon as it knows. The most is for GitHub's machine, where a puzzle can take ten times as long as alone on a fast one.
    let answer = solve_or_remember(
        &game.model.bytes(),
        Settings { seconds: 400.0, threads: 8, seed: 1, log: false, all: false, preparation: Preparation::Usual },
    )
    .unwrap();
    let is_won = answer.solutions.first().is_some_and(|values| {
        let line = game.line(values);
        match wins(&engine, &start, &line) {
            Err(why) if why == TOO_MANY => wins_each_time(&engine, &start, &line, 1000) == Ok(true),
            known => known == Ok(true),
        }
    });
    (answer.status, is_won)
}
#[test]
fn it_wins_what_can_be_won_and_nothing_more() {
    if is_missing() {
        return;
    }
    for name in ["lyonar", "vetruvian"] {
        assert_eq!(answer(&ours(name), SECOND, 0, Luck::None), (Status::Solved, true), "{name}");
        assert_eq!(answer(&ours(name), SECOND, 1, Luck::Chosen).0, Status::Impossible, "{name} with one more health");
    }
    // With today's Second Wish it can't be won. It is made to be won with another one.
    let original = known("parity/unsolved-puzzles.json", "AdvancedVetruvianChallenge2");
    assert_eq!(answer(&original, FIRST, 0, Luck::Chosen).0, Status::Impossible);
    let changed = known("parity/changed-puzzles.json", "AdvancedVetruvianChallenge2Changed");
    assert_eq!(answer(&changed, FIRST, 0, Luck::None), (Status::Solved, true));
}

/// Our General at 1,2 and theirs, with their health, and units by card, player and tile.
fn small(theirs: (i32, i32, i32), hand: &[u32], board: &[(u32, u8, i32, i32)]) -> Puzzle {
    let units: Vec<_> =
        board.iter().map(|(id, player, x, y)| json!({"id": id, "player": (*player > 0).then_some(player), "at": {"x": x, "y": y}})).collect();
    let (x, y, health) = theirs;
    let players = json!([
        {"general": 1, "at": {"x": 1, "y": 2}, "health": 20, "maxHealth": 25, "mana": 9, "hand": hand, "deck": []},
        {"general": 101, "at": {"x": x, "y": y}, "health": health, "maxHealth": 25, "mana": 3},
    ]);
    serde_json::from_value(json!({"name": "small", "position": {"players": players, "board": units}})).unwrap()
}
#[test]
fn health_gained_by_attacking_counts_against_trample() {
    const GORE_HORN: u32 = 166;
    const WAR_TALON: u32 = 11282;
    let mut puzzle = small((8, 4, 20), &[], &[(GORE_HORN, 1, 3, 2), (WAR_TALON, 2, 4, 2)]);
    (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
    same_as_the_engine(&puzzle, SECOND);
}

/// A short look, the same each time. `logic random` looks at more.
#[test]
fn random_positions_are_the_same() {
    if is_missing() {
        return;
    }
    const EACH: u64 = 60;
    std::thread::scope(|scope| {
        for cards in [FIRST, SECOND] {
            scope.spawn(move || {
                let cards = read(cards);
                let mut engine = Engine::from_json(&cards).unwrap();
                use_challenge_rules(&mut engine);
                let accepted = Accepted::read(&engine, &cards).unwrap();
                let mut same = 0;
                for seed in 0..EACH {
                    match compare_one(&engine, &accepted, None, seed, Measure::Nothing) {
                        Outcome::Same(_) => same += 1,
                        Outcome::Refused(_) => {}
                        Outcome::Different(puzzle, why) => panic!("{puzzle}\n{why}"),
                    }
                }
                // About two thirds are, but some sixty of them only half.
                assert!(same > EACH / 3, "only {same} of {EACH} are accepted");
            });
        }
    });
}
/// A difference at the end of a turn is printed with its line.
#[test]
fn a_line_is_read_as_it_was_written() {
    if is_missing() {
        return;
    }
    const GOLEM: u32 = 11;
    let (engine, start) = set_up(&small((8, 4, 20), &[CONSUMING_REBIRTH, GOLEM], &[(GOLEM, 1, 2, 2), (GOLEM, 2, 4, 2)]), FIRST);
    let text = "move 2,2 3,2; attack 3,2 4,2; play 0 3,2";
    let line = orders_of(&engine, &start, &read_line(text).unwrap()).unwrap();
    let states = states_of(&engine, start, &line).unwrap();
    assert_eq!((line.len(), states.len()), (3, 4));
    assert_eq!(write_line(&engine, &line, &states).unwrap(), text);
    assert_eq!(along(&engine, &line, &states, true), Ok(None));
}
/// Whole lines, long ones and wins that the usual solver finds: the model has to have room for them, or it could say that there is no
/// win where there is one. `logic lines` looks at more.
#[test]
fn whole_lines_fit() {
    if is_missing() {
        return;
    }
    const EVIL_TWIN: u32 = 260000; // makes our spells cheaper, and so does another one
    const HAILSTONE_PRISON: u32 = 20505; // brings a unit back to the hand
    std::thread::scope(|scope| {
        for (list, wanted, seeds) in [(FIRST, None, 40), (SECOND, None, 40), (SECOND, Some(EVIL_TWIN), 20), (SECOND, Some(HAILSTONE_PRISON), 40)] {
            scope.spawn(move || {
                let cards = read(list);
                let mut engine = Engine::from_json(&cards).unwrap();
                use_challenge_rules(&mut engine);
                let accepted = Accepted::read(&engine, &cards).unwrap();
                let mut all = lines::Tally::default();
                for seed in 0..seeds {
                    if let lines::Outcome::Tried(puzzle, tally) = lines::try_one(&engine, &accepted, wanted, seed) {
                        assert!(tally.wrong.is_empty(), "{puzzle}\n{}", tally.wrong.join("\n"));
                        all.add(tally);
                    }
                }
                assert!(all.given > 5 && all.won > 0, "only {} lines and {} wins", all.given, all.won);
            });
        }
    });
}
/// As much as there can be: spells that two of ours make free, and a minion that comes back to the hand and is played again.
#[test]
fn lines_with_all_that_can_be_done_fit() {
    if is_missing() {
        return;
    }
    const EVIL_TWIN: u32 = 260000;
    const PHOENIX_FIRE: u32 = 20423; // costs 2
    const PORTAL_GUARDIAN: u32 = 278; // costs 3
    let mut free = small2((8, 4, 20), &[PHOENIX_FIRE; 4], &[(EVIL_TWIN, 1, 0, 0), (EVIL_TWIN, 1, 0, 4)]);
    free.position.players[0].mana = 2;
    let mut back = small2((8, 4, 20), &[HAILSTONE], &[(PORTAL_GUARDIAN, 1, 2, 2)]);
    back.position.players[0].mana = 5;
    for puzzle in [free, back] {
        let (engine, start) = set_up(&puzzle, SECOND);
        let tally = lines::look_at(&engine, &start, &mut Random::new(1)).unwrap();
        assert!(tally.wrong.is_empty(), "{}", tally.wrong.join("\n"));
    }
}
/// Tusk Boar goes back to the hand as our next turn starts, and Rage Reactor hurts us then.
#[test]
fn what_happens_as_a_turn_starts_is_left_open() {
    const TUSK_BOAR: u32 = 175;
    const RAGE_REACTOR: u32 = 310609;
    let end_is_known = |hand: &[u32]| {
        let mut puzzle = small((8, 4, 20), hand, &[]);
        (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
        let (engine, start) = set_up(&puzzle, SECOND);
        Position::read(&engine, &start).unwrap().knows_end
    };
    assert!(end_is_known(&[]));
    assert!(!end_is_known(&[TUSK_BOAR]));
    assert!(!end_is_known(&[RAGE_REACTOR]));
}
#[test]
fn abilities_that_stop_working_are_the_same() {
    const CORSAIR: u32 = 10009; // immune to damage by Generals
    const VALE_HUNTER: u32 = 10021; // ranged
    const FIRE_SPITTER: u32 = 10017;
    const BLUETIP_SCORPION: u32 = 19029; // double damage to minions
    const TIGER: u32 = 10012;
    const SIPHON_ENERGY: u32 = 20073;
    same_as_the_engine(&small((8, 4, 20), &[], &[(CORSAIR, 2, 2, 2)]), FIRST);
    same_as_the_engine(&small((8, 4, 20), &[SIPHON_ENERGY], &[(VALE_HUNTER, 2, 6, 2), (FIRE_SPITTER, 1, 3, 2)]), FIRST);
    same_as_the_engine(&small((8, 4, 20), &[SIPHON_ENERGY], &[(BLUETIP_SCORPION, 2, 4, 2), (TIGER, 1, 3, 2)]), FIRST);
}
/// Walls can't move, and go away when silenced, which isn't a death. Some stun whoever hits them, which matters to whoever
/// has another attack.
#[test]
fn walls_and_stuns_are_the_same() {
    // In both lists: a unit with Celerity, one that grows when something dies, one with Frenzy, two walls, and a spell
    // that makes ready.
    const SIPHON_ENERGY: u32 = 20073;
    const DUELYST2_SIPHON_ENERGY: u32 = 20440;
    type Ids = [u32; 6];
    const ORIGINAL: Ids = [21, 311, 19040, 524, 525, 20086];
    const DUELYST2: Ids = [73, 368, 11206, 590, 591, 20553];
    std::thread::scope(|scope| {
        for (ids, generals, silences, cards) in [(ORIGINAL, (1, 101), SIPHON_ENERGY, FIRST), (DUELYST2, (60, 161), DUELYST2_SIPHON_ENERGY, SECOND)] {
            let [lion, vulture, mantis, spines, ice, focus] = ids;
            let boards = [
                vec![(lion, 1, 3, 2), (ice, 2, 4, 2), (spines, 2, 4, 3)],
                vec![(mantis, 1, 3, 2), (ice, 2, 4, 2), (spines, 2, 4, 3)],
                vec![(vulture, 1, 3, 2), (spines, 1, 2, 3), (ice, 2, 2, 2), (spines, 2, 2, 1)],
            ];
            for board in boards {
                scope.spawn(move || {
                    // Siphon Energy of Duelyst II could silence our lion, which is refused.
                    let refused = silences == DUELYST2_SIPHON_ENERGY && board.iter().any(|unit| unit.0 == lion);
                    let hand = if refused { vec![focus] } else { vec![focus, silences] };
                    let mut puzzle = small((8, 4, 20), &hand, &board);
                    (puzzle.position.players[0].general, puzzle.position.players[1].general) = generals;
                    same_as_the_engine(&puzzle, cards);
                });
            }
        }
    });
}
/// Silence takes a wall away, and that is no death. But it is one if it lived only by the health that it was given.
#[test]
fn a_silenced_wall_without_health_dies() {
    const BONECHILL_BARRIER: u32 = 525;
    const SHADOW_WATCHER: u32 = 311; // grows when a minion dies
    const SCIONS_SECOND_WISH: u32 = 20096;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const TIGER: u32 = 10012;
    let board = [(BONECHILL_BARRIER, 1, 3, 2), (SHADOW_WATCHER, 1, 2, 2), (TIGER, 2, 4, 2)];
    all_the_same(vec![
        (small((8, 4, 20), &[SCIONS_SECOND_WISH, EPHEMERAL_SHROUD], &board), FIRST),
        (small((8, 4, 20), &[EPHEMERAL_SHROUD], &board), FIRST),
    ]);
}
/// A minion without attack doesn't strike back at a wall that stuns, so it isn't stunned. With some attack it is.
#[test]
fn who_doesnt_strike_back_isnt_stunned() {
    const ICE_BARRIER: u32 = 591;
    const GREATER_FORTITUDE: u32 = 20480;
    const SWAMP_ENTANGLER: u32 = 11191; // no attack
    const FRIGID_SPINES: u32 = 590;
    let mut puzzle = small((8, 4, 20), &[GREATER_FORTITUDE], &[(ICE_BARRIER, 1, 3, 2), (SWAMP_ENTANGLER, 2, 4, 2), (FRIGID_SPINES, 2, 3, 3)]);
    (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
    same_as_the_engine(&puzzle, SECOND);
}
/// A copy is stunned if the other one is at that time. No card that is taken stuns a unit of theirs, so one is made up.
#[test]
fn a_copy_of_a_stunned_unit_is_the_same() {
    const MIRROR_MASTER: u32 = 219;
    const SIPHON_ENERGY: u32 = 20073;
    const INNER_FOCUS: u32 = 20086;
    const SQUIRE: u32 = 14;
    let mut puzzle = small((8, 4, 20), &[SIPHON_ENERGY, MIRROR_MASTER, INNER_FOCUS], &[(SQUIRE, 2, 2, 2)]);
    puzzle.cards.insert(SQUIRE.to_string(), json!({"abilities": [{"type": "ModifierStunned"}]}));
    same_as_the_engine(&puzzle, FIRST);
}
/// Mask of Dominion: whoever stands behind our General follows it, but not a wall, nor a lion that the ice has stunned.
#[test]
fn walls_and_stunned_units_dont_follow() {
    const MASK_OF_DOMINION: u32 = 30136;
    const AZURITE_LION: u32 = 73;
    const FRIGID_SPINES: u32 = 590;
    const ICE_BARRIER: u32 = 591;
    const EGG: u32 = 469;
    for behind in [AZURITE_LION, FRIGID_SPINES, EGG] {
        let mut puzzle = small((8, 4, 20), &[MASK_OF_DOMINION], &[(behind, 1, 0, 2), (ICE_BARRIER, 2, 0, 3)]);
        (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
        same_as_the_engine(&puzzle, SECOND);
    }
}
#[test]
fn cards_that_move_a_unit_are_the_same_without_room() {
    const BLINK: u32 = 20176;
    const TIGER: u32 = 10012;
    let around = [(0, 1), (0, 2), (1, 0), (1, 1), (2, 0)];
    let crowd: Vec<_> = around.iter().map(|&(x, y)| (TIGER, 2, x, y)).chain([(TIGER, 1, 0, 0)]).collect();
    same_as_the_engine(&small((8, 4, 20), &[BLINK, BLINK], &crowd), FIRST);
}
#[test]
fn celerity_banners_and_blows_that_do_more_are_the_same() {
    const AZURITE_LION: u32 = 21; // Celerity
    const INNER_FOCUS: u32 = 20086;
    const WHISTLING_BLADE: u32 = 19036;
    const CELESTIAL_PHANTOM: u32 = 117; // kills whatever it damages
    const SIPHON_ENERGY: u32 = 20073;
    const IRONCLIFFE_GUARDIAN: u32 = 17;
    const THOUGHT_EXCHANGE: u32 = 20381;
    const INDOMITABLE_WILL: u32 = 30001; // attack for minions next to our General
    const HORROR: u32 = 335;
    const TIGER: u32 = 10012;
    const LIONHEART_BLESSING: u32 = 20062; // a card for each blow
    const PIERCING_MANTIS: u32 = 19040; // Frenzy
    let there = (8, 4, 20);
    same_as_the_engine(&small(there, &[INNER_FOCUS], &[(AZURITE_LION, 1, 3, 2), (WHISTLING_BLADE, 2, 4, 2)]), FIRST);
    same_as_the_engine(&small(there, &[SIPHON_ENERGY], &[(CELESTIAL_PHANTOM, 2, 4, 2), (IRONCLIFFE_GUARDIAN, 1, 3, 2)]), FIRST);
    same_as_the_engine(&small(there, &[THOUGHT_EXCHANGE, INDOMITABLE_WILL], &[(HORROR, 1, 2, 1), (TIGER, 2, 2, 2)]), FIRST);
    let crowd = [(PIERCING_MANTIS, 1, 2, 2), (WHISTLING_BLADE, 2, 3, 2), (IRONCLIFFE_GUARDIAN, 2, 3, 1), (WHISTLING_BLADE, 2, 3, 3)];
    let mut puzzle = small(there, &[LIONHEART_BLESSING], &crowd);
    puzzle.position.players[0].deck = vec![TIGER; 3];
    same_as_the_engine(&puzzle, FIRST);
}
#[test]
fn inspiring_presence_is_the_same() {
    same_as_the_engine(&known("parity/puzzles.json", "AdvancedLyonarChallenge2"), FIRST);
}
const SHADOW_CREEP: u32 = 40004;
const CURSE_OF_AGONY: u32 = 20070;
const CONSUMING_REBIRTH: u32 = 20166;
#[test]
fn malediction_is_the_same() {
    same_as_the_engine(&known("parity/changed-puzzles.json", "AdvancedAbyssianChallenge1Changed"), FIRST);
}
#[test]
fn curses_and_creep_are_the_same() {
    const DAEMONIC_LURE: u32 = 20049;
    const TIGER: u32 = 10012;
    const WHISTLING_BLADE: u32 = 19036;
    let hand = [CURSE_OF_AGONY, CONSUMING_REBIRTH, DAEMONIC_LURE];
    let board =
        [(TIGER, 1, 6, 2), (TIGER, 2, 7, 2), (WHISTLING_BLADE, 2, 7, 3), (SHADOW_CREEP, 1, 7, 2), (SHADOW_CREEP, 1, 8, 2), (SHADOW_CREEP, 1, 0, 0)];
    for health in 1..=4 {
        same_as_the_engine(&small((8, 2, health), &hand, &board), FIRST);
    }
    // Only the cursed one of these hurts its General as the turn ends, and only from beside it.
    let mut puzzle = small((8, 4, 3), &[CURSE_OF_AGONY], &[(TIGER, 2, 7, 3), (TIGER, 2, 4, 0), (SHADOW_CREEP, 1, 7, 3), (SHADOW_CREEP, 1, 4, 0)]);
    puzzle.position.board.iter_mut().take(2).for_each(|unit| unit.health = Some(1));
    same_as_the_engine(&puzzle, FIRST);
}
#[test]
fn curses_that_do_more_are_refused() {
    const GRASP_OF_AGONY: u32 = 20469; // on any unit, also ours
    const LIONHEART_BLESSING: u32 = 20410;
    const FIREWHIRL: u32 = 20557;
    const FROSTBONE_NAGA: u32 = 11207;
    const DANCING_BLADES: u32 = 11224;
    const CELESTIAL_PHANTOM: u32 = 171;
    let read = |hand: &[u32], board: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small((8, 4, 20), hand, board);
        (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
        let (engine, start) = set_up(&puzzle, SECOND);
        Position::read(&engine, &start).map(|_| ())
    };
    assert_eq!(read(&[GRASP_OF_AGONY], &[]), Ok(()));
    for (other, why) in [
        (LIONHEART_BLESSING, "a card for each blow"),
        (FIREWHIRL, "turn before"),
        (FROSTBONE_NAGA, "hurts as it arrives"),
        (DANCING_BLADES, "hurts as it arrives"),
    ] {
        assert_eq!(read(&[other], &[]), Ok(()));
        let refused = read(&[GRASP_OF_AGONY, other], &[]).unwrap_err();
        assert!(refused.contains("curse") && refused.contains(why), "{refused}");
    }
    assert!(read(&[GRASP_OF_AGONY], &[(CELESTIAL_PHANTOM, 2, 4, 2)]).unwrap_err().contains("whose blows kill"));
}
#[test]
fn creep_and_curses_kill_as_the_turn_ends() {
    if is_missing() {
        return;
    }
    const TIGER: u32 = 10012;
    let ends = |health, hand: &[u32], board: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small((8, 4, health), hand, board);
        puzzle.ends_turn = true;
        for unit in puzzle.position.board.iter_mut().filter(|unit| unit.id == TIGER) {
            unit.health = Some(1);
        }
        answer(&puzzle, FIRST, 0, Luck::Chosen)
    };
    let won = (Status::Solved, true);
    let lost = (Status::Impossible, false);
    // Each tile of creep hurts by 1, however many there are.
    let creep = [(SHADOW_CREEP, 1, 8, 4), (SHADOW_CREEP, 1, 0, 0)];
    assert_eq!([ends(1, &[], &creep), ends(2, &[], &creep)], [won, lost]);
    // A cursed unit that dies of creep hurts its General by 3.
    let beside = [(TIGER, 2, 7, 3), (SHADOW_CREEP, 1, 7, 3)];
    assert_eq!([ends(3, &[CURSE_OF_AGONY], &beside), ends(4, &[CURSE_OF_AGONY], &beside), ends(1, &[], &beside)], [won, lost, lost]);
}
#[test]
fn malediction_is_won() {
    if is_missing() {
        return;
    }
    let puzzle = known("parity/changed-puzzles.json", "AdvancedAbyssianChallenge1Changed");
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::None), (Status::Solved, true));
}
#[test]
fn whoever_has_rush_acts_after_changing_sides() {
    if is_missing() {
        return;
    }
    const THOUGHT_EXCHANGE: u32 = 20381;
    const TIGER: u32 = 10012;
    const HORROR: u32 = 335;
    let mut puzzle = small((7, 2, 3), &[THOUGHT_EXCHANGE], &[(HORROR, 1, 5, 2), (TIGER, 2, 6, 2)]);
    puzzle.position.board[0].exhausted = Some(true);
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::Chosen), (Status::Solved, true));
}
#[test]
fn cards_that_would_be_wrong_are_refused() {
    const REFUSED: [(u32, &str, &str); 3] = [(267, SECOND, "gives others"), (18, FIRST, "gives others"), (11316, SECOND, "gives others")];
    for (id, cards, reason) in REFUSED {
        let mut puzzle = small((8, 4, 20), &[id], &[]);
        if cards == SECOND {
            (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
        }
        let (engine, start) = set_up(&puzzle, cards);
        assert!(Position::read(&engine, &start).is_err_and(|why| why.contains(reason)), "{id}");
    }
}

#[test]
fn what_it_does_not_know_is_refused_by_name() {
    let mut puzzle = ours("lyonar");
    const DARK_TERMINUS: u32 = 20467;
    puzzle.position.players[0].hand.push(DARK_TERMINUS);
    let (engine, start) = set_up(&puzzle, SECOND);
    let name = &engine.context.definition(DARK_TERMINUS).name;
    let why = Position::read(&engine, &start).unwrap_err();
    assert!(why.starts_with(name.as_str()), "{why}");
}

#[test]
fn a_bloodbound_spell_frees_no_place_in_the_hand() {
    const TIGER: u32 = 10012;
    let read = |held: usize| {
        let mut puzzle = small((8, 4, 20), &vec![TIGER; held], &[]);
        let us = &mut puzzle.position.players[0];
        (us.spell_ready, us.deck) = (true, vec![TIGER]);
        // Roar, but it draws a card.
        let changes = json!({"20174": {"targets": "anywhere", "effects": [{"type": "draw", "who": "me"}]}});
        puzzle.cards = changes.as_object().unwrap().clone();
        let (engine, start) = set_up(&puzzle, FIRST);
        Position::read(&engine, &start).map(|_| ())
    };
    assert_eq!(read(5), Ok(()));
    assert_eq!(read(6), Err("a hand that can get too full".into()));
}

/// What the check says of one part of a line.
fn is_needed(puzzle: &Puzzle, line: &str, wanted: fn(&Part) -> bool) -> bool {
    let (engine, start) = set_up(puzzle, SECOND);
    let position = Position::read(&engine, &start).unwrap();
    let (parts, end) = parts_of(&engine, &start, &read_line(line).unwrap()).unwrap();
    assert_eq!(end, End::Wins);
    let part = parts.into_iter().find(|(part, _)| wanted(part)).expect("it in the line");
    let settings = || Settings { seconds: 100.0, threads: 8, seed: 1, log: false, all: false, preparation: Preparation::Usual };
    match &check(&engine, &start, &position, &[part], settings, |_, _, _| {}).unwrap()[..] {
        [Verdict::Needed] => true,
        [Verdict::Without(_)] => false,
        other => panic!("{other:?}"),
    }
}
#[test]
fn it_tells_what_a_line_needs() {
    if is_missing() {
        return;
    }
    const AURYN_NEXUS: u32 = 20406;
    let puzzle = known("duelyst2/puzzles.json", "BeginnerFlyingChallenge1");
    // The General's move at the start does nothing.
    let line = "move 2,2 3,2; play 1 0,2; play 0 0,2; move 0,2 8,2; attack 8,2 7,2";
    assert!(is_needed(&puzzle, line, |part| *part == Part::Play(AURYN_NEXUS)));
    assert!(!is_needed(&puzzle, line, |part| matches!(part, Part::Move(who) if who.id == 60)));
}
#[test]
fn an_ability_counts_only_where_it_makes_a_difference() {
    if is_missing() {
        return;
    }
    const KAIDO_ASSASSIN: u32 = 164;
    const SILVERGUARD_KNIGHT: u32 = 64;
    const REPULSOR_BEAST: u32 = 11165;
    const CREEP: u32 = 40004; // of the first list
    let worked = |name: &str, hand: &[u32], board: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small((8, 4, 1), hand, board);
        let cards = if name == "creep" { FIRST } else { SECOND };
        if cards == SECOND {
            (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
        }
        let (engine, start) = set_up(&puzzle, cards);
        let tally = random_lines(&engine, &start, 1, Duration::from_secs(60), 1, Measure::All).unwrap();
        let count = tally.coverage.0[name];
        assert_eq!((count.there, count.unknown), (1, 0), "{name}");
        count.worked == 1
    };
    // From the front, and from behind.
    assert!(!worked("backstab", &[], &[(KAIDO_ASSASSIN, 1, 3, 0), (SILVERGUARD_KNIGHT, 2, 4, 0)]));
    assert!(worked("backstab", &[], &[(KAIDO_ASSASSIN, 1, 5, 0), (SILVERGUARD_KNIGHT, 2, 4, 0)]));
    // Under nobody, and under their General.
    assert!(!worked("creep", &[], &[(CREEP, 1, 4, 0)]));
    assert!(worked("creep", &[], &[(CREEP, 1, 8, 4)]));
    // Without an enemy that could be moved, and with one.
    assert!(!worked("play: SourceGoes", &[REPULSOR_BEAST], &[]));
    assert!(worked("play: SourceGoes", &[REPULSOR_BEAST], &[(SILVERGUARD_KNIGHT, 2, 3, 2)]));
}
/// Our own units lose the way they attack, and one with Rush that came this turn is tired. Tiles go away, and Generals can be hit.
#[test]
fn silencing_anything_is_the_same() {
    const VALE_HUNTER: u32 = 11170; // ranged
    const KAIDO_ASSASSIN: u32 = 164; // Backstab
    const PIERCING_MANTIS: u32 = 11206; // Frenzy
    const TUSK_BOAR: u32 = 175; // Rush
    const FRIGID_SPINES: u32 = 590;
    const SIPHON_ENERGY: u32 = 20440;
    const EPHEMERAL_SHROUD: u32 = 11169;
    const SUN_BLOOM: u32 = 20411;
    const CHROMATIC_COLD: u32 = 20494;
    const MANA_BURN: u32 = 20479;
    const MANA_TILE: u32 = 40001;
    let positions = [
        (vec![SIPHON_ENERGY, TUSK_BOAR], vec![(PIERCING_MANTIS, 1, 6, 2), (FRIGID_SPINES, 2, 7, 1), (FRIGID_SPINES, 2, 7, 2)]),
        (vec![SIPHON_ENERGY, EPHEMERAL_SHROUD], vec![(VALE_HUNTER, 1, 3, 2), (FRIGID_SPINES, 2, 4, 1)]),
        (vec![SIPHON_ENERGY, MANA_BURN], vec![(KAIDO_ASSASSIN, 1, 5, 2), (KAIDO_ASSASSIN, 1, 3, 2), (FRIGID_SPINES, 2, 4, 2)]),
        (vec![CHROMATIC_COLD, SUN_BLOOM], vec![(TUSK_BOAR, 1, 2, 2), (FRIGID_SPINES, 2, 3, 2), (MANA_TILE, 0, 3, 1)]),
    ];
    std::thread::scope(|scope| {
        for (hand, board) in positions {
            scope.spawn(move || {
                let mut puzzle = small((8, 4, 20), &hand, &board);
                (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
                same_as_the_engine(&puzzle, SECOND);
            });
        }
    });
}
/// A silenced General goes back to the health that the puzzle gives it, not to what its card says.
#[test]
fn a_silenced_general_keeps_its_own_health() {
    const SUN_BLOOM: u32 = 20411;
    const LIGHTBENDER: u32 = 11181;
    for (health, most) in [(8, 8), (30, 40)] {
        let mut puzzle = small((2, 3, health), &[SUN_BLOOM, LIGHTBENDER], &[]);
        for (player, general) in puzzle.position.players.iter_mut().zip([60, 161]) {
            (player.general, player.health, player.max_health) = (general, Some(health), Some(most));
        }
        same_as_the_engine(&puzzle, SECOND);
    }
}
/// Rush can only be lost once: whoever is made ready after that stays ready when silenced again.
#[test]
fn silencing_twice_tires_once() {
    const TUSK_BOAR: u32 = 175;
    const SIPHON_ENERGY: u32 = 20440;
    const INNER_FOCUS: u32 = 20553;
    let mut puzzle = small((8, 4, 20), &[TUSK_BOAR, SIPHON_ENERGY, SIPHON_ENERGY, INNER_FOCUS], &[]);
    (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
    same_as_the_engine(&puzzle, SECOND);
}
/// Shadow Creep of ours goes away as well.
#[test]
fn silencing_creep_is_the_same() {
    const SHADOW_CREEP: u32 = 40004;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const SUN_BLOOM: u32 = 20064;
    let creep = [(SHADOW_CREEP, 1, 2, 2), (SHADOW_CREEP, 1, 2, 3), (SHADOW_CREEP, 1, 3, 2)];
    same_as_the_engine(&small((8, 4, 20), &[EPHEMERAL_SHROUD, SUN_BLOOM], &creep), FIRST);
}
/// Dancing Blades hurts the minion in front of it, also one of ours, but no General.
#[test]
fn damage_in_front_is_the_same() {
    const DANCING_BLADES: u32 = 10959;
    const TIGER: u32 = 10012;
    same_as_the_engine(&small((3, 2, 20), &[DANCING_BLADES], &[(TIGER, 1, 3, 1), (TIGER, 2, 3, 3)]), FIRST);
}
/// A puzzle on Duelyst II's board, with its own Generals.
fn small2(theirs: (i32, i32, i32), hand: &[u32], board: &[(u32, u8, i32, i32)]) -> Puzzle {
    let mut puzzle = small(theirs, hand, board);
    (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
    puzzle
}
/// A wolf comes where Fenrir dies, on its own side and too tired to act, but not if Fenrir is silenced. Who watches summons grows.
#[test]
fn what_a_unit_leaves_is_the_same() {
    const FENRIR: u32 = 569;
    const CHROMATIC_COLD: u32 = 20494;
    const SIPHON_ENERGY: u32 = 20440;
    const INNER_FOCUS: u32 = 20553;
    const PORTAL_GUARDIAN: u32 = 278; // grows when a minion is summoned
    const PIERCING_MANTIS: u32 = 11206; // Frenzy
    std::thread::scope(|scope| {
        for (hand, board) in [
            (vec![SIPHON_ENERGY], vec![(PIERCING_MANTIS, 1, 3, 2), (FENRIR, 2, 4, 2), (FENRIR, 2, 4, 3), (PORTAL_GUARDIAN, 2, 4, 1)]),
            (vec![INNER_FOCUS], vec![(FENRIR, 1, 3, 2), (FENRIR, 2, 4, 2), (PORTAL_GUARDIAN, 1, 3, 1)]),
        ] {
            scope.spawn(move || same_as_the_engine(&small2((2, 3, 20), &hand, &board), SECOND));
        }
        // Silenced by what kills it.
        let mut puzzle = small2((8, 4, 20), &[CHROMATIC_COLD], &[(FENRIR, 2, 2, 2)]);
        puzzle.position.board[0].health = Some(2);
        scope.spawn(move || same_as_the_engine(&puzzle, SECOND));
    });
}
/// It hears of the death that brought it, but not of the second of two that are held back together. A curse can bring it as well.
#[test]
fn a_unit_that_is_left_watches_for_deaths() {
    const SHADOWDANCER: u32 = 375;
    const SHADOW_WATCHER: u32 = 368;
    const RITUAL_BANISHING: u32 = 20466;
    const GRASP_OF_AGONY: u32 = 20469;
    const TEMPEST: u32 = 20405;
    const PLAIN: u32 = 392;
    let mut all = Vec::new();
    for left in [SHADOWDANCER, SHADOW_WATCHER] {
        for hand in [[RITUAL_BANISHING, TEMPEST], [GRASP_OF_AGONY, TEMPEST]] {
            let mut puzzle = small2((8, 0, 20), &hand, &[(PLAIN, 1, 2, 2), (PLAIN, 2, 3, 2), (PLAIN, 2, 4, 2)]);
            puzzle.position.board.iter_mut().for_each(|unit| unit.dying_wish = Some(left));
            puzzle.position.board.iter_mut().for_each(|unit| unit.health = Some(2));
            all.push((puzzle, SECOND));
        }
    }
    all_the_same(all);
}
/// Each that strikes back wears the artifacts down by itself, and only the target of Frenzy strikes back.
#[test]
fn an_artifact_with_blast_is_the_same() {
    const WILDFIRE_ANKH: u32 = 30108;
    const PIERCING_MANTIS: u32 = 11206; // Frenzy
    const VALE_HUNTER: u32 = 11170; // Ranged, with little attack
    let board = [(VALE_HUNTER, 2, 3, 2), (VALE_HUNTER, 2, 4, 2), (VALE_HUNTER, 2, 2, 3), (PIERCING_MANTIS, 1, 1, 3)];
    let mut puzzle = small2((5, 2, 20), &[], &board);
    std::thread::scope(|scope| {
        for durability in 1..=3 {
            puzzle.position.players[0].artifacts = serde_json::from_value(json!([{"id": WILDFIRE_ANKH, "durability": durability}])).unwrap();
            let puzzle = puzzle.clone();
            scope.spawn(move || same_as_the_engine(&puzzle, SECOND));
        }
    });
}
/// Our spells can't be aimed at their Sand Howler, unless it is silenced, but at ours.
#[test]
fn a_unit_that_shrugs_off_spells_is_the_same() {
    const SAND_HOWLER: u32 = 210;
    const PHOENIX_FIRE: u32 = 20081;
    const CHROMATIC_COLD: u32 = 20134;
    const SQUIRE: u32 = 14;
    let board = [(SAND_HOWLER, 2, 3, 2), (SAND_HOWLER, 1, 1, 3), (SQUIRE, 2, 4, 2)];
    same_as_the_engine(&small((8, 4, 20), &[PHOENIX_FIRE, CHROMATIC_COLD], &board), FIRST);
    same_as_the_engine(&small((8, 4, 20), &[PHOENIX_FIRE, CHROMATIC_COLD], &[(SAND_HOWLER, 2, 2, 2)]), FIRST);
}
#[test]
fn a_buff_and_then_a_move_is_the_same() {
    const MIST_DRAGON_SEAL: u32 = 20422;
    const PLAIN: u32 = 570;
    same_as_the_engine(&small2((8, 4, 20), &[MIST_DRAGON_SEAL], &[(PLAIN, 1, 2, 2), (PLAIN, 2, 7, 3)]), SECOND);
}
fn all_the_same(puzzles: Vec<(Puzzle, &'static str)>) {
    std::thread::scope(|scope| {
        for (puzzle, cards) in puzzles {
            scope.spawn(move || same_as_the_engine(&puzzle, cards));
        }
    });
}
/// More attack on their half of the board, and a second move and attack only there. Theirs have it on our half.
#[test]
fn infiltrate_is_the_same() {
    const RHYNO: u32 = 573;
    const CLOAKER: u32 = 571;
    const HEARTH_SISTER: u32 = 583;
    const SIPHON_ENERGY: u32 = 20440;
    const INNER_FOCUS: u32 = 20553;
    const TUSK_BOAR: u32 = 175;
    const MANA_TILE: u32 = 40001;
    all_the_same(vec![
        (small2((8, 4, 20), &[], &[(RHYNO, 1, 4, 2), (TUSK_BOAR, 2, 6, 2)]), SECOND),
        (small2((7, 2, 20), &[HEARTH_SISTER, SIPHON_ENERGY], &[(RHYNO, 1, 5, 2), (TUSK_BOAR, 2, 6, 3)]), SECOND),
        (small2((8, 4, 20), &[HEARTH_SISTER, INNER_FOCUS], &[(CLOAKER, 1, 4, 1), (CLOAKER, 2, 3, 2), (RHYNO, 1, 5, 3)]), SECOND),
        (small2((8, 4, 20), &[HEARTH_SISTER], &[(CLOAKER, 1, 5, 1), (CLOAKER, 2, 2, 3), (MANA_TILE, 0, 1, 1), (MANA_TILE, 0, 1, 3)]), SECOND),
    ]);
}
/// Only Wraithlings of its own side make Black Solus grow.
#[test]
fn watching_for_one_card_is_the_same() {
    const BLACK_SOLUS: u32 = 321;
    const WRAITHLING: u32 = 315;
    const TIGER: u32 = 10012;
    const EPHEMERAL_SHROUD: u32 = 10020;
    let board = [(BLACK_SOLUS, 1, 2, 2), (BLACK_SOLUS, 2, 3, 2)];
    same_as_the_engine(&small((8, 4, 20), &[WRAITHLING, WRAITHLING, TIGER, EPHEMERAL_SHROUD], &board), FIRST);
}
/// The next card from the hand uses it up, whatever it is. A minion with 2 health dies of it, but still does what it does.
#[test]
fn flash_reincarnation_is_the_same() {
    const FLASH_REINCARNATION: u32 = 20112;
    const OVERLOAD: u32 = 20182;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const SILHOUETTE_TRACER: u32 = 19044;
    const ADAMANTINE_CLAWS: u32 = 30012;
    const SUN_BLOOM: u32 = 20064;
    const DANCING_BLADES: u32 = 10959;
    const REPULSOR_BEAST: u32 = 10016;
    const TIGER: u32 = 10012;
    const MANA_TILE: u32 = 40001;
    let board = [(TIGER, 2, 2, 2), (TIGER, 1, 3, 2), (MANA_TILE, 0, 1, 1)];
    let hands: [&[u32]; 5] = [
        &[FLASH_REINCARNATION, EPHEMERAL_SHROUD, EPHEMERAL_SHROUD],
        &[FLASH_REINCARNATION, SILHOUETTE_TRACER, ADAMANTINE_CLAWS],
        &[FLASH_REINCARNATION, SUN_BLOOM, DANCING_BLADES],
        &[FLASH_REINCARNATION, FLASH_REINCARNATION, REPULSOR_BEAST, TIGER],
        &[FLASH_REINCARNATION, OVERLOAD, TIGER],
    ];
    let mut puzzles: Vec<_> = hands.iter().map(|hand| (small((8, 4, 20), hand, &board), FIRST)).collect();
    // Our Bloodbound Spell isn't from the hand, and leaves it.
    let mut puzzle = known("parity/puzzles.json", "BeginnerMagmarChallenge2");
    puzzle.position.players[1].health = Some(25);
    puzzles.push((puzzle, FIRST));
    all_the_same(puzzles);
}
/// As `same_as_the_engine`, from where something has been done that random lines rarely do.
fn same_after(puzzle: &Puzzle, cards: &str, order: Order) {
    if is_missing() {
        return;
    }
    let (engine, start) = set_up(puzzle, cards);
    let after = &orders(&engine, &start, false).unwrap()[&order][0];
    let tally = random_lines(&engine, after, 1, Duration::from_secs(60), 40, Measure::Nothing).unwrap();
    assert!(tally.wrong.is_empty() && tally.positions == 40, "{} {:?}", tally.wrong.join("\n"), tally.refused);
}
/// With cards in the deck, and the next to be drawn last.
fn with_deck(mut puzzle: Puzzle, deck: &[u32]) -> Puzzle {
    puzzle.position.players[0].deck = deck.to_vec();
    puzzle
}
/// One of ours dies, then one of theirs. Whoever grows by deaths counts those that a curse brings as well.
#[test]
fn deaths_one_after_the_other_are_the_same() {
    const SHADOW_WATCHER: u32 = 311;
    const RITUAL_BANISHING: u32 = 20057;
    const TIGER: u32 = 10012;
    const FIRE_SPITTER: u32 = 10017;
    const CROSSBONES: u32 = 10953;
    const SIPHON: u32 = 20073;
    const EPHEMERAL_SHROUD: u32 = 10020;
    let hand = [RITUAL_BANISHING, CURSE_OF_AGONY];
    let near = [(SHADOW_WATCHER, 1, 4, 2), (TIGER, 1, 2, 2), (TIGER, 2, 5, 2), (TIGER, 2, 5, 3), (SHADOW_WATCHER, 1, 4, 3)];
    let ranged = [(FIRE_SPITTER, 2, 3, 2), (TIGER, 2, 3, 3), (SHADOW_WATCHER, 1, 2, 2)];
    all_the_same(vec![
        (small((6, 2, 20), &hand, &near), FIRST),
        (small((6, 2, 20), &hand, &near[..4]), FIRST),
        (small((8, 4, 20), &[CROSSBONES, EPHEMERAL_SHROUD], &ranged), FIRST),
        (small((8, 4, 20), &[CROSSBONES, RITUAL_BANISHING], &ranged), FIRST),
    ]);
    // Whoever is silenced has lost its Ranged.
    same_as_the_engine(&small((8, 4, 20), &[CROSSBONES, SIPHON], &[(FIRE_SPITTER, 2, 2, 2)]), FIRST);
}
/// Void Hunter, also silenced, and one with more to draw than there is.
#[test]
fn cards_for_a_death_are_the_same() {
    const VOID_HUNTER: u32 = 10982;
    const RITUAL_BANISHING: u32 = 20057;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const TIGER: u32 = 10012;
    const SOUL_SCYTHE: u32 = 383;
    const VOID_HUNTER_2: u32 = 11246;
    const TUSK_BOAR: u32 = 175;
    let board = [(VOID_HUNTER, 1, 2, 2), (VOID_HUNTER, 1, 2, 3), (VOID_HUNTER, 2, 3, 2), (TIGER, 2, 3, 3)];
    let scythe = |board: &[(u32, u8, i32, i32)]| {
        with_deck(small2((8, 4, 20), &[SOUL_SCYTHE], board), &[TUSK_BOAR, TUSK_BOAR, VOID_HUNTER_2, TUSK_BOAR, TUSK_BOAR])
    };
    all_the_same(vec![
        (with_deck(small((8, 4, 20), &[RITUAL_BANISHING, EPHEMERAL_SHROUD], &board), &[TIGER, VOID_HUNTER]), FIRST),
        (with_deck(small((8, 4, 20), &[RITUAL_BANISHING], &board), &[TIGER]), FIRST),
        (scythe(&[(VOID_HUNTER_2, 1, 4, 2)]), SECOND),
        // Without anyone to destroy there is nothing to draw either.
        (scythe(&[(TUSK_BOAR, 2, 4, 2)]), SECOND),
    ]);
}
/// Ten attack and ten health in place of its own. What is added before and after stays.
#[test]
fn other_stats_for_our_general_are_the_same() {
    const BOUNDED_LIFEFORCE: u32 = 20118;
    const OVERLOAD: u32 = 20182;
    const GREATER_FORTITUDE: u32 = 20116;
    const TIGER: u32 = 10012;
    let board = [(TIGER, 2, 2, 2), (TIGER, 2, 2, 3)];
    for hand in [&[BOUNDED_LIFEFORCE, OVERLOAD, OVERLOAD][..], &[BOUNDED_LIFEFORCE, GREATER_FORTITUDE]] {
        same_as_the_engine(&small((8, 4, 20), hand, &board), FIRST);
    }
    // Once it has them, silence doesn't take them away.
    const SUN_BLOOM: u32 = 20064;
    same_after(&small((8, 4, 20), &[BOUNDED_LIFEFORCE, SUN_BLOOM], &board), FIRST, Order::Play(BOUNDED_LIFEFORCE, Vec::new()));
}
#[test]
fn double_damage_to_minions_is_the_same() {
    const SCORPION: u32 = 19029;
    const BONE_SWARM: u32 = 20151;
    const TIGER: u32 = 10012;
    const IRONCLIFFE_GUARDIAN: u32 = 17;
    const GREATER_FORTITUDE: u32 = 20116;
    let board = [(SCORPION, 1, 5, 2), (SCORPION, 2, 5, 3), (IRONCLIFFE_GUARDIAN, 2, 6, 2), (TIGER, 2, 7, 3)];
    same_as_the_engine(&small((7, 2, 20), &[BONE_SWARM, GREATER_FORTITUDE], &board), FIRST);
    // Beside their General, with nobody that provokes.
    same_as_the_engine(&small((6, 2, 20), &[GREATER_FORTITUDE], &[(SCORPION, 1, 5, 2), (TIGER, 2, 5, 3)]), FIRST);
}
/// Only its own tribe makes Borean Bear grow.
#[test]
fn watching_for_a_tribe_is_the_same() {
    const BOREAN_BEAR: u32 = 512;
    const CRYSTAL_CLOAKER: u32 = 505;
    const TIGER: u32 = 10012;
    const EPHEMERAL_SHROUD: u32 = 10020;
    let board = [(BOREAN_BEAR, 1, 2, 2), (BOREAN_BEAR, 2, 3, 2)];
    same_as_the_engine(&small((8, 4, 20), &[CRYSTAL_CLOAKER, BOREAN_BEAR, TIGER, EPHEMERAL_SHROUD], &board), FIRST);
}
#[test]
fn puzzles_with_several_rules_are_won() {
    if is_missing() {
        return;
    }
    for (file, name, cards) in [
        ("parity", "BeginnerVetruvianChallenge1", FIRST),
        ("parity", "BeginnerMagmarChallenge2", FIRST),
        ("parity", "BeginnerVanarChallenge5", FIRST),
        ("parity", "BeginnerMagmarChallenge3", FIRST),
        ("parity", "BeginnerVetruvianChallenge4", FIRST),
        ("parity", "BeginnerAbyssianChallenge1", FIRST),
        ("parity", "BeginnerAbyssianChallenge5", FIRST),
        ("duelyst2", "BeginnerVanarChallenge5", SECOND),
    ] {
        assert_eq!(answer(&known(&format!("{file}/puzzles.json"), name), cards, 0, Luck::None), (Status::Solved, true), "{name}");
    }
}
/// Creep has no card in a position, so it is counted by itself.
#[test]
fn creep_is_an_ability_of_a_tile() {
    const SHADOW_CREEP: u32 = 40004;
    let (engine, start) = set_up(&small((8, 4, 20), &[], &[(SHADOW_CREEP, 1, 4, 2)]), FIRST);
    let position = Position::read(&engine, &start).unwrap();
    assert_eq!(abilities_of(&position, Measure::Tiles).len(), 1);
    assert!(abilities_of(&position, Measure::Card(SHADOW_CREEP)).is_empty());
}
/// Each Pandora summons one of seven minions around it as the turn ends: too many ways to go through.
#[test]
fn the_end_of_the_turn_is_left_alone_when_it_isnt_known() {
    const PANDORA: u32 = 11230;
    let mut puzzle = small((8, 4, 20), &[], &[(PANDORA, 1, 3, 2), (PANDORA, 1, 5, 2), (PANDORA, 1, 4, 0), (PANDORA, 1, 4, 4)]);
    (puzzle.position.players[0].general, puzzle.position.players[1].general) = (60, 161);
    let (engine, start) = set_up(&puzzle, SECOND);
    assert!(!Position::read(&engine, &start).unwrap().knows_end);
    same_as_the_engine(&puzzle, SECOND);
}
/// Healing hurts whoever stands next to Sunriser, once for each that is healed.
#[test]
fn damage_for_healing_is_the_same() {
    const SUNRISER: u32 = 74;
    const MARTYRDOM: u32 = 20409;
    const HOLY_IMMOLATION: u32 = 20415;
    const SIPHON_ENERGY: u32 = 20440;
    const TUSK_BOAR: u32 = 175;
    let board = [(SUNRISER, 1, 2, 2), (TUSK_BOAR, 2, 3, 2), (TUSK_BOAR, 2, 3, 3)];
    let theirs = [(SUNRISER, 2, 2, 2), (SUNRISER, 2, 2, 3), (TUSK_BOAR, 1, 3, 2)];
    all_the_same(vec![
        (small2((4, 2, 20), &[MARTYRDOM, HOLY_IMMOLATION], &board), SECOND),
        (small2((8, 4, 20), &[MARTYRDOM, SIPHON_ENERGY], &theirs), SECOND),
    ]);
}
/// Blood Siren heals our General or hurts it, whoever it belongs to. Shadowdancer does both at each death.
#[test]
fn deaths_that_heal_or_hurt_are_the_same() {
    const BLOOD_SIREN: u32 = 370;
    const SHADOWDANCER: u32 = 375;
    const SHADOW_WATCHER: u32 = 368;
    const SIPHON_ENERGY: u32 = 20440;
    const RITUAL_BANISHING: u32 = 20466;
    const GRASP_OF_AGONY: u32 = 20469;
    const EPHEMERAL_SHROUD: u32 = 11169;
    const ASSASSINATION_PROTOCOL: u32 = 20429;
    const SUNSTONE_BRACERS: u32 = 30102;
    const TUSK_BOAR: u32 = 175;
    let sirens = [(BLOOD_SIREN, 1, 2, 2), (BLOOD_SIREN, 1, 2, 3), (TUSK_BOAR, 2, 3, 2)];
    let dancers = [(SHADOWDANCER, 1, 4, 2), (SHADOWDANCER, 1, 4, 4), (TUSK_BOAR, 1, 5, 3), (TUSK_BOAR, 2, 5, 2)];
    // The curse of the first to be destroyed waits for both deaths.
    let watchers = [(SHADOW_WATCHER, 1, 2, 2), (SHADOWDANCER, 1, 2, 3), (TUSK_BOAR, 1, 1, 3), (TUSK_BOAR, 2, 3, 3)];
    let both = [(BLOOD_SIREN, 2, 2, 2), (SHADOWDANCER, 2, 3, 3), (TUSK_BOAR, 2, 2, 3)];
    // Each death wears our artifacts down by one.
    all_the_same(vec![
        (small2((8, 4, 20), &[RITUAL_BANISHING, EPHEMERAL_SHROUD], &sirens), SECOND),
        (small2((8, 2, 20), &[RITUAL_BANISHING, GRASP_OF_AGONY], &dancers), SECOND),
        (small2((8, 2, 20), &[RITUAL_BANISHING, GRASP_OF_AGONY], &watchers), SECOND),
        (small2((8, 2, 20), &[ASSASSINATION_PROTOCOL, EPHEMERAL_SHROUD], &dancers), SECOND),
        (small2((8, 4, 20), &[SUNSTONE_BRACERS, EPHEMERAL_SHROUD], &both), SECOND),
        (small2((8, 4, 20), &[SIPHON_ENERGY], &both[..1]), SECOND),
    ]);
}
/// The curse of our own unit hurts our General before Shadowdancer heals for either death. That shows only if the General dies of it, or
/// has almost all of its health.
#[test]
fn a_curse_hurts_before_deaths_heal() {
    const SHADOWDANCER: u32 = 375;
    const RITUAL_BANISHING: u32 = 20466;
    const GRASP_OF_AGONY: u32 = 20469;
    const TUSK_BOAR: u32 = 175;
    let far = [(SHADOWDANCER, 1, 0, 4), (TUSK_BOAR, 1, 2, 2), (TUSK_BOAR, 2, 7, 0)];
    // Hurt by the curse too, and there after the cursed one.
    let near = [(TUSK_BOAR, 1, 2, 2), (TUSK_BOAR, 2, 7, 0), (SHADOWDANCER, 1, 2, 3), (SHADOWDANCER, 1, 0, 4)];
    let puzzle = |health: i32, theirs: i32, board: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small2((8, 4, theirs), &[GRASP_OF_AGONY, RITUAL_BANISHING], board);
        puzzle.position.players[0].health = Some(health);
        (puzzle, SECOND)
    };
    all_the_same(vec![puzzle(2, 20, &far), puzzle(3, 20, &near), puzzle(24, 20, &far), puzzle(23, 20, &near)]);
    // Both Generals can die: it hurts theirs for each of the two, but not for one that the curse kills after that.
    all_the_same(vec![puzzle(3, 2, &far), puzzle(3, 3, &far), puzzle(3, 4, &near), puzzle(3, 5, &near)]);
}
/// An egg can't act, and comes only if the unit wasn't silenced.
#[test]
fn eggs_are_the_same() {
    const YOUNG_SILITHAR: u32 = 470;
    const SIPHON_ENERGY: u32 = 20440;
    const INNER_FOCUS: u32 = 20553;
    const RITUAL_BANISHING: u32 = 20466;
    let board = [(YOUNG_SILITHAR, 1, 2, 2), (YOUNG_SILITHAR, 2, 2, 3)];
    all_the_same(vec![
        (small2((8, 4, 20), &[RITUAL_BANISHING, INNER_FOCUS], &board), SECOND),
        (small2((8, 4, 20), &[SIPHON_ENERGY], &board), SECOND),
    ]);
}
/// Golem Vanguard makes the other golems on its side provoke, but not once it is silenced or gone.
#[test]
fn provoking_because_of_another_is_the_same() {
    const GOLEM_VANGUARD: u32 = 11205;
    const STORMMETAL_GOLEM: u32 = 11175;
    const SIPHON_ENERGY: u32 = 20440;
    const TUSK_BOAR: u32 = 175;
    let alone = [(STORMMETAL_GOLEM, 2, 2, 2), (GOLEM_VANGUARD, 2, 4, 4), (TUSK_BOAR, 1, 5, 4)];
    let two = [(GOLEM_VANGUARD, 2, 2, 2), (GOLEM_VANGUARD, 2, 3, 3), (TUSK_BOAR, 2, 1, 3)];
    all_the_same(vec![(small2((8, 0, 20), &[SIPHON_ENERGY], &alone), SECOND), (small2((8, 4, 20), &[SIPHON_ENERGY], &two), SECOND)]);
}
/// It takes away all damage to a General, and the card for it. Silence brings neither back.
#[test]
fn no_damage_to_generals_is_the_same() {
    const ASSASSINATION_PROTOCOL: u32 = 20429;
    const LIONHEART_BLESSING: u32 = 20410;
    const SUN_BLOOM: u32 = 20411;
    const TUSK_BOAR: u32 = 175;
    const RHYNO: u32 = 573;
    let near = [(TUSK_BOAR, 1, 2, 2), (TUSK_BOAR, 2, 3, 3)];
    let puzzle = small2((3, 2, 20), &[ASSASSINATION_PROTOCOL, LIONHEART_BLESSING], &near);
    all_the_same(vec![
        (with_deck(puzzle, &[TUSK_BOAR, TUSK_BOAR]), SECOND),
        (small2((3, 2, 20), &[ASSASSINATION_PROTOCOL, SUN_BLOOM], &near), SECOND),
        // Made ready, it has its second move and attack again.
        (small2((7, 2, 20), &[ASSASSINATION_PROTOCOL], &[(RHYNO, 1, 6, 3), (TUSK_BOAR, 2, 7, 3)]), SECOND),
    ]);
}
/// Only those on that half of the board, with the middle column on neither.
#[test]
fn half_of_the_board_is_the_same() {
    const SPIRIT_OF_THE_WILD: u32 = 20506;
    const AVALANCHE: u32 = 20497;
    const TUSK_BOAR: u32 = 175;
    let board = [(TUSK_BOAR, 1, 3, 2), (TUSK_BOAR, 1, 4, 3), (TUSK_BOAR, 1, 5, 2), (TUSK_BOAR, 2, 2, 3)];
    all_the_same(vec![
        (small2((7, 2, 20), &[SPIRIT_OF_THE_WILD], &board[..3]), SECOND),
        (small2((8, 4, 20), &[AVALANCHE], &board[1..]), SECOND),
        (small((7, 2, 20), &[20163], &[(10012, 1, 3, 2), (10012, 1, 5, 2)]), FIRST),
    ]);
}
/// Artifacts from the deck and as good as new, attack for each of them, and double damage from our Bloodbound Spell.
#[test]
fn what_artifacts_do_is_the_same() {
    const ARTIFACT_HUNTER: u32 = 10961;
    const NIGHTFALL_MECHANYST: u32 = 218;
    const AURORAS_TEARS: u32 = 20132;
    const STAFF_OF_YKIR: u32 = 30006;
    const TIGER: u32 = 10012;
    let board = [(TIGER, 2, 2, 2), (TIGER, 2, 1, 3)];
    let mut worn = small((8, 4, 20), &[NIGHTFALL_MECHANYST, AURORAS_TEARS, STAFF_OF_YKIR], &board);
    worn.position.players[0].general = 223;
    let deck = [TIGER, STAFF_OF_YKIR, TIGER, TIGER];
    all_the_same(vec![
        (worn, FIRST),
        (with_deck(small((8, 4, 20), &[ARTIFACT_HUNTER, ARTIFACT_HUNTER], &board[..1]), &deck), FIRST),
        (with_deck(small((8, 4, 20), &[ARTIFACT_HUNTER, AURORAS_TEARS], &board[..1]), &[TIGER]), FIRST),
    ]);
}
#[test]
fn puzzles_two_rules_away_are_won() {
    let puzzles = [
        ("parity", "BeginnerVetruvianChallenge2", FIRST),
        ("parity", "BeginnerVanarChallenge2", FIRST),
        ("parity", "BeginnerVanarChallenge3", FIRST),
        ("parity", "BeginnerAbyssianChallenge3", FIRST),
        ("parity", "BeginnerVanarChallenge4", FIRST),
        ("parity", "BeginnerMagmarChallenge4", FIRST),
        ("parity", "BeginnerRangedChallenge1", FIRST),
        ("parity", "BeginnerSonghaiChallenge1", FIRST),
        ("duelyst2", "BeginnerAbyssianChallenge5", SECOND),
        ("duelyst2", "BeginnerVetruvianChallenge4", SECOND),
        ("duelyst2", "BeginnerLyonarChallenge3", SECOND),
        ("duelyst2", "AdvancedVanarChallenge2", SECOND),
        ("duelyst2", "BeginnerMagmarChallenge4", SECOND),
        ("duelyst2", "BeginnerVanarChallenge3", SECOND),
        ("duelyst2", "BeginnerVanarChallenge6", SECOND),
        ("duelyst2", "BeginnerAbyssianChallenge1", SECOND),
        ("duelyst2", "BeginnerLyonarChallenge4", SECOND),
        ("duelyst2", "MediumSonghaiChallenge1", SECOND),
    ];
    for (file, name, cards) in puzzles {
        assert_eq!(answer(&known(&format!("{file}/puzzles.json"), name), cards, 0, Luck::None), (Status::Solved, true), "{file} {name}");
    }
}
/// Their artifact gives attack, heals for each kill and wears down, but still works for the hit that breaks it.
#[test]
fn an_artifact_of_the_enemy_general_is_the_same() {
    const SPECTRAL_BLADE: u32 = 30112;
    const CRYSTAL_WISP: u32 = 572;
    const PHOENIX_FIRE: u32 = 20423;
    const TUSK_BOAR: u32 = 175;
    const SUNSTONE_BRACERS: u32 = 30102;
    const JOINED: u32 = 11292; // hurts all that stand joined to its target
    let board = [(CRYSTAL_WISP, 1, 2, 1), (CRYSTAL_WISP, 1, 3, 1), (TUSK_BOAR, 1, 4, 2), (CRYSTAL_WISP, 2, 2, 3)];
    let worn = |durability: i32, ours: bool| {
        let mut puzzle = small2((3, 2, 12), &[PHOENIX_FIRE, SPECTRAL_BLADE], &board);
        let artifact: Vec<_> = serde_json::from_value(json!([{"id": SPECTRAL_BLADE, "durability": durability}])).unwrap();
        puzzle.position.players[1].artifacts = artifact.clone();
        if ours {
            puzzle.position.players[0].artifacts = artifact;
        }
        puzzle
    };
    all_the_same(vec![(worn(1, false), SECOND), (worn(2, true), SECOND), (worn(3, false), SECOND)]);
    // Several hits at once would wear it down several times.
    let refused = |id: u32| {
        let mut puzzle = small2((3, 2, 12), &[], &[(id, 1, 2, 1)]);
        puzzle.position.players[1].artifacts = serde_json::from_value(json!([{"id": SUNSTONE_BRACERS, "durability": 3}])).unwrap();
        let (engine, start) = set_up(&puzzle, SECOND);
        Position::read(&engine, &start).err().unwrap_or_default()
    };
    assert_eq!(refused(TUSK_BOAR), "");
    assert!(refused(JOINED).contains("several hits at once"));
}
/// Our artifact heals for the enemy that our General kills, not for those that its curse kills after that.
#[test]
fn our_artifact_heals_only_for_our_kills() {
    const SPECTRAL_BLADE: u32 = 30112;
    const GRASP_OF_AGONY: u32 = 20469;
    const SHADOWDANCER: u32 = 375; // hurts us at each death
    const BLOOD_SIREN: u32 = 370; // hurts us when it dies
    const TUSK_BOAR: u32 = 175;
    let worn = |hand: &[u32], board: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small2((8, 4, 20), hand, board);
        puzzle.position.players[0].health = Some(5);
        puzzle.position.players[0].artifacts = serde_json::from_value(json!([{"id": SPECTRAL_BLADE, "durability": 3}])).unwrap();
        puzzle
    };
    all_the_same(vec![(worn(&[GRASP_OF_AGONY], &[(TUSK_BOAR, 2, 2, 2), (TUSK_BOAR, 2, 3, 2), (TUSK_BOAR, 2, 3, 3)]), SECOND)]);
    // The engine heals before the damage for a death, which could save our General.
    for unit in [SHADOWDANCER, BLOOD_SIREN] {
        let puzzle = worn(&[], &[(TUSK_BOAR, 2, 2, 2), (unit, 2, 5, 2)]);
        all_the_same(vec![(puzzle, SECOND)]);
    }
}
/// What heals our General and what hurts it at the same deaths, in the engine's order, also with a curse, silence, or two deaths in turn.
#[test]
fn healing_and_damage_for_the_same_deaths_are_the_same() {
    const SHADOWDANCER: u32 = 375;
    const BLOOD_SIREN: u32 = 370;
    const PLAIN: u32 = 392;
    const TEMPEST: u32 = 20405; // 2 damage to everybody
    const GRASP_OF_AGONY: u32 = 20469;
    const RITUAL_BANISHING: u32 = 20466;
    const CHROMATIC_COLD: u32 = 20494; // silence
    const SYNAPTIC_ARBITRAGE: u32 = 20544; // changes sides
    let mut all = Vec::new();
    for hand in [[TEMPEST, GRASP_OF_AGONY], [RITUAL_BANISHING, TEMPEST], [CHROMATIC_COLD, GRASP_OF_AGONY], [SYNAPTIC_ARBITRAGE, CHROMATIC_COLD]] {
        for theirs in [SHADOWDANCER, BLOOD_SIREN] {
            let board = [(SHADOWDANCER, 1, 2, 2), (theirs, 2, 3, 2), (PLAIN, 1, 2, 3), (PLAIN, 2, 3, 3)];
            let mut puzzle = small2((8, 0, 20), &hand, &board);
            puzzle.position.players[0].health = Some(3);
            all.push((puzzle, SECOND));
        }
    }
    all_the_same(all);
}
/// Silence leaves the curse of the original game where it is.
#[test]
fn a_curse_that_silence_leaves_is_the_same() {
    const CURSE_OF_AGONY: u32 = 20070;
    const SIPHON_ENERGY: u32 = 20073;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const PHOENIX_FIRE: u32 = 20081;
    const TIGER: u32 = 10012;
    let mut all = Vec::new();
    for silence in [SIPHON_ENERGY, EPHEMERAL_SHROUD] {
        let board = [(TIGER, 2, 5, 2), (TIGER, 2, 6, 2), (TIGER, 1, 5, 3)];
        let puzzle = small((4, 2, 20), &[CURSE_OF_AGONY, silence, PHOENIX_FIRE], &board);
        all.push((puzzle, FIRST));
    }
    all_the_same(all);
}
/// An enemy that is cursed can become ours, which is refused before anything is played.
#[test]
fn a_curse_that_changes_sides_is_ours() {
    const CURSE_OF_AGONY: u32 = 20070;
    const THOUGHT_EXCHANGE: u32 = 20381;
    const DANCING_BLADES: u32 = 10959; // hurts whoever is in front of it as it arrives
    const TIGER: u32 = 10012;
    let read = |hand: &[u32]| {
        let puzzle = small((4, 2, 20), hand, &[(TIGER, 1, 2, 2), (TIGER, 2, 3, 2)]);
        let (engine, start) = set_up(&puzzle, FIRST);
        Position::read(&engine, &start).map(|_| ())
    };
    assert!(read(&[CURSE_OF_AGONY, THOUGHT_EXCHANGE, DANCING_BLADES]).is_err_and(|why| why.contains("a curse on our own unit")));
    assert_eq!(read(&[CURSE_OF_AGONY, DANCING_BLADES]), Ok(()));
    assert_eq!(read(&[CURSE_OF_AGONY, THOUGHT_EXCHANGE]), Ok(()));
}
/// It can be ours at first and change sides, before or after it is cursed.
#[test]
fn a_curse_on_a_unit_given_away_kills_as_the_turn_ends() {
    const CURSE_OF_AGONY: u32 = 20070;
    const THOUGHT_EXCHANGE: u32 = 20381;
    const TIGER: u32 = 10012;
    let board = [(TIGER, 1, 4, 2), (TIGER, 2, 5, 2), (SHADOW_CREEP, 1, 4, 2)];
    let mut puzzle = small((5, 3, 3), &[CURSE_OF_AGONY, THOUGHT_EXCHANGE], &board);
    puzzle.position.board[0].health = Some(1);
    same_as_the_engine(&puzzle, FIRST);
}
/// Which of two Blood Sirens came first isn't known if both come during the turn.
#[test]
fn new_sirens_on_both_sides_are_refused() {
    const BLOOD_SIREN: u32 = 370;
    const TEMPEST: u32 = 20405;
    const PLAIN: u32 = 392;
    let position = |hand: &[u32], left: Option<u32>| {
        let mut puzzle = small2((8, 0, 20), hand, &[(PLAIN, 2, 3, 2), (61, 1, 2, 2)]);
        puzzle.position.players[0].health = Some(4);
        puzzle.position.board[0].health = Some(1);
        puzzle.position.board[0].dying_wish = left;
        puzzle
    };
    let both = position(&[BLOOD_SIREN, TEMPEST], Some(BLOOD_SIREN));
    let (engine, start) = set_up(&both, SECOND);
    assert!(Position::read(&engine, &start).is_err_and(|why| why.contains("something else that comes of it")));
    all_the_same(vec![(position(&[BLOOD_SIREN, TEMPEST], None), SECOND), (position(&[TEMPEST], Some(BLOOD_SIREN)), SECOND)]);
}
/// A minion with a target or with something as it arrives, and a spell with a second choice: everybody is told of the death once that is done,
/// before the unit comes that the dead one leaves, and before its curse.
#[test]
fn deaths_that_are_held_back_are_the_same() {
    const BLOODTEAR_ALCHEMIST: u32 = 11217;
    const DANCING_BLADES: u32 = 11224;
    const SOUL_SCYTHE: u32 = 383;
    const DAEMONIC_LURE: u32 = 20458;
    const ZEN_RUI: u32 = 11258;
    const FIRST_ALCHEMIST: u32 = 19052;
    const FIRST_SHADOWDANCER: u32 = 318;
    const FIRST_CURSE: u32 = 20070;
    const GRASP_OF_AGONY: u32 = 20469;
    const SHADOWDANCER: u32 = 375;
    const SHADOW_WATCHER: u32 = 368;
    const PLAIN: u32 = 392;
    let mut all = Vec::new();
    for card in [BLOODTEAR_ALCHEMIST, DANCING_BLADES, SOUL_SCYTHE, DAEMONIC_LURE] {
        for left in [SHADOWDANCER, SHADOW_WATCHER] {
            let mut puzzle = small2((8, 0, 20), &[card], &[(PLAIN, 2, 3, 2), (PLAIN, 1, 2, 3), (SHADOWDANCER, 1, 0, 0), (SHADOWDANCER, 2, 8, 4)]);
            for unit in &mut puzzle.position.board[..2] {
                unit.health = Some(1);
                unit.dying_wish = Some(left);
            }
            all.push((puzzle, SECOND));
        }
    }
    let mut taken = small2((8, 0, 20), &[GRASP_OF_AGONY, ZEN_RUI], &[(BLOODTEAR_ALCHEMIST, 2, 3, 2), (SHADOWDANCER, 2, 3, 3)]);
    taken.position.board[1].health = Some(1);
    all.push((taken, SECOND));
    // The curse of the original game is only for enemies.
    let mut first = small((8, 0, 20), &[FIRST_CURSE, FIRST_ALCHEMIST], &[(FIRST_ALCHEMIST, 2, 3, 2), (FIRST_SHADOWDANCER, 2, 3, 3)]);
    first.position.board.iter_mut().for_each(|unit| unit.health = Some(1));
    all.push((first, FIRST));
    all_the_same(all);
}
/// If the card itself kills a General, the game is over before the Blood Siren that dies with it hurts ours.
#[test]
fn the_game_ends_before_deaths_that_are_held_back() {
    const FROSTBONE_NAGA: u32 = 11207;
    const BLOOD_SIREN: u32 = 370;
    const PLAIN: u32 = 392;
    let mut puzzle = small2((3, 1, 2), &[FROSTBONE_NAGA], &[(BLOOD_SIREN, 2, 3, 3)]);
    puzzle.position.players[0].health = Some(1);
    puzzle.position.players[0].at = serde_json::from_value(json!({"x": 1, "y": 1})).unwrap();
    let mut left = small2((3, 1, 2), &[FROSTBONE_NAGA], &[(PLAIN, 2, 3, 3)]);
    left.position.board[0].health = Some(1);
    left.position.board[0].dying_wish = Some(BLOOD_SIREN);
    all_the_same(vec![(puzzle, SECOND), (left, SECOND)]);
}
/// Whoever is left by another can go to the hand, also if that isn't printed on the card of the dead one.
#[test]
fn a_unit_that_is_left_goes_to_the_hand() {
    const ICE_CAGE: u32 = 20160;
    const PLAIN: u32 = 14;
    const TIGER: u32 = 10012;
    let mut puzzle = small((8, 0, 20), &[ICE_CAGE], &[(PLAIN, 1, 2, 2), (PLAIN, 2, 3, 2)]);
    puzzle.position.board[0].health = Some(1);
    puzzle.position.board[0].dying_wish = Some(TIGER);
    all_the_same(vec![(puzzle, FIRST)]);
}
/// Frostbone Naga, Firewhirl and Entropic Decay kill tile by tile, not in the order in which units came to the board.
#[test]
fn several_that_die_tile_by_tile_are_refused() {
    const FROSTBONE_NAGA: u32 = 11207;
    const FIREWHIRL: u32 = 20557;
    const ENTROPIC_DECAY: u32 = 20445;
    const BLOOD_SIREN: u32 = 370;
    for card in [FROSTBONE_NAGA, FIREWHIRL, ENTROPIC_DECAY] {
        let both = small2((8, 2, 2), &[card], &[(BLOOD_SIREN, 2, 3, 3), (BLOOD_SIREN, 1, 3, 2)]);
        let (engine, start) = set_up(&both, SECOND);
        assert!(Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED)), "{card}");
        all_the_same(vec![(small2((8, 2, 2), &[card], &[(BLOOD_SIREN, 2, 3, 3), (BLOOD_SIREN, 2, 3, 2)]), SECOND)]);
    }
}
/// Two Blood Sirens die at once, and only one of them has changed sides: one heals our General and the other hurts it.
#[test]
fn sirens_on_both_sides_after_an_exchange_are_the_same() {
    const SYNAPTIC_ARBITRAGE: u32 = 20544;
    const TEMPEST: u32 = 20405; // 2 damage to everybody
    const BLOOD_SIREN: u32 = 370;
    const PLAIN: u32 = 392;
    // The first can be exchanged for ours, the second is too far away.
    let (near, far) = ((BLOOD_SIREN, 2, 3, 2), (BLOOD_SIREN, 2, 6, 4));
    let mut all = Vec::new();
    for sirens in [[near, far], [far, near]] {
        for health in [3, 4, 25] {
            let mut puzzle = small2((8, 0, 20), &[SYNAPTIC_ARBITRAGE, TEMPEST], &[(PLAIN, 1, 2, 2), sirens[0], sirens[1]]);
            puzzle.position.players[0].health = Some(health);
            all.push((puzzle, SECOND));
        }
    }
    all_the_same(all);
}
/// Attack for all our other minions or for those near, and damage in the column of the enemy General.
#[test]
fn attack_for_minions_and_damage_in_a_column_are_the_same() {
    const RAZORBACK: u32 = 513;
    const WARBIRD: u32 = 501; // the General whose Bloodbound Spell it is
    const TIGER: u32 = 10012;
    const RAZORBACK_2: u32 = 579;
    const PRIMUS_FIST: u32 = 11203;
    const CRYSTAL_WISP: u32 = 572;
    let mut column =
        small((4, 2, 20), &[RAZORBACK, TIGER], &[(TIGER, 2, 4, 0), (TIGER, 2, 4, 3), (TIGER, 2, 5, 2), (TIGER, 1, 4, 1), (TIGER, 1, 7, 4)]);
    column.position.players[0].general = WARBIRD;
    column.position.players[0].spell_ready = true;
    let near = [(CRYSTAL_WISP, 1, 2, 2), (CRYSTAL_WISP, 1, 4, 2), (CRYSTAL_WISP, 2, 3, 3)];
    all_the_same(vec![(column, FIRST), (small2((5, 2, 20), &[RAZORBACK_2, PRIMUS_FIST], &near), SECOND)]);
}
const HORN_OF_THE_FORSAKEN: u32 = 30005;
const SHIELDMASTER: u32 = 19027; // provokes
const TIGER_CUB: u32 = 11113; // can act at once
const TIGER: u32 = 10012;
const ROCK: u32 = 19026; // provokes, 1/4
/// A Wraithling comes next to our General when that does damage, also where the attack has just killed someone.
#[test]
fn a_unit_that_comes_by_chance_is_the_same() {
    const BLACK_SOLUS: u32 = 321; // grows with each Wraithling
    const MANA_TILE: u32 = 40001;
    let board = [(BLACK_SOLUS, 1, 4, 3), (TIGER_CUB, 2, 1, 1), (SHIELDMASTER, 2, 2, 2), (MANA_TILE, 0, 0, 2)];
    let mut cornered = small((8, 4, 20), &[HORN_OF_THE_FORSAKEN], &[(SHIELDMASTER, 2, 0, 1), (SHIELDMASTER, 2, 1, 0), (SHIELDMASTER, 2, 1, 1)]);
    (cornered.position.players[0].at.x, cornered.position.players[0].at.y) = (0, 0);
    all_the_same(vec![(small((8, 4, 20), &[HORN_OF_THE_FORSAKEN, TIGER_CUB], &board), FIRST), (cornered, FIRST)]);
}
/// The Wraithling of an artifact can go back to the hand like any other minion, and be played again.
#[test]
fn a_unit_of_an_artifact_comes_back_to_the_hand() {
    const ICE_CAGE: u32 = 20160;
    const BOREAN_BEAR: u32 = 512; // hears of whoever is summoned
    const FLASH_REINCARNATION: u32 = 20112;
    let puzzle = small((2, 1, 20), &[HORN_OF_THE_FORSAKEN, ICE_CAGE], &[]);
    let worn = json!([{"id": HORN_OF_THE_FORSAKEN, "durability": 3}]);
    let mut wears = small((2, 1, 20), &[ICE_CAGE], &[]);
    wears.position.players[0].artifacts = serde_json::from_value(worn).unwrap();
    for puzzle in [&puzzle, &wears] {
        same_as_the_engine(puzzle, FIRST);
        if is_missing() {
            return;
        }
        let (engine, start) = set_up(puzzle, FIRST);
        assert!(!Position::read(&engine, &start).unwrap().loses_track());
    }
    // It would die as it arrives. That is seen from the start.
    let hand = [HORN_OF_THE_FORSAKEN, ICE_CAGE, FLASH_REINCARNATION];
    assert!(is_untried(&small((2, 1, 20), &hand, &[(BOREAN_BEAR, 1, 0, 3)]), FIRST));
}
/// Our General can't get away from who provokes it. A Tiger Cub reaches the enemy only from next to a Wraithling on the
/// right side of our General, so that isn't a win.
#[test]
fn a_win_doesnt_depend_on_where_a_unit_comes_by_chance() {
    if is_missing() {
        return;
    }
    let mut puzzle = small((6, 2, 2), &[HORN_OF_THE_FORSAKEN, TIGER_CUB], &[(SHIELDMASTER, 2, 0, 2)]);
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::None).0, Status::Impossible);
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::Chosen), (Status::Solved, false));
    // One tile nearer it doesn't need the Wraithling.
    puzzle.position.players[1].at.x = 5;
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::None), (Status::Solved, true));
    // Our General makes room for the Tiger, but the Wraithling could take it.
    let mut puzzle = small((0, 0, 3), &[], &[(TIGER, 2, 0, 1), (TIGER, 2, 1, 0), (TIGER_CUB, 2, 1, 1), (TIGER, 1, 3, 1)]);
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::None), (Status::Solved, true));
    puzzle.position.players[0].artifacts = serde_json::from_value(json!([{"id": HORN_OF_THE_FORSAKEN, "durability": 3}])).unwrap();
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::None).0, Status::Impossible);
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::Chosen), (Status::Solved, false));
}
/// A card has to take the unit that came by chance if nobody else can be chosen, or if it is the weakest. Without luck it
/// isn't played then.
#[test]
fn a_unit_that_comes_by_chance_can_be_the_only_choice() {
    const NATURAL_SELECTION: u32 = 20125;
    const SONGWEAVER: u32 = 10992; // for an ally next to it
    const ELUCIDATOR: u32 = 407;
    const PHALANXAR: u32 = 406;
    const WRAITHLING: u32 = 315;
    if is_missing() {
        return;
    }
    // Our General has to kill the Wraithling before an Elucidator is the weakest.
    let board = [(ELUCIDATOR, 2, 0, 1), (ELUCIDATOR, 2, 1, 0), (ELUCIDATOR, 2, 1, 1), (PHALANXAR, 1, 3, 1), (WRAITHLING, 2, 2, 3)];
    let mut puzzle = small((0, 0, 3), &[NATURAL_SELECTION], &board);
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::None), (Status::Solved, true));
    let horn = json!([{"id": HORN_OF_THE_FORSAKEN, "durability": 3}]);
    puzzle.position.players[0].artifacts = serde_json::from_value(horn.clone()).unwrap();
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::None).0, Status::Impossible);

    // Our General attacks, and a Tiger leaves 0,2, where the Wraithling can't be. Then Songweaver is played.
    let can_play = |ours: &[(u32, u8, i32, i32)], tiles: &[usize]| {
        let mut puzzle = small((8, 4, 20), &[SONGWEAVER], &[&[(SHIELDMASTER, 2, 2, 2), (TIGER, 1, 0, 2)], ours].concat());
        puzzle.position.players[0].artifacts = serde_json::from_value(horn.clone()).unwrap();
        let (engine, start) = set_up(&puzzle, FIRST);
        let position = Position::read(&engine, &start).unwrap();
        let mut game = Game::new(&position, 3, Luck::None, true);
        game.must_do(0, &Order::Attack(7, 12));
        game.must_do(1, &Order::Move(2, 4));
        game.must_do(2, &Order::Play(SONGWEAVER, tiles.to_vec()));
        let settings = Settings { seconds: 100.0, threads: 8, seed: 1, log: false, all: false, preparation: Preparation::Usual };
        solve_or_remember(&game.model.bytes(), settings).unwrap().status
    };
    assert_eq!(can_play(&[], &[2]), Status::Impossible);
    assert_eq!(can_play(&[(TIGER, 1, 0, 1)], &[2, 1]), Status::Solved);
    // Next to another Tiger, too far from our General for the Wraithling.
    assert_eq!(can_play(&[(TIGER, 1, 6, 1)], &[36, 31]), Status::Solved);
}
/// Nothing hurts it this turn, unless it is silenced. More attack for all, but more health only for a tribe.
#[test]
fn a_unit_that_nothing_hurts_is_the_same() {
    const ELEMENTAL_FURY: u32 = 20137;
    const PERMAFROST_SHIELD: u32 = 20135;
    const CHROMATIC_COLD: u32 = 20494;
    const BOUNDLESS_COURAGE: u32 = 20498;
    const FROSTFIRE: u32 = 20496;
    const CONCEALING_SHROUD: u32 = 20228;
    const SNOWPIERCER: u32 = 30015;
    const BOREAN_BEAR: u32 = 512; // of the tribe
    const PHOENIX_FIRE: u32 = 20423;
    const ABYSSIAN_STRENGTH: u32 = 20089; // only for Wraithlings
    const WRAITHLING: u32 = 315;
    const DEADLY: u32 = 117; // kills whatever it hurts
    const TUSK_BOAR: u32 = 175;
    let board = [(BOREAN_BEAR, 1, 2, 2), (TIGER, 1, 3, 3), (SHIELDMASTER, 2, 3, 2)];
    let deadly = [(BOREAN_BEAR, 1, 2, 2), (WRAITHLING, 1, 3, 3), (DEADLY, 2, 3, 2)];
    let boars = [(TUSK_BOAR, 1, 2, 2), (TUSK_BOAR, 2, 3, 2)];
    all_the_same(vec![
        (small((8, 4, 20), &[ELEMENTAL_FURY, PERMAFROST_SHIELD], &board), FIRST),
        (small((8, 4, 20), &[CONCEALING_SHROUD, SNOWPIERCER], &board), FIRST),
        (small((8, 4, 20), &[ELEMENTAL_FURY, ABYSSIAN_STRENGTH], &deadly), FIRST),
        (small2((8, 4, 20), &[BOUNDLESS_COURAGE, CHROMATIC_COLD, FROSTFIRE], &boars), SECOND),
        (small2((8, 4, 20), &[BOUNDLESS_COURAGE, PHOENIX_FIRE], &boars), SECOND),
    ]);
}
/// Bounded Lifeforce gives our General more health than its maximum was, also beside a unit that can heal it.
#[test]
fn a_new_maximum_counts_for_healing() {
    const BLOOD_SIREN: u32 = 370;
    const BOUNDED_LIFEFORCE: u32 = 20482;
    const TUSK_BOAR: u32 = 175;
    let mut puzzle = small2((8, 4, 20), &[BOUNDED_LIFEFORCE], &[(BLOOD_SIREN, 1, 2, 2), (TUSK_BOAR, 2, 3, 2)]);
    (puzzle.position.players[0].health, puzzle.position.players[0].max_health) = (Some(3), Some(3));
    all_the_same(vec![(puzzle, SECOND)]);
}
/// Whenever a unit dies, a Bloodmoon Priestess brings a Wraithling by chance. The model stops there, unless the
/// Priestess dies with it or is silenced, or the game is over.
#[test]
fn nothing_is_won_after_a_death_that_brings_a_unit() {
    const PRIESTESS: u32 = 310;
    const PLASMA_STORM: u32 = 20122;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const RITUAL_BANISHING: u32 = 20057;
    const FLASH_REINCARNATION: u32 = 20112;
    let board = [(PRIESTESS, 2, 3, 2), (TIGER, 2, 3, 3), (TIGER, 1, 2, 3), (SHIELDMASTER, 1, 2, 1)];
    all_the_same(vec![
        (small((8, 4, 20), &[PLASMA_STORM, EPHEMERAL_SHROUD], &board), FIRST),
        (small((8, 4, 20), &[RITUAL_BANISHING, FLASH_REINCARNATION, TIGER_CUB], &board), FIRST),
    ]);
    if is_missing() {
        return;
    }
    // Only a Tiger Cub's death makes room for our Tiger.
    let blocked = |priestess: &[(u32, u8, i32, i32)]| {
        let walls = [(TIGER, 2, 0, 1), (TIGER, 2, 1, 0), (TIGER_CUB, 2, 1, 1), (TIGER, 1, 3, 1)];
        small((0, 0, 3), &[], &[&walls, priestess].concat())
    };
    assert_eq!(answer(&blocked(&[]), FIRST, 0, Luck::None), (Status::Solved, true));
    let watched = blocked(&[(PRIESTESS, 2, 7, 2)]);
    assert_eq!(answer(&watched, FIRST, 0, Luck::Chosen).0, Status::Impossible);
    let (engine, start) = set_up(&watched, FIRST);
    assert!(Position::read(&engine, &start).unwrap().loses_track());
    // Silenced she brings nobody.
    let mut near = blocked(&[(PRIESTESS, 2, 4, 0)]);
    assert_eq!(answer(&near, FIRST, 0, Luck::None).0, Status::Impossible);
    near.position.players[0].hand = vec![EPHEMERAL_SHROUD];
    assert_eq!(answer(&near, FIRST, 0, Luck::None), (Status::Solved, true));
    // The last blow may kill others too: nothing comes after it.
    let last = small((7, 2, 2), &[20044], &[(TIGER, 2, 6, 0), (PRIESTESS, 2, 8, 4)]);
    assert_eq!(answer(&last, FIRST, 0, Luck::None), (Status::Solved, true));
}
/// A Coiled Crawler takes the only artifact of the enemy General. With two it is by chance which.
#[test]
fn taking_an_artifact_away_is_the_same() {
    const COILED_CRAWLER: u32 = 10957;
    const SPECTRAL_BLADE: u32 = 30014;
    const SNOWPIERCER: u32 = 30015;
    let worn = |artifacts: serde_json::Value| {
        let mut puzzle = small((3, 2, 12), &[COILED_CRAWLER], &[(TIGER, 1, 2, 1), (TIGER, 1, 3, 1)]);
        puzzle.position.players[1].artifacts = serde_json::from_value(artifacts).unwrap();
        puzzle
    };
    let blade = json!({"id": SPECTRAL_BLADE, "durability": 2});
    all_the_same(vec![(worn(json!([blade])), FIRST)]);
    let (engine, start) = set_up(&worn(json!([blade, {"id": SNOWPIERCER, "durability": 2}])), FIRST);
    assert!(Position::read(&engine, &start).unwrap_err().contains("one of several artifacts"));
}
/// Before a spell does anything, some units grow, and others hurt the enemy General and heal ours. Immunity that the spell
/// gives is there first.
#[test]
fn watching_for_spells_is_the_same() {
    const CHAKRI_AVATAR: u32 = 115;
    const MAGE_OF_FOUR_WINDS: u32 = 116;
    const PHOENIX_FIRE: u32 = 20081;
    const MANA_VORTEX: u32 = 20085;
    const LASTING_JUDGEMENT: u32 = 20046; // 3 attack for 3 health
    const SUN_BLOOM: u32 = 20064; // silences four tiles
    const TEMPEST: u32 = 20044; // hurts everyone
    const FOUR_WINDS_MAGUS: u32 = 170;
    const OWLBEAST_ADEPT: u32 = 11283; // also for each spell of the other side
    const BOUNDLESS_COURAGE: u32 = 20498; // immunity
    const SECOND_VORTEX: u32 = 20428;
    let board = [(CHAKRI_AVATAR, 1, 2, 2), (MAGE_OF_FOUR_WINDS, 1, 2, 3), (CHAKRI_AVATAR, 2, 4, 2), (TIGER, 2, 3, 2)];
    let mut hurt = small((8, 4, 8), &[PHOENIX_FIRE, MANA_VORTEX, SUN_BLOOM, LASTING_JUDGEMENT], &board);
    (hurt.position.players[0].health, hurt.position.players[0].spell_ready) = (Some(24), true);
    let mut frail = small((8, 4, 8), &[TEMPEST, PHOENIX_FIRE, MANA_VORTEX], &board);
    frail.position.players[0].health = Some(2);
    let board = [(FOUR_WINDS_MAGUS, 1, 2, 2), (OWLBEAST_ADEPT, 1, 2, 3), (OWLBEAST_ADEPT, 2, 3, 2)];
    let mut second = small((8, 4, 8), &[BOUNDLESS_COURAGE, SECOND_VORTEX], &board);
    (second.position.players[0].general, second.position.players[1].general) = (60, 161);
    all_the_same(vec![(hurt, FIRST), (frail, FIRST), (second, SECOND)]);
}
/// Health taken away kills, also a wall, and silence brings it back.
#[test]
fn losing_health_for_attack_is_the_same() {
    const ARCLYTE_SENTINEL: u32 = 12;
    const LASTING_JUDGEMENT: u32 = 20046;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const BONECHILL_BARRIER: u32 = 525;
    const SHADOWDANCER: u32 = 318;
    let board = [(TIGER, 1, 2, 2), (BONECHILL_BARRIER, 2, 2, 3), (SHIELDMASTER, 2, 3, 2), (SHADOWDANCER, 1, 0, 2)];
    all_the_same(vec![
        (small((8, 4, 20), &[ARCLYTE_SENTINEL, LASTING_JUDGEMENT, EPHEMERAL_SHROUD], &board), FIRST),
        (small((8, 4, 20), &[ARCLYTE_SENTINEL, ARCLYTE_SENTINEL], &board), FIRST),
    ]);
}
/// Sunstone Templar silences whoever it attacks, before the blow and before the answer, and whoever it strikes back at.
#[test]
fn silence_by_attacking_is_the_same() {
    const SUNSTONE_TEMPLAR: u32 = 10;
    const BONECHILL_BARRIER: u32 = 525;
    const LASTING_JUDGEMENT: u32 = 20046;
    const FLASH_REINCARNATION: u32 = 20112;
    const ROGUE_WARDEN: u32 = 19032;
    const SPECTRAL_BLADE: u32 = 30014;
    const MANA_VORTEX: u32 = 20085;
    let board = [(SUNSTONE_TEMPLAR, 1, 3, 2), (BONECHILL_BARRIER, 2, 4, 1), (SUNSTONE_TEMPLAR, 2, 4, 3), (ROGUE_WARDEN, 2, 4, 2)];
    let given = small((5, 0, 20), &[LASTING_JUDGEMENT], &board);
    let mut worn = small((4, 2, 20), &[LASTING_JUDGEMENT], &[(SUNSTONE_TEMPLAR, 1, 3, 2), (SUNSTONE_TEMPLAR, 1, 3, 3)]);
    worn.position.players[1].artifacts = serde_json::from_value(json!([{"id": SPECTRAL_BLADE, "durability": 2}])).unwrap();
    let theirs = [(SUNSTONE_TEMPLAR, 2, 2, 2), (TIGER, 1, 3, 2), (ROGUE_WARDEN, 1, 1, 0)];
    let mut struck = small((8, 4, 20), &[FLASH_REINCARNATION, MANA_VORTEX, LASTING_JUDGEMENT], &theirs);
    struck.position.players[0].spell_ready = true; // more attack, to be lost again
    all_the_same(vec![(given, FIRST), (worn, FIRST), (struck, FIRST)]);
}
/// Whoever has Ranged has to attack a Wind Stopper from anywhere, or who provokes it next to it, unless it is silenced.
#[test]
fn luring_those_with_ranged_is_the_same() {
    const WIND_STOPPER: u32 = 19010;
    const ROGUE_WARDEN: u32 = 19032;
    const EPHEMERAL_SHROUD: u32 = 10020;
    let board = [(WIND_STOPPER, 2, 5, 2), (ROGUE_WARDEN, 1, 2, 3), (ROGUE_WARDEN, 1, 3, 1), (SHIELDMASTER, 2, 2, 1), (TIGER, 2, 6, 2)];
    let other = [(WIND_STOPPER, 2, 3, 2), (WIND_STOPPER, 2, 5, 2), (ROGUE_WARDEN, 1, 2, 3), (WIND_STOPPER, 1, 0, 0), (ROGUE_WARDEN, 2, 6, 4)];
    all_the_same(vec![(small((8, 4, 20), &[], &board), FIRST), (small((8, 4, 20), &[EPHEMERAL_SHROUD, EPHEMERAL_SHROUD], &other), FIRST)]);
}
const SIPHON_ENERGY: u32 = 20440; // silences
const REAPER: u32 = 379; // Reaper of the Nine Moons
const TIGER2: u32 = 11162; // 3 attack, 2 health, can act at once
/// Reaper of the Nine Moons brings the General of the other side to where it dies, unless it is silenced.
#[test]
fn a_general_that_goes_where_a_unit_dies_is_the_same() {
    const GRASP_OF_AGONY: u32 = 20469;
    let board = |mine: u8| [(REAPER, mine, 4, 2), (TIGER2, 3 - mine, 5, 2), (TIGER2, 3 - mine, 5, 3)];
    all_the_same(vec![
        // The cursed one dies together with the Reaper, near its General or far from it.
        (small2((6, 2, 20), &[GRASP_OF_AGONY], &board(1)), SECOND),
        (small2((8, 4, 20), &[GRASP_OF_AGONY], &board(1)), SECOND),
        (small2((8, 4, 20), &[GRASP_OF_AGONY], &board(2)), SECOND),
        (small2((8, 4, 20), &[SIPHON_ENERGY], &board(1)), SECOND),
        (small2((8, 4, 20), &[SIPHON_ENERGY], &board(2)), SECOND),
    ]);
}
/// Deathfire Crescendo, also for a unit that was silenced before, and lost by silence after it.
#[test]
fn something_for_each_death_is_the_same() {
    const DEATHFIRE_CRESCENDO: u32 = 20462;
    let board = [(TIGER2, 1, 2, 2), (TIGER2, 1, 3, 3), (TIGER2, 2, 3, 2), (TIGER2, 2, 4, 3)];
    let puzzle = small2((8, 4, 20), &[DEATHFIRE_CRESCENDO, SIPHON_ENERGY, SIPHON_ENERGY], &board);
    // An enemy Sunstone Templar takes it away as it dies.
    const SUNSTONE_TEMPLAR: u32 = 10;
    const CRESCENDO: u32 = 20133;
    let mut silenced = small((8, 4, 20), &[CRESCENDO], &[(SUNSTONE_TEMPLAR, 2, 3, 2), (SHIELDMASTER, 1, 2, 2), (TIGER, 1, 2, 3)]);
    silenced.position.board[0].health = Some(1);
    all_the_same(vec![(puzzle, SECOND), (silenced, FIRST)]);
}
/// What our General hurts has 1 attack or is stunned, before it strikes back. Whoever had none before still doesn't.
#[test]
fn weakening_whoever_is_hurt_is_the_same() {
    const HEXBLADE: u32 = 30109; // also for Generals
    const POISON_HEXBLADE: u32 = 30011;
    const WINTERBLADE: u32 = 30019;
    const FROST_WELL: u32 = 589;
    const OWLBEAST_ADEPT: u32 = 11283; // grows with each spell
    let worn = |puzzle: Puzzle, id: u32| {
        let mut puzzle = puzzle;
        puzzle.position.players[0].artifacts = serde_json::from_value(json!([{"id": id, "durability": 1}])).unwrap();
        puzzle
    };
    let board = [(OWLBEAST_ADEPT, 2, 3, 2), (FROST_WELL, 2, 2, 3), (TIGER2, 1, 2, 4)];
    let hexed = worn(small2((2, 1, 20), &[SIPHON_ENERGY], &board), HEXBLADE);
    let first = [(TIGER, 2, 2, 2), (SHIELDMASTER, 2, 3, 1), (TIGER, 1, 3, 3)];
    let poisoned = worn(small((2, 1, 20), &[HORN_OF_THE_FORSAKEN], &first), POISON_HEXBLADE);
    let frozen = worn(small((2, 1, 20), &[], &first), WINTERBLADE);
    all_the_same(vec![(hexed, SECOND), (poisoned, FIRST), (frozen, FIRST)]);
}
/// Alcuin Loremaster brings back the last spell, not an artifact or a unit, and Staff of Y'kir goes to the deck as it breaks.
#[test]
fn a_spell_that_comes_back_is_the_same() {
    const ALCUIN_LOREMASTER: u32 = 11179;
    const STAFF_OF_YKIR: u32 = 30107;
    const AURORAS_TEARS: u32 = 20444;
    let mut puzzle = small2((3, 2, 20), &[ALCUIN_LOREMASTER, ALCUIN_LOREMASTER, STAFF_OF_YKIR, AURORAS_TEARS, SIPHON_ENERGY], &[(TIGER2, 2, 2, 3)]);
    puzzle.position.players[0].artifacts = serde_json::from_value(json!([{"id": STAFF_OF_YKIR, "durability": 1}])).unwrap();
    // Hurt as it arrives, it dies, but still brings the spell back and takes the mana.
    const ALCUIN: u32 = 10304;
    const FLASH_REINCARNATION: u32 = 20112;
    const MANA_TILE: u32 = 40001;
    let frail = small((8, 4, 20), &[FLASH_REINCARNATION, ALCUIN], &[(MANA_TILE, 0, 2, 2)]);
    all_the_same(vec![(puzzle, SECOND), (frail, FIRST)]);
}
/// Spells that cost more: also those that come later, free ones and the Bloodbound Spell, together with what makes them cheaper, and
/// even if our General is silenced. Keshrai Fanblade only does that to the other player.
#[test]
fn dearer_spells_are_the_same() {
    const KESHRAI_FANBLADE: u32 = 174;
    const STORM_KAGE: u32 = 172; // watches its own player's spells
    const MANA_VORTEX: u32 = 20428;
    const ALCUIN_LOREMASTER: u32 = 11179;
    const SUN_BLOOM: u32 = 20064; // silences four tiles
    const PHOENIX_FIRE: u32 = 20081;
    const MANA_VORTEX_1: u32 = 20085;
    let dearer = |mut puzzle: Puzzle, more: i32| {
        puzzle.position.players[0].spell_cost = Some(more);
        puzzle.position.players[0].spell_ready = true;
        puzzle
    };
    let board = [(STORM_KAGE, 2, 3, 2), (TIGER2, 1, 2, 2)];
    let hand = [MANA_VORTEX, SIPHON_ENERGY, KESHRAI_FANBLADE];
    let mut back = dearer(small2((8, 4, 20), &[SIPHON_ENERGY, ALCUIN_LOREMASTER], &board), 1);
    back.position.players[0].spell_ready = false;
    let silenced = small((8, 4, 20), &[SUN_BLOOM, PHOENIX_FIRE, MANA_VORTEX_1], &[(TIGER, 2, 2, 3)]);
    all_the_same(vec![(dearer(small2((8, 4, 20), &hand, &board), 2), SECOND), (back, SECOND), (dearer(silenced, 1), FIRST)]);
}
/// Egg Morph puts a minion in an egg, and hatches one: as its card says, ready, and on the side that the egg is on by then.
#[test]
fn a_unit_in_an_egg_is_the_same() {
    const EGG_MORPH: u32 = 20157;
    const ZEN_RUI: u32 = 10994;
    const SCARLET_VIPER: u32 = 111; // flies
    const HEARTSEEKER: u32 = 108; // ranged
    const SUN_BLOOM: u32 = 20064; // silences
    const SUNSTONE_TEMPLAR: u32 = 10; // silences whatever it hits
    const ROCK_PULVERIZER: u32 = 19026; // provokes
    const VIGILATOR: u32 = 46; // a structure, which has no attack whatever it is given
    const FIRST_SWORD: u32 = 10984; // gives others attack
    const VINE_ENTANGLER: u32 = 19025; // provokes too, without attack
    const OWLBEAST: u32 = 10305;
    const MANAFORGER: u32 = 10302; // of its tribe, and the model doesn't follow it once it has hatched
    let mut given =
        small((6, 2, 20), &[EGG_MORPH, EGG_MORPH, TIGER], &[(HEARTSEEKER, 1, 2, 2), (SCARLET_VIPER, 2, 3, 2), (ROCK_PULVERIZER, 1, 4, 3)]);
    given.position.board[0].buffs = serde_json::from_value(json!({"atk": 2, "health": 3})).unwrap();
    (given.position.board[1].health, given.position.board[2].provoke) = (Some(2), Some(true));
    let taken = small((8, 4, 20), &[EGG_MORPH, ZEN_RUI, EGG_MORPH], &[(HEARTSEEKER, 2, 3, 2), (VINE_ENTANGLER, 2, 4, 2)]);
    let silenced = small((8, 4, 20), &[EGG_MORPH, EGG_MORPH, SUN_BLOOM], &[(SUNSTONE_TEMPLAR, 1, 2, 2), (TIGER, 2, 3, 2), (HEARTSEEKER, 2, 3, 3)]);
    let of_a_tribe = small((8, 4, 20), &[EGG_MORPH, EGG_MORPH], &[(OWLBEAST, 1, 2, 2), (MANAFORGER, 1, 3, 3), (TIGER, 2, 4, 3)]);
    // Manaforger leaves enough mana for a second one after the egg was silenced.
    let spent = small((8, 4, 20), &[EGG_MORPH, SUN_BLOOM, EGG_MORPH], &[(MANAFORGER, 1, 0, 0), (ROCK_PULVERIZER, 2, 3, 2)]);
    let provokes = small((5, 2, 20), &[EGG_MORPH, EGG_MORPH], &[(ROCK_PULVERIZER, 2, 3, 2), (TIGER, 1, 2, 1)]);
    all_the_same([given, taken, silenced, of_a_tribe, spent.clone(), provokes].into_iter().map(|puzzle| (puzzle, FIRST)).collect());

    // In one model for all steps: nothing hatches from an egg that was silenced, but what wasn't hatches with all that it had.
    if !is_missing() {
        let shoots = small((8, 4, 20), &[EGG_MORPH, EGG_MORPH], &[(HEARTSEEKER, 1, 2, 2), (ROCK_PULVERIZER, 2, 6, 3)]);
        let lines = [
            (&spent, "play 0 3,2; play 1 3,2"),
            (&spent, "play 0 3,2; play 2 3,2"),
            (&shoots, "attack 2,2 6,3; play 0 2,2; play 1 2,2; attack 2,2 6,3"),
        ];
        for (puzzle, line) in lines {
            let (engine, start) = set_up(puzzle, FIRST);
            let line = orders_of(&engine, &start, &read_line(line).unwrap()).unwrap();
            let states = states_of(&engine, start, &line).unwrap();
            assert_eq!(along(&engine, &line, &states, true), Ok(None), "{line:?}");
        }
    }

    // With only one card nothing hatches. With two the model stops at what it doesn't follow, and then it can't say that there is no win.
    let loses_track = |hand: &[u32], id: u32| {
        let (engine, start) = set_up(&small((8, 4, 20), hand, &[(id, 2, 3, 2)]), FIRST);
        Position::read(&engine, &start).unwrap().loses_track()
    };
    assert!(!loses_track(&[EGG_MORPH], MANAFORGER) && loses_track(&[EGG_MORPH, EGG_MORPH], MANAFORGER));
    assert!(!loses_track(&[EGG_MORPH, EGG_MORPH], SCARLET_VIPER));

    // In an egg a structure can be given attack.
    let (engine, start) = set_up(&small((8, 4, 20), &[EGG_MORPH], &[(VIGILATOR, 2, 2, 2), (FIRST_SWORD, 2, 5, 4)]), FIRST);
    assert!(Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED)));
}
/// Duelyst II's Egg Morph gives mana for what hatches, and an egg that Zen'Rui takes is still one.
#[test]
fn a_unit_in_an_egg_of_duelyst2_is_the_same() {
    const EGG_MORPH: u32 = 20489;
    const ZEN_RUI: u32 = 11258;
    const ALCUIN_LOREMASTER: u32 = 11179; // brings a spell back
    const STORM_KAGE: u32 = 172;
    const SCARLET_VIPER: u32 = 165; // flies
    const HEARTSEEKER: u32 = 162; // ranged
    const KUJATA: u32 = 467;
    const MANAFORGER: u32 = 260000;
    const VENOM_TOTH: u32 = 11225;
    const VINDICATOR: u32 = 475;
    const PHOENIX_FIRE: u32 = 20423;
    const FOUR_WINDS_MAGUS: u32 = 170; // heals with each spell
    const CELESTIAL_PHANTOM: u32 = 171; // kills whatever it damages
    const MANA_TILE: u32 = 40001;
    let board = [(MANAFORGER, 1, 0, 0), (MANAFORGER, 1, 0, 1), (KUJATA, 1, 0, 3), (SCARLET_VIPER, 1, 4, 3), (HEARTSEEKER, 2, 4, 2)];
    let hatches = small2((6, 2, 20), &[EGG_MORPH, EGG_MORPH, ALCUIN_LOREMASTER], &board);
    let board = [(MANAFORGER, 1, 0, 0), (KUJATA, 1, 0, 3), (STORM_KAGE, 2, 3, 2), (HEARTSEEKER, 2, 4, 2)];
    let mut taken = small2((6, 2, 20), &[EGG_MORPH, ZEN_RUI, EGG_MORPH, PHOENIX_FIRE], &board);
    // Free to cast, and what hatches has the stats on its card, not those that Zen'Rui gives.
    taken.cards = serde_json::from_value(json!({"20489": {"cost": 2}})).unwrap();
    // A tile takes away what is more than 9 mana.
    let mut more = small2((6, 2, 20), &[EGG_MORPH, EGG_MORPH, TIGER2], &[board[0], board[0], (SCARLET_VIPER, 1, 2, 3), (MANA_TILE, 0, 3, 3)]);
    (more.position.board[1].at.y, more.position.players[0].mana) = (1, 9);
    let heard = [board[0], board[1], (VENOM_TOTH, 2, 3, 2), (VENOM_TOTH, 2, 4, 3), (FOUR_WINDS_MAGUS, 1, 3, 3), (CELESTIAL_PHANTOM, 2, 3, 1)];
    let heard = small2((6, 2, 20), &[EGG_MORPH, ZEN_RUI], &heard);
    // Vindicator makes the egg ready, which can attack then, but not move.
    let board = [board[0], board[1], (VINDICATOR, 1, 2, 3), (HEARTSEEKER, 2, 3, 2), (TIGER2, 2, 4, 2)];
    let spurs = small2((3, 1, 20), &[EGG_MORPH, ZEN_RUI, EGG_MORPH], &board);
    // Alcuin Loremaster brings the spell back, and Storm Kage is in the egg by then.
    let back = small2((6, 2, 20), &[EGG_MORPH, ALCUIN_LOREMASTER, PHOENIX_FIRE], &[board[0], board[1], (STORM_KAGE, 1, 3, 2), (TIGER2, 2, 4, 2)]);
    // Whoever stands behind our General follows it with Mask of Dominion, but not an egg.
    const MASK_OF_DOMINION: u32 = 30136;
    let follows = small2((6, 2, 20), &[EGG_MORPH, MASK_OF_DOMINION], &[(MANAFORGER, 1, 0, 2), (TIGER2, 2, 2, 1)]);
    all_the_same([hatches, taken.clone(), more, heard, spurs.clone(), back, follows].into_iter().map(|puzzle| (puzzle, SECOND)).collect());
    if is_missing() {
        return;
    }
    // In one model for all steps.
    for (puzzle, line) in [(&spurs, "play 0 3,2; play 1 2,1; choose 3,2"), (&taken, "play 0 3,2; play 1 2,1; choose 3,2; play 2 3,2")] {
        let (engine, start) = set_up(puzzle, SECOND);
        let line = orders_of(&engine, &start, &read_line(line).unwrap()).unwrap();
        let states = states_of(&engine, start, &line).unwrap();
        assert_eq!(along(&engine, &line, &states, true), Ok(None), "{line:?}");
    }
    const SIPHON_ENERGY: u32 = 20440;
    // Storm Kage comes back without the silence.
    const KAGE_LIGHTNING: u32 = 20424;
    let mut silenced = small2((6, 2, 20), &[SIPHON_ENERGY, ZEN_RUI, KAGE_LIGHTNING], &[board[0], (STORM_KAGE, 2, 3, 2), (TIGER2, 2, 4, 2)]);
    silenced.cards = serde_json::from_value(json!({"172": {"atk": 2}})).unwrap();
    same_as_the_engine(&silenced, SECOND);
    // Three cards that cost 3 each, with 7 mana: what hatches gives the rest.
    let cheaper = serde_json::from_value::<serde_json::Map<_, _>>(json!({"20489": {"cost": 3}})).unwrap();
    let mut paid = small2((6, 2, 20), &[EGG_MORPH, EGG_MORPH, ALCUIN_LOREMASTER], &[(SCARLET_VIPER, 1, 2, 2)]);
    (paid.cards, paid.position.players[0].mana) = (cheaper.clone(), 7);
    let (engine, start) = set_up(&paid, SECOND);
    assert!(Position::read(&engine, &start).unwrap().most_cards() >= 3);
    // Mind Steal brings the second one from their hand.
    const MIND_STEAL: u32 = 20488;
    let mut stolen = small2((6, 2, 20), &[EGG_MORPH, MIND_STEAL], &[(SCARLET_VIPER, 1, 2, 2)]);
    (stolen.cards, stolen.position.players[1].hand) = (cheaper, vec![EGG_MORPH, TIGER2]);
    all_the_same(vec![(paid, SECOND), (stolen, SECOND)]);
    // Silence would leave a taken unit with what Zen'Rui gave it, and not with what is on its card once it has hatched.
    let board = [board[0], board[1], board[3]];
    let (engine, start) = set_up(&small2((6, 2, 20), &[EGG_MORPH, ZEN_RUI, ALCUIN_LOREMASTER, SIPHON_ENERGY], &board), SECOND);
    assert!(Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED)));
    let line = orders_of(&engine, &start, &read_line("play 0 3,2; play 1 2,1; choose 3,2").unwrap()).unwrap();
    let after = states_of(&engine, start, &line).unwrap().pop().unwrap();
    assert!(Position::read(&engine, &after).is_err_and(|why| why.starts_with(UNTRIED)));
}
/// Kinetic Equilibrium hurts all minions on nine tiles, and ours among them get attack.
#[test]
fn damage_on_nine_tiles_is_the_same() {
    const KINETIC_EQUILIBRIUM: u32 = 20162;
    const KINETIC_EQUILIBRIUM_2: u32 = 20490;
    const STORM_KAGE: u32 = 118;
    const ALCUIN_LOREMASTER: u32 = 11179;
    let board = [(ROCK, 1, 3, 2), (ROCK, 2, 4, 2), (ROCK, 2, 5, 3), (ROCK, 1, 6, 2), (STORM_KAGE, 1, 2, 3)];
    let first = small((5, 2, 20), &[KINETIC_EQUILIBRIUM, KINETIC_EQUILIBRIUM], &board);
    let board = [(TIGER2, 1, 3, 2), (ALCUIN_LOREMASTER, 2, 4, 2), (TIGER2, 2, 5, 3), (ALCUIN_LOREMASTER, 1, 2, 1)];
    let second = small2((5, 2, 20), &[KINETIC_EQUILIBRIUM_2, KINETIC_EQUILIBRIUM_2], &board);
    all_the_same(vec![(first, FIRST), (second, SECOND)]);
    // It goes from tile to tile, so the order of deaths matters.
    const BLOOD_SIREN: u32 = 370;
    let sirens = [(BLOOD_SIREN, 1, 4, 2), (BLOOD_SIREN, 2, 5, 2)];
    assert!(is_untried(&small2((8, 2, 20), &[KINETIC_EQUILIBRIUM_2], &sirens), SECOND));
    const GRASP_OF_AGONY: u32 = 20469;
    assert!(is_untried(&small2((8, 2, 20), &[KINETIC_EQUILIBRIUM_2, GRASP_OF_AGONY], &[(TIGER2, 1, 4, 2)]), SECOND));
}
/// Some units do something when the other player draws a card. We always draw as our turn ends.
#[test]
fn whoever_waits_for_a_draw_is_known_as_long_as_nobody_draws() {
    const VINDICATOR: u32 = 417; // grows
    const DECIMUS: u32 = 11086; // hurts the General of whoever draws
    const FIRST_WISH: u32 = 20095; // draws a card
    same_as_the_engine(&small((3, 2, 9), &[TIGER], &[(VINDICATOR, 1, 2, 2), (DECIMUS, 2, 3, 3), (VINDICATOR, 2, 3, 1)]), FIRST);
    let read = |hand: &[u32], board: &[(u32, u8, i32, i32)]| {
        let (engine, start) = set_up(&small((8, 4, 20), hand, board), FIRST);
        Position::read(&engine, &start)
    };
    assert!(read(&[], &[(VINDICATOR, 2, 3, 2)]).unwrap().knows_end && !read(&[], &[(DECIMUS, 2, 3, 2)]).unwrap().knows_end);
    assert!(read(&[FIRST_WISH], &[(VINDICATOR, 1, 3, 2)]).is_ok());
    assert!(read(&[FIRST_WISH], &[(VINDICATOR, 2, 3, 2)]).is_err_and(|why| why.starts_with(UNTRIED)));
}
/// Storm Kage brings a card for each spell that does damage, and that card is such a spell too.
#[test]
fn a_card_for_each_spell_that_does_damage_is_the_same() {
    const STORM_KAGE: u32 = 118;
    const KAGE_LIGHTNING: u32 = 20141;
    const CHROMATIC_COLD: u32 = 20134; // silences, and hurts an enemy
    const GRAVITY_WELL: u32 = 523; // a wall
    const SUN_BLOOM: u32 = 20064; // silences
    const EGG_MORPH: u32 = 20157;
    const ZEN_RUI: u32 = 10994;
    const MANAFORGER: u32 = 10302;
    let board = [(STORM_KAGE, 1, 2, 2), (ROCK, 2, 4, 2), (STORM_KAGE, 2, 5, 4)];
    let chain = small((3, 3, 20), &[KAGE_LIGHTNING, CHROMATIC_COLD, SUN_BLOOM], &board);
    let taken = small((8, 4, 20), &[EGG_MORPH, ZEN_RUI, KAGE_LIGHTNING], &[(STORM_KAGE, 2, 3, 2), (MANAFORGER, 1, 0, 0), (ROCK, 2, 6, 3)]);
    // Silence takes a wall away, and then there is nobody to hurt.
    let wall = small((8, 4, 20), &[CHROMATIC_COLD], &[(STORM_KAGE, 1, 2, 2), (GRAVITY_WELL, 2, 4, 2), (ROCK, 2, 4, 3)]);
    all_the_same([chain, taken, wall].into_iter().map(|puzzle| (puzzle, FIRST)).collect());

    // Each costs 2 of 9 mana. With Manaforger some may be free, and then the model has no end of them.
    let read = |board: &[(u32, u8, i32, i32)]| {
        let (engine, start) = set_up(&small((8, 4, 20), &[KAGE_LIGHTNING], board), FIRST);
        Position::read(&engine, &start).unwrap()
    };
    let most = |position: &Position| position.kinds[position.kind_of(KAGE_LIGHTNING).unwrap()].most;
    let (paid, free) = (read(&board), read(&[board[0], board[1], (MANAFORGER, 1, 0, 0)]));
    assert!(!paid.loses_track() && most(&paid) == 5 && free.loses_track() && most(&free) == 17, "{} {}", most(&paid), most(&free));
}
/// Mana Burn of a changed puzzle hurts each minion next to a mana tile, also next to one without its mana, but not on it.
#[test]
fn damage_next_to_mana_tiles_is_the_same() {
    const MANA_BURN: u32 = 20044;
    const STORM_KAGE: u32 = 118;
    const MANA_TILE: u32 = 40001;
    let board = [(STORM_KAGE, 1, 2, 2), (ROCK, 2, 4, 2), (ROCK, 2, 5, 2), (ROCK, 1, 4, 4), (MANA_TILE, 0, 3, 2), (MANA_TILE, 0, 6, 2)];
    let mut puzzle = small((6, 3, 20), &[MANA_BURN, MANA_BURN], &board);
    puzzle.position.board[5].spent = Some(true);
    puzzle.cards = known("parity/changed-puzzles.json", "AdvancedMagmarChallenge1Changed").cards;
    same_as_the_engine(&puzzle, FIRST);
    // Shadow Creep takes the place of a mana tile.
    const SHADOW_NOVA: u32 = 20051;
    puzzle.position.players[0].hand.push(SHADOW_NOVA);
    let (engine, start) = set_up(&puzzle, FIRST);
    assert!(Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED)));
}
/// Venom Toth hurts us for each new minion, also for one that dies as it arrives, but not for the one that takes it.
#[test]
fn damage_for_new_minions_is_the_same_where_they_die_or_take_it() {
    const VENOM_TOTH: u32 = 10960;
    const KUJATA: u32 = 409;
    const ALCUIN_LOREMASTER: u32 = 10304;
    const ZEN_RUI: u32 = 10994;
    const EGG_MORPH: u32 = 20157;
    const MAGE_OF_FOUR_WINDS: u32 = 116; // heals with each spell
    const SCARLET_VIPER: u32 = 111; // flies
    let mut dies = small((8, 4, 20), &[ALCUIN_LOREMASTER, EGG_MORPH], &[(KUJATA, 1, 0, 0), (VENOM_TOTH, 2, 4, 2), (MAGE_OF_FOUR_WINDS, 1, 2, 3)]);
    dies.position.players[0].health = Some(2);
    let taken = small((8, 4, 20), &[EGG_MORPH, ZEN_RUI], &[(KUJATA, 1, 0, 0), (KUJATA, 1, 0, 1), (VENOM_TOTH, 2, 3, 2), (SCARLET_VIPER, 2, 4, 3)]);
    // With less attack it can be taken without an egg, and would hear of the minion that takes it.
    let mut weak = small((8, 4, 20), &[ZEN_RUI], &[(KUJATA, 1, 0, 0), (VENOM_TOTH, 2, 3, 2), (VENOM_TOTH, 2, 6, 2)]);
    weak.cards = serde_json::from_value(json!({"10960": {"atk": 2}})).unwrap();
    all_the_same([dies, taken, weak].into_iter().map(|puzzle| (puzzle, FIRST)).collect());
}
/// Another card takes the place of a unit, as tired as that was and on the same side. Nobody dies, and nobody is summoned.
#[test]
fn transforming_a_unit_is_the_same() {
    const ASPECT_OF_THE_FOX: u32 = 20501;
    const ICE_BARRIER: u32 = 591; // a wall
    const PORTAL_GUARDIAN: u32 = 278; // grows when a minion is summoned
    const GRIMROCK: u32 = 365;
    const DEATHFIRE_CRESCENDO: u32 = 20462; // for each death
    let board = [(ICE_BARRIER, 1, 2, 2), (REAPER, 1, 3, 1), (PORTAL_GUARDIAN, 1, 2, 3), (TIGER2, 2, 3, 2), (GRIMROCK, 1, 1, 0)];
    let hand = [ASPECT_OF_THE_FOX, ASPECT_OF_THE_FOX, TIGER2];
    all_the_same(vec![
        (small2((5, 2, 20), &hand, &board), SECOND),
        (small2((5, 2, 20), &[ASPECT_OF_THE_FOX, DEATHFIRE_CRESCENDO], &board[..4]), SECOND),
    ]);
}
/// Attack and health change places: damage is gone, the attack that an aura adds doesn't count, and whoever had no attack dies.
#[test]
fn attack_and_health_that_change_places_are_the_same() {
    const POLARITY: u32 = 20504;
    const ICE_BARRIER: u32 = 591;
    const FIRST_SWORD_OF_AKRANE: u32 = 11248;
    const DEATHFIRE_CRESCENDO: u32 = 20462;
    let board = [(ICE_BARRIER, 2, 3, 2), (REAPER, 1, 2, 2), (FIRST_SWORD_OF_AKRANE, 1, 1, 3), (ICE_BARRIER, 1, 2, 3)];
    let mut hurt = small2((8, 4, 20), &[POLARITY, POLARITY, DEATHFIRE_CRESCENDO], &board);
    (hurt.position.board[1].health, hurt.position.board[2].health) = (Some(1), Some(3));
    all_the_same(vec![(hurt, SECOND)]);
}
/// First Sword of Akrane, on both sides, silenced and killed. The original's leaves out the General.
#[test]
fn attack_for_all_on_a_side_is_the_same() {
    const FIRST_SWORD_OF_AKRANE: u32 = 11248;
    const FIRST_SWORD_1: u32 = 10984;
    const SUNSTONE_TEMPLAR: u32 = 10;
    let board = [(FIRST_SWORD_OF_AKRANE, 1, 2, 2), (FIRST_SWORD_OF_AKRANE, 2, 3, 3), (TIGER2, 2, 3, 2), (TIGER2, 1, 2, 1)];
    let first = [(FIRST_SWORD_1, 2, 4, 3), (TIGER, 2, 3, 2), (SUNSTONE_TEMPLAR, 1, 2, 2), (FIRST_SWORD_1, 1, 1, 0)];
    all_the_same(vec![
        (small2((2, 3, 20), &[SIPHON_ENERGY, FIRST_SWORD_OF_AKRANE], &board), SECOND),
        (small((3, 3, 20), &[FIRST_SWORD_1], &first), FIRST),
    ]);
}
/// Arclyte Regalia on the enemy General takes 2 off the first damage in a turn, and only wears down if some is left.
#[test]
fn absorbing_damage_is_the_same() {
    const ARCLYTE_REGALIA: u32 = 30103;
    const RUST_CRAWLER: u32 = 11222; // destroys it
    let with = |durability: i32| {
        let mut puzzle = small2((3, 2, 9), &[TIGER2, RUST_CRAWLER], &[(TIGER2, 1, 2, 2), (REAPER, 1, 2, 3)]);
        puzzle.position.players[1].artifacts = serde_json::from_value(json!([{"id": ARCLYTE_REGALIA, "durability": durability}])).unwrap();
        puzzle
    };
    all_the_same(vec![(with(1), SECOND), (with(3), SECOND)]);
}
/// A spell that does nothing to their General, because of Prophet of the White Palm, still uses up what the artifact absorbs.
#[test]
fn blocked_damage_uses_up_what_an_artifact_absorbs() {
    const ARCLYTE_REGALIA: u32 = 30103;
    const PROPHET: u32 = 11272;
    const PHOENIX_FIRE: u32 = 20423;
    let mut puzzle = small2((3, 2, 9), &[PROPHET, PHOENIX_FIRE], &[(TIGER2, 1, 2, 2)]);
    puzzle.position.players[1].artifacts = serde_json::from_value(json!([{"id": ARCLYTE_REGALIA, "durability": 3}])).unwrap();
    same_as_the_engine(&puzzle, SECOND);
}
/// So does an attack by a minion that does no damage to Generals, because of Vindicator or Assassination Protocol.
#[test]
fn a_harmless_attack_uses_up_what_an_artifact_absorbs() {
    const ARCLYTE_REGALIA: u32 = 30103;
    const VINDICATOR: u32 = 475;
    const ASSASSINATION_PROTOCOL: u32 = 20429;
    let with = |hand: &[u32], board: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small2((3, 2, 9), hand, board);
        puzzle.position.players[1].artifacts = serde_json::from_value(json!([{"id": ARCLYTE_REGALIA, "durability": 3}])).unwrap();
        puzzle
    };
    all_the_same(vec![
        (with(&[REAPER], &[(VINDICATOR, 1, 2, 3)]), SECOND),
        (with(&[ASSASSINATION_PROTOCOL], &[(TIGER2, 1, 2, 2), (TIGER2, 1, 2, 3)]), SECOND),
    ]);
}
/// Nor does Shadowdancer then hurt their General for whoever dies of Shadow Creep as the turn ends.
#[test]
fn a_harmless_minion_does_nothing_for_deaths_as_the_turn_ends() {
    const SHADOWDANCER: u32 = 375;
    const ASSASSINATION_PROTOCOL: u32 = 20429;
    const MIRAGE_MASTER: u32 = 276; // has 1 health
    const SHADOW_CREEP: u32 = 40019; // 2 damage
    let board = [(SHADOWDANCER, 1, 2, 2), (MIRAGE_MASTER, 2, 5, 1), (SHADOW_CREEP, 1, 5, 1), (SHADOW_CREEP, 1, 6, 3)];
    let puzzle = small2((6, 3, 3), &[ASSASSINATION_PROTOCOL], &board);
    same_as_the_engine(&puzzle, SECOND);
    if !is_missing() {
        let (engine, start) = set_up(&puzzle, SECOND);
        let line = orders_of(&engine, &start, &read_line("play 0 2,2").unwrap()).unwrap();
        let states = states_of(&engine, start, &line).unwrap();
        assert_eq!(along(&engine, &line, &states, true), Ok(None));
    }
}
/// The curse of such a minion is its own damage, so it doesn't hurt our General either, but it does hurt our minions.
#[test]
fn a_harmless_minion_with_a_curse_spares_our_general() {
    const VINDICATOR: u32 = 475;
    const GRASP_OF_AGONY: u32 = 20469;
    const TUSK_BOAR: u32 = 175;
    let mut puzzle = small2((8, 4, 20), &[TIGER2, GRASP_OF_AGONY], &[(VINDICATOR, 1, 2, 2), (TUSK_BOAR, 2, 3, 2)]);
    puzzle.position.players[0].health = Some(3);
    same_as_the_engine(&puzzle, SECOND);
}
/// Aymara Healer hurts the enemy General as it dies, but not if it does no damage to Generals. Whoever is destroyed by a card with two
/// parts has lost that by the time it is told of its death, so then it does.
#[test]
fn a_harmless_unit_that_dies_of_a_card_with_two_parts_hurts_the_general() {
    const AYMARA_HEALER: u32 = 277;
    const ASSASSINATION_PROTOCOL: u32 = 20429;
    const RITUAL_BANISHING: u32 = 20466;
    const SOUL_SCYTHE: u32 = 383;
    const PHOENIX_FIRE: u32 = 20423;
    let board = [(AYMARA_HEALER, 1, 2, 2), (PLAIN, 2, 5, 2)];
    for kills in [RITUAL_BANISHING, SOUL_SCYTHE, PHOENIX_FIRE] {
        let mut puzzle = small2((8, 4, 20), &[ASSASSINATION_PROTOCOL, kills], &board);
        puzzle.position.board[0].health = Some(3);
        same_as_the_engine(&puzzle, SECOND);
    }
}
/// Ice Barrier stuns Sunriser, which hurts the enemies next to it whenever anyone is healed.
#[test]
fn a_unit_that_hurts_ice_by_an_ability_is_stunned() {
    const SUNRISER: u32 = 74;
    const ICE_BARRIER: u32 = 591;
    const MARTYRDOM: u32 = 20409; // heals
    let mut puzzle = small2((8, 4, 20), &[MARTYRDOM], &[(SUNRISER, 1, 2, 2), (ICE_BARRIER, 2, 3, 2), (TIGER2, 1, 1, 1)]);
    puzzle.position.players[0].health = Some(5);
    same_as_the_engine(&puzzle, SECOND);
}
/// A mana tile that has been used stays on the board, but there is no more mana for a second Reaper of the Nine Moons.
#[test]
fn a_used_mana_tile_pays_for_nothing() {
    const REAPER_OF_THE_NINE_MOONS: u32 = 379;
    const HAILSTONE_PRISON: u32 = 20505;
    let mut puzzle = small2((8, 4, 20), &[REAPER_OF_THE_NINE_MOONS, HAILSTONE_PRISON], &[(TIGER2, 1, 2, 2)]);
    puzzle.position.players[0].mana = 6;
    puzzle.position.board.push(serde_json::from_value(json!({"id": 40001, "at": {"x": 3, "y": 2}})).unwrap());
    same_as_the_engine(&puzzle, SECOND);
}
/// What hasn't been tried together is refused from the start, also if a card, another unit or a change of sides brings it later.
#[test]
fn what_comes_later_is_refused_from_the_start() {
    const VINDICATOR: u32 = 475; // the next minion does no damage to Generals
    const WAR_TALON: u32 = 11282; // Trample
    const PUMMY: u32 = 11292; // hurts all that are joined
    const GRASP_OF_AGONY: u32 = 20469;
    const ICE_BARRIER: u32 = 591; // stuns
    const ZENRUI: u32 = 11258; // brings an enemy over
    const DEATHFIRE_CRESCENDO: u32 = 20462; // grows with each death
    const SYNAPTIC_ARBITRAGE: u32 = 20544; // changes sides
    const WRAITHLING_FURY: u32 = 20457; // Flying
    const WRAITHLING: u32 = 372;
    const KAIDO_ASSASSIN: u32 = 164; // Backstab
    const BLUETIP_SCORPION: u32 = 11195; // doubles what a curse makes it do
    type Board = [(u32, u8, i32, i32)];
    let read = |hand: &[u32], board: &Board| {
        let (engine, start) = set_up(&small2((8, 4, 20), hand, board), SECOND);
        Position::read(&engine, &start).map(|_| ())
    };
    let refused: [(&[u32], &Board); 4] = [
        (&[GRASP_OF_AGONY], &[(ICE_BARRIER, 2, 2, 2)]),
        (&[GRASP_OF_AGONY], &[(BLUETIP_SCORPION, 1, 2, 2)]),
        (&[ZENRUI, DEATHFIRE_CRESCENDO], &[(WRAITHLING, 2, 2, 2)]),
        (&[SYNAPTIC_ARBITRAGE, WRAITHLING_FURY], &[(WRAITHLING, 1, 2, 2)]),
    ];
    // These were refused as well.
    let known: [(&[u32], &Board); 3] = [
        (&[WAR_TALON], &[(VINDICATOR, 1, 2, 2), (WRAITHLING, 2, 3, 3)]),
        (&[PUMMY], &[(VINDICATOR, 1, 2, 2), (WRAITHLING, 2, 7, 2), (WRAITHLING, 2, 7, 3)]),
        (&[SYNAPTIC_ARBITRAGE], &[(KAIDO_ASSASSIN, 1, 2, 2), (WAR_TALON, 2, 3, 2)]),
    ];
    all_the_same(known.map(|(hand, board)| (small2((8, 4, 20), hand, board), SECOND)).to_vec());
    for (hand, board) in refused {
        assert!(read(hand, board).is_err_and(|why| why.starts_with(UNTRIED)), "{hand:?} {board:?}");
        // By themselves they are known.
        for id in hand {
            assert_eq!(read(&[*id], &[(WRAITHLING, 1, 2, 2)]), Ok(()), "{id}");
        }
        assert_eq!(read(&[], board), Ok(()), "{board:?}");
    }
}
/// The new minion can take the last tile that our General could go to. Then it stays where it is, and the card can be played.
#[test]
fn a_minion_on_the_last_free_tile_leaves_no_room() {
    const SILHOUETTE_TRACER: u32 = 11209;
    const TUSK_BOAR: u32 = 175;
    // All within three tiles of the corner but the last one, and with two free.
    let near = [(0, 1), (0, 2), (0, 3), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1), (3, 0)];
    let walled = |free: usize| {
        let mut puzzle = small2((8, 4, 20), &[SILHOUETTE_TRACER], &[]);
        let board: Vec<_> = near[..near.len() - free].iter().map(|&(x, y)| (TUSK_BOAR, if (x, y) == (2, 0) { 1 } else { 2 }, x, y)).collect();
        puzzle.position.board = small2((8, 4, 20), &[], &board).position.board;
        (puzzle.position.players[0].at.x, puzzle.position.players[0].at.y) = (0, 0);
        puzzle
    };
    all_the_same(vec![(walled(1), SECOND), (walled(2), SECOND)]);
}
/// Cinderbeast comes back as the turn ends, and hurts both Generals as the next one starts.
#[test]
fn whoever_comes_back_as_the_turn_ends_can_do_something_then() {
    const CINDERBEAST: u32 = 11194;
    const ONLY_KNOWN_ON_THE_BOARD: u32 = 597;
    const REBIRTH: u32 = 20473;
    let end_is_known = |unit: u32| {
        let (engine, start) = set_up(&small2((8, 4, 20), &[REBIRTH], &[(unit, 1, 2, 2)]), SECOND);
        let after = orders(&engine, &start, false).unwrap().into_iter().find(|(order, _)| matches!(order, Order::Play(REBIRTH, _)));
        Position::read(&engine, &after.expect("a play").1[0]).unwrap().knows_end
    };
    assert!(end_is_known(TIGER2));
    assert!(end_is_known(ONLY_KNOWN_ON_THE_BOARD));
    assert!(!end_is_known(CINDERBEAST));
    same_as_the_engine(&small2((8, 4, 20), &[REBIRTH], &[(ONLY_KNOWN_ON_THE_BOARD, 1, 2, 2)]), SECOND);
}
/// Kujata makes our minions cheaper and hurts each from the hand once it is there. Whoever dies of that still takes a mana tile,
/// and the Opening Gambit of a new minion can kill Kujata first.
#[test]
fn cheaper_minions_that_are_hurt_are_the_same() {
    const KUJATA: u32 = 467;
    const KUJATA_1: u32 = 409;
    const ABYSSAL_CRAWLER: u32 = 365; // 1 health, costs 1
    const FROSTBONE_NAGA: u32 = 19042; // damage all around
    const MANA_TILE: u32 = 40001;
    let mut tiles = small2((8, 4, 20), &[KUJATA, ABYSSAL_CRAWLER, TIGER2], &[(KUJATA, 1, 2, 2), (MANA_TILE, 0, 3, 3)]);
    tiles.position.players[0].mana = 5;
    let silenced = small2((3, 3, 20), &[SIPHON_ENERGY, TIGER2], &[(KUJATA, 1, 2, 2), (KUJATA, 2, 3, 2)]);
    let naga = small((8, 4, 20), &[FROSTBONE_NAGA, TIGER], &[(KUJATA_1, 1, 2, 2)]);
    all_the_same(vec![(tiles, SECOND), (silenced, SECOND), (naga, FIRST)]);
}
/// Vindicator makes the next minion next to it ready, once, and that does no damage to Generals. Silence makes it wait again.
#[test]
fn a_minion_made_ready_is_the_same() {
    const VINDICATOR: u32 = 475;
    const ABYSSAL_CRAWLER: u32 = 365;
    let hand = [ABYSSAL_CRAWLER, REAPER, SIPHON_ENERGY];
    let near = small2((4, 2, 20), &hand[..2], &[(VINDICATOR, 1, 2, 2), (TIGER2, 2, 3, 3)]);
    let silenced = small2((4, 2, 20), &hand[1..], &[(VINDICATOR, 1, 2, 2)]);
    all_the_same(vec![(near, SECOND), (silenced, SECOND)]);
}
/// Prophet of the White Palm: spells don't hurt whoever was there, unless silenced, but attacks do.
#[test]
fn no_damage_by_spells_is_the_same() {
    const PROPHET: u32 = 11272;
    const PHOENIX_FIRE: u32 = 20423;
    const CHROMATIC_COLD: u32 = 20494; // silences, then hurts
    let board = [(REAPER, 2, 2, 2), (TIGER2, 1, 2, 3)];
    let later = small2((3, 2, 20), &[PROPHET, PHOENIX_FIRE, TIGER2], &board[1..]);
    all_the_same(vec![(small2((3, 2, 20), &[PROPHET, PHOENIX_FIRE, CHROMATIC_COLD], &board[..1]), SECOND), (later, SECOND)]);
}
/// The fifth part of MECHAZ0R that breaks brings one to the enemy's hand, and Mind Steal takes that hand in place of ours. A part
/// that is silenced doesn't count, and no spell can be aimed at Chassis of MECHAZ0R or at a MECHAZ0R.
#[test]
fn taking_a_mechaz0r_is_the_same() {
    const MIND_STEAL: u32 = 20488;
    const PHOENIX_FIRE: u32 = 20423;
    const CHROMATIC_COLD: u32 = 20494; // silences a tile, without aiming at anyone
    const HELM: u32 = 11185;
    const CHASSIS: u32 = 11189;
    let with = |hand: &[u32], board: &[(u32, u8, i32, i32)], parts: i32| {
        let mut puzzle = small2((8, 4, 20), hand, board);
        puzzle.position.players[1].hand = vec![PHOENIX_FIRE, TIGER2];
        puzzle.position.players[1].mechaz0r_parts = parts;
        puzzle
    };
    let board = [(HELM, 2, 2, 2), (HELM, 2, 2, 3), (TIGER2, 1, 1, 3), (CHASSIS, 1, 0, 1)];
    all_the_same(vec![
        (with(&[MIND_STEAL, REAPER], &board[..3], 3), SECOND),
        (with(&[MIND_STEAL, SIPHON_ENERGY], &[board[0], board[3]], 4), SECOND),
        (with(&[CHROMATIC_COLD, PHOENIX_FIRE], &[(CHASSIS, 2, 2, 2), board[3]], 0), SECOND),
    ]);
}
/// What our minions bring when they die can come on top of a stolen hand, also from one that was played before that.
#[test]
fn a_stolen_hand_can_get_too_full() {
    const MIND_STEAL: u32 = 20488;
    const VOID_HUNTER: u32 = 11246; // two cards when it dies
    let read = |hand: &[u32], board: &[(u32, u8, i32, i32)], theirs: usize| {
        let mut puzzle = small2((8, 4, 20), hand, board);
        puzzle.position.players[0].deck = vec![TIGER2, TIGER2];
        puzzle.position.players[1].hand = vec![TIGER2; theirs];
        let (engine, start) = set_up(&puzzle, SECOND);
        Position::read(&engine, &start).map(|_| ())
    };
    let full = Err("a hand that can get too full".to_string());
    let there = [(VOID_HUNTER, 1, 2, 2)];
    assert_eq!(read(&[MIND_STEAL], &there, 4), Ok(()));
    assert_eq!(read(&[MIND_STEAL], &there, 5), full);
    assert_eq!(read(&[MIND_STEAL, VOID_HUNTER], &[], 4), Ok(()));
    assert_eq!(read(&[MIND_STEAL, VOID_HUNTER], &[], 5), full);
}
/// MECHAZ0R has Ranged and Frenzy: from afar it only hits its target.
#[test]
fn frenzy_from_afar_is_the_same() {
    const MECHAZ0R: u32 = 11184;
    let puzzle = small2((3, 3, 20), &[], &[(MECHAZ0R, 1, 2, 2), (TIGER2, 2, 3, 2), (REAPER, 2, 6, 2)]);
    all_the_same(vec![(puzzle, SECOND)]);
}
const HAILSTONE: u32 = 20505;
const MANAFORGER: u32 = 11177;
const SAGE: u32 = 11180;
/// The first three spells from the hand each turn cost 1 less by each of ours, also those that cost nothing, until it is silenced
/// or leaves. One that comes later starts anew.
#[test]
fn a_few_cheaper_spells_are_the_same() {
    const PHOENIX_FIRE: u32 = 20423;
    const INNER_FOCUS: u32 = 20553;
    let hand = [PHOENIX_FIRE, SIPHON_ENERGY, HAILSTONE, PHOENIX_FIRE, INNER_FOCUS, MANAFORGER];
    let ours = small2((6, 2, 20), &hand, &[(MANAFORGER, 1, 2, 2), (MANAFORGER, 1, 2, 3), (MANAFORGER, 2, 4, 2)]);
    let mut poor = small2((6, 2, 20), &hand[..5], &[(MANAFORGER, 1, 2, 2), (TIGER2, 1, 2, 3)]);
    poor.position.players[0].mana = 4;
    all_the_same(vec![(ours, SECOND), (poor, SECOND)]);
}
/// Two that make every spell cheaper make these free, so there are steps for all of them however little mana there is.
#[test]
fn there_are_steps_for_all_that_is_free() {
    const EVIL_TWIN: u32 = 260000;
    const PHOENIX_FIRE: u32 = 20423; // costs 2
    let steps = |mana: i32| {
        let mut puzzle = small2((8, 4, 20), &[PHOENIX_FIRE; 4], &[(EVIL_TWIN, 1, 2, 2), (EVIL_TWIN, 1, 2, 3)]);
        puzzle.position.players[0].mana = mana;
        let (engine, start) = set_up(&puzzle, SECOND);
        Position::read(&engine, &start).unwrap().most_steps()
    };
    assert_eq!(steps(2), steps(9));
}
/// Whoever goes back to the hand hasn't died, and is as new when it is played again.
#[test]
fn going_back_to_the_hand_is_the_same() {
    const ICE_CAGE: u32 = 20160;
    const FENRIR: u32 = 569;
    const FOX: u32 = 20501;
    let board = [(FENRIR, 1, 2, 2), (FENRIR, 2, 4, 2), (TIGER2, 1, 2, 3)];
    let foxes = small2((6, 2, 20), &[HAILSTONE, FOX, HAILSTONE], &board[..2]);
    let first = small((6, 2, 20), &[ICE_CAGE, ICE_CAGE, TIGER], &[(TIGER, 1, 2, 2), (TIGER, 2, 4, 2)]);
    all_the_same(vec![(foxes, SECOND), (small2((6, 2, 20), &[HAILSTONE, HAILSTONE], &board[1..]), SECOND), (first, FIRST)]);
}
const KEEPER_OF_THE_VALE: u32 = 11274;
const TUSK_BOAR2: u32 = 175; // Rush
/// Keeper of the Vale puts one of ours into the hand again: for 1 mana, with 1 attack and 1 health for good. What was given to the unit
/// or taken from it isn't on the card, but what is printed on it is.
#[test]
fn a_copy_in_the_hand_is_the_same() {
    const FENRIR: u32 = 569; // leaves a wolf
    const CHROMATIC_COLD: u32 = 20494; // silences
    let board = [(FENRIR, 1, 2, 2), (TIGER2, 2, 4, 2), (TUSK_BOAR2, 1, 2, 3)];
    let silenced = small2((3, 1, 20), &[KEEPER_OF_THE_VALE, CHROMATIC_COLD], &board);
    let mut stronger = small2((3, 1, 20), &[KEEPER_OF_THE_VALE], &board[1..]);
    let boar = stronger.position.board.iter_mut().find(|unit| unit.id == TUSK_BOAR2).unwrap();
    boar.buffs = serde_json::from_value(json!({"atk": 2, "health": 3})).unwrap();
    // One that is played first, and another of the same card that isn't a copy.
    let played = small2((3, 1, 20), &[KEEPER_OF_THE_VALE, TUSK_BOAR2, TUSK_BOAR2], &[]);
    all_the_same([silenced, stronger, played].map(|puzzle| (puzzle, SECOND)).to_vec());
}
/// The copy costs 1, comes only once, and has 1 attack.
#[test]
fn a_copy_in_the_hand_can_win() {
    if is_missing() {
        return;
    }
    let mut puzzle = small2((8, 2, 1), &[KEEPER_OF_THE_VALE], &[(TUSK_BOAR2, 1, 5, 2)]);
    let boar = puzzle.position.board.iter_mut().find(|unit| unit.id == TUSK_BOAR2).unwrap();
    boar.exhausted = Some(true);
    // Our General and Keeper are too far away or too tired: the copy has to come next to one of ours, and move.
    puzzle.position.players[0].mana = 5;
    assert_eq!(answer(&puzzle, SECOND, 0, Luck::None), (Status::Solved, true));
    assert_eq!(answer(&puzzle, SECOND, 1, Luck::None).0, Status::Impossible);
    puzzle.position.players[0].mana = 4;
    assert_eq!(answer(&puzzle, SECOND, 0, Luck::None).0, Status::Impossible);
}
/// Only one copy can come, whoever is chosen. What a copy of an egg would be isn't known, and Keeper could give another Keeper.
#[test]
fn what_keeper_of_the_vale_can_bring() {
    const SPIRIT_OF_THE_WILD: u32 = 20506;
    const ORB_WEAVER: u32 = 269; // isn't known in the hand
    if is_missing() {
        return;
    }
    let read = |puzzle: &Puzzle| {
        let (engine, start) = set_up(puzzle, SECOND);
        Position::read(&engine, &start).map(|position| (position.most_cards(), position.most_actions(), position.loses_track()))
    };
    let board = [(TIGER2, 1, 2, 2), (TUSK_BOAR2, 1, 2, 3), (KEEPER_OF_THE_VALE, 1, 0, 0)];
    assert_eq!(read(&small2((8, 4, 20), &[KEEPER_OF_THE_VALE], &board[..2])), Ok((2, 8, false)));
    // All of ours can act once more, and the copy is only one of them.
    assert_eq!(read(&small2((8, 4, 20), &[KEEPER_OF_THE_VALE, SPIRIT_OF_THE_WILD], &board[..2])).map(|read| read.1), Ok(18));
    assert_eq!(read(&small2((8, 4, 20), &[KEEPER_OF_THE_VALE], &[(ORB_WEAVER, 1, 2, 2)])).map(|read| read.2), Ok(true));
    assert!(read(&small2((8, 4, 20), &[KEEPER_OF_THE_VALE], &board)).is_err());
    assert!(read(&small2((8, 4, 20), &[KEEPER_OF_THE_VALE; 2], &board[..2])).is_err());
    assert!(read(&small2((8, 4, 20), &[KEEPER_OF_THE_VALE, HAILSTONE], &board[..2])).is_err());
}
/// A card can come back more often than there is mana for at its full price, where something makes it cheaper.
#[test]
fn a_cheaper_minion_comes_back_more_often() {
    const ICE_CAGE: u32 = 20160;
    const FLASH: u32 = 20112;
    let mut puzzle = small((8, 4, 20), &[ICE_CAGE, ICE_CAGE, FLASH], &[(TIGER, 1, 2, 2)]);
    puzzle.position.players[0].mana = 6;
    let (engine, start) = set_up(&puzzle, FIRST);
    let position = Position::read(&engine, &start).unwrap();
    assert_eq!(position.kind_of(TIGER).map(|kind| position.kinds[kind].most), Some(2));
    same_as_the_engine(&puzzle, FIRST);
}
/// Zen'Rui: an enemy with little attack dies, with all that follows from that, and one like it is there for us with 2 attack and 2
/// health, which silence doesn't take away.
#[test]
fn an_enemy_that_comes_back_as_ours_is_the_same() {
    const ZENRUI: u32 = 11258;
    const CHROMATIC_COLD: u32 = 20494;
    const TUSK_BOAR: u32 = 175; // Rush
    const POLARITY: u32 = 20504;
    const SHADOW_WATCHER: u32 = 368; // grows when a minion dies
    let hand = [ZENRUI, CHROMATIC_COLD, SIPHON_ENERGY];
    let watched = small2((4, 1, 20), &hand, &[(MANAFORGER, 2, 2, 2), (MANAFORGER, 2, 2, 3), (SHADOW_WATCHER, 1, 1, 1)]);
    let returned = small2((4, 1, 20), &[ZENRUI, HAILSTONE, POLARITY], &[(MANAFORGER, 2, 2, 2), (MANAFORGER, 1, 1, 3)]);
    let growing = small2((4, 1, 20), &[HAILSTONE, POLARITY, ZENRUI], &[(MANAFORGER, 2, 2, 2), (TUSK_BOAR, 2, 2, 1), (SAGE, 1, 1, 3)]);
    all_the_same(vec![(watched, SECOND), (returned, SECOND), (growing, SECOND)]);
}
/// Owlbeast Sage gives others of its tribe health for each spell of its player, before that does anything, so also before Polarity.
#[test]
fn health_for_a_tribe_with_each_spell_is_the_same() {
    const POLARITY: u32 = 20504;
    const PHOENIX_FIRE: u32 = 20423;
    let hand = [POLARITY, PHOENIX_FIRE, POLARITY];
    let two = small2((5, 2, 20), &hand, &[(SAGE, 1, 2, 2), (SAGE, 1, 2, 3), (MANAFORGER, 1, 3, 3), (TIGER2, 1, 1, 3)]);
    all_the_same(vec![(two, SECOND), (small2((5, 2, 20), &hand[..2], &[(SAGE, 1, 2, 2), (MANAFORGER, 2, 3, 2), (SAGE, 2, 4, 3)]), SECOND)]);
}
/// The solver doesn't find a win here in reasonable time, but the rules allow the one that is known.
#[test]
fn a_known_win_in_sixteen_commands_is_a_win() {
    if is_missing() {
        return;
    }
    const HEARTH_SISTER: u32 = 583;
    const POLARITY: u32 = 20504;
    const ZENRUI: u32 = 11258;
    const FOX: u32 = 20501;
    let puzzle = known("duelyst2/puzzles.json", "AdvancedVanarChallenge1");
    let at = |x: usize, y: usize| x * 5 + y;
    let play = |card: u32, tiles: &[(usize, usize)]| Order::Play(card, tiles.iter().map(|&(x, y)| at(x, y)).collect());
    let line = [
        play(HAILSTONE, &[(8, 3)]),
        play(HEARTH_SISTER, &[(4, 0), (8, 2)]),
        play(HAILSTONE, &[(8, 2)]),
        Order::Move(at(4, 0), at(2, 0)),
        Order::Move(at(5, 1), at(3, 1)),
        Order::Attack(at(3, 1), at(2, 2)),
        play(POLARITY, &[(2, 2)]),
        play(ZENRUI, &[(1, 1), (2, 2)]),
        play(FOX, &[(1, 2)]),
        play(POLARITY, &[(8, 1)]),
        play(HEARTH_SISTER, &[(0, 2), (8, 1)]),
        Order::Move(at(0, 2), at(0, 3)),
        Order::Attack(at(0, 3), at(1, 4)),
    ];
    let (engine, start) = set_up(&puzzle, SECOND);
    let position = Position::read(&engine, &start).unwrap();
    let is_won = |steps: usize| {
        let mut game = Game::new(&position, steps, Luck::None, true);
        line[..steps].iter().enumerate().for_each(|(step, order)| game.must_do(step, order));
        game.must_win();
        let settings = Settings { seconds: 60.0, threads: 4, seed: 1, log: false, all: false, preparation: Preparation::Usual };
        solve_or_remember(&game.model.bytes(), settings).unwrap().status
    };
    assert_eq!(is_won(line.len()), Status::Solved);
    assert_eq!(is_won(line.len() - 1), Status::Impossible);
    same_as_the_engine(&puzzle, SECOND);
}
/// What the rules for healing, eggs and double damage don't cover.
#[test]
fn healing_eggs_and_double_damage_have_limits() {
    const SUNRISER: u32 = 74;
    const HEALING_MYSTIC: u32 = 11245;
    const EGG: u32 = 469;
    const YOUNG_SILITHAR: u32 = 470;
    const ASTRAL_PHASING: u32 = 20577;
    let refused = |hand: &[u32], board: &[(u32, u8, i32, i32)]| {
        let (engine, start) = set_up(&small2((8, 4, 20), hand, board), SECOND);
        Position::read(&engine, &start).err().unwrap_or_default()
    };
    // The Mystic would be hurt by the healing that it brings.
    assert!(refused(&[HEALING_MYSTIC], &[(SUNRISER, 2, 2, 2)]).contains("heals as it arrives"));
    assert_eq!(refused(&[HEALING_MYSTIC], &[(SUNRISER, 1, 2, 2)]), "");
    // A copy is healed if Equality Constraint has changed the health of the unit.
    const EQUALITY_CONSTRAINT: u32 = 20336;
    const MIRROR_MASTER: u32 = 219;
    const TIGER: u32 = 10012;
    let (engine, start) = set_up(&small((8, 4, 20), &[EQUALITY_CONSTRAINT, MIRROR_MASTER], &[(TIGER, 2, 2, 2)]), FIRST);
    assert!(Position::read(&engine, &start).err().unwrap_or_default().contains("changed health"));
    // An egg that flies can move.
    for unit in [EGG, YOUNG_SILITHAR] {
        assert!(refused(&[ASTRAL_PHASING], &[(unit, 1, 2, 2)]).contains("without speed"));
    }
}
/// Each next to the one before. There are fewer only when there is no free tile left for the next.
#[test]
fn several_of_the_same_are_the_same() {
    const BONECHILL_BARRIER: u32 = 20491;
    const BLAZING_SPINES: u32 = 20493;
    const WRAITHLING_SWARM: u32 = 20472;
    const TUSK_BOAR: u32 = 175;
    const MANA_TILE: u32 = 40001;
    // Two free tiles in the corner, and one more.
    let walled = |hand: &[u32]| {
        let mut puzzle =
            small2((8, 4, 20), hand, &[(TUSK_BOAR, 2, 2, 0), (TUSK_BOAR, 2, 2, 1), (TUSK_BOAR, 2, 1, 2), (TUSK_BOAR, 2, 0, 3), (TUSK_BOAR, 2, 1, 3)]);
        (puzzle.position.players[0].at.x, puzzle.position.players[0].at.y) = (0, 0);
        puzzle
    };
    all_the_same(vec![
        (walled(&[BONECHILL_BARRIER, BONECHILL_BARRIER]), SECOND),
        (walled(&[WRAITHLING_SWARM, BLAZING_SPINES]), SECOND),
        (small2((8, 4, 20), &[BLAZING_SPINES, BLAZING_SPINES], &[(TUSK_BOAR, 2, 2, 2), (MANA_TILE, 0, 2, 1)]), SECOND),
    ]);
}
/// It comes back to our hand if it dies on their half of the board, and can be played again.
#[test]
fn a_unit_that_comes_back_to_the_hand_is_the_same() {
    const SNOWCHASER: u32 = 576;
    const EPHEMERAL_SHROUD: u32 = 11169;
    const MARTYRDOM: u32 = 20409;
    const SHADOWDANCER: u32 = 375;
    const RITUAL_BANISHING: u32 = 20466;
    const SIPHON_ENERGY: u32 = 20440;
    const TUSK_BOAR: u32 = 175;
    let board = [(SNOWCHASER, 1, 5, 2), (SNOWCHASER, 1, 3, 2), (TUSK_BOAR, 2, 6, 2), (SNOWCHASER, 2, 2, 3)];
    all_the_same(vec![
        (small2((8, 4, 20), &[RITUAL_BANISHING], &board), SECOND),
        (small2((6, 3, 20), &[SIPHON_ENERGY], &board[..3]), SECOND),
        (small2((8, 4, 20), &[EPHEMERAL_SHROUD], &[board[0], board[2]]), SECOND),
    ]);
    // Shadowdancer does a damage for each death, and only the same unit three times gives enough of them.
    if is_missing() {
        return;
    }
    let mut puzzle = small2((8, 4, 3), &[MARTYRDOM; 3], &[(SHADOWDANCER, 1, 0, 0), (SNOWCHASER, 1, 5, 0)]);
    (puzzle.position.players[0].at.x, puzzle.position.players[0].at.y) = (5, 1);
    assert_eq!(answer(&puzzle, SECOND, 0, Luck::None), (Status::Solved, true));
    assert_eq!(answer(&puzzle, SECOND, 1, Luck::None).0, Status::Impossible);
}

/// Each hit has its own force, silence and answer, and what a unit does besides follows what holds for its damage.
#[test]
fn a_unit_with_two_ways_to_attack_is_the_same() {
    const UNIT: u32 = 584; // plain, 2/2
    let ability = |name: &str| match name {
        "backstab" => json!({"type": "ModifierBackstab", "backstabBonus": 2}),
        "frenzy" => json!({"type": "ModifierFrenzy"}),
        "blast" => json!({"type": "ModifierBlastAttack"}),
        "double" => json!({"type": "ModifierDoubleDamageToMinions", "duelyst2": true}),
        "deadly" => json!({"type": "ModifierDealDamageWatchKillTarget"}),
        "trample" => json!({"type": "ModifierDealDamageWhileAttackingWatchTrampleGeneral"}),
        "joined" => json!({"type": "ModifierMyAttackWatchDamageJoinedEnemiesAndSwapPositions"}),
        "hushes" => json!({"type": "ModifierDispelOnAttack"}),
        "grows" => json!({"type": "ModifierMyAttackWatchBuffSelf", "gives": [{"type": "Modifier", "buffs": {"atk": 1, "maxHP": 1}}]}),
        _ => unreachable!("{name}"),
    };
    let pairs = [
        ("backstab", "frenzy"),
        ("backstab", "blast"),
        ("frenzy", "blast"),
        ("frenzy", "grows"),
        ("blast", "grows"),
        ("frenzy", "hushes"),
        ("blast", "hushes"),
        ("double", "trample"),
        ("double", "joined"),
        ("deadly", "joined"),
        ("frenzy", "trample"),
    ];
    const SQUIRE: u32 = 61;
    const HUSK: u32 = 392;
    let puzzle = |(one, other): (&str, &str)| {
        // Behind the first, with others around it and in a line.
        let mut puzzle = small2((3, 1, 9), &[], &[(UNIT, 1, 3, 2), (HUSK, 2, 2, 2), (SQUIRE, 2, 4, 2), (SQUIRE, 2, 5, 2), (HUSK, 2, 3, 3)]);
        puzzle.position.players[0].at = serde_json::from_value(json!({"x": 0, "y": 0})).unwrap();
        puzzle.cards.insert(UNIT.to_string(), json!({"hp": 9, "abilities": [ability(one), ability(other)]}));
        (puzzle, SECOND)
    };
    all_the_same(pairs.map(puzzle).to_vec());
}
/// Trample and Blast can both reach the enemy General, and each wears its artifact down. Without Blast it is one or the other.
#[test]
fn trample_with_blast_against_an_artifact_is_refused() {
    const WAR_TALON: u32 = 11282;
    const SYZYGY: u32 = 20441; // gives Blast
    const SPECTRAL_BLADE: u32 = 30112;
    const WRAITHLING: u32 = 372;
    let puzzle = |hand: &[u32]| {
        let mut puzzle = small2((5, 2, 20), hand, &[(WAR_TALON, 1, 3, 2), (WRAITHLING, 2, 4, 2)]);
        puzzle.position.players[1].artifacts = serde_json::from_value(json!([{"id": SPECTRAL_BLADE, "durability": 3}])).unwrap();
        puzzle
    };
    let (engine, start) = set_up(&puzzle(&[SYZYGY]), SECOND);
    assert!(Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED)));
    same_as_the_engine(&puzzle(&[]), SECOND);
}
/// Several strike back at a Blast, and the enemy General only heals if its blow is the one that kills.
#[test]
fn healing_for_a_kill_by_one_of_several_is_refused() {
    const PYROMANCER: u32 = 270; // Blast
    const PIERCING_MANTIS: u32 = 11206; // Frenzy: only its target strikes back
    const SPECTRAL_BLADE: u32 = 30112;
    const SQUIRE: u32 = 61;
    let puzzle = |unit: u32| {
        let mut puzzle = small2((4, 2, 9), &[], &[(unit, 1, 3, 2), (SQUIRE, 2, 5, 2), (SQUIRE, 2, 3, 3)]);
        puzzle.position.players[1].artifacts = serde_json::from_value(json!([{"id": SPECTRAL_BLADE, "durability": 2}])).unwrap();
        puzzle
    };
    let (engine, start) = set_up(&puzzle(PYROMANCER), SECOND);
    assert!(Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED)));
    same_as_the_engine(&puzzle(PIERCING_MANTIS), SECOND);
}
/// The same with cards that there are.
#[test]
fn two_ways_to_attack_with_cards_are_the_same() {
    const SYZYGY: u32 = 20441; // gives Blast
    const DIVINE_BOND: u32 = 20416; // attack follows health
    const ASSASSINATION_PROTOCOL: u32 = 20429; // no damage to Generals
    const GORE_HORN: u32 = 166; // Backstab, grows
    const PIERCING_MANTIS: u32 = 11206; // Frenzy
    const PYROMANCER: u32 = 270; // Blast
    const BLUETIP_SCORPION: u32 = 11195; // double damage to minions
    const WAR_TALON: u32 = 11282; // Trample
    const PUMMY: u32 = 11292; // hurts all that are joined
    const MASK_OF_SHADOWS: u32 = 30104; // Backstab
    const WILDFIRE_ANKH: u32 = 30108; // Blast
    const SPECTRAL_BLADE: u32 = 30112; // heals for a kill
    const SQUIRE: u32 = 61;
    const WRAITHLING: u32 = 372;
    let near = |unit: u32, hand: &[u32]| {
        // Each choice of Syzygy is another ally, and only the third gets Blast.
        let allies = [(SQUIRE, 1, 0, 0), (SQUIRE, 1, 0, 4)];
        let board = [(unit, 1, 3, 2), (SQUIRE, 2, 2, 2), (SQUIRE, 2, 4, 2), (BLUETIP_SCORPION, 2, 3, 3)];
        let board = if hand == [SYZYGY] { [&board[..], &allies].concat() } else { board.to_vec() };
        (small2((5, 2, 9), hand, &board), SECOND)
    };
    let mut all = vec![
        near(GORE_HORN, &[SYZYGY]),
        near(PIERCING_MANTIS, &[SYZYGY]),
        near(PYROMANCER, &[DIVINE_BOND]),
        near(BLUETIP_SCORPION, &[DIVINE_BOND]),
        near(WAR_TALON, &[ASSASSINATION_PROTOCOL]),
        near(PUMMY, &[ASSASSINATION_PROTOCOL]),
    ];
    for artifacts in [[MASK_OF_SHADOWS, WILDFIRE_ANKH], [WILDFIRE_ANKH, SPECTRAL_BLADE]] {
        let mut puzzle = small2((5, 2, 9), &[], &[(WRAITHLING, 2, 0, 2), (SQUIRE, 2, 2, 2), (WRAITHLING, 2, 3, 2)]);
        puzzle.position.players[0].health = Some(6);
        puzzle.position.players[0].artifacts = serde_json::from_value(json!(artifacts.map(|id| json!({"id": id, "durability": 3})))).unwrap();
        all.push((puzzle, SECOND));
    }
    all_the_same(all);
}

fn with_health(mut puzzle: Puzzle, health: i32) -> Puzzle {
    puzzle.position.players[0].health = Some(health);
    puzzle
}
/// Void Pulse on our own General hurts it before it heals, so that matters near its most health, and it can die of it.
#[test]
fn healing_after_damage_is_the_same() {
    const VOID_PULSE: u32 = 20461;
    const CIRCLE_OF_LIFE: u32 = 20413;
    const EMERALD_REJUVENATOR: u32 = 11259;
    const SUNRISER: u32 = 74;
    const BLOOD_SIREN: u32 = 370;
    const TUSK_BOAR: u32 = 175;
    // The damage for healing comes after it, and so does that of a death.
    let board = [(SUNRISER, 1, 7, 3), (BLOOD_SIREN, 2, 6, 2), (TUSK_BOAR, 2, 6, 3)];
    let hand = [VOID_PULSE, CIRCLE_OF_LIFE, EMERALD_REJUVENATOR];
    let mut puzzles: Vec<_> = [1, 22, 24, 25].map(|health| (with_health(small2((8, 3, 20), &hand, &board), health), SECOND)).into();
    puzzles.push((with_health(small2((8, 3, 1), &hand, &board[1..]), 23), SECOND));
    // It stuns the Sunriser that hurts it, but not once the card's own damage has destroyed it.
    const ICE_BARRIER: u32 = 591;
    let icy = [(SUNRISER, 1, 4, 2), (ICE_BARRIER, 2, 5, 2), (ICE_BARRIER, 2, 5, 3)];
    puzzles.push((with_health(small2((8, 3, 20), &[VOID_PULSE, VOID_PULSE, CIRCLE_OF_LIFE], &icy), 10), SECOND));
    all_the_same(puzzles);
}
/// Both Generals can die of it.
#[test]
fn damage_to_generals_by_a_new_minion_is_the_same() {
    const FLAMEBLOOD_WARLOCK: u32 = 11216;
    const ELUCIDATOR: u32 = 465;
    const SUNSTONE_BRACERS: u32 = 30102;
    const TUSK_BOAR: u32 = 175;
    let hand = [FLAMEBLOOD_WARLOCK, ELUCIDATOR, SUNSTONE_BRACERS];
    let puzzles = [(20, 20), (3, 20), (4, 3), (3, 3)];
    all_the_same(puzzles.map(|(ours, theirs)| (with_health(small2((3, 2, theirs), &hand, &[(TUSK_BOAR, 2, 2, 3)]), ours), SECOND)).into());
}
/// Silence takes them away, but whoever is silenced already can still be given them.
#[test]
fn given_keywords_are_the_same() {
    const COSMIC_FLESH: u32 = 20443;
    const DIRETIDE_FRENZY: u32 = 20477;
    const DEATHSTRIKE_SEAL: u32 = 20432;
    const HOLLOW_GROVEKEEPER: u32 = 11280;
    const EPHEMERAL_SHROUD: u32 = 11169;
    const SIPHON_ENERGY: u32 = 20440;
    const GOLEM: u32 = 11175; // enough health to survive a blow
    const AZURITE_LION: u32 = 73;
    const PIERCING_MANTIS: u32 = 11206; // Frenzy
    const TUSK_BOAR: u32 = 175;
    let enemies = [(TUSK_BOAR, 1, 3, 2), (AZURITE_LION, 2, 4, 2), (AZURITE_LION, 2, 4, 3)];
    let sweeps = [(PIERCING_MANTIS, 1, 3, 2), (TUSK_BOAR, 2, 4, 2), (AZURITE_LION, 2, 4, 3)];
    all_the_same(vec![
        (small2((8, 4, 20), &[COSMIC_FLESH, EPHEMERAL_SHROUD], &enemies), SECOND),
        (small2((8, 4, 20), &[DIRETIDE_FRENZY, EPHEMERAL_SHROUD], &sweeps), SECOND),
        (small2((8, 4, 20), &[DEATHSTRIKE_SEAL, EPHEMERAL_SHROUD], &enemies), SECOND),
        (small2((4, 1, 20), &[DEATHSTRIKE_SEAL, DIRETIDE_FRENZY], &enemies), SECOND),
        (small2((8, 4, 20), &[HOLLOW_GROVEKEEPER, EPHEMERAL_SHROUD], &sweeps), SECOND),
        (small2((8, 4, 20), &[SIPHON_ENERGY, COSMIC_FLESH], &[(TUSK_BOAR, 1, 3, 2), (TUSK_BOAR, 2, 4, 2)]), SECOND),
        (small2((4, 1, 20), &[SIPHON_ENERGY, DIRETIDE_FRENZY], &[(TUSK_BOAR, 1, 3, 2), (TUSK_BOAR, 2, 4, 2)]), SECOND),
        (small2((8, 4, 20), &[SIPHON_ENERGY, DEATHSTRIKE_SEAL], &[(TUSK_BOAR, 1, 3, 2), (GOLEM, 2, 4, 2)]), SECOND),
    ]);
}
/// Celestial Phantom kills whoever attacks it, unless that silences it first.
#[test]
fn a_silenced_unit_doesnt_kill_by_striking_back() {
    const SUNSTONE_TEMPLAR: u32 = 10;
    const CELESTIAL_PHANTOM: u32 = 117;
    let board = [(SUNSTONE_TEMPLAR, 1, 3, 2), (TIGER, 1, 3, 3), (CELESTIAL_PHANTOM, 2, 4, 2)];
    all_the_same(vec![(small((8, 4, 20), &[], &board), FIRST)]);
}
/// Each of these is known by itself, and so is the same position without the card.
#[test]
fn what_given_keywords_havent_been_tried_with_is_refused() {
    const DIRETIDE_FRENZY: u32 = 20477;
    const COSMIC_FLESH: u32 = 20443;
    const WAR_TALON: u32 = 11282; // Trample
    const TUSK_BOAR: u32 = 175;
    const SUNSTONE_BRACERS: u32 = 30102;
    const MASK_OF_DOMINION: u32 = 30136;
    let refused = |mut puzzle: Puzzle, player: usize, artifact: u32| {
        puzzle.position.players[player].artifacts = serde_json::from_value(json!([{"id": artifact, "durability": 3}])).unwrap();
        let (engine, start) = set_up(&puzzle, SECOND);
        Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED))
    };
    for (card, is_refused) in [(DIRETIDE_FRENZY, true), (TUSK_BOAR, false)] {
        assert_eq!(refused(small2((8, 4, 20), &[card], &[(WAR_TALON, 1, 3, 2)]), 1, SUNSTONE_BRACERS), is_refused);
    }
    for (card, is_refused) in [(COSMIC_FLESH, true), (TUSK_BOAR, false)] {
        assert_eq!(refused(small2((8, 4, 20), &[card], &[(TUSK_BOAR, 1, 3, 2)]), 0, MASK_OF_DOMINION), is_refused);
    }
}
/// It would also die of what these do to it by an ability.
#[test]
fn damage_by_an_ability_that_could_kill_is_refused() {
    const DEATHSTRIKE_SEAL: u32 = 20432;
    const SUNRISER: u32 = 74;
    const KUJATA: u32 = 467;
    for unit in [SUNRISER, KUJATA] {
        let puzzle = |hand: &[u32]| {
            let (engine, start) = set_up(&small2((8, 4, 20), hand, &[(unit, 1, 3, 2)]), SECOND);
            Position::read(&engine, &start).err()
        };
        assert_eq!(puzzle(&[]), None);
        assert!(puzzle(&[DEATHSTRIKE_SEAL]).is_some_and(|why| why.starts_with(UNTRIED)));
    }
}
/// Aymara Healer hurts the other General and heals its own.
#[test]
fn deaths_that_heal_and_hurt_are_the_same() {
    const AYMARA_HEALER: u32 = 277;
    const CREEP: u32 = 40011;
    const DECIMATE: u32 = 20420;
    const RITUAL_BANISHING: u32 = 20466;
    const EPHEMERAL_SHROUD: u32 = 11169;
    const SUNSTONE_BRACERS: u32 = 30102;
    let both = [(AYMARA_HEALER, 1, 3, 2), (AYMARA_HEALER, 2, 4, 2)];
    let puzzle = |ours: i32, theirs: i32, hand: &[u32]| (with_health(small2((8, 4, theirs), hand, &both), ours), SECOND);
    all_the_same(vec![
        puzzle(20, 20, &[DECIMATE, EPHEMERAL_SHROUD]),
        puzzle(23, 23, &[RITUAL_BANISHING, SUNSTONE_BRACERS]),
        puzzle(4, 20, &[DECIMATE, RITUAL_BANISHING]),
        puzzle(20, 5, &[DECIMATE, RITUAL_BANISHING]),
    ]);
    // Nobody dies as the turn ends, unless there is Shadow Creep. That hasn't been compared.
    let knows_end = |creep: &[(u32, u8, i32, i32)]| {
        let (engine, start) = set_up(&small2((8, 4, 1), &[], &[&both[..], creep].concat()), SECOND);
        Position::read(&engine, &start).unwrap().knows_end
    };
    assert!(knows_end(&[]));
    assert!(!knows_end(&[(CREEP, 1, 4, 2)]));
}
/// Whoever stands next to either General is spared.
#[test]
fn killing_all_away_from_generals_is_the_same() {
    const DECIMATE: u32 = 20420;
    const INNER_OASIS: u32 = 20456;
    const TUSK_BOAR: u32 = 175;
    let board = [(TUSK_BOAR, 1, 2, 3), (TUSK_BOAR, 1, 4, 2), (TUSK_BOAR, 2, 5, 3), (TUSK_BOAR, 2, 7, 3)];
    let deck = [TUSK_BOAR, DECIMATE];
    all_the_same(vec![
        (with_deck(small2((8, 4, 20), &[DECIMATE, INNER_OASIS], &board), &deck), SECOND),
        // Nobody of ours gets the health, but the card is drawn.
        (with_deck(small2((8, 4, 20), &[INNER_OASIS], &board[2..]), &deck), SECOND),
    ]);
}
/// Provoke that is given stays when that of a Golem Vanguard goes.
#[test]
fn provoke_from_two_sources_is_the_same() {
    const COSMIC_FLESH: u32 = 20443;
    const SIPHON_ENERGY: u32 = 20440;
    const GOLEM_VANGUARD: u32 = 11205;
    const GOLEM: u32 = 11175;
    let theirs = [(GOLEM_VANGUARD, 2, 5, 2), (GOLEM, 2, 2, 2)];
    let both = [(GOLEM_VANGUARD, 1, 5, 2), (GOLEM, 1, 2, 2), (GOLEM_VANGUARD, 2, 4, 3), (GOLEM, 2, 2, 3)];
    let hand = [COSMIC_FLESH, SIPHON_ENERGY];
    all_the_same(vec![(small2((8, 4, 20), &hand, &theirs), SECOND), (small2((8, 4, 20), &hand, &both), SECOND)]);
    // Silenced first, then given it, then the Vanguard is silenced.
    let hand = [SIPHON_ENERGY, SIPHON_ENERGY, COSMIC_FLESH];
    all_the_same(vec![(small2((8, 4, 20), &hand, &[(GOLEM_VANGUARD, 2, 2, 3), (GOLEM, 2, 2, 2)]), SECOND)]);
}
/// It dies before what it hits, but after it without the card.
#[test]
fn deaths_on_both_sides_with_damage_that_kills_are_refused() {
    const DEATHSTRIKE_SEAL: u32 = 20432;
    const BLOOD_SIREN: u32 = 370;
    const AYMARA_HEALER: u32 = 277;
    let refused = |hand: &[u32], board: &[(u32, u8, i32, i32)]| {
        let (engine, start) = set_up(&small2((8, 4, 20), hand, board), SECOND);
        Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED))
    };
    let board = [(BLOOD_SIREN, 1, 3, 2), (AYMARA_HEALER, 2, 4, 2)];
    assert!(!refused(&[], &board));
    assert!(!refused(&[DEATHSTRIKE_SEAL], &board[..1]));
    assert!(refused(&[DEATHSTRIKE_SEAL], &board));
}
/// Star's Fury brings a unit in front of each enemy, but there is no place for one in front of an enemy that comes later.
#[test]
fn units_in_front_of_enemies_that_come_later_are_refused() {
    const STARS_FURY: u32 = 20453;
    const ASPECT_OF_THE_FOX: u32 = 20501;
    const TUSK_BOAR: u32 = 175;
    let puzzle = |hand: &[u32]| small2((8, 4, 20), hand, &[(TUSK_BOAR, 2, 5, 2)]);
    all_the_same(vec![(puzzle(&[STARS_FURY]), SECOND), (puzzle(&[ASPECT_OF_THE_FOX]), SECOND)]);
    let (engine, start) = set_up(&puzzle(&[STARS_FURY, ASPECT_OF_THE_FOX]), SECOND);
    assert!(Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED)));
}
/// Pummy swaps places before what it hits dies of that, and the Priestess hears of a death before the damage for healing.
#[test]
fn what_happens_before_a_death_is_refused() {
    const DEATHSTRIKE_SEAL: u32 = 20432;
    const PUMMY: u32 = 11292;
    const CIRCLE_OF_LIFE: u32 = 20413;
    const SUNRISER: u32 = 74;
    const BLOODMOON_PRIESTESS: u32 = 367;
    const TUSK_BOAR: u32 = 175;
    let refused = |card: u32, board: &[(u32, u8, i32, i32)]| {
        let (engine, start) = set_up(&small2((8, 4, 20), &[card], board), SECOND);
        Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED))
    };
    for (card, board) in [
        (DEATHSTRIKE_SEAL, vec![(PUMMY, 1, 3, 2), (TUSK_BOAR, 2, 4, 2)]),
        (CIRCLE_OF_LIFE, vec![(SUNRISER, 2, 3, 2), (BLOODMOON_PRIESTESS, 1, 3, 3)]),
    ] {
        assert!(refused(card, &board));
        assert!(!refused(TUSK_BOAR, &board));
        assert!(!refused(card, &board[1..]));
    }
}
/// Healing by a card makes Lightchasers grow on both sides, each time and only once all else is done. So the damage of the same card
/// can kill them first.
#[test]
fn growing_by_healing_is_the_same() {
    const LIGHTCHASER: u32 = 15;
    const HEALING_MYSTIC: u32 = 10981;
    const SUNDROP_ELIXIR: u32 = 20043;
    const HOLY_IMMOLATION: u32 = 20067;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const CIRCLE_OF_LIFE: u32 = 20413;
    const LIGHTCHASER2: u32 = 68;
    let board = [(LIGHTCHASER, 1, 2, 2), (LIGHTCHASER, 2, 3, 2), (LIGHTCHASER, 2, 3, 3), (10204, 2, 2, 3)];
    let first = small((3, 1, 8), &[SUNDROP_ELIXIR, HOLY_IMMOLATION, HEALING_MYSTIC, EPHEMERAL_SHROUD], &board);
    let silenced = small((8, 4, 8), &[EPHEMERAL_SHROUD, SUNDROP_ELIXIR, HEALING_MYSTIC], &[(LIGHTCHASER, 1, 2, 2), (LIGHTCHASER, 2, 3, 2)]);
    let board = [(LIGHTCHASER2, 1, 2, 2), (LIGHTCHASER2, 2, 3, 2), (TIGER2, 2, 3, 3)];
    let second = small2((3, 1, 8), &[CIRCLE_OF_LIFE, 20404], &board);
    all_the_same(vec![(first, FIRST), (silenced, FIRST), (second, SECOND)]);
}
/// A golem or an artifact from the hand is cheaper, once a turn or always, whatever else is played.
#[test]
fn cheaper_golems_and_artifacts_are_the_same() {
    const METALLURGIST: u32 = 19038;
    const ARTIFICER: u32 = 11124;
    const BLOODSHARD_GOLEM: u32 = 10205;
    const INDOMITABLE_WILL: u32 = 30001;
    const SUNDROP_ELIXIR: u32 = 20043;
    const METALLURGIST2: u32 = 11204;
    let hand = [BLOODSHARD_GOLEM, 19048, INDOMITABLE_WILL, SUNDROP_ELIXIR, METALLURGIST];
    let first = small((8, 4, 20), &hand, &[(METALLURGIST, 1, 2, 2), (ARTIFICER, 1, 2, 3), (METALLURGIST, 2, 4, 2)]);
    let mut poor =
        small2((8, 4, 20), &[11173, 11213, 11172, TIGER2], &[(METALLURGIST2, 1, 2, 2), (METALLURGIST2, 1, 2, 3), (METALLURGIST2, 2, 4, 2)]);
    poor.position.players[0].mana = 5;
    all_the_same(vec![(first, FIRST), (poor, SECOND)]);
}
/// Two always make small golems free, so there are steps for all of them however little mana there is.
#[test]
fn there_are_steps_for_free_golems() {
    let steps = |mana: i32| {
        let mut puzzle = small2((8, 4, 20), &[11213; 4], &[(11204, 1, 2, 2), (11204, 1, 2, 3)]);
        puzzle.position.players[0].mana = mana;
        let (engine, start) = set_up(&puzzle, SECOND);
        Position::read(&engine, &start).unwrap().most_steps()
    };
    assert_eq!(steps(2), steps(9));
}
/// The original's Juxtaposition takes any two, also one from each side.
#[test]
fn two_of_any_side_that_swap_are_the_same() {
    const JUXTAPOSITION: u32 = 20129;
    const MANA_TILE: u32 = 40001;
    let board = [(10204, 1, 2, 2), (10205, 2, 4, 2), (19048, 2, 4, 3), (MANA_TILE, 0, 3, 2)];
    all_the_same(vec![
        (small((5, 2, 8), &[JUXTAPOSITION, JUXTAPOSITION], &board), FIRST),
        (small((5, 2, 8), &[JUXTAPOSITION, 19048], &board[..1]), FIRST), // nobody to swap with at first
    ]);
}
/// If the second can't be chosen the card can't be played, and otherwise only with others.
#[test]
fn two_to_choose_with_one_that_cant_be_is_the_same() {
    const SAND_HOWLER: u32 = 210; // not by spells of the other side
    const WHISTLING_BLADE: u32 = 11202; // not by any
    const SECOND_JUXTAPOSITION: u32 = 20434;
    let first = |board: &[(u32, u8, i32, i32)]| (small((8, 4, 20), &[20129, 10205], board), FIRST);
    let second = |board: &[(u32, u8, i32, i32)]| (small2((8, 4, 20), &[SECOND_JUXTAPOSITION, TIGER2], board), SECOND);
    all_the_same(vec![
        first(&[(SAND_HOWLER, 2, 4, 2), (10204, 2, 5, 3)]),
        first(&[(SAND_HOWLER, 1, 4, 2), (10204, 2, 5, 3)]),
        second(&[(WHISTLING_BLADE, 2, 4, 2), (TIGER2, 2, 5, 3)]),
        second(&[(WHISTLING_BLADE, 1, 4, 2), (TIGER2, 1, 5, 3), (TIGER2, 1, 3, 3)]),
    ]);
}
/// Some of a kind come from anywhere in the deck, by chance which, and what is drawn after that is what is left.
#[test]
fn cards_of_a_kind_from_the_deck_are_the_same() {
    const CRYOGENESIS: u32 = 20165;
    const HEAVENS_ECLIPSE: u32 = 20155;
    let vespyrs: Vec<u32> = {
        let game: serde_json::Value = serde_json::from_str(&read(FIRST)).unwrap();
        let fits = |card: &&serde_json::Value| card["race"] == 5 && card["cost"].as_i64().is_some_and(|cost| cost < 4);
        let ids: Vec<u32> = game["cards"].as_array().unwrap().iter().filter(fits).map(|card| card["id"].as_u64().unwrap() as u32).collect();
        let is_known = |id: &u32| {
            let (engine, start) = set_up(&small((8, 4, 20), &[*id], &[]), FIRST);
            Position::read(&engine, &start).is_ok()
        };
        ids.into_iter().filter(is_known).take(2).collect()
    };
    assert_eq!(vespyrs.len(), 2);
    let with_deck = |hand: &[u32], deck: &[u32]| {
        let puzzle = json!({"name": "small", "position": {"players": [
            {"general": 1, "at": {"x": 1, "y": 2}, "health": 20, "maxHealth": 25, "mana": 9, "hand": hand, "deck": deck},
            {"general": 101, "at": {"x": 8, "y": 4}, "health": 20, "maxHealth": 25, "mana": 3},
        ], "board": [{"id": 10204, "player": 2, "at": {"x": 4, "y": 2}}]}});
        serde_json::from_value::<Puzzle>(puzzle).unwrap()
    };
    let (a, b) = (vespyrs[0], vespyrs[1]);
    all_the_same(vec![
        (with_deck(&[CRYOGENESIS, CRYOGENESIS], &[a, 10205, b]), FIRST),
        (with_deck(&[HEAVENS_ECLIPSE], &[20043, 20044, 10205, 20081, 20043]), FIRST),
        (with_deck(&[HEAVENS_ECLIPSE], &[20043, 10205]), FIRST), // fewer than it wants
    ]);
}
/// Only those that have lost health, or only those that haven't.
#[test]
fn choosing_by_lost_health_is_the_same() {
    const AMPLIFICATION: u32 = 20119;
    const PUNISH: u32 = 20243;
    const INVINCIBLE: u32 = 20325;
    const TEMPEST: u32 = 20044;
    let board = [(10204, 1, 2, 2), (10205, 1, 2, 3), (10204, 2, 3, 2), (19048, 2, 3, 3)];
    all_the_same(vec![(small((8, 4, 20), &[AMPLIFICATION, PUNISH, INVINCIBLE, TEMPEST], &board), FIRST)]);
}
/// An enemy that is taken works for us from then on: it makes our spells cheaper, and hears of ours instead of theirs.
#[test]
fn taking_control_is_the_same() {
    const ENSLAVE: u32 = 20028;
    const ZENRUI: u32 = 10994;
    const MANAFORGER: u32 = 10302;
    const CHAKRI_AVATAR: u32 = 115;
    const OWLBEAST_SAGE: u32 = 10305;
    const PHOENIX_FIRE: u32 = 20081;
    const RITUAL_OF_THE_WIND: u32 = 20150;
    const TEMPEST: u32 = 20044;
    let board = [(MANAFORGER, 2, 2, 2), (CHAKRI_AVATAR, 2, 2, 3), (OWLBEAST_SAGE, 2, 3, 2), (10205, 1, 1, 3)];
    let with_mana = |hand: &[u32]| {
        let mut puzzle = small((8, 4, 20), hand, &board);
        puzzle.position.players[0].mana = 9;
        puzzle
    };
    all_the_same(vec![
        (with_mana(&[ENSLAVE, PHOENIX_FIRE, TEMPEST]), FIRST),
        (with_mana(&[ZENRUI, PHOENIX_FIRE, RITUAL_OF_THE_WIND, TEMPEST]), FIRST),
    ]);
}
/// Each new minion of ours is stronger and provokes after Lady Locke, but not she herself, and more so after two of them.
#[test]
fn something_for_each_new_minion_is_the_same() {
    const LADY_LOCKE: u32 = 10987;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const HEALING_MYSTIC: u32 = 10981;
    let board = [(10205, 1, 2, 2), (10204, 2, 4, 2)];
    let mut two = small((8, 4, 20), &[LADY_LOCKE, LADY_LOCKE, 19048], &board);
    two.position.players[0].mana = 9;
    all_the_same(vec![(two, FIRST), (small((8, 4, 20), &[LADY_LOCKE, EPHEMERAL_SHROUD, HEALING_MYSTIC], &board), FIRST)]);
}
/// Owlbeast Sage and Kindling give something to their tribe and to themselves, and Divine Bond already counts that health.
#[test]
fn something_for_a_tribe_and_itself_is_the_same() {
    const OWLBEAST_SAGE: u32 = 10305;
    const KINDLING: u32 = 136;
    const DIVINE_BOND: u32 = 20068;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const SUNDROP_ELIXIR: u32 = 20043;
    let board = [(OWLBEAST_SAGE, 1, 2, 2), (KINDLING, 1, 2, 3), (10205, 1, 1, 3), (KINDLING, 2, 4, 2)];
    all_the_same(vec![(small((8, 4, 20), &[DIVINE_BOND, SUNDROP_ELIXIR, EPHEMERAL_SHROUD], &board), FIRST)]);
}
/// The enemy's creep does nothing in our turn, but something can be aimed at it.
#[test]
fn creep_of_the_enemy_is_the_same() {
    const SHADOW_CREEP: u32 = 40004;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const CHROMATIC_COLD: u32 = 20134; // only where something is
    let board = [(SHADOW_CREEP, 2, 3, 2), (SHADOW_CREEP, 2, 2, 3), (SHADOW_CREEP, 1, 4, 2), (10205, 1, 2, 2), (10204, 2, 4, 2)];
    all_the_same(vec![(small((8, 4, 20), &[EPHEMERAL_SHROUD, CHROMATIC_COLD], &board), FIRST)]);
}
/// With three spells for Heaven's Eclipse the one that wins always comes, with four only by chance.
#[test]
fn a_win_doesnt_depend_on_which_card_comes() {
    if is_missing() {
        return;
    }
    const HEAVENS_ECLIPSE: u32 = 20155;
    const PHOENIX_FIRE: u32 = 20081;
    const SUNDROP_ELIXIR: u32 = 20043;
    let wins = |spells: usize, luck: Luck| {
        let mut deck = vec![SUNDROP_ELIXIR; spells - 1];
        deck.push(PHOENIX_FIRE);
        let puzzle = json!({"name": "small", "position": {"players": [
            {"general": 1, "at": {"x": 1, "y": 2}, "health": 20, "maxHealth": 25, "mana": 9, "hand": [HEAVENS_ECLIPSE], "deck": deck},
            {"general": 101, "at": {"x": 8, "y": 4}, "health": 3, "maxHealth": 25, "mana": 3},
        ], "board": []}});
        answer(&serde_json::from_value(puzzle).unwrap(), FIRST, 0, luck).0 == Status::Solved
    };
    assert!(wins(3, Luck::None));
    assert!(!wins(4, Luck::None));
    assert!(wins(4, Luck::Chosen));
}
/// Puzzles that need the rules of several of these cards at once.
#[test]
fn puzzles_with_healing_swaps_and_creep_are_won() {
    if is_missing() {
        return;
    }
    for name in ["MediumSonghaiChallenge1", "BeginnerVetruvianChallenge3", "AdvancedLyonarChallenge1"] {
        let puzzle = known("parity/unsolved-puzzles.json", name);
        assert_eq!(answer(&puzzle, FIRST, 0, Luck::None), (Status::Solved, true), "{name}");
    }
}
/// `small` with cards to draw.
fn small_with_deck(hand: &[u32], deck: &[u32], board: &[(u32, u8, i32, i32)]) -> Puzzle {
    let mut puzzle = small((8, 4, 20), hand, board);
    puzzle.position.players[0].deck = deck.to_vec();
    puzzle
}
/// Whether abilities that are known one by one are refused together.
fn is_untried(puzzle: &Puzzle, cards: &str) -> bool {
    let (engine, start) = set_up(puzzle, cards);
    Position::read(&engine, &start).is_err_and(|why| why.starts_with(UNTRIED))
}
/// A minion with Lionheart Blessing twice draws two cards for each blow, silence takes both, and two minions can have it.
#[test]
fn cards_for_each_blow_twice_are_the_same() {
    const LIONHEART_BLESSING: u32 = 20062;
    const DIRETIDE_FRENZY: u32 = 20113;
    const EPHEMERAL_SHROUD: u32 = 10020;
    let deck = [10205, 19048, 10204];
    let board = [(14, 1, 2, 2), (10205, 1, 2, 3), (10204, 2, 3, 2), (19048, 2, 3, 3), (14, 2, 3, 1)];
    let twice = [LIONHEART_BLESSING, LIONHEART_BLESSING];
    all_the_same(vec![
        (small_with_deck(&twice, &deck, &board), FIRST),
        (small_with_deck(&[&twice[..], &[DIRETIDE_FRENZY]].concat(), &deck[..2], &board), FIRST),
        (small_with_deck(&[&twice[..], &[EPHEMERAL_SHROUD]].concat(), &deck[..2], &board), FIRST),
    ]);
}
/// It would draw a card for the damage that it does by dying as well.
#[test]
fn a_card_for_each_blow_with_damage_by_dying_is_refused() {
    const LIONHEART_BLESSING: u32 = 20062;
    const AYMARA_HEALER: u32 = 220;
    let with = |player: u8| small_with_deck(&[LIONHEART_BLESSING], &[14, 14], &[(AYMARA_HEALER, player, 2, 2), (10204, 2, 3, 2)]);
    assert!(is_untried(&with(1), FIRST));
    assert!(!is_untried(&with(2), FIRST));
}
/// What Infiltrate gives isn't swapped with the health, and is there again wherever the unit stands on their half.
#[test]
fn swapped_stats_with_infiltrate_are_the_same() {
    const RITUAL_OF_THE_WIND: u32 = 20150;
    const ARCTIC_RHYNO: u32 = 507;
    const HEARTH_SISTER: u32 = 517;
    let board = [(ARCTIC_RHYNO, 1, 5, 2), (ARCTIC_RHYNO, 1, 3, 1), (10204, 2, 6, 3), (ARCTIC_RHYNO, 2, 2, 3)];
    all_the_same(vec![
        (small((8, 4, 20), &[RITUAL_OF_THE_WIND, RITUAL_OF_THE_WIND, HEARTH_SISTER], &board), FIRST),
        (small((8, 4, 20), &[RITUAL_OF_THE_WIND, HEARTH_SISTER, HEARTH_SISTER], &board), FIRST),
    ]);
}
/// An enemy that we have taken comes to our hand, and one that we haven't doesn't.
#[test]
fn whoever_was_taken_comes_to_our_hand() {
    const ZENRUI: u32 = 10994;
    const ENSLAVE: u32 = 20028;
    const ICE_CAGE: u32 = 20160;
    const LADY_LOCKE: u32 = 10987;
    let board = [(LADY_LOCKE, 2, 2, 2), (14, 2, 2, 3), (10205, 1, 1, 3)];
    all_the_same(vec![(small((8, 4, 20), &[ZENRUI, ICE_CAGE], &board), FIRST), (small((8, 4, 20), &[ENSLAVE, ICE_CAGE, ICE_CAGE], &board), FIRST)]);
}
/// A unit that is transformed stays on the side that it is on by then, as tired as it was. In its second round it was as tired as
/// others can be.
#[test]
fn transforming_whoever_was_taken_or_has_two_rounds_is_the_same() {
    const ASPECT_OF_THE_WOLF: u32 = 20144;
    const ZENRUI: u32 = 10994;
    const ARCTIC_RHYNO: u32 = 507;
    const LADY_LOCKE: u32 = 10987;
    const AZURITE_LION: u32 = 21; // two rounds everywhere
    let taken = [(14, 2, 2, 2), (10205, 1, 1, 3)];
    let twice = [(ARCTIC_RHYNO, 1, 5, 2), (ARCTIC_RHYNO, 1, 3, 2), (10204, 2, 6, 2), (14, 2, 4, 3)];
    let blessed = [(10205, 1, 2, 2), (14, 2, 3, 2)];
    all_the_same(vec![
        (small((8, 4, 20), &[ZENRUI, ASPECT_OF_THE_WOLF], &taken), FIRST),
        (small((8, 4, 20), &[ASPECT_OF_THE_WOLF, ASPECT_OF_THE_WOLF], &twice), FIRST),
        (small((8, 4, 20), &[ASPECT_OF_THE_WOLF], &[(AZURITE_LION, 1, 2, 2), (10204, 2, 3, 2)]), FIRST),
        // Lady Locke gives nothing to whoever takes the place of another.
        (small((8, 4, 20), &[LADY_LOCKE, ASPECT_OF_THE_WOLF, 14], &blessed), FIRST),
    ]);
}
const FRACTAL_REPLICATION: u32 = 20063;
/// Two come that are just like the one that is chosen: as hurt, as strong, stunned or silenced as it is, and tired unless they have
/// Rush. Both stand next to that one, as far as there is room.
#[test]
fn copies_of_our_units_are_the_same() {
    const ELUCIDATOR: u32 = 407;
    const AMPLIFICATION: u32 = 20119;
    const DIRETIDE_FRENZY: u32 = 20113;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const BLACK_SOLUS: u32 = 321;
    const WRAITHLING: u32 = 315;
    const TEMPEST: u32 = 20044;
    let mut hurt = small((8, 4, 20), &[FRACTAL_REPLICATION, AMPLIFICATION, DIRETIDE_FRENZY], &[(ELUCIDATOR, 1, 2, 2), (10204, 2, 4, 2)]);
    hurt.position.board[0].health = Some(3);
    let silenced = small((8, 4, 20), &[FRACTAL_REPLICATION, EPHEMERAL_SHROUD, DIRETIDE_FRENZY], &[(ELUCIDATOR, 1, 2, 2), (10204, 2, 4, 2)]);
    // In the corner, with one free tile next to it and with none.
    let one_free = [(ELUCIDATOR, 1, 0, 0), (14, 1, 1, 0), (14, 2, 1, 1)];
    let none_free = [&one_free[..], &[(14, 2, 0, 1)]].concat();
    let grown = small((8, 4, 20), &[FRACTAL_REPLICATION, WRAITHLING, TEMPEST], &[(ELUCIDATOR, 1, 2, 2), (WRAITHLING, 2, 3, 2), (10204, 2, 4, 2)]);
    all_the_same(vec![
        (hurt, FIRST),
        (silenced, FIRST),
        (small((8, 4, 20), &[FRACTAL_REPLICATION], &one_free), FIRST),
        (small((8, 4, 20), &[FRACTAL_REPLICATION, TEMPEST], &none_free), FIRST),
        (grown, FIRST),
        (small2((8, 4, 20), &[20474, SIPHON_ENERGY], &[(TIGER2, 1, 2, 2), (TIGER2, 2, 3, 2)]), SECOND),
    ]);
    // A copy with Infiltrate hasn't been tried, but theirs can have it, as nobody copies them.
    const ARCTIC_RHYNO: u32 = 507;
    let with = |player: u8| small((8, 4, 20), &[FRACTAL_REPLICATION], &[(ELUCIDATOR, 1, 2, 2), (ARCTIC_RHYNO, player, 3, 2)]);
    assert!(is_untried(&with(1), FIRST));
    assert!(!is_untried(&with(2), FIRST));
    // Black Solus watches for new units, which hasn't been tried.
    assert!(is_untried(&small((8, 4, 20), &[FRACTAL_REPLICATION], &[(BLACK_SOLUS, 1, 2, 2)]), FIRST));
}
/// Each copy of Kujata makes minions cheaper as well, and hurts those from the hand, but no copy.
#[test]
fn copies_of_kujata_are_the_same() {
    const KUJATA: u32 = 409;
    const FLASH_REINCARNATION: u32 = 20112;
    let board = [(KUJATA, 1, 2, 2), (14, 2, 3, 2)];
    all_the_same(vec![(small((8, 4, 20), &[FRACTAL_REPLICATION, FLASH_REINCARNATION, 10204, 14], &board), FIRST)]);
}
/// Both make a minion cheaper, but never less than free, and both hurt it.
#[test]
fn minions_cheaper_in_two_ways_are_the_same() {
    const KUJATA: u32 = 409;
    const FLASH_REINCARNATION: u32 = 20112;
    let board = [(KUJATA, 1, 2, 2), (KUJATA, 1, 2, 3), (10204, 2, 4, 2)];
    let hand = [FLASH_REINCARNATION, FLASH_REINCARNATION, 14, 10978, 10205];
    let mut poor = small((8, 4, 20), &hand, &board[1..]);
    poor.position.players[0].mana = 3;
    all_the_same(vec![(small((8, 4, 20), &hand, &board), FIRST), (poor, FIRST)]);
}
/// Flameblood Warlock dies of Flash Reincarnation, but takes a mana tile while its Opening Gambit is at work.
#[test]
fn a_frail_minion_with_an_opening_gambit_and_mana_tiles_is_refused() {
    const FLASH_REINCARNATION: u32 = 20112;
    const FLAMEBLOOD_WARLOCK: u32 = 19051;
    const KUJATA: u32 = 409;
    const MANA_TILE: u32 = 40001;
    let hand = [FLASH_REINCARNATION, FLAMEBLOOD_WARLOCK];
    let tile = (MANA_TILE, 0, 2, 2);
    assert!(is_untried(&small((8, 4, 20), &hand, &[tile]), FIRST));
    assert!(is_untried(&small((8, 4, 20), &[FLASH_REINCARNATION, 10205], &[tile, (KUJATA, 1, 1, 3)]), FIRST));
    assert!(!is_untried(&small((8, 4, 20), &[FLASH_REINCARNATION, 10205], &[tile]), FIRST));
    all_the_same(vec![(small((8, 4, 20), &hand, &[]), FIRST)]);
}
/// Puzzles that need copies of our units, or two cards for each blow.
#[test]
fn puzzles_with_copies_and_cards_for_blows_are_won() {
    if is_missing() {
        return;
    }
    for name in ["MediumMagmarChallenge1Changed", "BeginnerLyonarChallenge3Changed"] {
        let puzzle = known("parity/changed-puzzles.json", name);
        assert_eq!(answer(&puzzle, FIRST, 0, Luck::None), (Status::Solved, true), "{name}");
    }
}
/// A structure never moves or attacks, whatever it is given, and silence doesn't change that. It does nothing by striking back.
#[test]
fn structures_are_the_same() {
    const ETHEREAL_OBELYSK: u32 = 271;
    const FIREBLAZE_OBELYSK: u32 = 272;
    const WIND_DERVISH: u32 = 274;
    const ISBEES_MONUMENT: u32 = 11299;
    const BRAZIER_GOLDEN_FLAME: u32 = 215;
    const DERVISH: u32 = 217;
    const EPHEMERAL_SHROUD: u32 = 10020;
    const TUSK_BOAR: u32 = 175;
    const INNER_FOCUS: u32 = 20553;
    const BASTION: u32 = 11038;
    const SABERSPINE_SEAL: u32 = 20080;
    const SUNSTONE_TEMPLAR: u32 = 10;
    const FIRST_SWORD_OF_AKRANE: u32 = 10984;
    // Attack from a spell and from another unit, and a blow that silences.
    let armed = [(BASTION, 1, 2, 3), (SUNSTONE_TEMPLAR, 1, 2, 2), (BASTION, 2, 3, 2), (FIRST_SWORD_OF_AKRANE, 2, 7, 4)];
    let ours = [(FIREBLAZE_OBELYSK, 1, 2, 3), (WIND_DERVISH, 1, 3, 2), (WIND_DERVISH, 1, 4, 3), (TUSK_BOAR, 2, 4, 2)];
    let theirs = [(FIREBLAZE_OBELYSK, 2, 3, 2), (WIND_DERVISH, 2, 3, 3), (TUSK_BOAR, 1, 2, 2), (ETHEREAL_OBELYSK, 2, 4, 1)];
    all_the_same(vec![
        (small2((8, 4, 20), &[SIPHON_ENERGY, INNER_FOCUS], &ours), SECOND),
        (small2((8, 4, 20), &[SIPHON_ENERGY, ETHEREAL_OBELYSK], &theirs), SECOND),
        (small((8, 4, 20), &[SABERSPINE_SEAL, SABERSPINE_SEAL], &armed), FIRST),
        (small((8, 4, 20), &[EPHEMERAL_SHROUD, BRAZIER_GOLDEN_FLAME], &[(BRAZIER_GOLDEN_FLAME, 1, 2, 3), (DERVISH, 1, 3, 2), (14, 2, 4, 2)]), FIRST),
        (small2((8, 4, 20), &[ISBEES_MONUMENT, FIREBLAZE_OBELYSK], &[(WIND_DERVISH, 1, 2, 2), (TUSK_BOAR, 2, 3, 2)]), SECOND),
    ]);
}
/// Some can only choose minions or only Generals, and some can't be chosen, or only when hurt. Silence ends all that. Blast and
/// Frenzy still hit whoever can't be chosen.
#[test]
fn who_can_be_attacked_is_the_same() {
    const FUSION_BANSHEE: u32 = 287;
    const FIRE_SPITTER: u32 = 11166;
    const PANDDO: u32 = 167;
    const SAND_BURROWER: u32 = 11164;
    const TUSK_BOAR: u32 = 175;
    let aims = [(FUSION_BANSHEE, 1, 2, 2), (FIRE_SPITTER, 1, 2, 3), (TUSK_BOAR, 2, 3, 2), (TUSK_BOAR, 2, 3, 3)];
    let hides = [(SAND_BURROWER, 2, 3, 2), (PANDDO, 2, 3, 3), (TUSK_BOAR, 1, 2, 2), (FUSION_BANSHEE, 1, 2, 3)];
    let mut hurt = small2((8, 4, 20), &[SIPHON_ENERGY], &hides);
    hurt.position.board[0].health = Some(2);
    all_the_same(vec![
        (small2((8, 4, 20), &[FUSION_BANSHEE, SIPHON_ENERGY], &aims), SECOND),
        (small2((8, 4, 20), &[SIPHON_ENERGY], &hides), SECOND),
        (hurt, SECOND),
    ]);
}
/// Onyx Bear Seal: whoever becomes a Panddo can't be attacked any more.
#[test]
fn becoming_one_that_cannot_be_attacked_is_the_same() {
    const ONYX_BEAR_SEAL: u32 = 20430;
    const TUSK_BOAR: u32 = 175;
    let board = [(TUSK_BOAR, 1, 2, 2), (TUSK_BOAR, 2, 3, 2), (TIGER2, 2, 3, 3)];
    all_the_same(vec![(small2((8, 4, 20), &[ONYX_BEAR_SEAL, SIPHON_ENERGY], &board), SECOND)]);
}
/// Phalanxar goes only one tile until it is silenced, but it can fly.
#[test]
fn a_slow_unit_is_the_same() {
    const PHALANXAR: u32 = 464;
    const ASTRAL_PHASING: u32 = 20577;
    let board = [(PHALANXAR, 1, 2, 2), (PHALANXAR, 2, 5, 2)];
    all_the_same(vec![(small2((8, 4, 20), &[SIPHON_ENERGY, ASTRAL_PHASING], &board), SECOND)]);
}
/// Damage to the other General for each minion that it damages, and healing for its own as high as its damage, also when striking
/// back.
#[test]
fn what_comes_of_damage_done_is_the_same() {
    const SPECTRAL_REVENANT: u32 = 377;
    const SUN_SEER: u32 = 11176;
    const TUSK_BOAR: u32 = 175;
    let revenants = [(SPECTRAL_REVENANT, 1, 2, 2), (SPECTRAL_REVENANT, 2, 3, 2), (TUSK_BOAR, 1, 2, 3), (TUSK_BOAR, 2, 3, 3)];
    let seers = [(SUN_SEER, 1, 2, 2), (SUN_SEER, 2, 3, 2), (TUSK_BOAR, 1, 2, 3), (TUSK_BOAR, 2, 3, 3)];
    let mut healthy = small2((8, 4, 20), &[], &[(SUN_SEER, 1, 2, 2), (SPECTRAL_REVENANT, 2, 3, 2)]);
    healthy.position.players[0].health = healthy.position.players[0].max_health;
    let mut unhurt = small2((8, 4, 20), &[SIPHON_ENERGY], &seers);
    for player in &mut unhurt.position.players {
        player.health = player.max_health;
    }
    all_the_same(vec![
        (small2((8, 4, 20), &[SPECTRAL_REVENANT, SIPHON_ENERGY], &revenants), SECOND),
        (small2((8, 4, 20), &[SIPHON_ENERGY], &seers), SECOND),
        (small2((8, 4, 10), &[SIPHON_ENERGY], &[(SUN_SEER, 2, 3, 2), (TUSK_BOAR, 1, 2, 3)]), SECOND),
        // Never more than they had.
        (unhurt, SECOND),
        // Healed before the answer hurts our General, which that is too late for.
        (healthy, SECOND),
    ]);
}
/// Arclyte Regalia on the enemy General absorbs damage, and Sun Seer heals only by what is left of it.
#[test]
fn healing_by_damage_that_is_absorbed_is_refused() {
    const SUN_SEER: u32 = 11176;
    const ARCLYTE_REGALIA: u32 = 30103;
    let with = |player: u8| {
        let mut puzzle = small2((5, 2, 20), &[], &[(SUN_SEER, player, 4, 2)]);
        puzzle.position.players[1].artifacts = serde_json::from_value(json!([{"id": ARCLYTE_REGALIA, "durability": 3}])).unwrap();
        puzzle
    };
    assert!(is_untried(&with(1), SECOND));
    assert!(!is_untried(&with(2), SECOND));
}
/// Silence doesn't take away what Assassination Protocol gives, unlike the same limit of Fusion Banshee.
#[test]
fn a_limit_on_attacks_that_stays_is_refused() {
    const ASSASSINATION_PROTOCOL: u32 = 20323;
    let (engine, start) = set_up(&small((8, 4, 20), &[ASSASSINATION_PROTOCOL], &[(14, 1, 2, 2)]), FIRST);
    assert!(Position::read(&engine, &start).is_err());
    let at = duelyst_kernel::types::Position { x: 2, y: 2 };
    let after = results(&engine, &start, &Command::Play { hand: 0, at });
    let why = Position::read(&engine, &after[0]).err().unwrap_or_default();
    assert!(why.contains("ModifierCannotAttackGeneral"), "{why}");
}
/// A minion of Duelyst II without abilities.
const PLAIN: u32 = 575;
/// An enemy General that wears this artifact, which breaks at the second hit.
fn with_theirs(mut puzzle: Puzzle, artifact: u32) -> Puzzle {
    puzzle.position.players[1].artifacts = serde_json::from_value(json!([{"id": artifact, "durability": 2}])).unwrap();
    puzzle
}
/// What only waits for a card to be replaced does nothing in any line of the model, which says that it leaves those out.
#[test]
fn what_waits_for_a_replace_is_the_same() {
    const MINDWARPER: u32 = 11229;
    const AETHERMASTER: u32 = 11257;
    const WHITE_WIDOW: u32 = 11275;
    const WINGS_OF_PARADISE: u32 = 11276;
    const DREAMGAZER: u32 = 11278;
    const DEZARK: u32 = 11290;
    const AUGURY: u32 = 20527;
    let board = [(WINGS_OF_PARADISE, 1, 2, 2), (MINDWARPER, 1, 1, 3), (WHITE_WIDOW, 2, 3, 2), (AETHERMASTER, 2, 3, 3)];
    let hand = [AETHERMASTER, AUGURY, DREAMGAZER, DEZARK, WHITE_WIDOW];
    same_as_the_engine(&with_deck(small2((4, 2, 20), &hand, &board), &[DREAMGAZER, WINGS_OF_PARADISE]), SECOND);
    let could_replace = |hand: &[u32], deck: &[u32], theirs: &[u32]| {
        let mut puzzle = with_deck(small2((7, 2, 20), hand, &[]), deck);
        puzzle.position.players[1].deck = theirs.to_vec();
        let (mut engine, start) = set_up(&puzzle, SECOND);
        engine.context.rules.replaces_per_turn = 0;
        Position::read(&engine, &start).unwrap().could_replace
    };
    assert!(!could_replace(&[DEZARK], &[DEZARK], &[DEZARK]));
    assert!(could_replace(&[AETHERMASTER], &[DEZARK], &[]));
    assert!(could_replace(&[AUGURY], &[DEZARK], &[]));
    assert!(could_replace(&[AETHERMASTER, MINDWARPER], &[], &[DEZARK]));
    assert!(!could_replace(&[AETHERMASTER], &[], &[]));
    // Both decks are empty, but a card can come to the enemy's.
    const STAFF_OF_YKIR: u32 = 30107;
    const DOUBLE_AGENT: u32 = 11298;
    let mindwarper = small2((7, 2, 20), &[], &[(MINDWARPER, 1, 2, 2)]);
    let agent = small2((7, 2, 20), &[], &[(MINDWARPER, 1, 2, 2), (DOUBLE_AGENT, 1, 3, 2)]);
    for (puzzle, can) in [(mindwarper.clone(), false), (with_theirs(mindwarper, STAFF_OF_YKIR), true), (agent, true)] {
        let (engine, start) = set_up(&puzzle, SECOND);
        assert_eq!(Position::read(&engine, &start).unwrap().could_replace, can);
    }
}
/// Crystals only bring mana from the next turn on, and what makes the enemy's cards dearer is nothing to us. If ours are, it is refused.
#[test]
fn what_only_matters_in_the_next_turn_is_the_same() {
    const FYLGJA: u32 = 597;
    const MALICIOUS_WISP: u32 = 270312;
    const ARCHON_SPELLBINDER: u32 = 11208;
    const CROSSBONES: u32 = 11218;
    const HEX_CHARM: u32 = 30124;
    const GODHAMMER: u32 = 30127;
    let board = [(CROSSBONES, 1, 2, 2), (MALICIOUS_WISP, 1, 2, 3), (MALICIOUS_WISP, 2, 3, 2), (PLAIN, 2, 3, 3)];
    let mut dying = small2((4, 2, 20), &[CROSSBONES, MALICIOUS_WISP, FYLGJA, HEX_CHARM], &board);
    // With less mana than there can be.
    dying.position.players[0].mana = 7;
    same_as_the_engine(&dying, SECOND);
    let archon = small2((4, 2, 20), &[ARCHON_SPELLBINDER, GODHAMMER, 20527], &[(ARCHON_SPELLBINDER, 1, 2, 2), (PLAIN, 2, 3, 2)]);
    same_as_the_engine(&archon, SECOND);
    assert!(is_untried(&small2((7, 2, 20), &[], &[(ARCHON_SPELLBINDER, 2, 5, 2)]), SECOND));
    assert!(is_untried(&small2((7, 2, 20), &[], &[(CROSSBONES, 2, 5, 2)]), SECOND));
    let (engine, start) = set_up(&with_theirs(small2((7, 2, 20), &[], &[]), HEX_CHARM), SECOND);
    assert!(Position::read(&engine, &start).is_err());
}
/// Mask of Shadows also counts when the enemy General strikes back at someone right in front of it, and Skywind Glaives for its
/// neighbours, until the artifact breaks.
#[test]
fn artifacts_of_the_enemy_that_count_as_it_strikes_back_are_the_same() {
    const SKYWIND_GLAIVES: u32 = 30101;
    const MASK_OF_SHADOWS: u32 = 30104;
    const WILDFIRE_ANKH: u32 = 30108;
    const HEXBLADE: u32 = 30109;
    let fighters = [(11276, 1, 5, 2), (PLAIN, 1, 5, 3), (PLAIN, 2, 4, 3), (PLAIN, 2, 3, 2)];
    for artifact in [SKYWIND_GLAIVES, MASK_OF_SHADOWS, WILDFIRE_ANKH] {
        same_as_the_engine(&with_theirs(small2((4, 2, 20), &[], &fighters), artifact), SECOND);
    }
    // One hit by the other of them breaks it, before the General strikes back at the one in front.
    let mut breaks = with_theirs(small2((4, 2, 20), &[], &fighters[..2]), MASK_OF_SHADOWS);
    breaks.position.players[1].artifacts[0].durability = Some(1);
    same_as_the_engine(&breaks, SECOND);
    // Whoever is silenced keeps what the artifact gives it.
    const SUNSTONE_TEMPLAR: u32 = 10;
    const INDOMITABLE_WILL: u32 = 30001;
    let silencing = small((4, 2, 20), &[], &[(SUNSTONE_TEMPLAR, 1, 5, 3), (SUNSTONE_TEMPLAR, 1, 3, 4), (14, 2, 4, 3), (14, 2, 3, 2)]);
    same_as_the_engine(&with_theirs(silencing, INDOMITABLE_WILL), FIRST);
    // A Blast that hits several, who all strike back.
    let mut blast = small2((4, 2, 20), &[WILDFIRE_ANKH], &[(PLAIN, 2, 3, 2), (PLAIN, 2, 4, 3)]);
    blast.position.players[0].at = serde_json::from_value(json!({"x": 5, "y": 2})).unwrap();
    for artifact in [SKYWIND_GLAIVES, MASK_OF_SHADOWS] {
        same_as_the_engine(&with_theirs(blast.clone(), artifact), SECOND);
    }
    let mut hexblade = with_theirs(small2((4, 2, 20), &[], &[(PLAIN, 2, 4, 3)]), SKYWIND_GLAIVES);
    assert!(!is_untried(&hexblade, SECOND));
    hexblade.position.players[0].hand = vec![HEXBLADE];
    assert!(is_untried(&hexblade, SECOND));
    const POISON_HEXBLADE: u32 = 30011;
    let poison = with_theirs(small((4, 2, 20), &[POISON_HEXBLADE], &[(14, 2, 4, 3)]), INDOMITABLE_WILL);
    assert!(is_untried(&poison, FIRST));
}
/// Who watches the other player's summons, or those of weak minions and of Opening Gambits.
#[test]
fn more_who_watch_for_new_minions_are_the_same() {
    const AUROARA: u32 = 82;
    const CRIMSON_OCULUS: u32 = 11196;
    const VENOM_TOTH: u32 = 11225;
    const ARAKI_HEADHUNTER: u32 = 11273;
    const BLOODTEAR_ALCHEMIST: u32 = 11217;
    const SILVERGUARD_SQUIRE: u32 = 61; // attack 1
    const FOX_RAVAGER: u32 = 586; // attack 3
    const FYLGJA: u32 = 597; // an Opening Gambit
    let hand = [SILVERGUARD_SQUIRE, FOX_RAVAGER, BLOODTEAR_ALCHEMIST, FYLGJA];
    let ours = [(AUROARA, 1, 2, 2), (ARAKI_HEADHUNTER, 1, 2, 3)];
    same_as_the_engine(&small2((8, 2, 20), &hand, &ours), SECOND);
    // With one health left they die of what a new minion does.
    let mut theirs = small2((8, 2, 20), &hand, &[(CRIMSON_OCULUS, 2, 3, 2), (VENOM_TOTH, 2, 2, 3), (PLAIN, 1, 2, 2)]);
    same_as_the_engine(&theirs, SECOND);
    theirs.position.players[0].hand = vec![VENOM_TOTH, CRIMSON_OCULUS, AUROARA, ARAKI_HEADHUNTER];
    theirs.position.players[0].health = Some(2);
    same_as_the_engine(&theirs, SECOND);
    // Silenced or hurt by the new minion itself.
    const LIGHTBENDER: u32 = 11181;
    const FROSTBONE_NAGA: u32 = 11207;
    let board = [(CRIMSON_OCULUS, 2, 3, 2), (VENOM_TOTH, 2, 2, 3), (CRIMSON_OCULUS, 1, 1, 3), (PLAIN, 1, 2, 2)];
    same_as_the_engine(&small2((8, 2, 20), &[LIGHTBENDER, FROSTBONE_NAGA, BLOODTEAR_ALCHEMIST], &board), SECOND);
    // It kills their General first, or not quite, and then ours dies.
    for health in [2, 3] {
        let mut last = small2((3, 3, health), &[FROSTBONE_NAGA, BLOODTEAR_ALCHEMIST], &[(VENOM_TOTH, 2, 6, 2), (VENOM_TOTH, 2, 6, 3)]);
        (last.position.players[0].at.x, last.position.players[0].at.y) = (3, 1);
        for ours in [2, 4] {
            last.position.players[0].health = Some(ours);
            same_as_the_engine(&last, SECOND);
        }
    }
    // Each of them costs an artifact of ours one hit.
    let mut worn = small2((8, 2, 20), &[SILVERGUARD_SQUIRE, FOX_RAVAGER], &[(VENOM_TOTH, 2, 3, 2), (VENOM_TOTH, 2, 2, 3)]);
    worn.position.players[0].artifacts = serde_json::from_value(json!([{"id": 30101, "durability": 3}])).unwrap();
    same_as_the_engine(&worn, SECOND);
    const BLOODMOON_PRIESTESS: u32 = 367;
    assert!(is_untried(&small2((8, 2, 20), &[], &[(VENOM_TOTH, 1, 3, 2), (BLOODMOON_PRIESTESS, 2, 2, 3)]), SECOND));
    // A unit that damage brings.
    const VENOM_TOTH_FIRST: u32 = 10960;
    const NIGHTFALL_MECHANYST: u32 = 218;
    assert!(is_untried(&small((8, 2, 20), &[NIGHTFALL_MECHANYST], &[(VENOM_TOTH_FIRST, 2, 3, 2)]), FIRST));
    assert!(is_untried(&small((8, 2, 20), &[HORN_OF_THE_FORSAKEN], &[(VENOM_TOTH_FIRST, 2, 3, 2)]), FIRST));
    const FLASH_REINCARNATION: u32 = 20112;
    same_as_the_engine(&small((8, 2, 20), &[FLASH_REINCARNATION, 11022], &[(VENOM_TOTH_FIRST, 2, 3, 2)]), FIRST);
}
/// Attack for each time that their General is hurt, by a blow or by what a new minion brings, or that they are hurt themselves.
#[test]
fn who_watches_for_damage_is_the_same() {
    const RANCOUR: u32 = 487;
    const THORN_NEEDLER: u32 = 11197;
    const SWORN_AVENGER: u32 = 11219;
    const VENOM_TOTH: u32 = 11225;
    const PHOENIX_FIRE: u32 = 20423;
    const WILDFIRE_ANKH: u32 = 30108;
    const HEXBLADE: u32 = 30109;
    let ours = [(RANCOUR, 1, 2, 2), (SWORN_AVENGER, 1, 1, 3), (THORN_NEEDLER, 1, 2, 3), (VENOM_TOTH, 2, 3, 2)];
    same_as_the_engine(&small2((8, 2, 20), &[SWORN_AVENGER, PHOENIX_FIRE], &ours), SECOND);
    let theirs = [(RANCOUR, 2, 3, 2), (SWORN_AVENGER, 2, 4, 3), (THORN_NEEDLER, 2, 3, 3), (PLAIN, 1, 2, 2), (PLAIN, 1, 2, 3)];
    same_as_the_engine(&small2((4, 2, 20), &[PHOENIX_FIRE], &theirs), SECOND);
    // Blast hits the General and them at once, and each of them strikes our General by itself.
    let mut line = small2(
        (4, 2, 20),
        &[],
        &[(RANCOUR, 2, 3, 2), (SWORN_AVENGER, 2, 5, 2), (THORN_NEEDLER, 2, 2, 2), (RANCOUR, 1, 1, 1), (SWORN_AVENGER, 1, 1, 3)],
    );
    line.position.players[0].artifacts = serde_json::from_value(json!([{"id": WILDFIRE_ANKH, "durability": 3}])).unwrap();
    same_as_the_engine(&line, SECOND);
    assert!(is_untried(&small2((8, 2, 20), &[HEXBLADE], &[(THORN_NEEDLER, 2, 3, 2)]), SECOND));
    // Silenced first.
    const LIGHTBENDER: u32 = 11181;
    let board = [(RANCOUR, 2, 3, 2), (THORN_NEEDLER, 2, 2, 3), (RANCOUR, 1, 1, 1), (PLAIN, 1, 2, 2)];
    same_as_the_engine(&small2((4, 2, 20), &[LIGHTBENDER], &board), SECOND);
    // A blow that is far more than their General can take is still a win.
    let mut huge = small2((8, 2, 20), &[], &[(RANCOUR, 2, 3, 2), (PLAIN, 1, 7, 2)]);
    huge.position.board[1].buffs = serde_json::from_value(json!({"atk": 400})).unwrap();
    same_as_the_engine(&huge, SECOND);
}
/// Attack for those next to it, or for walls anywhere on its side, also silenced ones.
#[test]
fn attack_for_others_on_its_side_is_the_same() {
    const ROGUE_WARDEN: u32 = 11198;
    const BOREAN_BEAR: u32 = 578;
    const FRIGID_SPINES: u32 = 590;
    const ICE_BARRIER: u32 = 591;
    const LIGHTBENDER: u32 = 11181;
    const WILDFIRE_ANKH: u32 = 30108;
    std::thread::scope(|scope| {
        for (theirs, hand, board) in [
            ((8, 2, 20), vec![PLAIN], vec![(ROGUE_WARDEN, 1, 2, 2), (PLAIN, 1, 3, 3), (PLAIN, 2, 4, 2)]),
            // Those next to it can die, or it can be silenced.
            ((8, 2, 20), vec![LIGHTBENDER], vec![(ROGUE_WARDEN, 2, 3, 2), (PLAIN, 2, 4, 2), (FRIGID_SPINES, 2, 3, 1), (PLAIN, 1, 2, 2)]),
            ((8, 2, 20), vec![LIGHTBENDER], vec![(BOREAN_BEAR, 1, 2, 2), (ICE_BARRIER, 1, 5, 4), (FRIGID_SPINES, 1, 2, 3), (PLAIN, 2, 3, 2)]),
            ((8, 2, 20), vec![], vec![(BOREAN_BEAR, 2, 3, 2), (FRIGID_SPINES, 2, 3, 3), (ICE_BARRIER, 2, 7, 4), (PLAIN, 1, 2, 2), (PLAIN, 1, 2, 3)]),
        ] {
            scope.spawn(move || same_as_the_engine(&small2(theirs, &hand, &board), SECOND));
        }
        // They die of the same blow that it strikes back for.
        let mut line = small2((8, 2, 20), &[], &[(ROGUE_WARDEN, 2, 3, 2), (FRIGID_SPINES, 2, 4, 2), (BOREAN_BEAR, 2, 5, 2), (PLAIN, 1, 1, 1)]);
        line.position.players[0].artifacts = serde_json::from_value(json!([{"id": WILDFIRE_ANKH, "durability": 3}])).unwrap();
        line.position.board[1].health = Some(1);
        scope.spawn(move || same_as_the_engine(&line, SECOND));
    });
}
/// Purgatos heals its General by attacking, before anyone strikes back, and hurts the other General by striking back.
#[test]
fn healing_by_an_attack_and_damage_by_striking_back_are_the_same() {
    const PURGATOS: u32 = 11255;
    const LIGHTBENDER: u32 = 11181;
    std::thread::scope(|scope| {
        for (health, theirs) in [(1, (8, 2, 20)), (3, (4, 2, 3)), (24, (4, 2, 20)), (5, (4, 2, 20))] {
            scope.spawn(move || {
                let board = [(PURGATOS, 1, 2, 3), (PURGATOS, 2, 2, 2), (PLAIN, 1, 1, 1), (PLAIN, 2, 3, 3)];
                let mut puzzle = small2(theirs, &[LIGHTBENDER], &board);
                puzzle.position.players[0].health = Some(health);
                same_as_the_engine(&puzzle, SECOND);
            });
        }
        // The blow that it strikes back for kills it.
        let mut dying = small2((8, 2, 20), &[], &[(PURGATOS, 2, 2, 2), (PLAIN, 1, 2, 3)]);
        dying.position.board[0].health = Some(1);
        dying.position.players[0].health = Some(4);
        scope.spawn(move || same_as_the_engine(&dying, SECOND));
    });
    const SUNSTONE_BRACERS: u32 = 30102;
    assert!(is_untried(&small2((8, 2, 20), &[SUNSTONE_BRACERS], &[(PURGATOS, 2, 3, 2)]), SECOND));
}
/// Abilities that only do something if something else happens. That is refused, and without it they do nothing.
#[test]
fn what_waits_for_something_else_is_the_same() {
    const KHANUUM_KA: u32 = 260;
    const IRON_DERVISH: u32 = 225;
    const UMBRAL_STALKER: u32 = 188;
    const JUXTAPOSITION: u32 = 20434;
    const MASK_OF_DOMINION: u32 = 30136;
    const DEATHBLIGHTER: u32 = 11244;
    const SUNDROP_ELIXIR: u32 = 20404;
    const HEALING_MYSTIC: u32 = 11245;
    const DISCIPLE_OF_YGGDRA: u32 = 602;
    const YGGDRAS_VORACITY: u32 = 603;
    const FLASH_FREEZE: u32 = 20495;
    const ICE_BARRIER: u32 = 591;
    const CARRION_COLLECTOR: u32 = 270310;
    const ELDERCHAIN_CULTIST: u32 = 384;
    const LANTERN_FOX: u32 = 176;
    const THIEF_OF_MOMENTS: u32 = 179;
    const PHOENIX_FIRE: u32 = 20423;
    let theirs = (8, 2, 20);
    std::thread::scope(|scope| {
        for (hand, board) in [
            (vec![UMBRAL_STALKER, KHANUUM_KA], vec![(UMBRAL_STALKER, 1, 2, 2), (UMBRAL_STALKER, 2, 3, 2), (PLAIN, 1, 2, 3)]),
            (vec![CARRION_COLLECTOR, PHOENIX_FIRE], vec![(KHANUUM_KA, 1, 2, 2), (KHANUUM_KA, 2, 3, 2)]),
            (
                vec![PHOENIX_FIRE, PLAIN],
                vec![(CARRION_COLLECTOR, 1, 2, 2), (ELDERCHAIN_CULTIST, 1, 2, 3), (LANTERN_FOX, 2, 3, 2), (THIEF_OF_MOMENTS, 2, 3, 3)],
            ),
            (vec![DISCIPLE_OF_YGGDRA], vec![(YGGDRAS_VORACITY, 1, 2, 2), (DEATHBLIGHTER, 2, 3, 2), (DISCIPLE_OF_YGGDRA, 2, 2, 3)]),
        ] {
            scope.spawn(move || same_as_the_engine(&small2(theirs, &hand, &board), SECOND));
        }
    });
    for (hand, board) in [
        (vec![IRON_DERVISH], vec![(KHANUUM_KA, 1, 2, 2)]),
        (vec![], vec![(KHANUUM_KA, 2, 3, 2), (KHANUUM_KA, 2, 5, 2)]),
        (vec![JUXTAPOSITION], vec![(UMBRAL_STALKER, 2, 3, 2), (PLAIN, 1, 2, 2)]),
        // It follows our General from behind.
        (vec![MASK_OF_DOMINION], vec![(UMBRAL_STALKER, 2, 0, 2), (PLAIN, 1, 1, 1)]),
        (vec![SUNDROP_ELIXIR], vec![(DEATHBLIGHTER, 2, 3, 2)]),
        (vec![HEALING_MYSTIC], vec![(DEATHBLIGHTER, 1, 3, 2)]),
        (vec![FLASH_FREEZE], vec![(YGGDRAS_VORACITY, 1, 2, 2)]),
        (vec![], vec![(DISCIPLE_OF_YGGDRA, 2, 3, 2), (ICE_BARRIER, 1, 2, 2)]),
        (vec![CARRION_COLLECTOR], vec![(CARRION_COLLECTOR, 1, 2, 2)]),
        (vec![CARRION_COLLECTOR, CARRION_COLLECTOR], vec![]),
        (vec![KHANUUM_KA], vec![(ELDERCHAIN_CULTIST, 1, 2, 2)]),
    ] {
        assert!(is_untried(&small2(theirs, &hand, &board), SECOND), "{hand:?} {board:?}");
    }
}
/// The same for healing, for new minions, for spells and for artifacts, and for what the enemy only does in its own turn.
#[test]
fn what_waits_for_more_is_the_same() {
    const SUNFORGE_LANCER: u32 = 270307;
    const SUN_SISTER_STEROPE: u32 = 270201;
    const AVATAR_OF_THE_ZENITH: u32 = 81;
    const WIND_SISTER_MAIA: u32 = 270206;
    const GRAILMASTER: u32 = 11266;
    const MIRKBLOOD_DEVOURER: u32 = 11212;
    const VOICE_OF_THE_WIND: u32 = 581;
    const GLACIAL_ELEMENTAL: u32 = 585;
    const SILVER: u32 = 350001;
    const PRISMATIC_ILLUSIONIST: u32 = 11178;
    const ECHO_MAGE: u32 = 78;
    const PSIONIC_RESONATOR: u32 = 11296;
    const KOMODO_SCAVENGER: u32 = 11167;
    const STORM_ARATHA: u32 = 11201;
    const SLEET_DASHER: u32 = 601;
    const FLUTTERCRANE: u32 = 186;
    const ONYX_JAGUAR: u32 = 187;
    const RIBBON_DANCER: u32 = 200;
    const SKYCARRIER: u32 = 485;
    const SUNSTONE_TEMPLAR: u32 = 63;
    const RHYTHMWEAVER: u32 = 184;
    const ZEN_RUI: u32 = 11258;
    const BOREAN_BEAR: u32 = 578; // of the tribe that Glacial Elemental waits for
    const HEALING_MYSTIC: u32 = 11245;
    const PHOENIX_FIRE: u32 = 20423;
    const SUNSTONE_BRACERS: u32 = 30102;
    const JUXTAPOSITION: u32 = 20434;
    const MASK_OF_DOMINION: u32 = 30136;
    let theirs = (8, 2, 20);
    let untried = |hand: &[u32], board: &[(u32, u8, i32, i32)]| is_untried(&small2(theirs, hand, board), SECOND);
    std::thread::scope(|scope| {
        for (hand, board) in [
            // Our cards are nothing to those of the enemy.
            (
                vec![PHOENIX_FIRE, PLAIN],
                vec![(GRAILMASTER, 2, 3, 2), (PRISMATIC_ILLUSIONIST, 2, 3, 3), (WIND_SISTER_MAIA, 2, 2, 3), (PLAIN, 1, 2, 2)],
            ),
            (vec![SUNSTONE_BRACERS, PLAIN], vec![(KOMODO_SCAVENGER, 2, 3, 2), (MIRKBLOOD_DEVOURER, 2, 2, 3), (ECHO_MAGE, 1, 1, 1)]),
            // In our turn it matters neither how those attack nor that they kill, are hurt or see a card played.
            (vec![PLAIN], vec![(SLEET_DASHER, 2, 2, 3), (STORM_ARATHA, 2, 3, 2), (RHYTHMWEAVER, 2, 1, 3), (PLAIN, 1, 2, 2)]),
            (vec![PLAIN, PHOENIX_FIRE], vec![(FLUTTERCRANE, 2, 2, 3), (RIBBON_DANCER, 2, 3, 2), (SKYCARRIER, 2, 2, 1), (ONYX_JAGUAR, 2, 0, 1)]),
            // It has seen who was there before, and doesn't see itself.
            (vec![GRAILMASTER], vec![(PLAIN, 1, 2, 2), (PLAIN, 2, 3, 2), (SUNSTONE_TEMPLAR, 2, 2, 3)]),
            (vec![PLAIN, SILVER], vec![(GLACIAL_ELEMENTAL, 1, 2, 2), (BOREAN_BEAR, 1, 2, 3), (SUNFORGE_LANCER, 2, 3, 2)]),
        ] {
            scope.spawn(move || same_as_the_engine(&small2(theirs, &hand, &board), SECOND));
        }
    });
    for waits in [SUNFORGE_LANCER, SUN_SISTER_STEROPE, AVATAR_OF_THE_ZENITH] {
        assert!(untried(&[HEALING_MYSTIC], &[(waits, 1, 2, 2)]) && untried(&[HEALING_MYSTIC], &[(waits, 2, 3, 2)]), "{waits}");
    }
    for waits in [WIND_SISTER_MAIA, GRAILMASTER, MIRKBLOOD_DEVOURER, VOICE_OF_THE_WIND] {
        assert!(untried(&[PLAIN], &[(waits, 1, 2, 2)]) && untried(&[PLAIN, waits], &[]), "{waits}");
    }
    // This is known, but not if the enemy stuns whoever hurts it.
    const ICE_BARRIER: u32 = 591;
    let elemental = |enemy: u32| small2(theirs, &[BOREAN_BEAR], &[(GLACIAL_ELEMENTAL, 1, 2, 2), (enemy, 2, 3, 2), (PLAIN, 2, 6, 1)]);
    same_as_the_engine(&elemental(PLAIN), SECOND);
    assert!(is_untried(&elemental(ICE_BARRIER), SECOND));
    assert!(untried(&[], &[(SILVER, 2, 2, 2), (SILVER, 2, 4, 2)]));
    for waits in [PRISMATIC_ILLUSIONIST, ECHO_MAGE, PSIONIC_RESONATOR] {
        assert!(untried(&[PHOENIX_FIRE], &[(waits, 1, 2, 2)]) && untried(&[PHOENIX_FIRE, waits], &[]), "{waits}");
    }
    assert!(untried(&[SUNSTONE_BRACERS], &[(KOMODO_SCAVENGER, 1, 2, 2)]));
    // This one comes back into the deck when it breaks.
    const STAFF_OF_YKIR: u32 = 30107;
    let mut worn = small2(theirs, &[], &[(KOMODO_SCAVENGER, 1, 2, 2)]);
    worn.position.players[0].artifacts = serde_json::from_value(json!([{"id": STAFF_OF_YKIR, "durability": 1}])).unwrap();
    assert!(is_untried(&worn, SECOND));
    assert!(untried(&[], &[(SUNSTONE_TEMPLAR, 1, 2, 2)]));
    // What theirs do is nothing to us, unless they become ours.
    for waits in [STORM_ARATHA, SLEET_DASHER, FLUTTERCRANE, ONYX_JAGUAR, RIBBON_DANCER, RHYTHMWEAVER] {
        assert!(untried(&[ZEN_RUI], &[(waits, 2, 2, 2)]), "{waits}");
    }
    for waits in [FLUTTERCRANE, ONYX_JAGUAR] {
        assert!(untried(&[JUXTAPOSITION], &[(waits, 2, 3, 2)]) && untried(&[MASK_OF_DOMINION], &[(waits, 2, 3, 2)]), "{waits}");
    }
}
/// What Zen'Rui brings back has 2 attack for good, which Divine Bond doesn't change. The model let it follow its health.
#[test]
fn attack_that_is_replaced_and_follows_health_is_refused() {
    const DIVINE_BOND: u32 = 20416;
    const ZEN_RUI: u32 = 11258;
    let puzzle = small2((8, 0, 20), &[ZEN_RUI, DIVINE_BOND], &[(PLAIN, 1, 2, 2), (PLAIN, 2, 3, 2)]);
    assert!(is_untried(&puzzle, SECOND));
    // Afterwards too, when Zen'Rui isn't in hand any more. If it has taken nobody, there is nothing to refuse.
    let (engine, start) = set_up(&puzzle, SECOND);
    let (mut taken, mut not_taken) = (0, 0);
    for (order, states) in orders(&engine, &start, false).unwrap() {
        let Order::Play(ZEN_RUI, tiles) = order else { continue };
        let read = Position::read(&engine, &states[0]);
        if tiles.len() > 1 {
            assert!(read.is_err_and(|why| why.starts_with(UNTRIED)), "{tiles:?}");
            taken += 1;
        } else {
            assert!(read.is_ok(), "{tiles:?}");
            not_taken += 1;
        }
    }
    assert!(taken > 0 && not_taken > 0);
    // What a unit got for its company before is gone as well.
    const BOREAN_BEAR: u32 = 578;
    const BLAZING_SPINES: u32 = 20493;
    let puzzle = |hand: &[u32]| small2((8, 0, 20), hand, &[(BOREAN_BEAR, 2, 3, 2)]);
    assert!(is_untried(&puzzle(&[ZEN_RUI, BLAZING_SPINES]), SECOND));
    let (engine, start) = set_up(&puzzle(&[ZEN_RUI]), SECOND);
    let brings_back = |order: &Order| matches!(order, Order::Play(ZEN_RUI, tiles) if tiles.len() > 1);
    let after = orders(&engine, &start, false).unwrap().into_iter().find(|(order, _)| brings_back(order)).unwrap().1;
    assert!(Position::read(&engine, &after[0]).is_err_and(|why| why.starts_with(UNTRIED)));
}
/// What some units do when they die, are hurt or strike isn't followed. The model says so and stops there, but a blow that ends the
/// game by itself still counts, and what comes before is the same.
#[test]
fn what_is_not_followed_ends_the_line() {
    const VORPAL_REAVER: u32 = 371;
    const WIND_SHRIKE: u32 = 265;
    const SARLAC: u32 = 11210;
    const AZURE_HORN_SHAMAN: u32 = 11215;
    const DIOLTAS: u32 = 11240;
    const MANA_ARTIFICER: u32 = 11287;
    const CHAOS_ELEMENTAL: u32 = 11227;
    const KHYMERA: u32 = 11269;
    const DECAPOTHEOSIS: u32 = 11294;
    const VERDKIN: u32 = 11311;
    const TEMPTING_MANTELLA: u32 = 11314;
    const RED_SYNJA: u32 = 11221;
    const OROPSISAUR: u32 = 486;
    const SILVERTONGUE_CORSAIR: u32 = 11161;
    const SYVREL: u32 = 11238;
    const DARKSPINE_ELEMENTAL: u32 = 373;
    const HANK_HART: u32 = 11253;
    const KUJATA: u32 = 467;
    const PHOENIX_FIRE: u32 = 20423;
    const CHROMATIC_COLD: u32 = 20494; // silences
    const SIPHON_ENERGY: u32 = 20440;
    let theirs = (8, 2, 20);
    let read = |puzzle: &Puzzle| {
        let (engine, start) = set_up(puzzle, SECOND);
        Position::read(&engine, &start)
    };
    let boards = [
        [(VORPAL_REAVER, 2, 3, 2), (CHAOS_ELEMENTAL, 2, 2, 3), (PLAIN, 1, 2, 2)],
        [(WIND_SHRIKE, 2, 3, 2), (KHYMERA, 1, 2, 2), (PLAIN, 2, 3, 3)],
        [(SARLAC, 2, 3, 2), (VERDKIN, 2, 2, 3), (PLAIN, 1, 2, 2)],
        [(AZURE_HORN_SHAMAN, 2, 3, 2), (TEMPTING_MANTELLA, 1, 2, 2), (PLAIN, 2, 3, 3)],
        [(DIOLTAS, 1, 2, 2), (DECAPOTHEOSIS, 2, 3, 2), (PLAIN, 2, 3, 3)],
        [(MANA_ARTIFICER, 1, 2, 2), (OROPSISAUR, 2, 3, 2), (PLAIN, 2, 3, 3)],
        [(RED_SYNJA, 2, 3, 2), (SILVERTONGUE_CORSAIR, 1, 2, 2), (PLAIN, 2, 3, 3)],
        [(SYVREL, 1, 2, 2), (DARKSPINE_ELEMENTAL, 2, 3, 2), (PLAIN, 2, 2, 3)],
        [(HANK_HART, 1, 2, 2), (RED_SYNJA, 1, 2, 3), (PLAIN, 2, 3, 2)],
        [(KUJATA, 1, 2, 2), (OROPSISAUR, 1, 1, 3), (PLAIN, 2, 3, 2)],
        [(HANK_HART, 2, 2, 2), (HANK_HART, 2, 2, 3), (PLAIN, 1, 1, 3)],
    ];
    std::thread::scope(|scope| {
        for (n, board) in boards.iter().enumerate() {
            let hand = if board[0].0 == KUJATA { [VERDKIN, CHAOS_ELEMENTAL] } else { [PHOENIX_FIRE, CHROMATIC_COLD] };
            let mut puzzle = small2(theirs, &hand, board);
            // It heals itself by striking back.
            puzzle.position.board.iter_mut().filter(|unit| unit.id == HANK_HART && unit.player == Some(2)).for_each(|unit| unit.health = Some(3));
            assert!(read(&puzzle).unwrap().loses_track(), "{n}");
            scope.spawn(move || same_until_unknown(&puzzle, SECOND));
        }
    });
    if is_missing() {
        return;
    }
    // Only a unit's death makes room for our own. Afterwards nothing is won any more, unless it is silent.
    let blocked = |last: u32| {
        let walls = [(PLAIN, 2, 0, 1), (PLAIN, 2, 1, 0), (last, 2, 1, 1), (PLAIN, 1, 2, 1)];
        let mut puzzle = small2((0, 0, 1), &[], &walls);
        puzzle.position.board[2].health = Some(1);
        puzzle
    };
    let solved = (Status::Solved, true);
    assert_eq!(answer(&blocked(PLAIN), SECOND, 0, Luck::None), solved);
    // It jumps when it is hurt, but not once it is dead.
    assert_eq!(answer(&blocked(CHAOS_ELEMENTAL), SECOND, 0, Luck::None), solved);
    for baffling in [VORPAL_REAVER, SARLAC, DIOLTAS, KHYMERA] {
        assert_eq!(answer(&blocked(baffling), SECOND, 0, Luck::Chosen).0, Status::Impossible, "{baffling}");
    }
    let mut silent = blocked(VORPAL_REAVER);
    silent.position.board[2].health = Some(2);
    assert_eq!(answer(&silent, SECOND, 0, Luck::Chosen).0, Status::Impossible);
    silent.position.players[0].hand = vec![SIPHON_ENERGY];
    assert_eq!(answer(&silent, SECOND, 0, Luck::None), solved);
    // Syvrel pulls nobody by hitting a General, so there can be two of them.
    let mut twice = small2((8, 2, 1), &[], &[(SYVREL, 1, 2, 2), (SYVREL, 1, 2, 3)]);
    twice.position.players[1].health = Some(2);
    assert_eq!(answer(&twice, SECOND, 0, Luck::None), solved);
    // The last blow counts, whatever it sets off.
    for (striker, watcher) in [(SILVERTONGUE_CORSAIR, PLAIN), (HANK_HART, PLAIN), (DARKSPINE_ELEMENTAL, PLAIN), (PLAIN, RED_SYNJA)] {
        let last = small2((3, 2, 1), &[], &[(striker, 1, 2, 2), (watcher, 2, 3, 3)]);
        assert_eq!(answer(&last, SECOND, 0, Luck::None), solved, "{striker} {watcher}");
    }
    // Refused: what they do could change what else happens in the same step.
    const WAR_TALON: u32 = 11282;
    const VENOM_TOTH: u32 = 11225;
    const GRASP_OF_AGONY: u32 = 20469;
    const BOUNDLESS_COURAGE: u32 = 20498;
    const ZEN_RUI: u32 = 11258;
    let untried = |hand: &[u32], board: &[(u32, u8, i32, i32)]| is_untried(&small2(theirs, hand, board), SECOND);
    assert!(untried(&[], &[(VERDKIN, 1, 2, 2), (WAR_TALON, 2, 3, 2)]));
    assert!(untried(&[ZEN_RUI], &[(VORPAL_REAVER, 2, 3, 2)]) && untried(&[ZEN_RUI], &[(RED_SYNJA, 1, 3, 2), (PLAIN, 2, 4, 2)]));
    assert!(untried(&[], &[(VENOM_TOTH, 2, 3, 2), (DIOLTAS, 1, 2, 2)]));
    assert!(untried(&[GRASP_OF_AGONY], &[(DIOLTAS, 1, 2, 2)]));
    assert!(untried(&[BOUNDLESS_COURAGE], &[(CHAOS_ELEMENTAL, 1, 2, 2)]) && !untried(&[BOUNDLESS_COURAGE], &[(DIOLTAS, 1, 2, 2)]));
}
/// What ours do as they move, attack, kill or see a card, and shields, blows in return and the like on either side: the model stops
/// there too. Where that can hurt or heal a General, it doesn't even say who wins by the same step.
#[test]
fn what_can_change_who_wins_is_not_followed_either() {
    const PROJECT_OMEGA: u32 = 350000;
    const DREADFLAYER: u32 = 11199;
    const TAYGETE: u32 = 270205;
    const ECLIPSE: u32 = 11250;
    const KELAINO: u32 = 270204;
    const WOLFRAVEN: u32 = 577;
    const EMISSARY: u32 = 11312;
    const CHEW_E: u32 = 11284;
    const FLUTTERCRANE: u32 = 186;
    const FLAMEWREATH: u32 = 180;
    const WIND_RUNNER: u32 = 11263;
    const ONYX_JAGUAR: u32 = 187;
    const RIBBON_DANCER: u32 = 200;
    const SONGWEAVER: u32 = 11256;
    const THIEF_OF_MOMENTS: u32 = 179;
    const LANTERN_FOX: u32 = 176;
    const RHYTHMWEAVER: u32 = 184;
    const SLEET_DASHER: u32 = 601;
    const STORM_ARATHA: u32 = 11201;
    const HANK_HART: u32 = 11253;
    const SYVREL: u32 = 11238;
    const HEARTH_SISTER: u32 = 583; // changes places with a minion
    const PHOENIX_FIRE: u32 = 20423;
    const MASK_OF_DOMINION: u32 = 30136;
    const JUXTAPOSITION: u32 = 20434;
    const DAEMONIC_LURE: u32 = 20458;
    const FIREWHIRL: u32 = 20557;
    let theirs = (8, 2, 20);
    let boards = [
        (vec![PHOENIX_FIRE, PLAIN], vec![(PROJECT_OMEGA, 2, 3, 2), (TAYGETE, 1, 2, 2), (PLAIN, 2, 3, 3)]),
        (vec![PHOENIX_FIRE, DREADFLAYER], vec![(ECLIPSE, 2, 3, 2), (DREADFLAYER, 2, 2, 3), (PLAIN, 1, 2, 2)]),
        (vec![PHOENIX_FIRE, PLAIN], vec![(KELAINO, 2, 5, 2), (WOLFRAVEN, 2, 3, 2), (EMISSARY, 1, 2, 2)]),
        (vec![PHOENIX_FIRE, KELAINO], vec![(CHEW_E, 1, 2, 2), (PLAIN, 2, 3, 2), (KELAINO, 1, 1, 1)]),
        (vec![HEARTH_SISTER, MASK_OF_DOMINION], vec![(ONYX_JAGUAR, 1, 2, 2), (PLAIN, 1, 1, 1), (PLAIN, 2, 3, 3)]),
        (vec![JUXTAPOSITION, PLAIN], vec![(FLUTTERCRANE, 1, 2, 2), (FLAMEWREATH, 1, 1, 1), (PLAIN, 2, 3, 3)]),
        (vec![MASK_OF_DOMINION, HEARTH_SISTER], vec![(WIND_RUNNER, 1, 2, 2), (FLUTTERCRANE, 1, 1, 1), (PLAIN, 2, 3, 3)]),
        (vec![PHOENIX_FIRE, RIBBON_DANCER, SONGWEAVER], vec![(PLAIN, 1, 2, 2), (PLAIN, 2, 3, 3)]),
        (vec![PHOENIX_FIRE, THIEF_OF_MOMENTS], vec![(LANTERN_FOX, 1, 2, 2), (RHYTHMWEAVER, 1, 2, 3), (PLAIN, 2, 3, 2)]),
        (vec![PHOENIX_FIRE], vec![(SLEET_DASHER, 1, 2, 2), (STORM_ARATHA, 1, 2, 3), (PLAIN, 2, 3, 2), (PLAIN, 2, 3, 3)]),
    ];
    std::thread::scope(|scope| {
        for (hand, board) in &boards {
            scope.spawn(move || same_until_unknown(&small2(theirs, hand, board), SECOND));
        }
    });
    // It has what its victims had besides its own, so that both count from then on.
    let mut eats = small2(theirs, &[], &[(CHEW_E, 2, 3, 2), (HANK_HART, 1, 2, 2), (SYVREL, 1, 2, 3), (PLAIN, 1, 3, 3), (PLAIN, 1, 3, 1)]);
    (eats.position.board[1].health, eats.position.board[2].health) = (Some(1), Some(1));
    same_until_unknown(&eats, SECOND);
    // Healed at once, our General survives a blow that would have killed it.
    let mut healed = small2(theirs, &[], &[(KELAINO, 1, 0, 0), (KELAINO, 1, 0, 1), (PLAIN, 2, 2, 2)]);
    healed.position.players[0].health = Some(2);
    same_until_unknown(&healed, SECOND);
    if is_missing() {
        return;
    }
    let solved = (Status::Solved, true);
    let finds = |puzzle: &Puzzle| answer(puzzle, SECOND, 0, Luck::None);
    let is_lost = |puzzle: &Puzzle| answer(puzzle, SECOND, 0, Luck::Chosen).0 == Status::Impossible;
    // Only a unit's death makes room for our own.
    let blocked = |last: u32, killer: u32| {
        let walls = [(PLAIN, 2, 0, 1), (PLAIN, 2, 1, 0), (last, 2, 1, 1), (killer, 1, 2, 1), (PLAIN, 1, 2, 2)];
        let mut puzzle = small2((0, 0, 1), &[], &walls);
        puzzle.position.board[2].health = Some(1);
        (puzzle.position.players[0].at.x, puzzle.position.players[0].at.y) = (8, 4); // too far to help
        puzzle
    };
    assert_eq!(finds(&blocked(PLAIN, PLAIN)), solved);
    for baffling in [PROJECT_OMEGA, DREADFLAYER, TAYGETE, ECLIPSE, KELAINO, WOLFRAVEN, EMISSARY] {
        assert!(is_lost(&blocked(baffling, PLAIN)), "{baffling}");
    }
    // Ours, where all of ours that can be there do the same.
    let all_ours = |baffling: u32| {
        let mut puzzle = blocked(PLAIN, baffling);
        puzzle.position.board[4].id = baffling;
        puzzle
    };
    for baffling in [CHEW_E, SLEET_DASHER, THIEF_OF_MOMENTS, STORM_ARATHA] {
        assert!(is_lost(&all_ours(baffling)), "{baffling}");
    }
    // By itself or after a step. That someone else moves is nothing to most.
    let walks = |walker: u32, x: i32, other: u32| small2((8, 2, 1), &[], &[(walker, 1, x, 2), (other, 1, 1, 4)]);
    assert_eq!(finds(&walks(PLAIN, 5, PLAIN)), solved);
    for baffling in [FLUTTERCRANE, WIND_RUNNER, FLAMEWREATH, ONYX_JAGUAR] {
        assert!(is_lost(&walks(baffling, 5, PLAIN)), "{baffling}");
        assert_eq!(finds(&walks(baffling, 7, PLAIN)), solved, "{baffling}");
        assert_eq!(finds(&walks(PLAIN, 5, baffling)).0 == Status::Solved, baffling != ONYX_JAGUAR, "{baffling}");
    }
    // Theirs do nothing in our turn.
    for theirs in [THIEF_OF_MOMENTS, STORM_ARATHA, ONYX_JAGUAR, SONGWEAVER, RIBBON_DANCER] {
        let mut puzzle = small2((8, 2, 3), &[], &[(PLAIN, 1, 5, 2), (PLAIN, 1, 7, 3), (theirs, 2, 0, 0)]);
        puzzle.position.players[0].at.x = 1;
        assert_eq!(finds(&puzzle), solved, "{theirs}");
    }
    // The last blow counts, but not if the enemy General could be healed for it or ours hurt.
    let last = |ours: u32, theirs: u32| {
        let mut puzzle = small2((3, 2, 1), &[], &[(ours, 1, 2, 2), (theirs, 2, 3, 3)]);
        (puzzle.position.players[0].at.x, puzzle.position.players[0].at.y) = (8, 4);
        puzzle
    };
    for ours in [THIEF_OF_MOMENTS, CHEW_E, SLEET_DASHER, KELAINO] {
        assert_eq!(finds(&last(ours, PLAIN)), solved, "{ours}");
    }
    // It is struck back and hurt. A shield only counts if the blow would have killed.
    assert!(is_lost(&last(STORM_ARATHA, PLAIN)) && is_lost(&last(TAYGETE, PLAIN)) && is_lost(&last(PROJECT_OMEGA, PLAIN)));
    const SUNSTEEL_DEFENDER: u32 = 11028;
    let mut sturdy = small((3, 2, 1), &[], &[(SUNSTEEL_DEFENDER, 1, 2, 2), (TIGER, 2, 3, 3)]);
    (sturdy.position.players[0].at.x, sturdy.position.players[0].at.y) = (8, 4);
    assert_eq!(answer(&sturdy, FIRST, 0, Luck::None), solved);
    // The second card wins, after they have seen the first.
    let plays = |watcher: u32| {
        let mut puzzle = small2((8, 2, 6), &[PHOENIX_FIRE, PHOENIX_FIRE], &[(watcher, 1, 1, 4)]);
        puzzle.position.players[0].at.x = 0;
        puzzle
    };
    assert_eq!(finds(&plays(PLAIN)), solved);
    for baffling in [RIBBON_DANCER, SONGWEAVER] {
        assert!(is_lost(&plays(baffling)), "{baffling}");
    }
    // Refused: a second choice after the damage, and damage to an empty tile.
    let untried = |hand: &[u32], board: &[(u32, u8, i32, i32)]| is_untried(&small2(theirs, hand, board), SECOND);
    for baffling in [PROJECT_OMEGA, DREADFLAYER, KELAINO] {
        assert!(untried(&[DAEMONIC_LURE], &[(baffling, 2, 3, 2)]), "{baffling}");
    }
    assert!(untried(&[FIREWHIRL], &[(ONYX_JAGUAR, 1, 2, 2)]));
    assert!(untried(&[FIREWHIRL], &[(KELAINO, 2, 3, 2)]) && !untried(&[FIREWHIRL], &[(TAYGETE, 2, 3, 2)]));
}
/// Shields and the like in the original game.
#[test]
fn what_the_original_does_after_damage_is_not_followed() {
    const SUNSTEEL_DEFENDER: u32 = 11028;
    const NIMBUS: u32 = 232;
    const SHADOW_SISTER: u32 = 324;
    const SUN_SEER: u32 = 10301;
    const FROST_BOMB: u32 = 544;
    const TOUGH_DINO: u32 = 453;
    const DAY_WATCHER: u32 = 11079;
    const QUAHOG: u32 = 11111;
    const SWORN_DEFENDER: u32 = 10955;
    const FIREBREATHER: u32 = 452;
    let boards = [
        [(SUNSTEEL_DEFENDER, 2, 3, 2), (SUN_SEER, 1, 2, 2), (TIGER, 2, 3, 3)],
        [(NIMBUS, 2, 3, 2), (FIREBREATHER, 1, 2, 2), (TIGER, 2, 3, 3)],
        [(SHADOW_SISTER, 2, 3, 2), (TIGER, 1, 2, 2), (FROST_BOMB, 2, 2, 3)],
        [(TOUGH_DINO, 2, 3, 2), (DAY_WATCHER, 1, 2, 2), (TIGER, 2, 2, 3)],
        [(QUAHOG, 1, 2, 2), (SWORN_DEFENDER, 1, 1, 1), (TIGER, 2, 3, 2)],
    ];
    std::thread::scope(|scope| {
        for board in &boards {
            scope.spawn(move || same_until_unknown(&small((8, 2, 20), &[TIGER], board), FIRST));
        }
    });
}
/// Syvrel pulls whom he hits besides a General, and Flash Reincarnation hurts the minion that it makes cheaper.
#[test]
fn what_is_not_followed_also_comes_of_other_damage() {
    const SYVREL: u32 = 11238;
    const DIRETIDE_FRENZY: u32 = 20477;
    // Those of the original game.
    const FLASH_REINCARNATION: u32 = 20112;
    const CHAOS_ELEMENTAL: u32 = 10962;
    const KHYMERA: u32 = 11013;
    const TETHERMANCER: u32 = 11025;
    let pulls = small2((3, 3, 20), &[DIRETIDE_FRENZY], &[(SYVREL, 1, 3, 2), (PLAIN, 2, 2, 1), (PLAIN, 2, 3, 1)]);
    let hurts = |minion: u32| small((8, 2, 20), &[FLASH_REINCARNATION, minion], &[(TIGER, 2, 3, 3), (TIGER, 1, 2, 2)]);
    std::thread::scope(|scope| {
        scope.spawn(|| same_until_unknown(&pulls, SECOND));
        for minion in [CHAOS_ELEMENTAL, KHYMERA, TETHERMANCER] {
            scope.spawn(move || same_until_unknown(&hurts(minion), FIRST));
        }
    });
}

/// Whoever hurts these is destroyed or silenced for it, and then no longer hears of the death.
#[test]
fn a_reaction_that_the_model_does_not_follow_can_stop_the_last_blow() {
    const SHADOWDANCER: u32 = 375;
    const VERDKIN: u32 = 11311;
    const TEMPTING_MANTELLA: u32 = 11314;
    if is_missing() {
        return;
    }
    let strikes = |at: u32, theirs: i32| {
        let mut puzzle = small2((8, 0, theirs), &[], &[(SHADOWDANCER, 1, 2, 2), (at, 2, 3, 2)]);
        puzzle.position.board[1].health = Some(1);
        puzzle
    };
    assert_eq!(answer(&strikes(PLAIN, 1), SECOND, 0, Luck::None), (Status::Solved, true));
    for baffling in [VERDKIN, TEMPTING_MANTELLA] {
        same_until_unknown(&strikes(baffling, 1), SECOND);
        assert_eq!(answer(&strikes(baffling, 1), SECOND, 0, Luck::None).0, Status::Impossible, "{baffling}");
    }
}

/// Four Winds Magus hurts the enemy General for a spell, even if it may not, once that spell has destroyed it.
#[test]
fn damage_for_a_spell_from_a_unit_that_may_do_none_is_refused() {
    const FOUR_WINDS_MAGUS: u32 = 170;
    const ASSASSINATION_PROTOCOL: u32 = 20429;
    const RITUAL_BANISHING: u32 = 20466;
    let with = |hand: &[u32], unit: u32| small2((8, 4, 20), hand, &[(unit, 1, 2, 2), (PLAIN, 2, 3, 2)]);
    assert!(is_untried(&with(&[ASSASSINATION_PROTOCOL, RITUAL_BANISHING], FOUR_WINDS_MAGUS), SECOND));
    all_the_same(vec![(with(&[RITUAL_BANISHING], FOUR_WINDS_MAGUS), SECOND), (with(&[ASSASSINATION_PROTOCOL, RITUAL_BANISHING], PLAIN), SECOND)]);
}

/// What Consuming Rebirth brings back as the turn ends is a new minion, for which Venom Toth hurts the other General.
#[test]
fn a_minion_that_comes_back_can_hurt_a_general() {
    const CONSUMING_REBIRTH: u32 = 20473;
    const VENOM_TOTH: u32 = 11225;
    let knows_end = |hand: &[u32], unit: u32, player: u8| {
        let (engine, start) = set_up(&small2((8, 4, 20), hand, &[(PLAIN, 1, 2, 2), (unit, player, 2, 3)]), SECOND);
        Position::read(&engine, &start).unwrap().knows_end
    };
    for player in [1, 2] {
        assert!(!knows_end(&[CONSUMING_REBIRTH], VENOM_TOTH, player));
        assert!(knows_end(&[], VENOM_TOTH, player));
        assert!(knows_end(&[CONSUMING_REBIRTH], PLAIN, player));
    }
}

/// Twin Strike hits two enemy minions, by chance which. Only with exactly two of them nothing is left to chance.
#[test]
fn two_enemies_by_chance_are_the_same() {
    const TWIN_STRIKE: u32 = 20082;
    const DERVISH: u32 = 225; // without abilities
    const CHAOS_ELEMENTAL: u32 = 10962; // it goes anywhere when it is hurt
    let with = |enemies: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small((8, 4, 2), &[TWIN_STRIKE], &[&[(DERVISH, 1, 2, 2)][..], enemies].concat());
        puzzle.position.board.iter_mut().for_each(|unit| unit.health = Some(2));
        puzzle
    };
    let three = [(DERVISH, 2, 3, 2), (DERVISH, 2, 3, 3), (DERVISH, 2, 3, 1)];
    let puzzles = (0..=3).map(|count| (with(&three[..count]), FIRST)).collect();
    all_the_same(puzzles);
    same_as_the_engine(&with(&[(CHAOS_ELEMENTAL, 2, 3, 2), three[1], three[2]]), FIRST);
    // The two in front of their General have to die for a blow to reach it.
    let blocked = |more: &[(u32, u8, i32, i32)]| {
        const PROVOKES: u32 = 11;
        let mut puzzle = small((7, 2, 2), &[TWIN_STRIKE], &[&[(DERVISH, 1, 6, 2), (PROVOKES, 2, 6, 3), (PROVOKES, 2, 6, 1)][..], more].concat());
        puzzle.position.board.iter_mut().for_each(|unit| unit.health = Some(2));
        puzzle
    };
    assert_eq!(answer(&blocked(&[]), FIRST, 0, Luck::None), (Status::Solved, true));
    let chancy = blocked(&[(DERVISH, 2, 8, 0)]);
    assert_eq!(answer(&chancy, FIRST, 0, Luck::None).0, Status::Impossible);
    assert_eq!(answer(&chancy, FIRST, 0, Luck::Chosen), (Status::Solved, false));
}

/// Snow Elemental hurts an enemy minion, by chance which, for each Vespyr that comes to its side.
#[test]
fn damage_to_an_enemy_for_each_new_vespyr_is_the_same() {
    const SNOW_ELEMENTAL: u32 = 519;
    const BOREAN_BEAR: u32 = 512;
    const DERVISH: u32 = 225; // without abilities, and no Vespyr
    let with = |hand: &[u32], ours: &[(u32, u8, i32, i32)], enemies: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small((8, 4, 2), hand, &[ours, enemies].concat());
        puzzle.position.board.iter_mut().filter(|unit| unit.id == DERVISH).for_each(|unit| unit.health = Some(2));
        puzzle
    };
    let one = [(SNOW_ELEMENTAL, 1, 2, 2)];
    let two = [one[0], (SNOW_ELEMENTAL, 1, 2, 3)];
    let foes = [(DERVISH, 2, 6, 0), (DERVISH, 2, 6, 1), (437, 2, 6, 4)];
    let mut puzzles = Vec::new();
    for count in 0..=3 {
        puzzles.push((with(&[BOREAN_BEAR, DERVISH], &one, &foes[..count]), FIRST));
        puzzles.push((with(&[SNOW_ELEMENTAL], &two, &foes[..count]), FIRST));
    }
    // One that dies as it arrives counts, and one that becomes a copy of a Vespyr doesn't.
    const FLASH_REINCARNATION: u32 = 20112;
    const WATER_BEAR: u32 = 518;
    const MIRROR_MASTER: u32 = 219;
    puzzles.push((with(&[FLASH_REINCARNATION, WATER_BEAR], &one, &foes), FIRST));
    puzzles.push((with(&[MIRROR_MASTER], &one, &[(WATER_BEAR, 2, 3, 3), foes[2]]), FIRST));
    all_the_same(puzzles);
    const DEATHSTRIKE_SEAL: u32 = 20094;
    const CRIMSON_OCULUS: u32 = 19030;
    assert!(is_untried(&with(&[BOREAN_BEAR, DEATHSTRIKE_SEAL], &one, &foes), FIRST));
    assert!(is_untried(&with(&[BOREAN_BEAR], &one, &[(CRIMSON_OCULUS, 2, 6, 0)]), FIRST));
    // In the way of our blow at their General there is a minion that only this kills, or perhaps another one.
    const PROVOKES: u32 = 11;
    let blocked = |more: &[(u32, u8, i32, i32)]| {
        let board = [&[one[0], (DERVISH, 1, 6, 3), (PROVOKES, 2, 5, 4)][..], more].concat();
        let mut puzzle = small((7, 3, 2), &[BOREAN_BEAR], &board);
        puzzle.position.board.iter_mut().for_each(|unit| unit.health = Some(2));
        puzzle
    };
    assert_eq!(answer(&blocked(&[]), FIRST, 0, Luck::None), (Status::Solved, true));
    let chancy = blocked(&[(DERVISH, 2, 8, 0)]);
    assert_eq!(answer(&chancy, FIRST, 0, Luck::None).0, Status::Impossible);
    assert_eq!(answer(&chancy, FIRST, 0, Luck::Chosen), (Status::Solved, false));
}
#[test]
fn beginner_vanar_one_is_won() {
    let first = known("parity/unsolved-puzzles.json", "BeginnerVanarChallenge1");
    let changed = known("parity/changed-puzzles.json", "BeginnerVanarChallenge1Changed");
    for puzzle in [first, changed] {
        assert_eq!(answer(&puzzle, FIRST, 0, Luck::None), (Status::Solved, true), "{}", puzzle.name);
    }
}

/// Two enemy Sunrisers hurt our General twice for one healing, and each time Sworn Avenger gains attack.
#[test]
fn attack_for_several_hits_to_our_general_is_refused() {
    const SUNRISER: u32 = 22;
    const SWORN_AVENGER: u32 = 10954;
    const SUNDROP_ELIXIR: u32 = 20043;
    let with = |ours: u32| small((8, 4, 20), &[SUNDROP_ELIXIR], &[(ours, 1, 0, 0), (SUNRISER, 2, 2, 2), (SUNRISER, 2, 2, 3)]);
    assert!(is_untried(&with(SWORN_AVENGER), FIRST));
    same_as_the_engine(&with(225), FIRST);
}

/// A card that heals our General wins, and only after that their Sunrisers would hurt ours for it.
#[test]
fn nobody_is_hurt_for_healing_after_a_win() {
    const SUNRISER: u32 = 74;
    const VOID_PULSE: u32 = 20461;
    for health in [1, 2] {
        let mut puzzle = small2((8, 4, health), &[VOID_PULSE], &[(SUNRISER, 2, 2, 2), (SUNRISER, 2, 2, 3)]);
        for ours in [1, 3] {
            puzzle.position.players[0].health = Some(ours);
            same_as_the_engine(&puzzle, SECOND);
        }
    }
    const SUNRISER_FIRST: u32 = 22;
    const VOID_PULSE_FIRST: u32 = 20052;
    for health in [2, 3] {
        let mut puzzle = small((8, 4, health), &[VOID_PULSE_FIRST], &[(SUNRISER_FIRST, 2, 2, 2), (SUNRISER_FIRST, 2, 2, 3)]);
        puzzle.position.players[0].health = Some(1);
        same_as_the_engine(&puzzle, FIRST);
    }
    // This one heals first.
    const HOLY_IMMOLATION: u32 = 20067;
    for health in [4, 5] {
        let board = [(225, 1, 3, 2), (SUNRISER_FIRST, 2, 2, 1), (SUNRISER_FIRST, 2, 1, 1), (SUNRISER_FIRST, 2, 2, 3)];
        let mut puzzle = small((4, 2, health), &[HOLY_IMMOLATION], &board);
        puzzle.position.board[0].health = Some(1);
        puzzle.position.players[0].health = Some(1);
        same_as_the_engine(&puzzle, FIRST);
    }
}

/// Martyrdom destroys a minion and heals, for which two Sunrisers kill our Bloodmoon Priestess. She has seen the first death.
#[test]
fn who_dies_of_healing_has_seen_who_died_before() {
    const SUNRISER: u32 = 74;
    const MARTYRDOM: u32 = 20409;
    const BLOODMOON_PRIESTESS: u32 = 367;
    let board = [(BLOODMOON_PRIESTESS, 1, 5, 2), (SUNRISER, 2, 6, 1), (SUNRISER, 2, 6, 3), (PLAIN, 2, 6, 2)];
    let puzzle = small2((8, 4, 3), &[MARTYRDOM], &board);
    same_as_the_engine(&puzzle, SECOND);
    // The model knows that it doesn't know what comes of that.
    let (engine, start) = set_up(&puzzle, SECOND);
    assert!(Position::read(&engine, &start).unwrap().loses_track());
}

/// As `same_until_unknown`, where the model also goes on after it has lost sight of a unit.
fn same_without_a_place(puzzle: &Puzzle, cards: &str) {
    let (engine, start) = set_up(puzzle, cards);
    assert!(Position::read(&engine, &start).unwrap().is_plain());
    let tally = random_lines(&engine, &start, 1, Duration::from_secs(120), 300, Measure::Nothing).unwrap();
    assert!(tally.wrong.is_empty(), "{}", tally.wrong.join("\n"));
    assert!(tally.positions == 300 && tally.unsure >= 5, "{} {}", tally.positions, tally.unsure);
}
/// Chaos Elemental goes to a tile by chance when it is hurt. What doesn't depend on where it is can still be done.
#[test]
fn whoever_jumps_can_still_be_hit() {
    if is_missing() {
        return;
    }
    const CHAOS: u32 = 10962;
    const TWIN_STRIKE: u32 = 20082;
    const TRUE_STRIKE: u32 = 20066;
    const PHOENIX_FIRE: u32 = 20081;
    const MANTIS: u32 = 19040; // Frenzy
    const PYROMANCER: u32 = 213; // Blast
    const FIRE_SPITTER: u32 = 10017; // Ranged
    const TREANT: u32 = 516; // Provoke
    const TIGER: u32 = 225;
    let first = |hand: &[u32], board: &[(u32, u8, i32, i32)]| (small((5, 2, 9), hand, board), FIRST);
    let second = |hand: &[u32], board: &[(u32, u8, i32, i32)]| (small2((5, 2, 9), hand, board), SECOND);
    let puzzles = [
        first(&[TWIN_STRIKE, PHOENIX_FIRE], &[(CHAOS, 2, 4, 2), (CHAOS, 2, 4, 3), (FIRE_SPITTER, 1, 3, 2)]),
        first(&[TWIN_STRIKE, TRUE_STRIKE], &[(CHAOS, 2, 4, 2), (MANTIS, 1, 3, 3), (FIRE_SPITTER, 1, 0, 2), (TIGER, 2, 4, 3)]),
        first(&[TRUE_STRIKE, PHOENIX_FIRE], &[(CHAOS, 2, 4, 2), (PYROMANCER, 1, 3, 2), (FIRE_SPITTER, 1, 0, 0), (TREANT, 2, 4, 1)]),
        second(&[20412, 20423], &[(11227, 2, 4, 2), (11227, 2, 4, 3), (11234, 1, 3, 2), (11206, 1, 3, 3)]),
    ];
    std::thread::scope(|scope| {
        for (puzzle, cards) in puzzles {
            scope.spawn(move || same_without_a_place(&puzzle, cards));
        }
    });
    // Our General hits it, and then something else is done.
    let at = |x: usize, y: usize| x * 5 + y;
    let then = |ours: u32, order: Order| {
        let puzzle = small((8, 4, 9), &[], &[(CHAOS, 2, 2, 3), (ours, 1, 3, 1), (TIGER, 2, 4, 1)]);
        let (engine, start) = set_up(&puzzle, FIRST);
        let position = Position::read(&engine, &start).unwrap();
        let mut game = Game::new(&position, 2, Luck::Chosen, false);
        game.must_do(0, &Order::Attack(at(1, 2), at(2, 3)));
        game.must_do(1, &order);
        let settings = Settings { seconds: 60.0, threads: 1, seed: 1, log: false, all: false, preparation: Preparation::Usual };
        solve_or_remember(&game.model.bytes(), settings).unwrap().status
    };
    let hit = || Order::Attack(at(3, 1), at(4, 1));
    assert_eq!(then(FIRE_SPITTER, hit()), Status::Solved);
    assert_eq!(then(MANTIS, hit()), Status::Impossible, "it could stand next to the attacker");
    assert_eq!(then(PYROMANCER, hit()), Status::Impossible, "it could stand in the line");
    assert_eq!(then(FIRE_SPITTER, Order::Move(at(3, 1), at(3, 0))), Status::Impossible, "it could stand there");
}
/// Jade Ogre, changed so that it can hit the General: it surely does if there is nobody else, also as it dies.
#[test]
fn whoever_is_alone_is_surely_hit() {
    const TIGER: u32 = 225;
    let changed = known("parity/changed-puzzles.json", "BeginnerSonghaiChallenge3Changed");
    let with = |theirs: &[(i32, i32)], ogre: i32, health: i32| {
        let mut puzzle = small((5, 2, health), &[20081], &[(114, 1, 4, 2), (114, 1, 4, 1)]);
        puzzle.cards = changed.cards.clone();
        puzzle.position.board.iter_mut().for_each(|unit| unit.health = Some(ogre));
        let more = small((5, 2, health), &[], &theirs.iter().map(|&(x, y)| (TIGER, 2, x, y)).collect::<Vec<_>>());
        puzzle.position.board.extend(more.position.board);
        puzzle
    };
    let mut puzzles = Vec::new();
    for ogre in [1, 2, 3] {
        for health in [1, 4, 5, 6, 9] {
            puzzles.push((with(&[], ogre, health), FIRST));
        }
        puzzles.push((with(&[(5, 3)], ogre, 9), FIRST));
    }
    std::thread::scope(|scope| {
        for (puzzle, cards) in puzzles {
            scope.spawn(move || {
                let (engine, start) = set_up(&puzzle, cards);
                let tally = random_lines(&engine, &start, 1, Duration::from_secs(120), 60, Measure::Nothing).unwrap();
                assert!(tally.wrong.is_empty(), "{}", tally.wrong.join("\n"));
            });
        }
    });
    // 4 of its attack and 1 for being struck back, but not if someone else can be hit for that.
    assert_eq!(answer(&with(&[], 3, 13), FIRST, 0, Luck::None), (Status::Solved, true));
    assert_eq!(answer(&with(&[(7, 4)], 3, 13), FIRST, 0, Luck::None).0, Status::Impossible);
}
#[test]
fn twin_strike_wins_wherever_they_went() {
    let puzzle = known("parity/changed-puzzles.json", "BeginnerSonghaiChallenge3Changed");
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::None), (Status::Solved, true));
}

/// Rasha's Curse takes the enemy General's artifact, and a Dervish comes next to that General if there is room.
#[test]
fn rashas_curse_is_the_same() {
    const RASHAS_CURSE: u32 = 20099;
    const RASHAS_CURSE_SECOND: u32 = 20451;
    const TRUE_STRIKE: u32 = 20066;
    const PHOENIX_FIRE: u32 = 20423;
    const TIGER: u32 = 225;
    const BRACERS: (u32, u32) = (30004, 30102);
    const REGALIA: (u32, u32) = (30018, 30103); // absorbs damage
    let with = |mut puzzle: Puzzle, worn: &[u32]| {
        let worn: Vec<_> = worn.iter().map(|id| json!({"id": id, "durability": 2})).collect();
        puzzle.position.players[1].artifacts = serde_json::from_value(json!(worn)).unwrap();
        puzzle
    };
    // In the corner there is room only once one of these is dead.
    let crowd = |id: u32| [(id, 2, 7, 4), (id, 2, 7, 3), (id, 2, 8, 3), (id, 1, 6, 3)];
    let first = |board: &[(u32, u8, i32, i32)], health: i32| small((8, 4, health), &[RASHAS_CURSE, TRUE_STRIKE], board);
    let second = |board: &[(u32, u8, i32, i32)], health: i32| small2((8, 4, health), &[RASHAS_CURSE_SECOND, PHOENIX_FIRE], board);
    let twice = small((3, 2, 6), &[RASHAS_CURSE, RASHAS_CURSE], &[(TIGER, 2, 4, 3)]);
    all_the_same(vec![
        (first(&crowd(TIGER), 9), FIRST),
        (with(first(&crowd(TIGER), 9), &[BRACERS.0]), FIRST),
        (with(twice, &[BRACERS.0]), FIRST),
        (with(small((2, 3, 9), &[RASHAS_CURSE, TRUE_STRIKE], &[]), &[REGALIA.0]), FIRST),
        (with(second(&crowd(PLAIN), 9), &[BRACERS.1]), SECOND),
        (with(small2((2, 3, 9), &[RASHAS_CURSE_SECOND, PHOENIX_FIRE], &[]), &[REGALIA.1]), SECOND),
    ]);
    let two = with(small((3, 2, 6), &[RASHAS_CURSE], &[]), &[BRACERS.0, REGALIA.0]);
    let (engine, start) = set_up(&two, FIRST);
    assert!(Position::read(&engine, &start).unwrap_err().contains("one of several artifacts"));
    // The Dervish and our General win only without what absorbs the damage.
    let wins = with(small((3, 2, 4), &[RASHAS_CURSE], &[]), &[REGALIA.0]);
    assert_eq!(answer(&wins, FIRST, 0, Luck::None), (Status::Solved, true));
}
#[test]
fn medium_vetruvian_two_is_won() {
    let puzzle = known("parity/puzzles.json", "MediumVetruvianChallenge2");
    assert_eq!(answer(&puzzle, FIRST, 0, Luck::None), (Status::Solved, true));
}

/// The same with some cards for 1 mana, for those that there is never enough mana for in one turn.
fn same_if_cheap(puzzle: &Puzzle, cards: &str, cheap: &[u32]) {
    if is_missing() {
        return;
    }
    let mut game: serde_json::Value = serde_json::from_str(&read(cards)).unwrap();
    for card in game["cards"].as_array_mut().unwrap() {
        if cheap.iter().any(|&id| card["id"] == id) {
            card["cost"] = json!(1);
        }
    }
    let engine = challenge_engine(&game.to_string(), puzzle).unwrap();
    let start = engine.create_position(&puzzle.position, None).unwrap();
    let tally = random_lines(&engine, &start, 1, Duration::from_secs(120), 150, Measure::Nothing).unwrap();
    assert!(tally.wrong.is_empty() && tally.refused.is_empty() && tally.positions == 150, "{} {:?}", tally.wrong.join("\n"), tally.refused);
}
const FOUNTAIN_OF_YOUTH: u32 = 20455;
const MAKANTOR: u32 = 463; // Rush and Frenzy
/// Duelyst II's Fountain of Youth makes a minion as its card says, on either side and as tired as it was: whatever it was given or has
/// lost is gone, and so are damage, a silence, and the stats that it had for good.
#[test]
fn a_renewed_unit_is_the_same() {
    const DOMINATE_WILL: u32 = 20439;
    const BLINDSCORCH: u32 = 20442;
    const ZENRUI: u32 = 11258;
    const INNER_FOCUS: u32 = 20553; // ready again
    const LIFE: u32 = FOUNTAIN_OF_YOUTH;
    let cheap = [DOMINATE_WILL, ZENRUI, KEEPER_OF_THE_VALE, MAKANTOR];
    let near = |mut puzzle: Puzzle| {
        puzzle.position.players[0].at.x = 3;
        for unit in puzzle.position.board.iter_mut().filter(|unit| unit.id == MAKANTOR) {
            unit.health = Some(2);
            unit.buffs = serde_json::from_value(json!({"atk": 2, "health": 1})).unwrap();
        }
        puzzle
    };
    let board = [(MAKANTOR, 1, 3, 3), (TIGER2, 2, 4, 2), (MAKANTOR, 2, 4, 3)];
    let held: [&[u32]; 6] = [
        &[LIFE, LIFE],
        &[LIFE, BLINDSCORCH, BLINDSCORCH],
        &[LIFE, INNER_FOCUS, MAKANTOR],
        &[LIFE, KEEPER_OF_THE_VALE],
        &[LIFE, DOMINATE_WILL, LIFE],
        &[LIFE, BLINDSCORCH, ZENRUI],
    ];
    std::thread::scope(|scope| {
        for hand in held {
            scope.spawn(move || same_if_cheap(&near(small2((5, 2, 20), hand, &board)), SECOND, &cheap));
        }
    });
}
/// One of ours that was silenced provokes again, and one with no attack left has it back. What is stunned isn't any more.
#[test]
fn a_silenced_unit_that_is_renewed_is_the_same() {
    const PROVOKER: u32 = 11193;
    const PLAIN_ONE: u32 = 61;
    const CHROMATIC_COLD: u32 = 20494;
    let hand = [CHROMATIC_COLD, FOUNTAIN_OF_YOUTH, CHROMATIC_COLD];
    let board = [(PROVOKER, 2, 3, 2), (PROVOKER, 1, 2, 3), (PLAIN_ONE, 1, 2, 1)];
    same_as_the_engine(&small2((5, 2, 20), &hand, &board), SECOND);
}
/// Whoever Vindicator has made ready stays so when it is renewed, and can hurt Generals again.
#[test]
fn a_hasty_unit_that_is_renewed_is_the_same() {
    const VINDICATOR: u32 = 475;
    const SQUIRE: u32 = 61;
    let hand = [SQUIRE, FOUNTAIN_OF_YOUTH, FOUNTAIN_OF_YOUTH];
    let boards = [[(VINDICATOR, 1, 3, 2), (SQUIRE, 1, 3, 3)], [(VINDICATOR, 1, 4, 3), (SQUIRE, 2, 4, 1)]];
    all_the_same(boards.iter().map(|board| (small2((5, 2, 20), &hand, board), SECOND)).collect());
}
/// Nothing is said of what comes after a unit is renewed that hears of new minions, as it then does so after all others.
#[test]
fn the_model_stops_at_a_renewed_unit_that_it_doesnt_know() {
    const PORTAL_GUARDIAN: u32 = 278; // grows when a minion is summoned
    let board = [(PORTAL_GUARDIAN, 1, 2, 2), (PORTAL_GUARDIAN, 2, 4, 2)];
    same_until_unknown(&small2((5, 2, 20), &[FOUNTAIN_OF_YOUTH, TIGER2], &board), SECOND);
}
/// What the enemy's artifact gives to its minions for a later turn makes no difference to what a renewed one is, also once it breaks.
#[test]
fn a_unit_renewed_under_an_artifact_is_the_same() {
    const GODHAMMER: u32 = 30127;
    let mut puzzle = small2((2, 2, 20), &[FOUNTAIN_OF_YOUTH, FOUNTAIN_OF_YOUTH], &[(11193, 2, 3, 3), (61, 1, 1, 3)]);
    puzzle.position.players[1].artifacts = serde_json::from_value(json!([{"id": GODHAMMER, "durability": 1}])).unwrap();
    same_as_the_engine(&puzzle, SECOND);
    let (engine, start) = set_up(&puzzle, SECOND);
    assert!(!Position::read(&engine, &start).unwrap().loses_track());
}
/// Where the model can't tell what a renewed unit does it says so, and it refuses what silence would do to one that had other stats.
#[test]
fn what_isnt_known_of_a_renewed_unit() {
    if is_missing() {
        return;
    }
    const CHROMATIC_COLD: u32 = 20494;
    const PORTAL_GUARDIAN: u32 = 278; // grows when a minion is summoned
    let loses_track = |id: u32| {
        let (engine, start) = set_up(&small2((8, 4, 20), &[FOUNTAIN_OF_YOUTH], &[(id, 1, 2, 2)]), SECOND);
        Position::read(&engine, &start).unwrap().loses_track()
    };
    assert_eq!([TIGER2, MAKANTOR, PORTAL_GUARDIAN].map(loses_track), [false, false, true]);
    let hand = [FOUNTAIN_OF_YOUTH, CHROMATIC_COLD];
    assert!(is_untried(&small2((8, 4, 20), &hand, &[(MAKANTOR, 1, 2, 2)]), SECOND));
    assert!(is_untried(&small2((8, 4, 20), &[FOUNTAIN_OF_YOUTH, CHROMATIC_COLD, KEEPER_OF_THE_VALE], &[(11193, 1, 2, 2)]), SECOND));
    assert!(!is_untried(&small2((8, 4, 20), &hand, &[(11193, 1, 2, 2)]), SECOND));
}
const MIRAGE_MASTER: u32 = 276;
/// Duelyst II's Mirage Master becomes a copy of any minion as that is by then: hurt, with what it was given, silenced, or on our side only
/// since this turn. Whatever comes later is done to each by itself.
#[test]
fn a_copy_of_ours_is_the_same() {
    const DOMINATE_WILL: u32 = 20439;
    const BLINDSCORCH: u32 = 20442;
    const CHROMATIC_COLD: u32 = 20494;
    const ZENRUI: u32 = 11258;
    const LIFE: u32 = FOUNTAIN_OF_YOUTH;
    const PROVOKER: u32 = 11193;
    let cheap = [DOMINATE_WILL, ZENRUI, KEEPER_OF_THE_VALE, MAKANTOR, MIRAGE_MASTER];
    let hurt = |mut puzzle: Puzzle| {
        puzzle.position.players[0].at.x = 3;
        for unit in puzzle.position.board.iter_mut().filter(|unit| unit.id == MAKANTOR) {
            unit.health = Some(2);
            unit.buffs = serde_json::from_value(json!({"atk": 2, "health": 1})).unwrap();
        }
        puzzle
    };
    let fighters = [(MAKANTOR, 1, 3, 3), (TIGER2, 2, 4, 2), (MAKANTOR, 2, 4, 3)];
    let plain = [(PROVOKER, 1, 3, 3), (61, 2, 4, 2)];
    let cases: [(&[u32], &[_]); 8] = [
        (&[MIRAGE_MASTER, LIFE, LIFE], &fighters),
        (&[MIRAGE_MASTER, BLINDSCORCH, LIFE], &fighters),
        (&[MIRAGE_MASTER, BLINDSCORCH, ZENRUI], &fighters),
        (&[MIRAGE_MASTER, DOMINATE_WILL], &fighters),
        (&[MIRAGE_MASTER, CHROMATIC_COLD], &fighters),
        (&[MIRAGE_MASTER, CHROMATIC_COLD, LIFE], &plain),
        (&[MIRAGE_MASTER, KEEPER_OF_THE_VALE], &fighters),
        (&[MIRAGE_MASTER, MAKANTOR], &plain),
    ];
    std::thread::scope(|scope| {
        for (hand, board) in cases {
            scope.spawn(move || same_if_cheap(&hurt(small2((5, 2, 20), hand, board)), SECOND, &cheap));
        }
    });
}
/// With one on the board Keeper of the Vale gives us a second to play, and each can become what the other has become.
#[test]
fn a_copy_of_a_copy_is_the_same() {
    let cheap = [KEEPER_OF_THE_VALE, MIRAGE_MASTER];
    let hand = [MIRAGE_MASTER, KEEPER_OF_THE_VALE];
    for board in [&[(MIRAGE_MASTER, 1, 2, 3)][..], &[(MIRAGE_MASTER, 1, 2, 3), (61, 2, 4, 2)]] {
        let puzzle = small2((5, 2, 20), &hand, board);
        same_if_cheap(&puzzle, SECOND, &cheap);
        let (engine, start) = set_up(&puzzle, SECOND);
        assert!(!Position::read(&engine, &start).unwrap().loses_track());
    }
}
/// A copy of a unit that can't shoot any more can't either, also once it is ready.
#[test]
fn a_copy_of_one_that_cant_shoot_is_the_same() {
    const CHROMATIC_COLD: u32 = 20494;
    const INNER_FOCUS: u32 = 20553; // ready again
    const ENVY: u32 = 11234; // shoots
    if is_missing() {
        return;
    }
    let silenced = small2((6, 2, 20), &[CHROMATIC_COLD, MIRAGE_MASTER, INNER_FOCUS], &[(ENVY, 1, 2, 2)]);
    let (engine, start) = set_up(&silenced, SECOND);
    let line = [Order::Play(CHROMATIC_COLD, vec![12]), Order::Play(MIRAGE_MASTER, vec![11, 12]), Order::Play(INNER_FOCUS, vec![11])];
    let states = states_of(&engine, start, &line).expect("a line that can be played");
    assert_eq!(along(&engine, &line, &states, true), Ok(None));
}
/// A copy in the hand of a unit that comes back when it dies isn't known: its card gives the usual one.
#[test]
fn a_copy_in_the_hand_that_comes_back_stops_the_model() {
    const SNOWCHASER: u32 = 576;
    let puzzle = small2((5, 2, 20), &[KEEPER_OF_THE_VALE], &[(SNOWCHASER, 1, 4, 2)]);
    same_until_unknown(&puzzle, SECOND);
    // Also once the usual one is gone.
    let (engine, start) = set_up(&puzzle, SECOND);
    let states = states_of(&engine, start, &[Order::Play(KEEPER_OF_THE_VALE, vec![17, 22])]).expect("a line that can be played");
    assert!(Position::read(&engine, states.last().unwrap()).is_err());
}
/// The check of a line knows a copy in the hand from the usual card.
#[test]
fn it_tells_that_a_copy_in_the_hand_is_needed() {
    if is_missing() {
        return;
    }
    let mut puzzle = small2((8, 2, 1), &[KEEPER_OF_THE_VALE], &[(TUSK_BOAR2, 1, 5, 2)]);
    puzzle.position.board.iter_mut().find(|unit| unit.id == TUSK_BOAR2).unwrap().exhausted = Some(true);
    puzzle.position.players[0].mana = 5;
    let line = "play 0 1,1; choose 5,2; play 0 6,2; move 6,2 7,2; attack 7,2 8,2";
    assert!(is_needed(&puzzle, line, |part| matches!(part, Part::Play(id) if *id != KEEPER_OF_THE_VALE)));
}
/// A copy in the hand has 1 health, so Kujata kills it as it arrives. One that also swaps places is refused, as the usual one is.
#[test]
fn a_copy_in_the_hand_that_dies_as_it_swaps_is_refused() {
    const KUJATA: u32 = 467;
    const HEARTH_SISTER: u32 = 583;
    let board = [(KUJATA, 1, 2, 3), (HEARTH_SISTER, 1, 2, 1)];
    assert!(is_untried(&small2((8, 4, 20), &[KEEPER_OF_THE_VALE], &board), SECOND));
    assert!(!is_untried(&small2((8, 4, 20), &[KEEPER_OF_THE_VALE], &board[..1]), SECOND));
}
/// A copy of a unit that was silenced has lost the same, in the original too.
#[test]
fn a_copy_of_a_silenced_fighter_is_the_same() {
    const MIRROR_MASTER: u32 = 219;
    const CHROMATIC_COLD: u32 = 20134;
    const PIERCING_MANTIS: u32 = 19040; // Frenzy
    const WHISTLING_BLADE: u32 = 19036;
    for id in [PIERCING_MANTIS, WHISTLING_BLADE] {
        let hand = [CHROMATIC_COLD, MIRROR_MASTER];
        same_as_the_engine(&small((8, 4, 20), &hand, &[(id, 2, 2, 2), (10012, 2, 3, 2)]), FIRST);
    }
}
/// A copy of ours that does something else than fight isn't known, and the model says so.
#[test]
fn what_isnt_known_of_a_copy_of_ours() {
    if is_missing() {
        return;
    }
    const LIGHTCHASER: u32 = 68; // grows when someone is healed
    let puzzle = |id: u32| small2((8, 4, 20), &[MIRAGE_MASTER], &[(id, 1, 2, 2)]);
    let loses_track = |id: u32| {
        let (engine, start) = set_up(&puzzle(id), SECOND);
        Position::read(&engine, &start).unwrap().loses_track()
    };
    assert_eq!([TIGER2, MAKANTOR, LIGHTCHASER].map(loses_track), [false, false, true]);
    same_until_unknown(&puzzle(LIGHTCHASER), SECOND);
}
/// Where ours can also go over to the enemy neither is known.
#[test]
fn an_exchange_with_other_changes_is_refused() {
    const SYNAPTIC_ARBITRAGE: u32 = 20544;
    const THOUGHT_EXCHANGE: u32 = 20381;
    let board = [(TIGER2, 2, 4, 2), (TIGER2, 1, 2, 2)];
    for other in [11258, 20442] {
        assert!(is_untried(&small2((5, 2, 20), &[SYNAPTIC_ARBITRAGE, other], &board), SECOND));
    }
    assert!(is_untried(&small((5, 2, 20), &[THOUGHT_EXCHANGE, 20075], &[(TIGER, 2, 4, 2), (TIGER, 1, 2, 2)]), FIRST));
}
/// A card that takes control of an enemy, with attack that becomes 0 and with Zen'Rui. Zen'Rui can't take who is ours by then, but
/// can take an enemy that only now has little enough attack.
#[test]
fn control_with_other_changes_is_the_same() {
    const DOMINATE_WILL: u32 = 20439;
    const BLINDSCORCH: (u32, u32) = (20075, 20442);
    const ZENRUI: u32 = 11258;
    const CHROMATIC_COLD: u32 = 20494; // silences
    let cheap = [DOMINATE_WILL, ENSLAVE, ZENRUI, CHROMATIC_COLD];
    let near = |mut puzzle: Puzzle| {
        puzzle.position.players[0].at.x = 3;
        puzzle
    };
    let board = [(TIGER2, 2, 4, 2), (TUSK_BOAR2, 2, 4, 3), (TIGER2, 1, 2, 2)];
    let held: [&[u32]; 4] = [
        &[DOMINATE_WILL, BLINDSCORCH.1, BLINDSCORCH.1],
        &[DOMINATE_WILL, ZENRUI, DOMINATE_WILL],
        &[DOMINATE_WILL, ZENRUI, BLINDSCORCH.1, CHROMATIC_COLD],
        &[DOMINATE_WILL, ZENRUI, KEEPER_OF_THE_VALE],
    ];
    std::thread::scope(|scope| {
        for hand in held {
            scope.spawn(move || same_if_cheap(&near(small2((5, 2, 20), hand, &board)), SECOND, &cheap));
        }
        let first = near(small((5, 2, 20), &[ENSLAVE, BLINDSCORCH.0, BLINDSCORCH.0], &[(TIGER, 2, 4, 2), (TIGER, 2, 4, 3)]));
        scope.spawn(move || same_if_cheap(&first, FIRST, &cheap));
    });
}
/// Blindscorch makes attack 0, on either side. What others give still counts, but not what the unit got for this very spell.
#[test]
fn blindscorch_is_the_same() {
    const BLINDSCORCH: (u32, u32) = (20075, 20442);
    const CHAKRI_AVATAR: (u32, u32) = (115, 169); // grows with each of our spells
    const MIZUCHI: u32 = 143;
    const GORE_HORN: u32 = 166;
    const FIRST_SWORD_OF_AKRANE: u32 = 11248; // attack for all others on its side
    const TIGER: u32 = 225;
    const PYROMANCER: u32 = 213;
    const SUNSTONE_TEMPLAR: u32 = 10; // silences whoever it hits
    let first = |board: &[(u32, u8, i32, i32)]| small((4, 3, 9), &[BLINDSCORCH.0, BLINDSCORCH.0], board);
    let second = |board: &[(u32, u8, i32, i32)]| small2((4, 3, 9), &[BLINDSCORCH.1], board);
    all_the_same(vec![
        (first(&[(CHAKRI_AVATAR.0, 1, 3, 2), (MIZUCHI, 2, 4, 2)]), FIRST),
        (first(&[(TIGER, 1, 5, 2), (MIZUCHI, 2, 4, 2)]), FIRST),
        // Whoever has no attack doesn't strike back: not from behind either, and it silences nobody that way.
        (first(&[(PYROMANCER, 1, 5, 2), (SUNSTONE_TEMPLAR, 2, 4, 2)]), FIRST),
        (second(&[(CHAKRI_AVATAR.1, 1, 5, 2), (GORE_HORN, 2, 4, 2)]), SECOND),
        (second(&[(GORE_HORN, 1, 3, 2), (FIRST_SWORD_OF_AKRANE, 2, 4, 2), (GORE_HORN, 2, 3, 3)]), SECOND),
    ]);
}
/// Duelyst II's Entropic Decay destroys all minions in our General's row, on both sides, and hurts no General.
#[test]
fn entropic_decay_is_the_same() {
    const ENTROPIC_DECAY: u32 = 20445;
    let board = [(PLAIN, 1, 3, 2), (PLAIN, 2, 4, 2), (PLAIN, 2, 3, 3), (PLAIN, 1, 1, 0), (PLAIN, 2, 7, 2)];
    all_the_same(vec![
        (small2((2, 1, 9), &[ENTROPIC_DECAY, ENTROPIC_DECAY], &board), SECOND),
        (small2((8, 2, 9), &[ENTROPIC_DECAY], &board), SECOND),
    ]);
}
#[test]
fn advanced_vetruvian_two_is_won() {
    let puzzle = known("duelyst2/puzzles.json", "AdvancedVetruvianChallenge2");
    assert_eq!(answer(&puzzle, SECOND, 0, Luck::None), (Status::Solved, true));
}
/// Shadow Nova puts our creep on four tiles, in place of any tile that is there: the enemy's, a mana tile, or creep of another kind.
#[test]
fn shadow_nova_is_the_same() {
    const NOVA: [u32; 2] = [20051, 20460];
    const COUNTED_CREEP: u32 = 40011;
    const MANA_TILE: u32 = 40001;
    let board = |creep: u32, [ours, theirs]: [u32; 2]| [(creep, 2, 3, 2), (creep, 1, 4, 2), (MANA_TILE, 0, 3, 3), (ours, 1, 2, 2), (theirs, 2, 4, 3)];
    let mut both = small2((8, 4, 4), &[NOVA[1]], &board(COUNTED_CREEP, [PLAIN, PLAIN]));
    both.position.players[0].mana = 6;
    // On the enemy General at the edge, where two kinds of creep and a curse add up.
    let edge = small2((8, 4, 4), &[NOVA[1], 20469], &[(COUNTED_CREEP, 1, 8, 4), (COUNTED_CREEP, 1, 7, 4), (PLAIN, 2, 7, 3)]);
    all_the_same(vec![(small((8, 4, 2), &[NOVA[0]], &board(SHADOW_CREEP, [10205, 10204])), FIRST), (both, SECOND), (edge, SECOND)]);
}
/// Each kind of creep has its own damage. The one that counts leaves itself out, and Abyssal Crawler's own creep can take its place, but
/// only after the damage has been counted.
#[test]
fn each_kind_of_creep_hurts_as_much_as_it_says() {
    if is_missing() {
        return;
    }
    const COUNTED: u32 = 40011;
    const BY_TWO: u32 = 40019;
    const CRAWLER: u32 = 365;
    let ends = |health, board: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small2((8, 4, health), &[], board);
        puzzle.ends_turn = true;
        answer(&puzzle, SECOND, 0, Luck::Chosen).0
    };
    let most = |board: &[(u32, u8, i32, i32)]| (1..8).take_while(|&health| ends(health, board) == Status::Solved).count();
    assert_eq!(most(&[(COUNTED, 1, 8, 4)]), 1);
    assert_eq!(most(&[(COUNTED, 1, 8, 4), (COUNTED, 1, 0, 4), (COUNTED, 1, 1, 4)]), 3);
    assert_eq!(most(&[(COUNTED, 1, 8, 4), (COUNTED, 2, 0, 4), (BY_TWO, 1, 1, 4)]), 1);
    assert_eq!(most(&[(BY_TWO, 1, 8, 4), (BY_TWO, 1, 0, 4), (COUNTED, 1, 1, 4)]), 2);
    assert_eq!(most(&[(COUNTED, 1, 8, 4), (COUNTED, 1, 0, 4), (CRAWLER, 1, 0, 4)]), 2);
}
/// Creep that kills a Blood Siren hurts our General or heals theirs, which the model doesn't follow.
#[test]
fn creep_with_a_unit_that_hurts_as_it_dies_is_not_known_at_the_end() {
    const BLOOD_SIREN: u32 = 370;
    const BY_TWO: u32 = 40019;
    let knows = |board: &[(u32, u8, i32, i32)]| {
        let (engine, start) = set_up(&small2((8, 4, 20), &[], board), SECOND);
        Position::read(&engine, &start).unwrap().knows_end
    };
    assert!(knows(&[(BLOOD_SIREN, 2, 4, 2)]) && knows(&[(BY_TWO, 1, 4, 2)]));
    assert!(!knows(&[(BLOOD_SIREN, 2, 4, 2), (BY_TWO, 1, 0, 4)]));
}
/// Two of them make one minion 4 cheaper. A spell in between doesn't use that up, and a minion that costs nothing does.
#[test]
fn darkfire_sacrifice_is_the_same() {
    const DARK_SACRIFICE: u32 = 20059;
    const DARKFIRE_SACRIFICE: u32 = 20465;
    const DRAGONBONE_GOLEM: u32 = 11174; // costs 7
    const CRAWLER: u32 = 365; // costs 1
    const DAEMONIC_LURE: u32 = 20458;
    let board = [(CRAWLER, 1, 2, 2), (CRAWLER, 1, 2, 3), (PLAIN, 2, 6, 2)];
    let with_mana = |mut puzzle: Puzzle, mana: i32| {
        puzzle.position.players[0].mana = mana;
        puzzle
    };
    all_the_same(vec![
        (with_mana(small2((8, 4, 9), &[DARKFIRE_SACRIFICE, DARKFIRE_SACRIFICE, DRAGONBONE_GOLEM], &board), 3), SECOND),
        (with_mana(small2((8, 4, 9), &[DARKFIRE_SACRIFICE, CRAWLER, DAEMONIC_LURE], &board), 2), SECOND),
        (with_mana(small((8, 4, 9), &[DARK_SACRIFICE, 10205], &[(10205, 1, 2, 2), (10204, 2, 4, 2)]), 2), FIRST),
    ]);
}
/// The solver finds a win by itself in 40 s on a fast machine, which is too long for GitHub's. So only the line that is known.
#[test]
fn the_known_win_of_advanced_abyssian_one_is_a_win() {
    if is_missing() {
        return;
    }
    let puzzle = known("duelyst2/puzzles.json", "AdvancedAbyssianChallenge1");
    let (engine, start) = set_up(&puzzle, SECOND);
    let position = Position::read(&engine, &start).unwrap();
    assert!(position.knows_end);
    // Without the end of the turn.
    let line = orders_of(&engine, &start, &puzzle.solution[..puzzle.solution.len() - 1]).unwrap();
    let mut game = Game::new(&position, line.len(), Luck::None, true);
    line.iter().enumerate().for_each(|(step, order)| game.must_do(step, order));
    game.must_win_by_the_end();
    let settings = Settings { seconds: 100.0, threads: 4, seed: 1, log: false, all: false, preparation: Preparation::Usual };
    assert_eq!(solve_or_remember(&game.model.bytes(), settings).unwrap().status, Status::Solved);
}
/// Creep hurts as the turn ends, when an enemy that is immune for this turn still is.
#[test]
fn creep_under_an_immune_enemy_is_the_same() {
    const BOUNDLESS_COURAGE: u32 = 20498;
    const BY_TWO: u32 = 40019;
    all_the_same(vec![(small2((8, 4, 1), &[BOUNDLESS_COURAGE], &[(PLAIN, 1, 7, 4), (BY_TWO, 1, 8, 4)]), SECOND)]);
}
/// It costs too much to play once it is back in the hand, unless one waits there that makes it cheaper.
#[test]
fn a_dying_wish_that_comes_back_cheaper_is_refused() {
    const CARRION_COLLECTOR: u32 = 270310;
    const MALICIOUS_WISP: u32 = 270312;
    const HAILSTONE_PRISON: u32 = 20505;
    let with = |hand: &[u32], board: &[(u32, u8, i32, i32)]| {
        let mut puzzle = small2((8, 4, 20), hand, board);
        puzzle.position.players[0].mana = 2;
        puzzle
    };
    let wisp = [(MALICIOUS_WISP, 1, 5, 4)];
    assert!(is_untried(&with(&[CARRION_COLLECTOR, HAILSTONE_PRISON], &wisp), SECOND));
    assert!(is_untried(&with(&[HAILSTONE_PRISON], &[wisp[0], (CARRION_COLLECTOR, 1, 2, 2)]), SECOND));
    assert!(!is_untried(&with(&[HAILSTONE_PRISON], &wisp), SECOND));
}
/// The model doesn't follow Red Synja when its General is hurt, but once it is something else that doesn't matter.
#[test]
fn absorbed_damage_after_red_synja_is_gone_is_the_same() {
    const RED_SYNJA: u32 = 11221;
    const ONYX_BEAR_SEAL: u32 = 20430;
    const ARCLYTE_REGALIA: u32 = 30103;
    let puzzle = small2((8, 4, 20), &[ONYX_BEAR_SEAL], &[(RED_SYNJA, 2, 5, 0), (PLAIN, 1, 7, 4)]);
    same_until_unknown(&with_theirs(puzzle, ARCLYTE_REGALIA), SECOND);
}
/// Blood Rage counts whoever was hurt this turn on either side, whatever by: blows and answers with Blast and Frenzy, spells, a
/// new minion that was cheaper, and what a death brings. Twice in hand, so that each is compared after more of it.
#[test]
fn blood_rage_counts_all_damage() {
    const BLOOD_RAGE: u32 = 20531;
    const TEMPEST: u32 = 20405;
    const DIRETIDE_FRENZY: u32 = 20477;
    const KUJATA: u32 = 467;
    const ELUCIDATOR: u32 = 465;
    const SCARAB: u32 = 266; // Blast
    const PORTAL_GUARDIAN: u32 = 278; // Frenzy
    const BLOOD_SIREN: u32 = 370;
    const WAR_TALON: u32 = 11282;
    const TUSK_BOAR: u32 = 175;
    const ENVY: u32 = 11234; // ranged
    let twice = [BLOOD_RAGE, BLOOD_RAGE];
    let with = |card: u32| [BLOOD_RAGE, BLOOD_RAGE, card];
    all_the_same(vec![
        (small2((4, 3, 20), &twice, &[(TUSK_BOAR, 1, 3, 2), (PORTAL_GUARDIAN, 1, 3, 3), (TUSK_BOAR, 2, 4, 2)]), SECOND),
        (small2((5, 2, 20), &twice, &[(SCARAB, 1, 2, 2), (TUSK_BOAR, 2, 3, 2), (PORTAL_GUARDIAN, 2, 4, 2)]), SECOND),
        // Two that Blast hits strike back.
        (small2((8, 4, 20), &twice, &[(SCARAB, 1, 2, 2), (ENVY, 2, 3, 2), (ENVY, 2, 4, 2)]), SECOND),
        (small2((8, 4, 20), &with(TEMPEST), &[(BLOOD_SIREN, 1, 2, 2), (BLOOD_SIREN, 2, 3, 2), (SCARAB, 2, 3, 3)]), SECOND),
        (small2((8, 4, 20), &with(ELUCIDATOR), &[(KUJATA, 1, 2, 2), (KUJATA, 1, 1, 3), (TUSK_BOAR, 2, 3, 2)]), SECOND),
        (small2((8, 4, 20), &with(DIRETIDE_FRENZY), &[(TUSK_BOAR, 1, 3, 2), (TUSK_BOAR, 2, 4, 2), (KUJATA, 2, 4, 3)]), SECOND),
    ]);
    // Trample hurts the General in the same blow.
    assert!(is_untried(&small2((8, 4, 20), &twice, &[(WAR_TALON, 1, 3, 2)]), SECOND));
}
/// Each of two copies has what the other has: a cheaper next minion, another artifact card, and what the enemy's grow by.
#[test]
fn copies_of_ours_near_enemies_that_grow_are_the_same() {
    const FRACTAL_REPLICATION: u32 = 20474;
    const KUJATA: u32 = 467;
    const MANAFORGER: u32 = 11177;
    const ELUCIDATOR: u32 = 465;
    const SIPHON_ENERGY: u32 = 20440;
    const PORTAL_GUARDIAN: u32 = 278;
    all_the_same(vec![
        (small2((8, 4, 20), &[FRACTAL_REPLICATION, ELUCIDATOR], &[(KUJATA, 1, 2, 2), (PORTAL_GUARDIAN, 2, 3, 2)]), SECOND),
        (small2((8, 4, 20), &[FRACTAL_REPLICATION, SIPHON_ENERGY, SIPHON_ENERGY], &[(MANAFORGER, 1, 2, 2), (PORTAL_GUARDIAN, 2, 3, 2)]), SECOND),
    ]);
}
/// The enemy General gets an artifact when a Wind Shrike of theirs dies, whole even if the same blow hurts the General, and
/// strikes back harder from then on. Not if the Shrike is silenced.
#[test]
fn an_artifact_that_a_death_brings_is_the_same() {
    const WIND_SHRIKE: u32 = 265;
    const INNER_FOCUS: u32 = 20553;
    const PORTAL_GUARDIAN: u32 = 278; // Frenzy
    const CHROMATIC_COLD: u32 = 20494; // silences
    const TUSK_BOAR: u32 = 175;
    all_the_same(vec![
        (small2((4, 2, 20), &[INNER_FOCUS], &[(PORTAL_GUARDIAN, 1, 3, 2), (WIND_SHRIKE, 2, 4, 3), (WIND_SHRIKE, 2, 4, 1)]), SECOND),
        (small2((3, 2, 20), &[CHROMATIC_COLD, TUSK_BOAR], &[(TUSK_BOAR, 1, 2, 3), (WIND_SHRIKE, 2, 3, 3)]), SECOND),
    ]);
    // Of ours the model doesn't follow it.
    same_until_unknown(&small2((8, 4, 20), &[], &[(WIND_SHRIKE, 1, 2, 3), (TUSK_BOAR, 2, 3, 2)]), SECOND);
}
/// The solver finds a win by itself in a minute on a fast machine, too long for GitHub's. So only the line that is known, in which
/// Wind Shrikes die and bring artifacts.
#[test]
fn the_known_win_of_medium_magmar_one_is_a_win() {
    if is_missing() {
        return;
    }
    let puzzle = known("duelyst2/puzzles.json", "MediumMagmarChallenge1");
    let (engine, start) = set_up(&puzzle, SECOND);
    let position = Position::read(&engine, &start).unwrap();
    let line = orders_of(&engine, &start, &puzzle.solution).unwrap();
    let mut game = Game::new(&position, line.len(), Luck::None, true);
    line.iter().enumerate().for_each(|(step, order)| game.must_do(step, order));
    game.must_win();
    let settings = Settings { seconds: 100.0, threads: 4, seed: 1, log: false, all: false, preparation: Preparation::Usual };
    assert_eq!(solve_or_remember(&game.model.bytes(), settings).unwrap().status, Status::Solved);
}
/// A card that comes back to the hand and costs more than there can be isn't among those that the model looks at. That it wouldn't be
/// tried with another in hand is no mistake then. With enough mana the start is refused.
#[test]
fn what_comes_back_too_dear_is_no_difference() {
    const VOICE_OF_THE_WIND: u32 = 515; // costs 4, and waits for new minions
    const ICE_CAGE: u32 = 20160;
    const LUX_IGNIS: u32 = 10973; // costs 5
    let with_mana = |mana: i32| {
        let mut puzzle = small((8, 4, 20), &[ICE_CAGE, VOICE_OF_THE_WIND], &[(LUX_IGNIS, 1, 5, 2)]);
        puzzle.position.players[0].mana = mana;
        puzzle
    };
    assert!(is_untried(&with_mana(5), FIRST) && !is_untried(&with_mana(4), FIRST));
    same_until_unknown(&with_mana(4), FIRST);
}
/// Creep that kills the enemy General wins, unless a unit does something as it is hurt or dies there: Eclipse hurts our General as well.
/// The model has to know of each of those that it doesn't know the end of the turn. Needs no solver.
#[test]
fn whoever_reacts_to_creep_makes_the_end_unknown() {
    const ECLIPSE: u32 = 11250;
    let (mut unknown, mut wrong) = (Vec::new(), Vec::new());
    for (cards, creep, damage, plain) in [(FIRST, 40004, 1, 10012), (SECOND, 40019, 2, PLAIN)] {
        let make = if cards == FIRST { small } else { small2 };
        let (engine, _) = set_up(&make((8, 4, 20), &[], &[]), cards);
        // Some walls have no health.
        let units = engine.context.cards.values().filter(|card| card.kind == Kind::Unit && !card.general && card.hp > 0);
        let ids: Vec<u32> = units.map(|card| card.id).collect();
        let mut known = 0;
        for (id, player) in ids.into_iter().flat_map(|id| [(id, 1), (id, 2)]) {
            for (weak, is_first) in [(false, false), (false, true), (true, false), (true, true)] {
                let mut board = vec![(id, player, 7, 4), (plain, 2, 7, 3), (creep, 1, 7, 3), (creep, 1, 8, 4)];
                board.insert(if is_first { 2 } else { 4 }, (creep, 1, 7, 4));
                let mut puzzle = make((8, 4, damage), &[], &board);
                puzzle.position.players[0].at = serde_json::from_value(json!({"x": 6, "y": 3})).unwrap();
                puzzle.position.players[0].health = Some(1);
                if weak {
                    puzzle.position.board.iter_mut().take(2).for_each(|unit| unit.health = Some(1));
                }
                let start = engine.create_position(&puzzle.position, None).unwrap();
                let Ok(position) = Position::read(&engine, &start) else { continue };
                if !position.knows_end {
                    unknown.push((cards, id));
                    continue;
                }
                known += 1;
                let ends = results(&engine, &start, &Command::EndTurn);
                if !ends.iter().all(|end| outcome_of_end(end) == Seen::Over(true, false)) {
                    wrong.push(format!("{} {id} of player {player}, weak: {weak}, first: {is_first}", engine.context.definition(id).name));
                }
            }
        }
        assert!(known > 1000, "{known}");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(unknown.contains(&(SECOND, ECLIPSE)));
}
/// Whoever hurts these is silenced at once. Portal Guardian loses the attack that it had gained, and does nothing to the General next.
#[test]
fn an_attacker_silenced_between_two_hits_doesnt_win() {
    const TETHERMANCER: u32 = 11025;
    const VERDKIN: u32 = 11311;
    let guardian = |id: u32| (id, 1, 7, 3);
    for (puzzle, cards) in [
        (small((8, 4, 1), &[10012], &[guardian(221), (TETHERMANCER, 2, 7, 4)]), FIRST),
        (small2((8, 4, 1), &[PLAIN], &[guardian(278), (VERDKIN, 2, 7, 4)]), SECOND),
    ] {
        same_until_unknown(&puzzle, cards);
    }
}
/// War Talon tramples when it strikes back. If a Blast hits another too that has already killed the attacker, less is left over.
#[test]
fn trample_after_another_has_struck_back_isnt_followed() {
    const PYROMANCER: u32 = 270;
    const WAR_TALON: u32 = 11282;
    const FIRE_SPITTER: u32 = 11166;
    let board = [(PYROMANCER, 1, 4, 1), (WAR_TALON, 2, 3, 1), (FIRE_SPITTER, 2, 1, 1)];
    same_until_unknown(&small2((8, 4, 20), &[], &board), SECOND);
    // Alone it is followed.
    same_as_the_engine(&small2((8, 4, 20), &[], &board[..2]), SECOND);
}
/// Gambler can shoot again and again at a minion that it doesn't hurt. That has no end, but listing what can happen has.
#[test]
fn what_chance_can_repeat_for_ever_is_listed_soon() {
    const GAMBLER: u32 = 11122;
    const GAUJ: u32 = 11081;
    let (engine, start) = set_up(&small((8, 4, 20), &[], &[(GAMBLER, 1, 2, 2), (GAUJ, 2, 4, 2)]), FIRST);
    let at = |x| duelyst_kernel::types::Position { x, y: 2 };
    let began = std::time::Instant::now();
    let after = results(&engine, &start, &Command::Attack { from: at(2), to: at(4) });
    assert_eq!(after.len(), MOST_WAYS); // so that it is known that some were left out
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
}
/// Deepfire Devourer destroys our other minions next to it, and grows for each. Whoever else watches hears of all of them.
#[test]
fn neighbours_are_sacrificed() {
    const DEVOURER: u32 = 312;
    const SHADOWDANCER: u32 = 318;
    const WRAITHLING: u32 = 315;
    const TIGER: u32 = 10012;
    const YOUNG_SILITHAR: u32 = 412;
    let far = (8, 4, 20);
    // Two of ours, one too far away, an enemy, and our General: only the first two die.
    let board = [(WRAITHLING, 1, 2, 1), (TIGER, 1, 3, 2), (TIGER, 1, 5, 4), (TIGER, 2, 3, 3)];
    same_as_the_engine(&small(far, &[DEVOURER], &board), FIRST);
    // With a second one, which the first can be sacrificed to with all that it has gained.
    same_as_the_engine(&small(far, &[DEVOURER, DEVOURER], &board[..2]), FIRST);
    // Shadowdancer hurts their General for each that dies, from where it is safe.
    let away = [(SHADOWDANCER, 1, 0, 0), (WRAITHLING, 1, 2, 1), (WRAITHLING, 1, 2, 3)];
    same_until_unknown(&small(far, &[DEVOURER], &away), FIRST);
    if is_missing() {
        return;
    }
    assert_eq!(answer(&small((8, 4, 2), &[DEVOURER], &away), FIRST, 0, Luck::None), (Status::Solved, true));
    assert_eq!(answer(&small((8, 4, 3), &[DEVOURER], &away), FIRST, 0, Luck::None).0, Status::Impossible);
    // If it dies as well, it depends on the tiles which deaths it hears of. The model says that it doesn't know.
    let near = small(far, &[DEVOURER], &[(SHADOWDANCER, 1, 2, 1), (WRAITHLING, 1, 2, 3)]);
    let (engine, start) = set_up(&near, FIRST);
    assert!(Position::read(&engine, &start).unwrap().loses_track());
    same_until_unknown(&near, FIRST);
    // What a sacrificed minion leaves could watch for deaths too.
    assert!(is_untried(&small(far, &[DEVOURER], &[(SHADOWDANCER, 1, 0, 0), (YOUNG_SILITHAR, 1, 2, 1)]), FIRST));
}
/// Shadowspawn puts two Wraithlings on tiles by chance next to our General. Without luck a win may only rely on what is so in any case.
#[test]
fn several_come_by_chance() {
    const SHADOWSPAWN: u32 = 20180;
    const WIND_SHROUD: u32 = 20178; // one
    const DEVOURER: u32 = 312; // destroys our minions next to it
    const SHADOWDANCER: u32 = 318; // hurts the enemy General for each
    const SABERSPINE_TIGER: u32 = 10012; // rush
    const GRUNT: u32 = 10204; // does nothing else
    let dancer = [(SHADOWDANCER, 1, 0, 0)];
    let crowd = [(SHADOWDANCER, 1, 0, 0), (GRUNT, 2, 2, 1), (GRUNT, 1, 2, 2), (GRUNT, 2, 2, 3), (GRUNT, 2, 1, 1), (GRUNT, 1, 1, 3)];
    same_as_the_engine(&small((8, 4, 20), &[SHADOWSPAWN, DEVOURER], &dancer), FIRST);
    same_as_the_engine(&small((8, 4, 20), &[SHADOWSPAWN, WIND_SHROUD, SHADOWSPAWN], &crowd), FIRST);
    if is_missing() {
        return;
    }
    let solve = |puzzle: &Puzzle, luck| answer(puzzle, FIRST, 0, luck);
    // Our General goes away, and Deepfire Devourer to where it was. There both Wraithlings are next to it, wherever they are.
    let sacrifice = |health| small((8, 4, health), &[SHADOWSPAWN, DEVOURER], &dancer);
    assert_eq!(solve(&sacrifice(2), Luck::None), (Status::Solved, true));
    assert_eq!(solve(&sacrifice(3), Luck::None).0, Status::Impossible);
    // Only from a Wraithling in front of our General does the tiger come far enough.
    let lucky = small((8, 2, 3), &[SHADOWSPAWN, SABERSPINE_TIGER], &[]);
    assert_eq!(solve(&lucky, Luck::Chosen).0, Status::Solved);
    assert_eq!(solve(&lucky, Luck::None).0, Status::Impossible);
    // The only free tile is that one, so there one comes for sure. Our General can't leave.
    let around =
        [(SHIELDMASTER, 2, 0, 2), (GRUNT, 2, 0, 1), (GRUNT, 2, 0, 3), (GRUNT, 2, 1, 1), (GRUNT, 2, 1, 3), (GRUNT, 2, 2, 1), (GRUNT, 2, 2, 3)];
    assert_eq!(solve(&small((6, 2, 3), &[SHADOWSPAWN, SABERSPINE_TIGER], &around), Luck::None), (Status::Solved, true));
    assert_eq!(solve(&small((6, 2, 3), &[SABERSPINE_TIGER], &around), Luck::Chosen).0, Status::Impossible);
    // Of two free tiles it is one, and the tiger can come next to both of them.
    let shroud = |around: &[(u32, u8, i32, i32)]| small((6, 2, 3), &[WIND_SHROUD, SABERSPINE_TIGER], around);
    assert_eq!(solve(&shroud(&around[..6]), Luck::None), (Status::Solved, true));
    // If the other one is at the side of our General, the tiger can't.
    let mut side = around.to_vec();
    side.retain(|&(_, _, x, y)| (x, y) != (1, 3));
    assert_eq!(solve(&shroud(&side), Luck::Chosen).0, Status::Solved);
    assert_eq!(solve(&shroud(&side), Luck::None).0, Status::Impossible);
}
/// What the model may do once some have come by chance, and what it may not, with Deepfire Devourer that destroys our minions next to it, and
/// Shadowdancer that hurts the enemy General for each.
#[test]
fn nothing_relies_on_who_came_by_chance() {
    const SHADOWSPAWN: u32 = 20180;
    const DEVOURER: u32 = 312;
    const SHADOWDANCER: u32 = 318;
    const DARK_SACRIFICE: u32 = 20059; // destroys one of our minions
    const GRUNT: u32 = 10204;
    if is_missing() {
        return;
    }
    let with = |theirs: (i32, i32, i32), hand: &[u32], ours: &[(u32, i32, i32)], blocked: &[(i32, i32)]| {
        let mut board = vec![(SHADOWDANCER, 1, 0, 0)];
        board.extend(ours.iter().map(|&(id, x, y)| (id, 1, x, y)));
        board.extend(blocked.iter().map(|&(x, y)| if (x, y) == (0, 2) { (SHIELDMASTER, 2, x, y) } else { (GRUNT, 2, x, y) }));
        small(theirs, hand, &board)
    };
    let only_by_luck = |puzzle: &Puzzle| {
        assert_eq!(answer(puzzle, FIRST, 0, Luck::Chosen).0, Status::Solved);
        assert_eq!(answer(puzzle, FIRST, 0, Luck::None).0, Status::Impossible);
    };
    // A Wraithling can only be destroyed by a card if it is known where it is.
    let sides = [(0, 1), (0, 2), (0, 3), (1, 1), (1, 3), (2, 1), (2, 3)];
    let hand = [SHADOWSPAWN, DARK_SACRIFICE];
    assert_eq!(answer(&with((8, 4, 1), &hand, &[], &sides), FIRST, 0, Luck::None), (Status::Solved, true));
    only_by_luck(&with((8, 4, 1), &hand, &[], &[]));
    // Our General can't leave, and next to the golem there needn't be any.
    only_by_luck(&with((8, 4, 3), &[SHADOWSPAWN, DEVOURER], &[(GRUNT, 4, 2)], &[(0, 2)]));
    // Our General can't go where one may be. It has to hit the enemy General as well.
    let blocked = [(0, 1), (0, 3), (1, 1), (1, 3), (3, 1), (3, 3)];
    only_by_luck(&with((3, 2, 4), &[SHADOWSPAWN, DEVOURER], &[], &blocked));
    // The second time there needn't be room for both.
    let blocked = [(0, 1), (0, 3), (1, 3), (3, 1), (3, 3), (4, 1), (4, 2), (4, 3)];
    only_by_luck(&with((8, 4, 4), &[SHADOWSPAWN, SHADOWSPAWN, DEVOURER], &[], &blocked));
}
/// Where a unit has come by chance decides whom Sunriser hurts when someone is healed, and who has more attack next to our General. The
/// model would take the tile that suits it.
#[test]
fn what_depends_on_a_tile_by_chance_is_refused() {
    const SHADOWSPAWN: u32 = 20180;
    const WIND_SHROUD: u32 = 20178;
    const SUNRISER: u32 = 22; // hurts the enemies next to it whenever anyone is healed
    const INDOMITABLE_WILL: u32 = 30001; // attack for the minions next to our General
    const PLASMA_STORM: u32 = 20122; // kills whoever has at most 3 attack
    const SHADOWDANCER: u32 = 318;
    assert!(is_untried(&small((8, 4, 20), &[SHADOWSPAWN], &[(SUNRISER, 2, 3, 2)]), FIRST));
    let dancer = [(SHADOWDANCER, 1, 0, 0)];
    assert!(is_untried(&small((8, 4, 1), &[INDOMITABLE_WILL, WIND_SHROUD, PLASMA_STORM], &dancer), FIRST));
}
/// The cards as MediumAbyssianChallenge1Changed has them: Abyssal Crawler leaves Shadow Creep where it dies and Abyssal Juggernaut where it
/// kills, and each Shadow Creep does as much damage as there are of them.
#[test]
fn creep_that_does_more_the_more_there_is() {
    const SHADOW_NOVA: u32 = 20051; // costs 7
    const VOID_PULSE: u32 = 20052;
    const CRAWLER: u32 = 308;
    const JUGGERNAUT: u32 = 309;
    const DARK_SIREN: u32 = 313; // hurts everyone next to it
    const SHADOWDANCER: u32 = 318;
    const CREEP: u32 = 40004;
    const KOMODO_CHARGER: u32 = 10018; // 1/3
    const GOLEM: u32 = 10204; // 4/9
    let puzzle = known("parity/changed-puzzles.json", "MediumAbyssianChallenge1Changed");
    let cards = &puzzle.cards;
    let changed =
        |theirs, hand: &[u32], board: &[(u32, u8, i32, i32)]| Puzzle { cards: cards.clone(), ends_turn: true, ..small(theirs, hand, board) };
    same_as_the_engine(&puzzle, FIRST);
    let fight = [(JUGGERNAUT, 1, 3, 2), (CRAWLER, 1, 3, 3), (KOMODO_CHARGER, 2, 4, 2), (GOLEM, 2, 4, 3), (CREEP, 1, 4, 3), (SHADOWDANCER, 1, 1, 0)];
    same_as_the_engine(&changed((5, 2, 9), &[VOID_PULSE], &fight), FIRST);
    // The second charger dies of the curse of the first, not of the Juggernaut.
    let cursed = [(JUGGERNAUT, 1, 3, 2), (KOMODO_CHARGER, 2, 4, 2), (KOMODO_CHARGER, 2, 5, 2), (GOLEM, 2, 5, 3)];
    same_as_the_engine(&changed((8, 4, 20), &[CURSE_OF_AGONY], &cursed), FIRST);
    // The golem survives the Juggernaut's blow, and then dies of the charger's curse.
    const DIRETIDE_FRENZY: u32 = 20113;
    let mut swept = changed((8, 4, 20), &[DIRETIDE_FRENZY, CURSE_OF_AGONY], &[(JUGGERNAUT, 1, 3, 2), (KOMODO_CHARGER, 2, 4, 2), (GOLEM, 2, 4, 3)]);
    swept.position.board[2].health = Some(5);
    same_as_the_engine(&swept, FIRST);
    // Shadowdancer comes back as the turn ends, and still hears of the deaths by creep.
    let knows_end = |hand: &[u32]| {
        let (engine, start) = set_up(&small((8, 4, 1), hand, &[(SHADOWDANCER, 1, 2, 2), (KOMODO_CHARGER, 2, 5, 2), (CREEP, 1, 5, 2)]), FIRST);
        Position::read(&engine, &start).unwrap().knows_end
    };
    assert!(knows_end(&[]) && !knows_end(&[CONSUMING_REBIRTH]));
    // One of those that it hurts watches for deaths. If it dies along with others, it depends on the tiles which it hears of.
    let mut siren = changed((8, 4, 20), &[DARK_SIREN], &[(SHADOWDANCER, 1, 2, 1), (CRAWLER, 1, 2, 3), (KOMODO_CHARGER, 2, 3, 3)]);
    siren.position.board.iter_mut().for_each(|unit| unit.health = Some(1));
    same_until_unknown(&siren, FIRST);
    let (engine, start) = set_up(&siren, FIRST);
    assert!(Position::read(&engine, &start).unwrap().loses_track());
    if is_missing() {
        return;
    }
    // The enemy General dies along with Shadowdancer, so it doesn't matter what that hears of.
    let mut last = changed((0, 0, 1), &[DARK_SIREN], &[(SHADOWDANCER, 1, 1, 0), (11, 2, 2, 1)]);
    last.position.players[0].at = serde_json::from_value(json!({"x": 8, "y": 4})).unwrap();
    last.position.board[0].health = Some(1);
    assert_eq!(answer(&last, FIRST, 0, Luck::None), (Status::Solved, true));
    let result = |health, board: &[(u32, u8, i32, i32)]| answer(&changed((8, 4, health), &[SHADOW_NOVA], board), FIRST, 0, Luck::None);
    // Each of the four does 4 damage, and Shadowdancer 1 more for the charger that dies with it.
    let near = [(KOMODO_CHARGER, 2, 8, 3), (SHADOWDANCER, 1, 0, 0)];
    assert_eq!(result(4, &near[..1]), (Status::Solved, true));
    assert_eq!(result(5, &near[..1]).0, Status::Impossible);
    assert_eq!(result(5, &near), (Status::Solved, true));
    assert_eq!(result(6, &near).0, Status::Impossible);
    // Nobody hears of one that survives.
    assert_eq!(result(5, &[(GOLEM, 2, 8, 3), (SHADOWDANCER, 1, 0, 0)]).0, Status::Impossible);
    // The Juggernaut makes a fifth where it kills.
    let more = [(KOMODO_CHARGER, 2, 5, 2), (JUGGERNAUT, 1, 3, 2)];
    assert_eq!(result(5, &more), (Status::Solved, true));
    assert_eq!(result(6, &more).0, Status::Impossible);
}
/// The cards as printed: Abyssal Juggernaut grows with our Shadow Creep, Dark Siren takes attack away for the turn, and Abyssal Crawler
/// makes creep next to itself as the turn ends, which is too late to hurt anyone.
#[test]
fn a_unit_that_counts_creep_and_less_attack_are_the_same() {
    const SHADOW_NOVA: u32 = 20051;
    const FLASH_REINCARNATION: u32 = 20112; // the next minion costs less and is hurt by 2
    const CRAWLER: u32 = 308;
    const JUGGERNAUT: u32 = 309; // 3/3
    const DARK_SIREN: u32 = 313;
    const CREEP: u32 = 40004;
    const KOMODO_CHARGER: u32 = 10018; // 1/3
    const SILVERGUARD_KNIGHT: u32 = 11; // 1/5, and 2 more attack next to its General
    const CREEP_2: u32 = 40019;
    const JUGGERNAUT_2: u32 = 366; // 1/1
    const HORRIFIC_VISAGE: u32 = 20340; // 4 less attack for all enemies
    const NATURAL_SELECTION: u32 = 20125;
    const DRAIN_MORALE: u32 = 20534; // 1 less attack for everyone
    const SILVERGUARD_SQUIRE: u32 = 61; // 1/4
    const KUJATA: u32 = 467; // our minions cost 1 less and are hurt by 1 as they arrive
    const LIGHTBENDER: u32 = 10306;
    let puzzle = known("parity/unsolved-puzzles.json", "MediumAbyssianChallenge1");
    // As it arrives, with creep there already and some that comes later, and hurt or silenced.
    let grows = [(JUGGERNAUT, 1, 3, 2), (KOMODO_CHARGER, 2, 4, 2), (CREEP, 1, 6, 0), (CREEP, 1, 6, 1), (10, 2, 3, 3)];
    let less = [(JUGGERNAUT, 1, 4, 1), (SILVERGUARD_KNIGHT, 2, 4, 2), (KOMODO_CHARGER, 2, 3, 3)];
    let weak = [(CREEP_2, 1, 7, 0), (CREEP_2, 1, 7, 1), (SILVERGUARD_SQUIRE, 2, 5, 2)];
    // One that is hurt as it arrives has grown by then.
    let flash = [(CREEP, 1, 6, 0), (CREEP, 1, 6, 1), (KOMODO_CHARGER, 2, 4, 2)];
    all_the_same(vec![
        (puzzle, FIRST),
        (small((8, 4, 20), &[SHADOW_NOVA, JUGGERNAUT], &grows), FIRST),
        (small((5, 2, 20), &[DARK_SIREN, DARK_SIREN], &less), FIRST),
        (small2((8, 4, 20), &[JUGGERNAUT_2, DRAIN_MORALE], &weak), SECOND),
        // Attack below 0 is as little as 0 for a card that asks for the weakest.
        (small((8, 4, 20), &[HORRIFIC_VISAGE, NATURAL_SELECTION], &[(KOMODO_CHARGER, 2, 5, 2), (21, 2, 5, 3), (10205, 1, 2, 2)]), FIRST),
        (small((8, 4, 20), &[FLASH_REINCARNATION, JUGGERNAUT], &flash), FIRST),
    ]);
    // One of them could die if there is less creep. That isn't known.
    assert!(is_untried(&small((8, 4, 20), &[LIGHTBENDER], &grows), FIRST));
    assert!(is_untried(&small2((8, 4, 20), &[JUGGERNAUT_2], &[(KUJATA, 1, 2, 2), (CREEP_2, 1, 7, 0)]), SECOND));
    // Nor is attack that follows health, for one that has lost some before.
    const DIVINE_BOND: u32 = 20416;
    const HEARTH_SISTER: u32 = 583; // 3/2
    let bond = |by: i32| {
        let mut puzzle = small2((8, 4, 20), &[DIVINE_BOND], &[(HEARTH_SISTER, 2, 2, 2)]);
        puzzle.position.board[0].buffs = serde_json::from_value(json!({"atk": by})).unwrap();
        is_untried(&puzzle, SECOND)
    };
    assert!(bond(-1) && !bond(1));
    if is_missing() {
        return;
    }
    // 3 attack, 4 more for the creep, and 2 for that which is there.
    let result = |health, hand: &[u32]| {
        let board = [(JUGGERNAUT, 1, 6, 4), (CREEP, 1, 0, 0), (CREEP, 1, 0, 1)];
        answer(&small((8, 4, health), hand, &board), FIRST, 0, Luck::None)
    };
    assert_eq!(result(9, &[SHADOW_NOVA]), (Status::Solved, true));
    assert_eq!(result(10, &[SHADOW_NOVA]).0, Status::Impossible);
    assert_eq!(result(5, &[]), (Status::Solved, true));
    assert_eq!(result(6, &[]).0, Status::Impossible);
    // What Crawler makes as the turn ends comes too late.
    let crawls = |creep: bool| {
        // Too far away to attack.
        let board = [(CRAWLER, 1, 4, 2), (CREEP, 1, 8, 4)];
        let mut puzzle = small((8, 4, 1), &[], &board[..if creep { 2 } else { 1 }]);
        puzzle.ends_turn = true;
        answer(&puzzle, FIRST, 0, Luck::Chosen).0
    };
    assert_eq!((crawls(true), crawls(false)), (Status::Solved, Status::Impossible));
}
/// With Mind Steal in hand the model doesn't follow an enemy that jumps, but it does once that card is played. That it doesn't know
/// from the start how such a line goes on is no mistake.
#[test]
fn a_line_can_be_followed_only_after_a_card_is_played() {
    if is_missing() {
        return;
    }
    const MIND_STEAL: u32 = 20488;
    const CHAOS_ELEMENTAL: u32 = 11227; // has 4 health
    const ZEN_RUI: u32 = 11258; // has 4 attack
    let puzzle = small2((3, 3, 5), &[MIND_STEAL], &[(ZEN_RUI, 1, 2, 1), (CHAOS_ELEMENTAL, 2, 4, 2)]);
    let (engine, start) = set_up(&puzzle, SECOND);
    let line = orders_of(&engine, &start, &read_line("play 0 2,2; move 2,1 4,1; attack 4,1 4,2").unwrap()).unwrap();
    let states = states_of(&engine, start, &line).unwrap();
    assert!(!Position::read(&engine, &states[0]).unwrap().is_plain() && Position::read(&engine, &states[1]).unwrap().is_plain());
    assert_eq!(along(&engine, &line, &states, true), Ok(None));
}
/// A minion that only lives by the health that it was given goes by the silence of Chromatic Cold, before that can hurt it. So
/// Storm Kage gives no card for it.
#[test]
fn what_goes_by_a_silence_is_not_hurt() {
    const STORM_KAGE: u32 = 172;
    const CHROMATIC_COLD: u32 = 20494;
    let at_health = |health: i32| {
        let mut puzzle = small2((8, 2, 20), &[CHROMATIC_COLD], &[(STORM_KAGE, 1, 2, 2)]);
        let given = json!({"id": TIGER2, "player": 2, "at": {"x": 4, "y": 2}, "health": health, "buffs": {"atk": 0, "health": 2}});
        puzzle.position.board.push(serde_json::from_value(given).unwrap());
        (puzzle, SECOND)
    };
    all_the_same((1..=4).map(at_health).collect());

    // An egg goes back to 1 health, whoever is in it.
    const EGG_MORPH: u32 = 20489;
    const GREATER_FORTITUDE: u32 = 20480; // gives 2 health
    const EMERALD_REJUVENATOR: u32 = 11259; // has 4 health
    if !is_missing() {
        let hand = [EGG_MORPH, GREATER_FORTITUDE, CHROMATIC_COLD];
        let puzzle = small2((8, 2, 20), &hand, &[(STORM_KAGE, 1, 2, 4), (EMERALD_REJUVENATOR, 2, 2, 2)]);
        let (engine, start) = set_up(&puzzle, SECOND);
        let line = orders_of(&engine, &start, &read_line("play 0 2,2; play 1 2,2; attack 1,2 2,2; play 2 2,2").unwrap()).unwrap();
        let states = states_of(&engine, start, &line).unwrap();
        assert_eq!(along(&engine, &line, &states, true), Ok(None));
    }
}
/// Storm Kage that comes back to the hand where another one is, and one that changes sides by a spell that Alcuin brings back.
#[test]
fn each_storm_kage_that_can_come_is_counted() {
    const STORM_KAGE: u32 = 172;
    const ALCUIN_LOREMASTER: u32 = 10304;
    const HAILSTONE_PRISON: u32 = 20505;
    const SYNAPTIC_ARBITRAGE: u32 = 20544;
    let back = small2((8, 2, 20), &[STORM_KAGE, HAILSTONE_PRISON], &[(STORM_KAGE, 1, 2, 2), (TIGER2, 2, 4, 2)]);
    let board = [(TIGER2, 1, 2, 2), (TIGER2, 2, 4, 2), (STORM_KAGE, 2, 5, 3)];
    let swapped = small2((8, 2, 20), &[SYNAPTIC_ARBITRAGE, ALCUIN_LOREMASTER], &board);
    all_the_same(vec![(back, SECOND), (swapped, SECOND)]);
}
/// Frostbone Naga kills one after the other. An enemy Blood Siren hurts our General then, and Shadowdancer heals it, so it can be dead
/// before the last one dies.
#[test]
fn a_general_can_die_between_two_deaths() {
    const SHADOWDANCER: u32 = 375;
    const BLOOD_SIREN: u32 = 370;
    const FROSTBONE_NAGA: u32 = 11207;
    let with = |siren: u8| small2((8, 2, 3), &[FROSTBONE_NAGA], &[(SHADOWDANCER, 1, 2, 2), (BLOOD_SIREN, siren, 5, 1), (TIGER2, 2, 5, 2)]);
    assert!(is_untried(&with(2), SECOND));
    same_as_the_engine(&with(1), SECOND);
}

const SOUL_GRIMWAR: u32 = 30002; // 2 attack for its General whenever a minion dies
const SHARIAN_SHADOWDANCER: u32 = 318;
const TRUE_STRIKE: u32 = 20066; // 2 damage to a minion
const ENSLAVE: u32 = 20028;
const STARS_FURY: u32 = 20105;
const OLD_MANAFORGER: u32 = 10302;

/// Gives a General Soul Grimwar that has seen some deaths.
fn with_grimwar(mut puzzle: Puzzle, player: usize, durability: i32, deaths: i32) -> Puzzle {
    let worn = json!([{"id": SOUL_GRIMWAR, "durability": durability, "triggered": deaths}]);
    puzzle.position.players[player].artifacts = serde_json::from_value(worn).unwrap();
    puzzle
}
/// What it has given goes when it breaks, and not before. Silence leaves it, also if it comes just before the blow.
#[test]
fn attack_for_deaths_from_an_artifact_is_the_same() {
    const SUNSTONE_TEMPLAR: u32 = 10; // silences whomever it attacks
    const MAELSTROM: u32 = 20078; // our General is ready again
    const BRIGHTMOSS_GOLEM: u32 = 10204; // enough health to live through some blows
    let board = [(TIGER, 1, 2, 1), (TIGER, 2, 2, 2), (BRIGHTMOSS_GOLEM, 1, 4, 2), (TIGER, 2, 4, 3)];
    let theirs = |durability| with_grimwar(small((3, 2, 12), &[TRUE_STRIKE, TRUE_STRIKE], &board), 1, durability, 1);
    let ours = |durability| with_grimwar(small((3, 2, 12), &[TRUE_STRIKE, TRUE_STRIKE], &board), 0, durability, 1);
    let played = small((3, 2, 12), &[TRUE_STRIKE, SOUL_GRIMWAR], &board);
    // Our General attacks, which breaks it, and then once more.
    let broken = with_grimwar(small((2, 2, 20), &[MAELSTROM], &[(TIGER, 2, 1, 3)]), 0, 1, 2);
    let silenced = with_grimwar(small((3, 2, 12), &[], &[(SUNSTONE_TEMPLAR, 1, 2, 2), (BRIGHTMOSS_GOLEM, 1, 4, 2)]), 1, 3, 2);
    all_the_same([theirs(1), theirs(2), theirs(3), ours(1), ours(3), played, broken, silenced].map(|puzzle| (puzzle, FIRST)).into());

    // What two of them have given would have to be kept apart.
    let two = with_grimwar(small((3, 2, 12), &[SOUL_GRIMWAR], &[]), 0, 3, 0);
    assert!(is_untried(&two, FIRST));
}
/// Each death hurts the enemy General once more for each Shadowdancer of ours, and each time its artifact wears down.
#[test]
fn damage_for_deaths_wears_an_artifact_down_each_time() {
    const TEMPEST: u32 = 20044; // can kill several at once
    let tigers = [(TIGER, 2, 4, 2), (TIGER, 2, 5, 2), (TIGER, 1, 4, 3)];
    let board = [&tigers[..], &[(SHARIAN_SHADOWDANCER, 1, 2, 1)]].concat();
    let two = [&board[..], &[(SHARIAN_SHADOWDANCER, 1, 2, 3)]].concat();
    let with = |board: &[(u32, u8, i32, i32)], durability| (with_grimwar(small((3, 2, 15), &[TEMPEST, TRUE_STRIKE], board), 1, durability, 1), FIRST);
    all_the_same(vec![with(&board, 1), with(&board, 2), with(&board, 3), with(&two, 2), with(&two, 3)]);
}
/// An enemy that Enslave has taken gets no Dervish in front of it, and the wishes work on it as on any of ours.
#[test]
fn whoever_enslave_takes_is_one_of_ours() {
    const SCIONS_SECOND_WISH: u32 = 20096; // no damage from Generals
    const SCIONS_THIRD_WISH: u32 = 20097; // Flying, for a Dervish
    const WIND_DERVISH: u32 = 217;
    let forgers = [(OLD_MANAFORGER, 1, 0, 0), (OLD_MANAFORGER, 1, 0, 1), (OLD_MANAFORGER, 1, 0, 3)];
    let fury = [&forgers[..], &[(TIGER, 2, 2, 2), (TIGER, 2, 5, 3)]].concat();
    let wishes = [&forgers[..], &[(WIND_DERVISH, 2, 2, 2), (WIND_DERVISH, 2, 2, 3)]].concat();
    let fury = small((7, 2, 9), &[ENSLAVE, STARS_FURY], &fury);
    let wishes = small((3, 2, 9), &[ENSLAVE, SCIONS_SECOND_WISH, SCIONS_THIRD_WISH], &wishes);
    all_the_same(vec![(fury, FIRST), (wishes, FIRST)]);
}
/// Lady Locke gives the Dervishes of Stars' Fury something as well. She may come before or after them.
#[test]
fn dervishes_in_front_of_enemies_are_blessed() {
    const LADY_LOCKE: u32 = 10987;
    let board = [(TIGER, 2, 4, 2), (TIGER, 2, 6, 3), (OLD_MANAFORGER, 1, 0, 1)];
    same_as_the_engine(&small((7, 2, 9), &[LADY_LOCKE, STARS_FURY], &board), FIRST);
}
/// Dervishes are taken away as the turn ends, which is no death. With Shadow Creep someone can die then, and that isn't known.
#[test]
fn a_dervish_that_goes_as_the_turn_ends_is_no_death() {
    const WIND_DERVISH: u32 = 217;
    let board = [(WIND_DERVISH, 1, 4, 2), (WIND_DERVISH, 1, 4, 3), (SHARIAN_SHADOWDANCER, 1, 2, 1), (SHARIAN_SHADOWDANCER, 2, 6, 3)];
    let puzzle = small((7, 2, 1), &[], &board);
    let (engine, start) = set_up(&small((7, 2, 1), &[], &[&board[..], &[(SHADOW_CREEP, 1, 6, 3)]].concat()), FIRST);
    assert!(!Position::read(&engine, &start).unwrap().knows_end);
    if !is_missing() {
        let (engine, start) = set_up(&puzzle, FIRST);
        let position = Position::read(&engine, &start).unwrap();
        assert!(position.knows_end);
        assert_eq!(along(&engine, &[], &[start], true), Ok(None));
    }
    same_as_the_engine(&puzzle, FIRST);
}
/// Whoever lives only by the health that it was given dies as Lightbender silences it, and that can be several at once. Those who watch
/// for deaths hear of each.
#[test]
fn several_that_die_of_being_silenced_are_counted() {
    const LIGHTBENDER: u32 = 11181;
    const LIGHTBENDER_1: u32 = 10306;
    const SOUL_GRIMOIRE: u32 = 30110; // 2 attack for its General whenever a minion dies
    const SHADOW_WATCHER: u32 = 368;
    const SHADOWDANCER: u32 = 375;
    const SHADOW_WATCHER_1: u32 = 311;
    const GOLEM: u32 = 11;
    const FENRIR: u32 = 569; // leaves a wolf where it dies, which others can hear of in between
    let board = [(PLAIN, 1, 4, 1), (PLAIN, 2, 5, 1), (PLAIN, 2, 5, 3), (PLAIN, 1, 3, 3)];
    let weak = |mut puzzle: Puzzle| {
        for unit in puzzle.position.board.iter_mut().filter(|unit| [PLAIN, GOLEM].contains(&unit.id)) {
            unit.buffs = serde_json::from_value(json!({"atk": 0, "health": 3})).unwrap();
            unit.health = Some(1);
        }
        puzzle
    };
    std::thread::scope(|scope| {
        let mut beside = board.to_vec();
        beside.push((FENRIR, 2, 3, 1));
        let mut worn = weak(small2((7, 2, 20), &[LIGHTBENDER], &beside));
        worn.position.players[1].artifacts = serde_json::from_value(json!([{"id": SOUL_GRIMOIRE, "durability": 3}])).unwrap();
        scope.spawn(move || same_as_the_engine(&worn, SECOND));
        for watcher in [SHADOW_WATCHER, SHADOWDANCER] {
            for player in [1, 2] {
                let mut watched = beside.clone();
                watched.push((watcher, player, 7, 4));
                let puzzle = weak(small2((7, 2, 20), &[LIGHTBENDER], &watched));
                scope.spawn(move || same_as_the_engine(&puzzle, SECOND));
            }
        }
        let mut watched = board.map(|(_, player, x, y)| (GOLEM, player, x, y)).to_vec();
        watched.push((SHADOW_WATCHER_1, 2, 7, 4));
        let first = weak(small((7, 2, 20), &[LIGHTBENDER_1], &watched));
        scope.spawn(move || same_as_the_engine(&first, FIRST));
    });
}
/// Chew-e that has eaten Kujata hurts each new minion of ours. One that dies of that is eaten as well, which the model doesn't follow.
#[test]
fn whoever_hurts_new_minions_can_kill_them() {
    const CHEW_E: u32 = 11284;
    const KUJATA: u32 = 467;
    const ALCUIN: u32 = 10304; // 1 health
    let mut puzzle = small2((8, 4, 20), &[ALCUIN, PLAIN], &[(CHEW_E, 1, 3, 2), (KUJATA, 2, 4, 2)]);
    puzzle.position.board[1].health = Some(1);
    same_after(&puzzle, SECOND, Order::Attack(17, 22));
}
