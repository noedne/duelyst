//! What the model takes, in lines that can be compared with those of another version:
//! `cargo run --release -p duelyst-logic --example taken cards <1|2>`     each card in each place where it can be
//! `cargo run --release -p duelyst-logic --example taken puzzles <1|2>`   each puzzle, and all that a refused one still lacks
//! `cargo run --release -p duelyst-logic --example taken wins <1|2>`      each puzzle with a known win, and where the model can't follow that
//! `cargo run --release -p duelyst-logic --example taken sizes <1|2>`     how large the model of each puzzle is, and a number that shows any change in it
//! `cargo run --release -p duelyst-logic --example taken times <1|2> <puzzle>...`   how long these take, with a few seeds
//! 1 is the original and 2 is Duelyst II. Save the lines before a change and `diff` them afterwards: a card that was taken may be
//! refused now. A refusal only names the first thing in the way, so each card of a refused puzzle is also tried by itself, and
//! then the puzzle without those that are refused, which shows a combination that is in the way as well.
//!
//! Later card changes broke some puzzles of the original. Where there is a changed version that can be won, the old one is outdated:
//! it comes last, without what it lacks, and isn't counted with the others.
//!
//! That a puzzle is taken doesn't mean that the model can find its win: some units do something that it doesn't follow, and after that it
//! says that it doesn't know. A card shouldn't make the models of puzzles without it larger, which `sizes` shows. Only those that it shows need
//! `times`, before and after: the same model takes as long as before, and how long differs a lot from seed to seed. So look at `wins` before choosing what to add next. It needs OR-Tools: see main.rs.

use duelyst_kernel::Engine;
use duelyst_kernel::types::{Command, PositionSetup};
use duelyst_logic::cpsat::{Preparation, Settings, Status, race_with_shorter, solve};
use duelyst_logic::play::{Order, orders_of};
use duelyst_logic::position::Position;
use duelyst_logic::random::Accepted;
use duelyst_logic::rules::{Game, Luck};
use duelyst_solver::{Puzzle, challenge_engine, read_puzzles, use_challenge_rules};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;
use std::{env, fs, process, thread};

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

/// The outdated puzzles and the current ones.
fn read_all_puzzles(folder: &str) -> (Vec<Puzzle>, Vec<Puzzle>) {
    let files = ["puzzles", "unsolved-puzzles", "changed-puzzles"].map(|name| read(&format!("packages/{folder}/{name}.json")));
    let puzzles: Vec<Puzzle> = read_puzzles(&files.each_ref().map(String::as_str)).unwrap();
    let names: Vec<String> = puzzles.iter().map(|puzzle| puzzle.name.clone()).collect();
    puzzles.into_iter().partition(|puzzle| puzzle.solution.is_empty() && names.contains(&format!("{}Changed", puzzle.name)))
}

fn show_puzzles(cards: &str, folder: &str) {
    let (outdated, current) = read_all_puzzles(folder);
    let mut taken = 0;
    for puzzle in &current {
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
    if !outdated.is_empty() {
        println!("Outdated, as there is a changed version:");
        let mut taken = 0;
        for puzzle in &outdated {
            let answer = read_position(&challenge_engine(cards, puzzle).unwrap(), &puzzle.position);
            taken += usize::from(answer.is_ok());
            println!("  {}: {}", puzzle.name, answer.map_or_else(|why| format!("REFUSED, {why}"), |_| "taken".into()));
        }
        println!("  {taken} of these {} are taken", outdated.len());
    }
    println!("RESULT {taken} of {} puzzles are taken", current.len());
}

/// What `logic solve` asks of a puzzle, in so many steps.
fn game_of<'a>(puzzle: &Puzzle, position: &'a Position, steps: usize) -> Result<Game<'a>, String> {
    let mut game = Game::new(position, steps, Luck::None, true);
    match puzzle.ends_turn {
        false => game.must_win(),
        true if position.knows_end => game.must_win_by_the_end(),
        true => return Err("it doesn't know what happens as the turn ends".into()),
    }
    Ok(game)
}

fn show_sizes(cards: &str, folder: &str) {
    const LANES: usize = 4;
    let (_, puzzles) = read_all_puzzles(folder);
    let size_of = |puzzle: &Puzzle| -> Result<(usize, usize, usize, u64), String> {
        let position = read_position(&challenge_engine(cards, puzzle)?, &puzzle.position)?;
        let steps = position.most_steps();
        let game = game_of(puzzle, &position, steps)?;
        let (variables, constraints) = game.model.size();
        let mut hasher = DefaultHasher::new();
        game.model.bytes().hash(&mut hasher);
        Ok((steps, variables, constraints, hasher.finish()))
    };
    let shares: Vec<Vec<_>> = thread::scope(|scope| {
        let (puzzles, size_of) = (&puzzles, &size_of);
        let lane = |lane: usize| move || puzzles.iter().skip(lane).step_by(LANES).map(size_of).collect();
        let lanes: Vec<_> = (0..LANES).map(|nth| scope.spawn(lane(nth))).collect();
        lanes.into_iter().map(|lane| lane.join().expect("a size for each")).collect()
    });
    let mut all = 0;
    for (nth, puzzle) in puzzles.iter().enumerate() {
        match &shares[nth % LANES][nth / LANES] {
            Ok((steps, variables, constraints, number)) => {
                all += constraints;
                println!("{}: {steps} steps, {variables} variables, {constraints} constraints, {number:016x}", puzzle.name);
            }
            Err(why) => println!("{}: REFUSED, {why}", puzzle.name),
        }
    }
    println!("RESULT {all} constraints");
}

/// One after the other, as they would slow each other down.
fn show_times(cards: &str, folder: &str, names: &[&str]) {
    let (_, puzzles) = read_all_puzzles(folder);
    for name in names {
        let puzzle = puzzles.iter().find(|puzzle| puzzle.name == *name).unwrap_or_else(|| panic!("no current puzzle {name}"));
        let position = read_position(&challenge_engine(cards, puzzle).unwrap(), &puzzle.position).unwrap();
        let most = position.most_steps();
        // The shorter ones as in `logic solve`.
        let [model, short, longer] = [(1, 1), (2, 3), (5, 6)].map(|(of, all)| {
            let game = game_of(puzzle, &position, (most * of).div_ceil(all)).unwrap();
            game.model.bytes()
        });
        let shorter = [short, longer];
        let mut times: Vec<(f64, String)> = Vec::new();
        for seed in 1..=5 {
            let settings = Settings { seconds: 120.0, threads: 12, seed, log: false, all: false, preparation: Preparation::Usual };
            let began = Instant::now();
            let (_, answer) = race_with_shorter(&model, &shorter, settings).unwrap();
            times.push((began.elapsed().as_secs_f64(), format!("{:?}", answer.status)));
        }
        times.sort_by(|a, b| a.0.total_cmp(&b.0));
        let each: Vec<String> = times.iter().map(|(time, status)| format!("{time:.1} {status}")).collect();
        println!("{name}: {:.1} s in the middle of {}", times[times.len() / 2].0, each.join(", "));
    }
}

/// Whoever does something in this position that the model doesn't follow.
fn unfollowed(position: &Position) -> Vec<String> {
    let units = position.units.iter().filter(|unit| unit.baffled_later());
    let mut names: Vec<String> = units.map(|unit| format!("{} {}", unit.id, unit.name)).collect();
    names.sort();
    names.dedup();
    names
}

/// Whether the model has this line, and if asked also that it wins.
fn allows(puzzle: &Puzzle, position: &Position, line: &[Order], luck: Luck, wins: bool) -> Result<bool, String> {
    let mut game = Game::new(position, line.len(), luck, true);
    line.iter().enumerate().for_each(|(step, order)| game.must_do(step, order));
    match wins {
        true if puzzle.ends_turn => game.must_win_by_the_end(),
        true => game.must_win(),
        false => {}
    }
    let settings = Settings { seconds: 60.0, threads: 4, seed: 1, log: false, all: false, preparation: Preparation::Usual };
    match solve(&game.model.bytes(), settings)?.status {
        Status::Solved => Ok(true),
        Status::Impossible => Ok(false),
        other => Err(format!("{other:?} for a line that is given")),
    }
}

/// How far the model follows the known win of a puzzle that it takes.
fn follow(engine: &Engine, puzzle: &Puzzle, position: &Position) -> Result<String, String> {
    let commands: Vec<Command> = puzzle.solution.iter().filter(|command| !matches!(command, Command::EndTurn)).cloned().collect();
    let line = orders_of(engine, &engine.create_position(&puzzle.position, None)?, &commands)?;
    if puzzle.ends_turn && !position.knows_end {
        return Err("it doesn't know what happens as the turn ends".into());
    }
    if allows(puzzle, position, &line, Luck::None, true)? {
        return Ok("followed".into());
    }
    if allows(puzzle, position, &line, Luck::Chosen, true)? {
        return Ok("FOLLOWED ONLY WITH LUCK".into());
    }
    // The first step that it doesn't have. If it has none of them it hasn't the ones after that either.
    let (mut has, mut lacks) = (0, line.len() + 1);
    while lacks - has > 1 {
        let middle = (has + lacks) / 2;
        if allows(puzzle, position, &line[..middle], Luck::Chosen, false)? { has = middle } else { lacks = middle }
    }
    Ok(match line.get(has) {
        None => format!("NOT FOLLOWED, all {has} steps are possible, but it isn't a win"),
        Some(next) => {
            let last = if has == 0 { "the start".into() } else { format!("{:?}", line[has - 1]) };
            format!("NOT FOLLOWED after {has} of {} steps: {next:?} isn't possible after {last}", line.len())
        }
    })
}

fn show_wins(cards: &str, folder: &str) {
    let files = ["puzzles", "changed-puzzles"].map(|name| read(&format!("packages/{folder}/{name}.json")));
    let mut puzzles: Vec<Puzzle> = read_puzzles(&files.each_ref().map(String::as_str)).unwrap();
    puzzles.retain(|puzzle| !puzzle.solution.is_empty());
    // A few at the same time, as each takes threads of its own.
    const LANES: usize = 4;
    let shares: Vec<Vec<(String, bool)>> = thread::scope(|scope| {
        let puzzles = &puzzles;
        let lane = |lane: usize| move || puzzles.iter().skip(lane).step_by(LANES).map(|puzzle| show_win(cards, puzzle)).collect();
        let lanes: Vec<_> = (0..LANES).map(|nth| scope.spawn(lane(nth))).collect();
        lanes.into_iter().map(|lane| lane.join().expect("an answer for each")).collect()
    });
    let answers: Vec<&(String, bool)> = (0..puzzles.len()).map(|nth| &shares[nth % LANES][nth / LANES]).collect();
    answers.iter().for_each(|(line, _)| println!("{line}"));
    println!("RESULT {} of {} known wins are followed", answers.iter().filter(|(_, is_followed)| *is_followed).count(), puzzles.len());
}

/// What to show of a puzzle, and whether the model follows its known win.
fn show_win(cards: &str, puzzle: &Puzzle) -> (String, bool) {
    let engine = challenge_engine(cards, puzzle).unwrap();
    let (what, names) = match read_position(&engine, &puzzle.position) {
        Ok(position) => {
            let what = follow(&engine, puzzle, &position).unwrap_or_else(|why| format!("NOT TRIED, {why}"));
            (what, unfollowed(&position))
        }
        // Each by itself, as far as that is taken.
        Err(why) => {
            // A spell of the General that is refused would hide all the others.
            let mut setup = puzzle.position.clone();
            setup.players.iter_mut().for_each(|player| player.spell_ready = false);
            let parts = parts_of(&setup).1;
            let taken = parts.iter().filter_map(|(_, _, with)| read_position(&engine, with).ok());
            let mut names: Vec<String> = taken.flat_map(|position| unfollowed(&position)).collect();
            names.sort();
            names.dedup();
            (format!("REFUSED, {why}"), names)
        }
    };
    let is_followed = what == "followed";
    let mut line = format!("{}, {} commands: {what}", puzzle.name, puzzle.solution.len());
    if !is_followed && !names.is_empty() {
        line += &format!("\n    the model doesn't follow all that these do: {}", names.join(", "));
    }
    (line, is_followed)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["cards", "1"] => show_cards(&read("out/cards.json")),
        ["cards", "2"] => show_cards(&read("out/duelyst2.json")),
        ["puzzles", "1"] => show_puzzles(&read("out/cards.json"), "parity"),
        ["puzzles", "2"] => show_puzzles(&read("out/duelyst2.json"), "duelyst2"),
        ["wins", "1"] => show_wins(&read("out/cards.json"), "parity"),
        ["wins", "2"] => show_wins(&read("out/duelyst2.json"), "duelyst2"),
        ["sizes", "1"] => show_sizes(&read("out/cards.json"), "parity"),
        ["sizes", "2"] => show_sizes(&read("out/duelyst2.json"), "duelyst2"),
        ["times", "1", ref names @ ..] if !names.is_empty() => show_times(&read("out/cards.json"), "parity", names),
        ["times", "2", ref names @ ..] if !names.is_empty() => show_times(&read("out/duelyst2.json"), "duelyst2", names),
        _ => {
            eprintln!("taken cards|puzzles|wins|sizes <1|2>, or taken times <1|2> <puzzle>...");
            process::exit(1);
        }
    }
}
