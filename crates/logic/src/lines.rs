//! Whether whole lines fit in the model. A line that it leaves out can be the only win, and then "no win" is wrong. Two kinds are
//! tried on random positions: lines that go on for as long as they can, and wins that the usual solver finds. The model isn't asked to
//! find them. It is told each step, and only has to allow it, which is quick and never ends without an answer.

use crate::answers::solve_or_remember;
use crate::cpsat::{Preparation, Settings, Status};
use crate::play::{Order, orders, orders_of, outcome_of, wins};
use crate::position::{Position, TILES};
use crate::random::{Accepted, Random, at, puzzle_start};
use crate::rules::{Game, Luck};
use duelyst_kernel::Engine;
use duelyst_kernel::types::{Command, GameState, Status as Over};
use duelyst_solver::{Limits, Plan, Verdict};
use serde_json::{Value, json};
use std::time::Duration;

/// Lines that are played from one position. Of each the numbers are looked at, and the longest is given to the model.
const LINES: usize = 6;
/// Orders that are tried for each step, to go on with the one that leaves most to do.
const TRIES: usize = 6;
/// What the usual solver may try. Counted, so that the same seed always gives the same.
const COMMANDS: u64 = 10_000;

#[derive(Default)]
pub struct Tally {
    pub lines: usize,
    /// The most steps that a line had.
    pub longest: usize,
    /// Lines that the model was asked about.
    pub given: usize,
    /// Wins that it was asked about.
    pub won: usize,
    /// Wins that depend on what is drawn, or replace a card. The model leaves those out.
    pub left_out: usize,
    pub wrong: Vec<String>,
}
impl Tally {
    pub fn add(&mut self, other: Tally) {
        self.lines += other.lines;
        self.longest = self.longest.max(other.longest);
        self.given += other.given;
        self.won += other.won;
        self.left_out += other.left_out;
        self.wrong.extend(other.wrong);
    }
}
pub enum Outcome {
    Refused(String),
    Tried(Value, Tally),
}

/// The same seed gives the same position and the same lines. Without a card that is wanted, half of the positions have one that changes
/// how much can be done. By chance alone those hardly ever come with enough mana, copies and time to matter.
pub fn try_one(engine: &Engine, accepted: &Accepted, wanted: Option<u32>, seed: u64) -> Outcome {
    let mut random = Random::new(seed);
    let wanted = wanted.or_else(|| if random.below(2) == 0 { accepted.busy_card(&mut random) } else { None });
    let mut puzzle = accepted.position_of(&mut random, wanted, true);
    repeat_some(&mut puzzle, wanted, &mut random);
    let start = match puzzle_start(engine, &puzzle) {
        Ok(start) => start,
        Err(why) => return Outcome::Refused(format!("the engine refuses the position: {why}")),
    };
    match look_at(engine, &start, &mut random) {
        Ok(tally) => Outcome::Tried(puzzle, tally),
        Err(why) => Outcome::Refused(why),
    }
}

/// Several of the same card and unit, and little mana. How often something can be done is easily wrong there.
fn repeat_some(puzzle: &mut Value, wanted: Option<u32>, random: &mut Random) {
    const HAND: usize = 6;
    const LITTLE: usize = 4;
    let position = &mut puzzle["position"];
    if random.below(3) > 0 {
        let hand = position["players"][0]["hand"].as_array_mut().expect("a hand");
        while hand.len() < HAND && random.below(4) > 0 {
            hand.push(hand[random.below(hand.len())].clone());
        }
    }
    if random.below(3) > 0 {
        let most = if random.below(3) > 0 { LITTLE } else { 9 };
        position["players"][0]["mana"] = json!(1 + random.below(most));
    }
    if random.below(2) == 0 {
        // Another of the card that is wanted, if we have that. If not, the first on the board is one of our units.
        let is_free = |tile: &Value| {
            let is_there = |one: &Value| one["at"] == *tile;
            !["board", "players"].iter().any(|part| position[part].as_array().is_some_and(|all| all.iter().any(is_there)))
        };
        let free: Vec<Value> = (0..TILES).map(at).filter(is_free).collect();
        let is_wanted = |one: &&Value| one["player"] == 1 && wanted.is_some_and(|id| one["id"] == id);
        let board = position["board"].as_array().expect("a board");
        let mut twin = board.iter().find(is_wanted).unwrap_or(&board[0]).clone();
        twin["at"] = free[random.below(free.len())].clone();
        position["board"].as_array_mut().expect("a board").push(twin);
    }
}

/// What is wrong with the model in this position. An error is why the model doesn't take it.
pub fn look_at(engine: &Engine, start: &GameState, random: &mut Random) -> Result<Tally, String> {
    let position = Position::read(engine, start)?;
    if position.loses_track() {
        return Err("the model loses track, and says so".into());
    }
    let mut tally = Tally::default();
    // A fault in this itself has to be seen too.
    if let Err(why) = try_lines(engine, start, &position, random, &mut tally) {
        tally.wrong.push(why);
    }
    Ok(tally)
}
fn try_lines(engine: &Engine, start: &GameState, position: &Position, random: &mut Random, tally: &mut Tally) -> Result<(), String> {
    let mut longest: Vec<Order> = Vec::new();
    for nth in 0..LINES {
        let line = long_line(engine, start, random, nth % 2 == 0)?;
        tally.lines += 1;
        if let Some(why) = too_much(position, &line) {
            tally.wrong.push(format!("{why}, in {line:?}"));
            return Ok(());
        }
        if line.len() > longest.len() {
            longest = line;
        }
    }
    tally.longest = longest.len();
    tally.given = 1;
    if !allows(position, &longest, false)? {
        tally.wrong.push(format!("the model doesn't allow {longest:?}"));
        return Ok(());
    }
    let limits = Limits { commands: COMMANDS, time: Duration::from_secs(60), ..Limits::default() };
    let solution = duelyst_solver::solve(engine, start, limits);
    if solution.result != Verdict::Win {
        return Ok(());
    }
    let Some(line) = solution.plan.as_ref().and_then(commands_of) else {
        tally.left_out = 1;
        return Ok(());
    };
    let line = orders_of(engine, start, &line)?;
    if wins(engine, start, &line) != Ok(true) {
        return Err("a win of the usual solver that can't be played again".into());
    }
    tally.won = 1;
    if let Some(why) = too_much(position, &line) {
        tally.wrong.push(format!("{why}, in the win {line:?}"));
    } else if !allows(position, &line, true)? {
        tally.wrong.push(format!("the model denies the win {line:?}"));
    }
    Ok(())
}

/// Without a part that depends on chance, and without replacing a card.
fn commands_of(mut plan: &Plan) -> Option<Vec<Command>> {
    let mut line = Vec::new();
    loop {
        match plan {
            Plan::Won => return Some(line),
            Plan::Then(Command::Replace { .. } | Command::CancelFollowup, _) | Plan::Random(..) => return None,
            Plan::Then(command, rest) => {
                line.push(command.clone());
                plan = rest;
            }
        }
    }
}

/// Goes on until nothing is left to do, without killing a General. Either at random, or so that much is left to do.
fn long_line(engine: &Engine, start: &GameState, random: &mut Random, careful: bool) -> Result<Vec<Order>, String> {
    /// Nothing takes so long. If something does, the model has no such line, which shows.
    const MOST: usize = 60;
    let (mut state, mut line) = (start.clone(), Vec::new());
    while line.len() < MOST {
        // What it leads to may be more than the model knows. That is another matter.
        let Ok(all) = orders(engine, &state, false) else { break };
        let kind = |order: &Order| match order {
            Order::Move(..) => 0,
            Order::Attack(..) => 1,
            Order::End => 2,
            Order::Play(id, _) => 3 + id,
        };
        let all: Vec<(&Order, &Vec<GameState>)> = all.iter().filter(|(_, states)| states.iter().all(|state| state.status != Over::Over)).collect();
        let mut kinds: Vec<u32> = all.iter().map(|(order, _)| kind(order)).collect();
        kinds.dedup();
        let mut best: Option<(usize, &Order, GameState)> = None;
        for _ in 0..if careful { TRIES } else { 1 } {
            if kinds.is_empty() {
                break;
            }
            let wanted = kinds[random.below(kinds.len())];
            let alike: Vec<_> = all.iter().filter(|(order, _)| kind(order) == wanted).collect();
            let (order, states) = alike[random.below(alike.len())];
            let next = &states[random.below(states.len())];
            if outcome_of(engine, next).is_err() {
                continue;
            }
            let left = Position::read(engine, next).map_or(0, |position| position.most_steps());
            if best.as_ref().is_none_or(|(most, ..)| left > *most) {
                best = Some((left, order, next.clone()));
            }
        }
        let Some((_, order, next)) = best else { break };
        line.push(order.clone());
        state = next;
    }
    Ok(line)
}

/// Whether a line does something more often than the position says it can be done.
fn too_much(position: &Position, line: &[Order]) -> Option<String> {
    let played = |id: u32| line.iter().filter(|order| matches!(order, Order::Play(other, _) if *other == id)).count();
    for order in line {
        let Order::Play(id, _) = order else { continue };
        let most = position.kind_of(*id).map_or(0, |kind| position.kinds[kind].most as usize);
        if played(*id) > most {
            return Some(format!("card {id} is played {} times and not at most {most}", played(*id)));
        }
    }
    let cards = line.iter().filter(|order| matches!(order, Order::Play(..))).count();
    let (most_cards, most_actions) = (position.most_cards(), position.most_actions());
    if cards > most_cards {
        return Some(format!("{cards} cards and not at most {most_cards}"));
    }
    let actions = line.len() - cards;
    (actions > most_actions).then(|| format!("{actions} moves and attacks and not at most {most_actions}"))
}

/// Whether the model has this line, and says that it wins if that is asked.
fn allows(position: &Position, line: &[Order], must_win: bool) -> Result<bool, String> {
    let luck = if must_win { Luck::None } else { Luck::Chosen };
    let mut game = Game::new(position, line.len(), luck, must_win);
    line.iter().enumerate().for_each(|(step, order)| game.must_do(step, order));
    if must_win {
        game.must_win();
    }
    let settings = Settings { seconds: 60.0, threads: 1, seed: 1, log: false, all: false, preparation: Preparation::Usual };
    match solve_or_remember(&game.model.bytes(), settings)?.status {
        Status::Solved => Ok(true),
        Status::Impossible => Ok(false),
        other => Err(format!("{other:?} for a line that is given")),
    }
}
