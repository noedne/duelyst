//! Whether a puzzle can be won without what its line is about. A line is taken apart into what it does: each card it
//! plays, on whom, who attacks whom, and who moves. For each of these: is there a win that does it fewer times?

use crate::cards::*;
use crate::cpsat::{Settings, Status, race};
use crate::model::Sum;
use crate::play::{Order, commands, results, wins};
use crate::position::*;
use crate::rules::*;
use duelyst_kernel::Engine;
use duelyst_kernel::types::{Command, GameState, Position as At};

/// Units of one card count together, by where they come from. A unit stays the same when it changes sides.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sort {
    pub id: u32,
    pub from: Origin,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    Us,
    Them,
    Later,
}

/// One kind of thing that a line does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Part {
    Play(u32),
    /// With one of these as this choice.
    PlayOn(u32, usize, Sort),
    /// With this pair, either way around.
    Swap(u32, Sort, Sort),
    Attack(Sort, Sort),
    Move(Sort),
}

#[derive(Clone, Debug)]
pub enum Verdict {
    /// There is no win that does it fewer times: none without luck, and without replacing a card.
    Needed,
    Without(Vec<Order>),
    Unknown,
}

/// Reads a line such as `play 1 0,2; choose 1,2; move 0,2 4,2; attack 4,2 5,2`.
pub fn read_line(line: &str) -> Known<Vec<Command>> {
    let read = |command: &str| -> Option<Command> {
        let words: Vec<&str> = command.split_whitespace().collect();
        let at = |word: &str| -> Option<At> {
            let (x, y) = word.split_once(',')?;
            Some(At { x: x.parse().ok()?, y: y.parse().ok()? })
        };
        Some(match words[..] {
            ["play", hand, to] => Command::Play { hand: hand.parse().ok()?, at: at(to)? },
            ["spell", to] => Command::Spell { at: at(to)? },
            ["choose", to] => Command::Followup { at: at(to)? },
            ["move", from, to] => Command::Move { from: at(from)?, to: at(to)? },
            ["attack", from, to] => Command::Attack { from: at(from)?, to: at(to)? },
            _ => return None,
        })
    };
    let commands = line.split(';').map(str::trim).filter(|command| !command.is_empty());
    commands.map(|command| read(command).ok_or(format!("not a command: {command}"))).collect()
}

/// Writes a line so that `read_line` can read it. `states` has the start and what came of each order.
pub fn write_line(engine: &Engine, line: &[Order], states: &[GameState]) -> Option<String> {
    let at = |tile: &At| format!("{},{}", tile.x, tile.y);
    let mut all = Vec::new();
    for (order, state) in line.iter().zip(states) {
        for command in commands(engine, state, order)? {
            all.push(match &command {
                Command::Play { hand, at: to } => format!("play {hand} {}", at(to)),
                Command::Spell { at: to } => format!("spell {}", at(to)),
                Command::Followup { at: to } => format!("choose {}", at(to)),
                Command::Move { from, to } => format!("move {} {}", at(from), at(to)),
                Command::Attack { from, to } => format!("attack {} {}", at(from), at(to)),
                _ => return None,
            });
        }
    }
    Some(all.join("; "))
}

fn sort_at(engine: &Engine, start: &GameState, state: &GameState, tile: At) -> Option<Sort> {
    let (_, unit) = state.board_cards().find(|(_, card)| card.at == tile && card.kind == duelyst_kernel::types::Kind::Unit)?;
    let before = start.board_cards().find(|(_, card)| card.index == unit.index);
    let from = match before {
        Some((_, card)) if card.owner == Some(start.current) => Origin::Us,
        Some(_) => Origin::Them,
        None => Origin::Later,
    };
    debug_assert!(engine.context.on_board(tile));
    Some(Sort { id: unit.id, from })
}

/// How a line ends.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum End {
    /// Whatever chance decides.
    Wins,
    DoesNotWin,
    /// One of its commands isn't possible, and why.
    Stops(String),
}

/// What a line does, with how many times, in order: as far as it can be played.
pub fn parts_of(engine: &Engine, start: &GameState, line: &[Command]) -> Known<(Vec<(Part, i64)>, End)> {
    let mut parts: Vec<(Part, i64)> = Vec::new();
    let mut add = |part: Part| match parts.iter_mut().find(|(known, _)| *known == part) {
        Some((_, count)) => *count += 1,
        None => parts.push((part, 1)),
    };
    let mut states = vec![start.clone()];
    // The card being played, how many tiles were chosen, and the first unit.
    let mut playing: Option<(u32, usize, Option<Sort>)> = None;
    for command in line {
        let state = &states[0];
        if let Some(why) = states.iter().find_map(|state| engine.why_illegal(state, command)) {
            return Ok((parts, End::Stops(format!("{command:?}: {why}"))));
        }
        let sort = |tile: At| sort_at(engine, start, state, tile);
        let mut choose = |id: u32, place: usize, first: Option<Sort>, tile: At| -> Known<Option<Sort>> {
            let rule = rule_of(&engine.context, id)?;
            // The first tile of a unit is where it arrives.
            let Some(stage) = place.checked_sub(usize::from(rule.is_unit)) else { return Ok(None) };
            let Some(Stage { pick: Pick::Unit { .. }, .. }) = rule.stages.get(stage) else { return Ok(first) };
            let Some(on) = sort(tile) else { return Ok(first) };
            let is_swap = rule.swaps_two();
            match first {
                _ if !is_swap => add(Part::PlayOn(id, stage, on)),
                Some(first) => add(Part::Swap(id, first, on)),
                None => {}
            }
            Ok(Some(on))
        };
        match command {
            Command::Move { from, .. } => add(Part::Move(sort(*from).ok_or("a move of nobody")?)),
            Command::Attack { from, to } => add(Part::Attack(sort(*from).ok_or("an attack by nobody")?, sort(*to).ok_or("an attack on nobody")?)),
            Command::Play { hand, at } => {
                let card = state.player(state.current).hand.get(*hand).copied().flatten().ok_or("a card that isn't in hand")?;
                let id = held_id(state.card(card));
                let first = choose(id, 0, None, *at)?;
                playing = Some((id, 1, first));
                add(Part::Play(id));
            }
            Command::Spell { at } => {
                let id = state.card(state.player(state.current).spell.ok_or("no Bloodbound Spell")?).id;
                let first = choose(id, 0, None, *at)?;
                playing = Some((id, 1, first));
                add(Part::Play(id));
            }
            Command::Followup { at } => {
                let (id, place, first) = playing.ok_or("a choice without a card")?;
                playing = Some((id, place + 1, choose(id, place, first, *at)?));
            }
            other => return Err(format!("{other:?} in a line")),
        }
        let mut next = Vec::new();
        for state in &states {
            next.extend(results(engine, state, command));
        }
        states = next;
        if states.len() > 1000 {
            return Err("too many ways that chance can go".into());
        }
    }
    let wins = states.iter().all(|state| state.player(start.current).winner);
    Ok((parts, if wins { End::Wins } else { End::DoesNotWin }))
}

fn is_of(position: &Position, unit: usize, sort: Sort) -> bool {
    let unit = &position.units[unit];
    let from = match (unit.arrives, unit.mine) {
        (Arrives::Already, true) => Origin::Us,
        (Arrives::Already, false) => Origin::Them,
        _ => Origin::Later,
    };
    Sort { id: unit.id, from } == sort
}

impl Game<'_> {
    /// How many times a solution does this.
    fn times(&mut self, part: &Part) -> Sum {
        let mut times = Sum::default();
        let position = self.position;
        let kind_of = |id: u32| position.kinds.iter().position(|copies| copies.rule.id == id).expect("a card that can come to hand");
        let of = |sort: Sort| -> Vec<usize> { (0..position.units.len()).filter(|&u| is_of(position, u, sort)).collect() };
        for step in &self.steps {
            let m = &mut self.model;
            match *part {
                Part::Play(id) => times += Sum::from(step.plays[kind_of(id)]),
                Part::PlayOn(id, stage, sort) => {
                    let picks = &step.picks[kind_of(id)][stage];
                    of(sort).into_iter().filter(|&u| u < picks.len()).for_each(|u| times += Sum::from(picks[u]));
                }
                Part::Swap(id, a, b) => {
                    let [first, second] = &step.picks[kind_of(id)][..] else { continue };
                    let mut each = Vec::new();
                    for (a, b) in [(of(a), of(b)), (of(b), of(a))] {
                        let first = m.or(a.iter().map(|&u| first[u]));
                        let second = m.or(b.iter().map(|&u| second[u]));
                        each.push(m.and([first, second]));
                    }
                    times += Sum::from(m.or(each));
                }
                Part::Attack(a, b) => {
                    let attacks = m.or(of(a).iter().map(|&u| step.attacks[u]));
                    let target = m.or(of(b).iter().map(|&u| step.target[u]));
                    times += Sum::from(m.and([attacks, target]));
                }
                Part::Move(sort) => of(sort).into_iter().for_each(|u| times += Sum::from(step.moves[u])),
            }
        }
        times
    }
}

/// Looks for a win that does each part fewer times than the line. Calls back as soon as one is settled.
pub fn check(
    engine: &Engine,
    start: &GameState,
    position: &Position,
    parts: &[(Part, i64)],
    settings: impl Fn() -> Settings,
    mut tell: impl FnMut(usize, &Verdict, f64),
) -> Known<Vec<Verdict>> {
    let steps = position.most_steps();
    let mut verdicts: Vec<Option<Verdict>> = vec![None; parts.len()];
    for now in 0..parts.len() {
        if verdicts[now].is_some() {
            continue;
        }
        let began = std::time::Instant::now();
        let mut game = Game::new(position, steps, Luck::None, true);
        game.must_win();
        let times: Vec<Sum> = parts.iter().map(|(part, _)| game.times(part)).collect();
        game.model.at_most(&times[now], parts[now].1 - 1, &[]);
        let answer = race(&game.model.bytes(), settings())?;
        let took = began.elapsed().as_secs_f64();
        let verdict = match answer.status {
            Status::Invalid => return Err("CP-SAT doesn't accept the model".into()),
            Status::Unknown => Verdict::Unknown,
            Status::Impossible => Verdict::Needed,
            Status::Solved => {
                let values = &answer.solutions[0];
                let line: Vec<Order> = (0..steps).map_while(|step| game.order(values, step)).collect();
                if !wins(engine, start, &line)? {
                    return Err(format!("the engine says that this doesn't win: {line:?}"));
                }
                // It may settle others too.
                for (other, (_, count)) in parts.iter().enumerate() {
                    if other != now && verdicts[other].is_none() && times[other].value(values) < *count {
                        let verdict = Verdict::Without(line.clone());
                        tell(other, &verdict, 0.0);
                        verdicts[other] = Some(verdict);
                    }
                }
                Verdict::Without(line)
            }
        };
        tell(now, &verdict, took);
        verdicts[now] = Some(verdict);
    }
    Ok(verdicts.into_iter().map(|verdict| verdict.expect("a verdict for each")).collect())
}

/// For people to read.
pub fn name_of(engine: &Engine, part: &Part, count: i64) -> String {
    let card = |id: u32| {
        let name = &engine.context.definition(printed_id(id)).name;
        if id == printed_id(id) { name.clone() } else { format!("the copy of {name}") }
    };
    let unit = |sort: &Sort| {
        let whose = match sort.from {
            Origin::Us => "our",
            Origin::Them => "their",
            Origin::Later => "a new",
        };
        format!("{whose} {}", card(sort.id))
    };
    let what = match part {
        Part::Play(id) => format!("play {}", card(*id)),
        Part::PlayOn(id, 0, on) => format!("play {} on {}", card(*id), unit(on)),
        Part::PlayOn(id, place, on) => format!("play {} with choice {} on {}", card(*id), place + 1, unit(on)),
        Part::Swap(id, a, b) => format!("play {} on {} and {}", card(*id), unit(a), unit(b)),
        Part::Attack(a, b) => format!("attack with {} on {}", unit(a), unit(b)),
        Part::Move(who) => format!("move {}", unit(who)),
    };
    if count > 1 { format!("{what}, {count} times") } else { what }
}
