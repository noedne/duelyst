//! Finds a way to win this turn, or proves that there is none.
//!
//! From each position it tries the commands that look best first. It begins by trusting its first impression, then
//! allows ever more doubt: a command far down the list uses up more of it. Once there is doubt enough for everything and
//! still no win, there is none. A win that depends on luck doesn't count: it must work whatever is drawn.

use crate::key::{Key, Keys};
use duelyst_kernel::Engine;
use duelyst_kernel::names::ModifierType;
use duelyst_kernel::queries::stats_of;
use duelyst_kernel::types::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What to do. After a command whose result is random there is a plan for each result, by the key it gives.
#[derive(Clone, Debug)]
pub enum Plan {
    Won,
    Then(Command, Box<Plan>),
    Random(Command, Vec<(Key, Plan)>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Win,
    /// A proof. Without `ends_turn` it says nothing about what happens at the end of the turn.
    None,
    /// It ran out of time or commands, or left out something with too many random results.
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Solution {
    pub result: Verdict,
    /// Only for a win.
    pub plan: Option<Plan>,
    /// Commands tried, and positions looked at. One that was forgotten counts again.
    pub steps: u64,
    pub positions: usize,
    pub took: Duration,
    /// It ran out while it checked commands that won every time so far, but have random results.
    pub unchecked: bool,
}

/// What counts towards a first impression, in health of the enemy general. No style is best at every puzzle.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// For a card still in hand.
    pub card: f64,
    /// For an enemy minion, and for each health it has.
    pub guard: f64,
    pub guard_health: f64,
    /// The share of its attack that a unit threatens with while something is in its way.
    pub blocked: f64,
    /// For each better use of the same card or unit.
    pub again: f64,
}
pub const STYLES: [Style; 4] = [
    Style { card: 0.5, guard: 0.0, guard_health: 0.0, blocked: 0.6, again: 0.6 },
    Style { card: 0.0, guard: 0.5, guard_health: 0.2, blocked: 0.6, again: 0.6 },
    Style { card: 0.5, guard: 0.0, guard_health: 0.0, blocked: 0.9, again: 0.2 },
    Style { card: 1.5, guard: 0.3, guard_health: 0.1, blocked: 0.3, again: 1.5 },
];

pub struct Limits<'a> {
    pub style: Style,
    pub time: Duration,
    /// The most commands to try, for a search that ends in the same place however fast the computer is.
    pub commands: u64,
    /// A command with more random results than this is left out.
    pub outcomes: usize,
    /// How many commands to remember, over all positions: a million take about 70 MB. When there are more it
    /// forgets them all, and works out again what it needs.
    pub room: usize,
    /// Whether ending the turn counts as something to do, for what happens at its end. After that it is too late.
    pub ends_turn: bool,
    /// Told of every command it tries. Returning true ends the search, as running out of time does.
    pub watch: Option<&'a mut dyn FnMut(&Command) -> bool>,
}
impl Default for Limits<'_> {
    fn default() -> Self {
        Limits { style: STYLES[0], time: Duration::from_secs(60), commands: u64::MAX, outcomes: 60, room: 5_000_000, ends_turn: false, watch: None }
    }
}

struct Choice {
    command: Command,
    key: Key,
    score: f64,
    random: bool,
}

/// What came of searching a position.
enum Found {
    Win(Plan),
    None,
    /// None, but something was left out for having too many random results. More doubt won't help.
    LeftOut,
    /// None with so little doubt.
    Unsure,
}
/// Out of time or commands.
pub(crate) struct Stopped;

/// How much doubt a position has been tried with, in vain. With `PROVEN` there is no win.
type Doubt = u32;
const PROVEN: Doubt = Doubt::MAX;
const LEFT_OUT: Doubt = Doubt::MAX - 1;

/// Answers questions about positions, and remembers what it finds out from one to the next. All have to be about the
/// same player, on the same turn.
pub struct Solver<'a, 'w> {
    engine: &'a Engine,
    me: Player,
    /// For each question.
    pub limits: Limits<'w>,
    began: Instant,
    keys: Keys,
    choices: HashMap<Key, Rc<[Choice]>>,
    /// How many commands are in there.
    kept: usize,
    /// Never forgotten, or a long search might not end. It takes little room.
    failed: HashMap<Key, Doubt>,
    positions: usize,
    steps: u64,
}

/// Answers one question.
pub fn solve(engine: &Engine, start: &GameState, limits: Limits) -> Solution {
    Solver::new(engine, start.current, limits).solve(start)
}

/// Gives the results wanted for the first random draws, and the first possible one for the rest.
pub(crate) struct Dice<'a> {
    pub wanted: &'a [usize],
    /// What was drawn, and from how many.
    pub draws: Vec<(usize, usize)>,
}
impl Observer for Dice<'_> {
    fn wants_events(&self) -> bool {
        false
    }
    fn choose(&mut self, max: usize) -> Option<usize> {
        if max < 2 {
            return Some(0);
        }
        let drawn = self.wanted.get(self.draws.len()).copied().unwrap_or(0);
        self.draws.push((drawn, max));
        Some(drawn)
    }
}

/// What to want after these, to go through all there can be, as on an odometer. None after the last.
pub(crate) fn next_draws(draws: &[(usize, usize)]) -> Option<Vec<usize>> {
    let last = draws.iter().rposition(|&(drawn, max)| drawn + 1 < max)?;
    let mut wanted: Vec<usize> = draws[..=last].iter().map(|&(drawn, _)| drawn).collect();
    wanted[last] += 1;
    Some(wanted)
}

impl<'a, 'w> Solver<'a, 'w> {
    pub fn new(engine: &'a Engine, me: Player, limits: Limits<'w>) -> Self {
        Solver {
            engine,
            me,
            limits,
            began: Instant::now(),
            keys: Keys::default(),
            choices: HashMap::new(),
            kept: 0,
            failed: HashMap::new(),
            positions: 0,
            steps: 0,
        }
    }

    /// Whether there is a win from here.
    pub fn solve(&mut self, state: &GameState) -> Solution {
        let key = self.keys.of(state);
        self.deepen(|solver, doubt| solver.search(state, key, doubt))
    }
    /// Whether there is a win that begins with this command, which has to be legal.
    pub fn solve_after(&mut self, state: &GameState, command: &Command) -> Solution {
        let mut choice = None;
        self.deepen(|solver, doubt| {
            if choice.is_none() {
                let (after, draws) = solver.run(state, command, &[])?;
                choice = Some(Choice { command: command.clone(), key: solver.keys.of(&after), score: 0.0, random: !draws.is_empty() });
            }
            solver.follow(state, choice.as_ref().expect("just made"), doubt)
        })
    }
    /// The same for everything that can be done, which shows how many ways there are to begin, and how many that look good fail.
    pub fn solve_each(&mut self, state: &GameState) -> Vec<(Command, Solution)> {
        let mut commands = self.engine.legal_commands(state);
        commands.retain(|command| self.is_worth_trying(command));
        commands.into_iter().map(|command| (command.clone(), self.solve_after(state, &command))).collect()
    }

    /// Not going back on a choice, which leads nowhere new, nor usually ending the turn, when it is too late.
    fn is_worth_trying(&self, command: &Command) -> bool {
        match command {
            Command::EndTurn => self.limits.ends_turn,
            Command::CancelFollowup => false,
            _ => true,
        }
    }

    /// Searches with ever more doubt, until there is an answer or no more time.
    fn deepen(&mut self, mut search: impl FnMut(&mut Self, Doubt) -> Result<Found, Stopped>) -> Solution {
        (self.began, self.steps, self.positions) = (Instant::now(), 0, 0);
        let mut doubt = 0;
        let (result, plan) = loop {
            match search(self, doubt) {
                Ok(Found::Win(plan)) => break (Verdict::Win, Some(plan)),
                Ok(Found::None) => break (Verdict::None, None),
                Ok(Found::LeftOut) | Err(Stopped) => break (Verdict::Unknown, None),
                Ok(Found::Unsure) => doubt += 1,
            }
        };
        Solution { result, plan, steps: self.steps, positions: self.positions, took: self.began.elapsed(), unchecked: false }
    }

    /// The state after a command, and what was drawn on the way.
    fn run(&mut self, state: &GameState, command: &Command, wanted: &[usize]) -> Result<(GameState, Vec<(usize, usize)>), Stopped> {
        if self.steps >= self.limits.commands
            || self.began.elapsed() > self.limits.time
            || self.limits.watch.as_mut().is_some_and(|watch| watch(command))
        {
            return Err(Stopped);
        }
        self.steps += 1;
        let mut dice = Dice { wanted, draws: Vec::new() };
        let (after, _) = self.engine.step_legal(state, command, Some(&mut dice));
        Ok((after, dice.draws))
    }

    /// Every result a command can have, or None if there are too many.
    fn outcomes_of(&mut self, state: &GameState, command: &Command) -> Result<Option<Vec<(Key, GameState)>>, Stopped> {
        let most = self.limits.outcomes;
        let mut found: Vec<(Key, GameState)> = Vec::new();
        let mut tried = 0; // many draws can give the same result
        let mut wanted = Vec::new();
        loop {
            let (after, draws) = self.run(state, command, &wanted)?;
            let key = self.keys.of(&after);
            if found.iter().all(|(other, _)| *other != key) {
                found.push((key, after));
            }
            tried += 1;
            if found.len() > most || tried > most * 10 {
                return Ok(None);
            }
            let Some(next) = next_draws(&draws) else { return Ok(Some(found)) };
            wanted = next;
        }
    }

    fn choices_for(&mut self, state: &GameState, key: Key) -> Result<Rc<[Choice]>, Stopped> {
        if let Some(known) = self.choices.get(&key) {
            return Ok(known.clone());
        }
        let mut seen = HashSet::from([key]);
        let mut found: Vec<Choice> = Vec::new();
        for command in self.engine.legal_commands(state) {
            if !self.is_worth_trying(&command) {
                continue;
            }
            let (after, draws) = self.run(state, &command, &[])?;
            let random = !draws.is_empty();
            if !random && after.status == Status::Over && !after.player(self.me).winner {
                continue;
            }
            let key = self.keys.of(&after);
            // A random one only might lead there, so it doesn't count as having been.
            if !random && !seen.insert(key) {
                continue;
            }
            let score = impression(self.engine, &after, self.me, &self.limits.style) + if random { 1.0 } else { 0.0 };
            found.push(Choice { command, key, score, random });
        }
        let by_score = |a: &Choice, b: &Choice| a.score.total_cmp(&b.score);
        found.sort_by(by_score);
        // Each further use of the same card or unit waits a little longer, so that twenty tiles for one minion don't hide the rest.
        let mut uses: HashMap<User, f64> = HashMap::new();
        for choice in &mut found {
            let before = uses.entry(user_of(&choice.command)).or_insert(0.0);
            choice.score += self.limits.style.again * *before;
            *before += 1.0;
        }
        found.sort_by(by_score);
        let found: Rc<[Choice]> = found.into();
        if self.kept + found.len() > self.limits.room {
            self.choices.clear(); // those in use live on until they are done with
            self.kept = 0;
        }
        self.kept += found.len();
        self.positions += 1;
        self.choices.insert(key, found.clone());
        Ok(found)
    }

    /// What is known after trying a position in vain with this much doubt.
    fn verdict_so_far(&self, key: Key, doubt: Doubt) -> Option<Found> {
        match self.failed.get(&key) {
            Some(&PROVEN) => Some(Found::None),
            Some(&LEFT_OUT) => Some(Found::LeftOut),
            Some(&tried) if tried >= doubt => Some(Found::Unsure),
            _ => None,
        }
    }

    fn search(&mut self, state: &GameState, key: Key, doubt: Doubt) -> Result<Found, Stopped> {
        if state.status == Status::Over {
            return Ok(if state.player(self.me).winner { Found::Win(Plan::Won) } else { Found::None });
        }
        if state.current != self.me {
            return Ok(Found::None); // the turn is over
        }
        if let Some(known) = self.verdict_so_far(key, doubt) {
            return Ok(known);
        }
        let mut tried = PROVEN;
        for (i, choice) in self.choices_for(state, key)?.iter().enumerate() {
            // Its place in the list, counted from 1 and as a power of 2, rounded up.
            let Some(left) = doubt.checked_sub((i + 1).next_power_of_two().ilog2()) else {
                tried = doubt;
                break;
            };
            match self.follow(state, choice, left)? {
                Found::Win(plan) => return Ok(Found::Win(plan)),
                Found::Unsure => tried = doubt,
                Found::LeftOut => tried = tried.min(LEFT_OUT),
                Found::None => {}
            }
        }
        self.failed.insert(key, tried);
        Ok(self.verdict_so_far(key, doubt).expect("just found out"))
    }

    fn follow(&mut self, state: &GameState, choice: &Choice, doubt: Doubt) -> Result<Found, Stopped> {
        let command = &choice.command;
        if !choice.random {
            if let Some(known) = self.verdict_so_far(choice.key, doubt) {
                return Ok(known);
            }
            let (after, _) = self.run(state, command, &[])?;
            return Ok(match self.search(&after, choice.key, doubt)? {
                Found::Win(next) => Found::Win(Plan::Then(command.clone(), Box::new(next))),
                vain => vain,
            });
        }
        let Some(all) = self.outcomes_of(state, command)? else { return Ok(Found::LeftOut) };
        let mut results = Vec::new();
        for (key, after) in all {
            match self.search(&after, key, doubt)? {
                Found::Win(next) => results.push((key, next)),
                vain => return Ok(vain),
            }
        }
        Ok(Found::Win(Plan::Random(command.clone(), results)))
    }
}

/// The unit or card a command uses, or its kind.
type User = (std::mem::Discriminant<Command>, Option<Position>, Option<usize>);
fn user_of(command: &Command) -> User {
    let (from, hand) = match command {
        Command::Move { from, .. } | Command::Attack { from, .. } => (Some(*from), None),
        Command::Play { hand, .. } | Command::Replace { hand } => (None, Some(*hand)),
        _ => (None, None),
    };
    (std::mem::discriminant(command), from, hand)
}

/// How far a position looks from won: the health the enemy general keeps if everything that might reach it hits, and
/// something for what is still to do.
fn impression(engine: &Engine, state: &GameState, me: Player, style: &Style) -> f64 {
    if state.player(me).winner {
        return f64::NEG_INFINITY;
    }
    let units = || state.board.iter().map(|&card| state.card(card)).filter(|card| card.kind == Kind::Unit);
    let is_mine = |card: &Card| card.owner == Some(me);
    let Some(enemy) = units().find(|card| card.general && !is_mine(card)) else { return 0.0 };
    let threat = units().filter(|card| is_mine(card)).fold(0.0, |sum, unit| sum + threat_of(engine, state, unit, enemy, style));
    let hp = |card: &Card| f64::from(stats_of(&engine.context, card).hp);
    let cards = state.player(me).hand.iter().flatten().count() as f64;
    let guards =
        units().filter(|card| !is_mine(card) && card.index != enemy.index).fold(0.0, |sum, card| sum + style.guard + style.guard_health * hp(card));
    hp(enemy) - threat + cards * style.card + guards
}

/// The harm that a unit may still do to the enemy general this turn.
pub(crate) fn threat_of(engine: &Engine, state: &GameState, unit: &Card, enemy: &Card, style: &Style) -> f64 {
    let stats = stats_of(&engine.context, unit);
    let hits = stats.attacks - unit.attacks_made;
    if unit.exhausted || hits <= 0 {
        return 0.0;
    }
    let apart = |at: Position| ((at.x - enemy.at.x).abs(), (at.y - enemy.at.y).abs());
    let in_reach = |at: Position| apart(at).0.max(apart(at).1) <= stats.reach;
    let has = |ty: ModifierType| unit.modifiers.iter().any(|m| m.ty == ty);
    let harm = f64::from(stats.atk * hits);
    if in_reach(unit.at) {
        return harm * if has(ModifierType::ModifierProvoked) { style.blocked } else { 1.0 };
    }
    if unit.moves_made >= stats.moves || unit.attacks_made > 0 {
        return 0.0;
    }
    let (across, along) = apart(unit.at);
    let steps = (across - stats.reach).max(0) + (along - stats.reach).max(0);
    if steps > stats.speed && !has(ModifierType::ModifierFlying) {
        return -0.01 * f64::from(steps);
    }
    let gets_there = state.follow_up.is_some() || engine.moves_from(state, unit.at).into_iter().any(in_reach);
    harm * if gets_there { 0.9 } else { style.blocked }
}
