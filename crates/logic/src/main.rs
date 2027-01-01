//! `logic solve <puzzle.json> <cards.json>`     a win this turn, or a proof that there is none
//!     --steps=26 --seconds=60 --threads=20    how far and how long to look; 20 threads or as many as there is memory for
//!     --health=1                              with that much more health for the enemy General
//!     --luck                                  the solver may choose what chance decides, for a proof that nothing wins
//!     --log                                   what CP-SAT says meanwhile
//! `logic check <puzzle.json> <cards.json> --line="play 1 0,2; choose 1,2; move 0,2 4,2; attack 4,2 5,2"`
//!     whether each thing that the line does is needed, or a win without it; --seconds is for each
//! `logic compare <puzzle.json> <cards.json>`   random lines, to see whether the rules are the engine's
//!     --seconds=40 --threads=10 --seed=1
//!     --line="move 0,2 4,2"                   only along this line, written as for `check`, and at the end of the turn after it
//! `logic random <cards.json>`                  the same, on random positions of all the cards that it accepts
//!     --seconds=40 --threads=10 --seed=1
//!     --with=20381                            with this card in each of them, after a change to its rule
//!     --coverage                              also how often each ability took effect; takes several times as long
//! `logic lines <cards.json>`                   whether the model has room for whole lines, long ones and wins of the usual solver
//!     --seconds=40 --threads=10 --seed=1 --with=20381
//! `logic card <cards.json> 79 "Tusk Boar"`     whether the model takes a card, by itself and in random positions, and what of it took effect
//!     --seconds=10 --threads=10 --seed=1      for each card
//!
//! Needs OR-Tools. Unzip its Python package, `pip download --no-deps ortools==10.0.0rc1`, into target/ortools, or set
//! ORTOOLS to a library with its C interface. Version 9.15 works too, but took ten times as long for one of the proofs.

use duelyst_kernel::Engine;
use duelyst_kernel::types::{GameState, Kind};
use duelyst_logic::check::{End, Verdict, check, name_of, parts_of, read_line};
use duelyst_logic::compare::{Tally, along, random_lines, states_of};
use duelyst_logic::coverage::{Count, Coverage, Measure, abilities_of};
use duelyst_logic::cpsat::{Preparation, Settings, Status, free_memory, race_with_shorter, threads_that_fit};
use duelyst_logic::lines;
use duelyst_logic::play::*;
use duelyst_logic::position::Position;
use duelyst_logic::random::{Accepted, Outcome, compare_one, smaller};
use duelyst_logic::rules::{Game, Luck};
use duelyst_solver::{Puzzle, challenge_engine, use_challenge_rules};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

fn fail(why: impl std::fmt::Display) -> ! {
    eprintln!("{why}");
    process::exit(1)
}

struct Options(Vec<String>);
impl Options {
    fn has(&self, name: &str) -> bool {
        self.0.iter().any(|arg| arg.strip_prefix("--") == Some(name))
    }
    fn text(&self, name: &str) -> Option<&str> {
        self.0.iter().find_map(|arg| arg.strip_prefix("--")?.strip_prefix(name)?.strip_prefix('='))
    }
    fn number(&self, name: &str) -> Option<i64> {
        let value = self.text(name)?;
        Some(value.parse().unwrap_or_else(|_| fail(format!("--{name} needs a number"))))
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (options, plain): (Vec<_>, Vec<_>) = args.into_iter().partition(|arg| arg.starts_with("--"));
    let options = Options(options);
    let read = |path: &str| fs::read_to_string(path).unwrap_or_else(|why| fail(format!("{path}: {why}")));
    if let [what, cards] = &plain[..]
        && what == "random"
    {
        return compare_random(&read(cards), &options);
    }
    if let [what, cards] = &plain[..]
        && what == "lines"
    {
        return try_lines(&read(cards), &options);
    }
    if let [what, cards, wanted @ ..] = &plain[..]
        && what == "card"
        && !wanted.is_empty()
    {
        return check_cards(&read(cards), wanted, &options);
    }
    let [what, puzzle, cards] = &plain[..] else {
        fail("logic solve|check|compare <puzzle.json> <cards.json>, logic random|lines <cards.json>, or logic card <cards.json> <card>...")
    };
    let mut puzzle: Puzzle = serde_json::from_str(&read(puzzle)).unwrap_or_else(|why| fail(why));
    if puzzle.ends_turn && what == "check" {
        fail("a puzzle where the end of the turn counts");
    }
    let engine = challenge_engine(&read(cards), &puzzle).unwrap_or_else(|why| fail(why));
    if let Some(more) = options.number("health") {
        let enemy = &mut puzzle.position.players[1];
        let most = enemy.max_health.unwrap_or_else(|| engine.context.definition(enemy.general).hp);
        let health = enemy.health.unwrap_or(most) + more as i32;
        (enemy.health, enemy.max_health) = (Some(health), Some(most.max(health)));
    }
    let start = engine.create_position(&puzzle.position, None).unwrap_or_else(|why| fail(why));
    match what.as_str() {
        "solve" => find(&engine, &start, &options, puzzle.ends_turn),
        "check" => check_line(&engine, &start, &options),
        "compare" => compare(&engine, &start, &options),
        _ => fail("solve, check or compare"),
    }
}

/// With fewer threads for a large model, unless it is said how many.
fn settings_for(options: &Options, constraints: usize) -> Settings {
    let all = settings(options);
    let threads = if options.text("threads").is_some() { all.threads } else { threads_that_fit(all.threads, constraints, free_memory()) };
    if threads < all.threads {
        println!("{threads} threads in place of {}, for the memory. --threads sets another number", all.threads);
    }
    Settings { threads, ..all }
}

fn settings(options: &Options) -> Settings {
    Settings {
        seconds: options.number("seconds").unwrap_or(60) as f64,
        threads: options.number("threads").unwrap_or(20) as u64,
        seed: options.number("seed").unwrap_or(1) as u64,
        log: options.has("log"),
        all: false,
        preparation: Preparation::Usual,
    }
}

const LOSES_TRACK: &str = "without what the model does not follow: what some units do when they die, are hurt or strike, a card back in the hand that it does not know, what hatches from some eggs, or cards without an end";

fn check_line(engine: &Engine, start: &GameState, options: &Options) {
    let position = Position::read(engine, start).unwrap_or_else(|why| fail(format!("not a position that the model knows: {why}")));
    let line = read_line(options.text("line").unwrap_or_else(|| fail("--line=... is missing"))).unwrap_or_else(|why| fail(why));
    let (parts, end) = parts_of(engine, start, &line).unwrap_or_else(|why| fail(why));
    match end {
        End::Wins => println!("The line wins."),
        End::DoesNotWin => println!("THE LINE DOESN'T WIN for sure."),
        End::Stops(why) => println!("THE LINE CAN'T BE PLAYED, only the parts before this count: {why}"),
    }
    let limits = [(true, "without luck"), (position.could_replace, "without replacing a card"), (position.loses_track(), LOSES_TRACK)];
    let limits = limits.iter().filter(|(is, _)| *is).map(|(_, limit)| *limit).collect::<Vec<_>>().join(", ");
    println!("\"Needed\" means that there is no win with less of it, {limits}.");
    let (_, constraints) = Game::new(&position, position.most_steps(), Luck::None, true).model.size();
    let settings = settings_for(options, constraints);
    let began = Instant::now();
    let tell = |part: usize, verdict: &Verdict, took: f64| {
        let what = name_of(engine, &parts[part].0, parts[part].1);
        match verdict {
            Verdict::Needed => println!("needed      {what}  ({took:.1} s)"),
            Verdict::Unknown => println!("unknown     {what}  ({took:.1} s)"),
            Verdict::Without(line) => println!("NOT NEEDED  {what}  ({took:.1} s)\n              {line:?}"),
        }
    };
    let verdicts = check(engine, start, &position, &parts, || settings, tell).unwrap_or_else(|why| fail(why));
    let count = |wanted: fn(&Verdict) -> bool| verdicts.iter().filter(|verdict| wanted(verdict)).count();
    println!(
        "RESULT {} parts: {} needed, {} not needed, {} unknown, in {:.0} s",
        parts.len(),
        count(|verdict| matches!(verdict, Verdict::Needed)),
        count(|verdict| matches!(verdict, Verdict::Without(_))),
        count(|verdict| matches!(verdict, Verdict::Unknown)),
        began.elapsed().as_secs_f64()
    );
}

/// How often a win is played that can go in too many ways to try each.
const TIMES: usize = 5000;

fn find(engine: &Engine, start: &GameState, options: &Options, ends_turn: bool) {
    let position = Position::read(engine, start).unwrap_or_else(|why| fail(format!("not a position that the model knows: {why}")));
    let enough = position.most_steps();
    let steps = options.number("steps").map_or(enough, |steps| steps as usize);
    let luck = if options.has("luck") { Luck::Chosen } else { Luck::None };
    let began = Instant::now();
    let made = |steps: usize| {
        let mut game = Game::new(&position, steps, luck, true);
        if !ends_turn {
            game.must_win();
        } else if position.knows_end {
            game.must_win_by_the_end();
        } else {
            fail("not a position that the model knows: something else happens as the turn ends");
        }
        game
    };
    let mut game = made(steps);
    // A win is often much shorter than the longest line, and easier to find in a smaller model.
    let shorter = [(2, 3), (5, 6)].map(|(of, all)| made((steps * of).div_ceil(all)));
    let short_models = shorter.each_ref().map(|game| game.model.bytes());
    let model = game.model.bytes();
    let (variables, constraints) = game.model.size();
    println!("{steps} steps of at most {enough}, {variables} variables, {constraints} constraints, built in {:.1} s", began.elapsed().as_secs_f64());
    let settings = settings_for(options, constraints);
    let began = Instant::now();
    let (which, answer) = race_with_shorter(&model, &short_models, settings).unwrap_or_else(|why| fail(why));
    if let Some(which) = which {
        game = shorter.into_iter().nth(which).expect("one of them");
    }
    let took = began.elapsed().as_secs_f64();
    match answer.status {
        Status::Invalid => fail("CP-SAT doesn't accept the model"),
        Status::Unknown => println!("RESULT unknown after {took:.0} s"),
        Status::Impossible => {
            let is_proof = luck == Luck::Chosen && steps >= enough && !position.could_replace && !position.loses_track();
            let limits = [
                (luck == Luck::None, "without luck"),
                (steps < enough, "in so few steps"),
                (position.could_replace, "without replacing a card"),
                (position.loses_track(), LOSES_TRACK),
            ];
            let limits: Vec<&str> = limits.iter().filter(|(is, _)| *is).map(|(_, limit)| *limit).collect();
            println!("RESULT no win {}, in {took:.1} s", if is_proof { "at all".into() } else { limits.join(", ") });
        }
        Status::Solved => {
            let values = &answer.solutions[0];
            let line = game.line(values);
            println!("RESULT win in {took:.1} s, {} steps", line.len());
            for (step, order) in line.iter().enumerate() {
                println!("  {}", describe(engine, &position, &game, values, step, order));
            }
            match wins(engine, start, &line) {
                Ok(true) => println!("The engine agrees."),
                Ok(false) => println!("{}", if luck == Luck::None { "THE ENGINE SAYS IT DOESN'T WIN" } else { "It needs luck." }),
                Err(why) if luck == Luck::None && why == TOO_MANY => match wins_each_time(engine, start, &line, TIMES) {
                    Ok(true) => println!("The engine agrees in {TIMES} games drawn by chance. There are too many ways to try all."),
                    Ok(false) => println!("THE ENGINE SAYS IT DOESN'T WIN"),
                    Err(why) => println!("THE ENGINE REFUSES: {why}"),
                },
                Err(why) if luck == Luck::Chosen => println!("It needs luck, or the engine refuses it: {why}"),
                Err(why) => println!("THE ENGINE REFUSES: {why}"),
            }
        }
    }
}

fn compare_line(engine: &Engine, start: &GameState, line: &str) {
    let line = read_line(line).unwrap_or_else(|why| fail(why));
    if let (_, End::Stops(why)) = parts_of(engine, start, &line).unwrap_or_else(|why| fail(why)) {
        fail(format!("the engine refuses the line: {why}"));
    }
    let line = orders_of(engine, start, &line).unwrap_or_else(|why| fail(why));
    let states = states_of(engine, start.clone(), &line).unwrap_or_else(|| fail("a line that ends the game or depends on chance"));
    match along(engine, &line, &states, true) {
        Ok(None) => println!("RESULT 0 differences"),
        Ok(Some(why)) => {
            println!("{why}\n\nRESULT 1 differences");
            process::exit(1);
        }
        Err(why) => fail(format!("can't be compared: {why}")),
    }
}

fn compare(engine: &Engine, start: &GameState, options: &Options) {
    let time = Duration::from_secs(options.number("seconds").unwrap_or(40) as u64);
    let threads = options.number("threads").unwrap_or(10) as u64;
    let seed = options.number("seed").unwrap_or(1) as u64;
    if let Err(why) = Position::read(engine, start) {
        fail(format!("not a position that the model knows: {why}"));
    }
    if let Some(line) = options.text("line") {
        return compare_line(engine, start, line);
    }
    let tallies: Vec<Tally> = thread::scope(|scope| {
        let each: Vec<_> =
            (0..threads).map(|n| scope.spawn(move || random_lines(engine, start, seed * 1000 + n, time, usize::MAX, Measure::Nothing))).collect();
        each.into_iter().map(|one| one.join().expect("a comparison that doesn't crash").unwrap_or_else(|why| fail(why))).collect()
    });
    let mut all = Tally::default();
    for one in tallies {
        all.lines += one.lines;
        all.reached += one.reached;
        all.positions += one.positions;
        all.orders += one.orders;
        all.random += one.random;
        all.unknown += one.unknown;
        all.wrong.extend(one.wrong);
        one.kinds.into_iter().for_each(|(kind, count)| *all.kinds.entry(kind).or_default() += count);
        one.refused.into_iter().for_each(|(why, count)| *all.refused.entry(why).or_default() += count);
    }
    for wrong in all.wrong.iter().take(6) {
        println!("{wrong}\n");
    }
    println!(
        "{} lines, {} positions, {} of them again in one model, {} orders compared, {} with chance",
        all.lines, all.positions, all.reached, all.orders, all.random
    );
    println!("played: {:?}", all.kinds);
    if !all.refused.is_empty() {
        println!("lines that led to something unknown: {:?}", all.refused);
    }
    println!("RESULT {} differences", all.wrong.len());
    if !all.wrong.is_empty() {
        process::exit(1);
    }
}

fn random_positions(engine: &Engine, accepted: &Accepted, wanted: Option<u32>, measure: Measure, options: &Options, time: Duration) -> Vec<Outcome> {
    for_each_seed(options, time, |seed| compare_one(engine, accepted, wanted, seed, measure))
}
/// The usual solver goes a call deeper for each command, and some positions have hundreds that cost nothing.
const STACK: usize = 256 << 20;
fn for_each_seed<T: Send>(options: &Options, time: Duration, look: impl Fn(u64) -> T + Sync) -> Vec<T> {
    // Seeds are far apart, so that another one gives other positions.
    let next = AtomicU64::new(options.number("seed").unwrap_or(1) as u64 * 1_000_000);
    let began = Instant::now();
    thread::scope(|scope| {
        let lane = || {
            let mut outcomes = Vec::new();
            while began.elapsed() < time {
                outcomes.push(look(next.fetch_add(1, Ordering::Relaxed)));
            }
            outcomes
        };
        let each: Vec<_> = (0..options.number("threads").unwrap_or(10))
            .map(|_| thread::Builder::new().stack_size(STACK).spawn_scoped(scope, lane).expect("a thread"))
            .collect();
        each.into_iter().flat_map(|one| one.join().expect("a comparison that doesn't crash")).collect()
    })
}

/// All that there is to know of a card before it is trusted.
fn check_cards(cards: &str, wanted: &[String], options: &Options) {
    /// An ability that worked in fewer positions than this has hardly been tested.
    const FEW: usize = 20;
    let mut engine = Engine::from_json(cards).unwrap_or_else(|why| fail(why));
    use_challenge_rules(&mut engine);
    let accepted = Accepted::read(&engine, cards).unwrap_or_else(|why| fail(why));
    let definitions = &engine.context.cards;
    let time = Duration::from_secs(options.number("seconds").unwrap_or(10) as u64);
    let mut good = 0;
    let ids: Vec<u32> = wanted
        .iter()
        .flat_map(|wanted| {
            let is_it = |id: u32, name: &str| wanted.parse() == Ok(id) || name.eq_ignore_ascii_case(wanted);
            let mut ids: Vec<u32> = definitions.iter().filter(|(id, card)| is_it(**id, &card.name)).map(|(id, _)| *id).collect();
            if ids.is_empty() {
                fail(format!("no card {wanted}"));
            }
            ids.sort_unstable();
            ids
        })
        .collect();
    for &id in &ids {
        println!("{id} {}", engine.context.definition(id).name);
        let mut doubts = Vec::new();
        let places = accepted.places_of(&engine, id);
        let what = if engine.context.definition(id).kind == Kind::Tile { Measure::Tiles } else { Measure::Card(id) };
        for (place, position) in &places {
            match position {
                Ok(position) if !position.knows_end => println!("  {place}: taken, without what it does as a turn starts or ends"),
                Ok(_) => println!("  {place}: taken"),
                Err(why) => {
                    println!("  {place}: REFUSED, {why}");
                    doubts.push("refused");
                }
            }
        }
        if places.iter().all(|(_, position)| position.is_err()) {
            continue;
        }
        let (mut same, mut coverage, mut different) = (0, Coverage::default(), None);
        let (mut refused, mut unknown) = (BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new());
        for outcome in random_positions(&engine, &accepted, Some(id), what, options, time) {
            match outcome {
                Outcome::Same(tally) => {
                    same += tally.positions;
                    coverage.add(tally.coverage);
                    tally.refused.into_iter().for_each(|(why, count)| *unknown.entry(why).or_default() += count);
                }
                Outcome::Refused(why) => *refused.entry(why).or_default() += 1,
                Outcome::Different(puzzle, why) => different = different.or(Some((puzzle, why))),
            }
        }
        println!("  {same} places on random lines are the same");
        if same == 0 {
            doubts.push("never compared");
        }
        // Not what others gave it, or what it was turned into.
        let own: BTreeSet<String> =
            places.iter().filter_map(|(_, position)| position.as_ref().ok()).flat_map(|position| abilities_of(position, what)).collect();
        for name in own {
            let Count { there, worked, unknown } = coverage.0.entry(name.clone()).or_default();
            let few = if *worked < FEW { "  HARDLY TESTED" } else { "" };
            let unknown = if *unknown > 0 { format!(", unknown in {unknown}") } else { String::new() };
            println!("  {name}: took effect in {worked} of {there}{unknown}{few}");
            if *worked < FEW {
                doubts.push("hardly tested");
            }
        }
        for (what, reasons) in [("positions refused", refused), ("results not compared", unknown)] {
            let total: usize = reasons.values().sum();
            let mut reasons: Vec<_> = reasons.into_iter().collect();
            reasons.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            for (why, count) in reasons.into_iter().take(3) {
                println!("  {count} of {total} {what}: {why}");
            }
        }
        if let Some((puzzle, why)) = different {
            let (puzzle, why) = smaller(&engine, puzzle, why);
            println!("  DIFFERENT from the engine:\n{puzzle}\n{why}");
            doubts.push("different");
        }
        doubts.dedup();
        println!("  {}", if doubts.is_empty() { "good".to_string() } else { doubts.join(", ") });
        good += usize::from(doubts.is_empty());
    }
    println!("RESULT {good} of {} are good", ids.len());
    if good < ids.len() {
        process::exit(1);
    }
}

/// The card of `--with`, if there is one.
fn wanted_card(accepted: &Accepted, options: &Options) -> Option<u32> {
    let wanted = options.number("with").map(|id| id as u32);
    if wanted.is_some_and(|id| !accepted.has(id)) {
        fail("the card of --with isn't accepted");
    }
    wanted
}

fn try_lines(cards: &str, options: &Options) {
    let mut engine = Engine::from_json(cards).unwrap_or_else(|why| fail(why));
    use_challenge_rules(&mut engine);
    let accepted = Accepted::read(&engine, cards).unwrap_or_else(|why| fail(why));
    let wanted = wanted_card(&accepted, options);
    let time = Duration::from_secs(options.number("seconds").unwrap_or(40) as u64);
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    let (mut all, mut positions, mut different) = (lines::Tally::default(), 0, 0);
    for outcome in for_each_seed(options, time, |seed| lines::try_one(&engine, &accepted, wanted, seed)) {
        match outcome {
            lines::Outcome::Refused(why) => *refused.entry(why).or_default() += 1,
            lines::Outcome::Tried(puzzle, tally) => {
                positions += 1;
                if let Some(why) = tally.wrong.first() {
                    different += 1;
                    if different <= 6 {
                        println!("{puzzle}\n{why}\n");
                    }
                }
                all.add(tally);
            }
        }
    }
    println!("refused: {refused:?}");
    println!(
        "{positions} random positions, {} lines of at most {} steps, {} of them given to the model, and {} wins; {} wins were left out",
        all.lines, all.longest, all.given, all.won, all.left_out
    );
    println!("RESULT {different} differences");
    if different > 0 {
        process::exit(1);
    }
}

fn compare_random(cards: &str, options: &Options) {
    let mut engine = Engine::from_json(cards).unwrap_or_else(|why| fail(why));
    use_challenge_rules(&mut engine);
    let accepted = Accepted::read(&engine, cards).unwrap_or_else(|why| fail(why));
    println!("{} cards are accepted.", accepted.count);
    let wanted = wanted_card(&accepted, options);
    let measure = if options.has("coverage") { Measure::All } else { Measure::Nothing };
    let mut coverage = Coverage::default();
    let time = Duration::from_secs(options.number("seconds").unwrap_or(40) as u64);
    let outcomes = random_positions(&engine, &accepted, wanted, measure, options, time);
    let (mut same, mut places, mut orders, mut different, mut ends) = (0, 0, 0, 0, 0);
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    for outcome in outcomes {
        match outcome {
            Outcome::Same(tally) => {
                same += 1;
                ends += tally.ends;
                places += tally.positions;
                orders += tally.orders;
                coverage.add(tally.coverage);
            }
            Outcome::Refused(why) => *refused.entry(why).or_default() += 1,
            Outcome::Different(puzzle, why) => {
                different += 1;
                if different <= 6 {
                    println!("{puzzle}\n{why}\n");
                }
            }
        }
    }
    println!("refused: {refused:?}");
    if measure == Measure::All {
        coverage.print();
    }
    println!("{same} random positions are the same, at {places} places on their lines, {orders} orders compared");
    println!("{ends} of them are about what happens as the turn ends");
    println!("RESULT {different} differences");
    if different > 0 {
        process::exit(1);
    }
}
