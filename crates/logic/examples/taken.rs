//! What the model takes, in lines that can be compared with those of another version:
//! `cargo run --release -p duelyst-logic --example taken cards <1|2>`     each card in each place where it can be
//! `cargo run --release -p duelyst-logic --example taken puzzles <1|2>`   each puzzle, and all that a refused one still lacks
//! 1 is the original and 2 is Duelyst II. Save the lines before a change and `diff` them afterwards: a card that was taken may be
//! refused now. A refusal only names the first thing in the way, so each card of a refused puzzle is also tried by itself, and
//! then the puzzle without those that are refused, which shows a combination that is in the way as well.

use duelyst_kernel::Engine;
use duelyst_kernel::types::PositionSetup;
use duelyst_logic::position::Position;
use duelyst_logic::random::Accepted;
use duelyst_solver::{Puzzle, challenge_engine, read_puzzles, use_challenge_rules};
use std::{env, fs, process};

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|why| panic!("{path}: {why}"))
}

fn show_cards(cards: &str) {
    let mut engine = Engine::from_json(cards).unwrap();
    use_challenge_rules(&mut engine);
    let accepted = Accepted::read(&engine, cards).unwrap();
    let mut ids: Vec<u32> = engine.context.cards.iter().filter(|(_, card)| !card.general).map(|(id, _)| *id).collect();
    ids.sort_unstable();
    let (mut taken, mut all) = (0, 0);
    for id in ids {
        for (place, position) in accepted.places_of(&engine, id) {
            let what = match position {
                Ok(position) if position.knows_end => "taken".to_string(),
                Ok(_) => "taken, without what it does as a turn starts or ends".into(),
                Err(why) => format!("REFUSED, {why}"),
            };
            (taken, all) = (taken + usize::from(!what.starts_with("REFUSED")), all + 1);
            println!("{id} {} {place}: {what}", engine.context.definition(id).name);
        }
    }
    println!("RESULT {taken} of {all} places are taken");
}

fn read_position(engine: &Engine, setup: &PositionSetup) -> Result<Position, String> {
    Position::read(engine, &engine.create_position(setup, None)?)
}

/// Everything in a position that can be left out: where it is, which card, and the position with only that added to the Generals.
fn parts_of(setup: &PositionSetup) -> (PositionSetup, Vec<(&'static str, u32, PositionSetup)>) {
    let mut bare = setup.clone();
    bare.board.clear();
    for player in &mut bare.players {
        player.hand.clear();
        player.deck.clear();
        player.artifacts.clear();
    }
    let mut parts = Vec::new();
    for (n, player) in setup.players.iter().enumerate() {
        let places = if n == 0 { ["in our hand", "in our deck", "worn by us"] } else { ["in their hand", "in their deck", "worn by them"] };
        for &id in &player.hand {
            let mut with = bare.clone();
            with.players[n].hand.push(id);
            parts.push((places[0], id, with));
        }
        for &id in &player.deck {
            let mut with = bare.clone();
            with.players[n].deck.push(id);
            parts.push((places[1], id, with));
        }
        for worn in &player.artifacts {
            let mut with = bare.clone();
            with.players[n].artifacts.push(worn.clone());
            parts.push((places[2], worn.id, with));
        }
    }
    for placed in &setup.board {
        let mut with = bare.clone();
        with.board.push(placed.clone());
        parts.push(("on the board", placed.id, with));
    }
    (bare, parts)
}

/// The position without what is refused by itself, given in the order of `parts_of`.
fn without(setup: &PositionSetup, refused: &[bool]) -> PositionSetup {
    let mut rest = setup.clone();
    let mut refused = refused.iter();
    let mut stays = || !refused.next().expect("one for each part");
    for player in &mut rest.players {
        player.hand.retain(|_| stays());
        player.deck.retain(|_| stays());
        player.artifacts.retain(|_| stays());
    }
    rest.board.retain(|_| stays());
    rest
}

fn show_lacks(engine: &Engine, setup: &PositionSetup) {
    let mut setup = setup.clone();
    let (mut bare, mut parts) = parts_of(&setup);
    if let Err(why) = read_position(engine, &bare)
        && setup.players.iter().any(|player| player.spell_ready)
    {
        println!("    the Generals with a spell that is ready: {why}");
        setup.players.iter_mut().for_each(|player| player.spell_ready = false);
        (bare, parts) = parts_of(&setup);
    }
    if let Err(why) = read_position(engine, &bare) {
        println!("    the Generals by themselves: {why}");
        return;
    }
    let mut lines = Vec::new();
    let mut refused = Vec::new();
    for (place, id, with) in &parts {
        let answer = read_position(engine, with);
        refused.push(answer.is_err());
        if let Err(why) = answer {
            let line = format!("    {id} {} {place}: {why}", engine.context.definition(*id).name);
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
    }
    lines.iter().for_each(|line| println!("{line}"));
    if let Err(why) = read_position(engine, &without(&setup, &refused)) {
        println!("    the others together: {why}");
    }
}

fn show_puzzles(cards: &str, folder: &str) {
    let files = ["puzzles", "unsolved-puzzles", "changed-puzzles"].map(|name| read(&format!("packages/{folder}/{name}.json")));
    let puzzles: Vec<Puzzle> = read_puzzles(&files.each_ref().map(String::as_str)).unwrap();
    let mut taken = 0;
    for puzzle in &puzzles {
        let engine = challenge_engine(cards, puzzle).unwrap();
        match read_position(&engine, &puzzle.position) {
            Ok(position) => {
                taken += 1;
                let limit = if puzzle.ends_turn && !position.knows_end { ", but not what happens as the turn ends" } else { "" };
                println!("{}: taken{limit}", puzzle.name);
            }
            Err(why) => {
                println!("{}: REFUSED, {why}", puzzle.name);
                show_lacks(&engine, &puzzle.position);
            }
        }
    }
    println!("RESULT {taken} of {} puzzles are taken", puzzles.len());
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["cards", "1"] => show_cards(&read("out/cards.json")),
        ["cards", "2"] => show_cards(&read("out/duelyst2.json")),
        ["puzzles", "1"] => show_puzzles(&read("out/cards.json"), "parity"),
        ["puzzles", "2"] => show_puzzles(&read("out/duelyst2.json"), "duelyst2"),
        _ => {
            eprintln!("taken cards|puzzles <1|2>");
            process::exit(1);
        }
    }
}
