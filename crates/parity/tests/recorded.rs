//! The Rust kernel does what the recordings say. `npm run export-cards` writes the cards that this needs.

use duelyst_kernel::Engine;
use duelyst_kernel::types::*;
use duelyst_parity::{BadSetup, Recording, play, replay};
use std::path::{Path, PathBuf};
use std::{fs, thread};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn engine() -> Engine {
    engine_of("out/cards.json")
}
fn engine_of(file: &str) -> Engine {
    let cards = fs::read_to_string(root().join(file)).unwrap_or_else(|why| panic!("{file}: {why}. `npm run test:rust` writes it"));
    Engine::from_json(&cards).expect("the cards as exported")
}
fn lines<T: serde::de::DeserializeOwned>(path: &str) -> Vec<T> {
    let text = fs::read_to_string(root().join(path)).expect(path);
    text.lines().map(|line| serde_json::from_str(line).expect(path)).collect()
}

/// Everything the original and the TypeScript kernel agreed on.
#[test]
fn recorded_games_are_the_same() {
    let mut files: Vec<_> = fs::read_dir(root().join("packages/parity/recorded")).unwrap().map(|file| file.unwrap().path()).collect();
    files.sort_unstable();
    let games: Vec<(String, Recording)> = files.iter().flat_map(|file| named_games(file)).collect();
    assert!(games.len() > 1500, "only {} games", games.len());
    assert_eq!(replay(engine, &games), []);
}
/// As Duelyst II itself played them. See `packages/duelyst2/src/record.ts`.
#[test]
fn duelyst2_is_the_same() {
    let files = fs::read_dir(root().join("packages/duelyst2/recorded")).unwrap().map(|file| file.unwrap().path());
    let games: Vec<(String, Recording)> = files.flat_map(|file| named_games(&file)).collect();
    assert!(games.len() > 100, "only {} games", games.len());
    assert_eq!(replay(|| engine_of("out/duelyst2.json"), &games), []);
}
/// What those don't show, as the TypeScript kernel does it. See `packages/parity/src/record-rust.ts`.
#[test]
fn other_rules_and_refusals_are_the_same() {
    assert_eq!(replay(engine, &named_games(&root().join("crates/parity/recorded/rules.jsonl"))), []);
}
fn named_games(file: &Path) -> Vec<(String, Recording)> {
    let name = file.file_stem().unwrap().to_string_lossy();
    let games = lines::<Recording>(file.to_str().unwrap()).into_iter().enumerate();
    games.map(|(i, game)| (format!("{name}, line {}", i + 1), game)).collect()
}

#[test]
fn bad_setups_are_refused() {
    let engine = engine();
    for BadSetup { decks, position, why } in lines("crates/parity/recorded/setups.jsonl") {
        let made = match (&decks, &position) {
            (Some(decks), _) => engine.create_game(decks, 1, None),
            (_, Some(position)) => engine.create_position(position, None),
            _ => panic!("nothing to set up"),
        };
        assert_eq!(made.err(), Some(why));
    }
}

/// The quick way to ask where a unit can go gives the same as looking through every command. A game played without
/// anyone watching goes the same way, too, and leaves the states before it as they were.
#[test]
fn shortcuts_give_the_same() {
    let games = &lines::<Recording>("packages/parity/recorded/themes.jsonl")[..24];
    thread::scope(|scope| {
        for games in games.chunks(4) {
            scope.spawn(move || games.iter().for_each(check_shortcuts));
        }
    });
}
fn check_shortcuts(game: &Recording) {
    let mut engine = engine();
    engine.context.rules.starting_mana = game.starting_mana.unwrap_or(engine.context.rules.starting_mana);
    let mut state = engine.create_game(game.decks.as_ref().unwrap(), game.seed, None).unwrap();
    for command in &game.commands {
        let legal = engine.legal_commands(&state);
        for from in engine.context.all_tiles().filter(|_| state.status == Status::Active && state.follow_up.is_none()) {
            let mut moves = engine.moves_from(&state, from);
            let to_from_here = |command: &Command| match command {
                Command::Move { from: tile, to } if *tile == from => Some(*to),
                _ => None,
            };
            let mut listed: Vec<Position> = legal.iter().filter_map(to_from_here).collect();
            moves.sort_unstable_by_key(|tile| (tile.x, tile.y));
            listed.sort_unstable_by_key(|tile| (tile.x, tile.y));
            assert_eq!(moves, listed, "from {from:?}");
        }
        let before = format!("{state:?}");
        let (next, events) = engine.step(&state, command, None).unwrap();
        assert!(events.is_empty());
        assert_eq!(before, format!("{state:?}"), "after {command:?}");
        state = next;
    }
    let mut last = String::new();
    play(&mut engine, game, |seen| {
        last = seen;
        true
    })
    .unwrap();
    let mut legal: Vec<String> = engine.legal_commands(&state).iter().map(duelyst_parity::view::command).collect();
    legal.sort_unstable();
    let quoted = legal.iter().map(|command| format!("\"{}\"", command.replace('"', "\\\"")));
    let expected = if state.status == Status::Active { format!("[{}]", duelyst_parity::view::list(quoted)) } else { "[[]]".into() };
    assert_eq!(last, expected);
}

/// A tool can decide what is drawn at random, to try every outcome.
#[test]
fn an_observer_can_choose_what_is_drawn() {
    struct Last(Vec<RandomDraw>);
    impl Observer for Last {
        fn wants_events(&self) -> bool {
            false
        }
        fn on_draw(&mut self, draw: RandomDraw) {
            self.0.push(draw);
        }
        fn choose(&mut self, max: usize) -> Option<usize> {
            max.checked_sub(1)
        }
    }
    let engine = engine();
    let decks = lines::<Recording>("packages/parity/recorded/themes.jsonl").remove(0).decks.unwrap();
    let state = engine.create_game(&decks, 1, None).unwrap();
    let last_card = state.players[0].deck.last().copied();
    let mut observer = Last(Vec::new());
    let mulligan = Command::Mulligan { player: 1, indices: vec![0] };
    let (state, events) = engine.step(&state, &mulligan, Some(&mut observer)).unwrap();
    assert!(!observer.0.is_empty() && observer.0.iter().all(|draw| draw.result == draw.max as f64 - 1.0));
    assert!(events.is_empty());
    assert_eq!(state.players[0].hand[0].map(|card| state.card(card).id), last_card.map(|card| state.card(card).id));
}
