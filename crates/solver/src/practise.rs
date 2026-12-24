//! Finds a way to win this turn by practice. It can't prove that there is none: `solve` does that.
//!
//! It plays the turn again and again, at first almost at random, and grows ever more likely to do what the best try so
//! far did. Then it forgets everything and starts over, with other settings. This is nested rollout policy adaptation,
//! by Rosin. It suits the puzzles that the search is slow at, where an early step only pays off much later.
//!
//! A try ends as soon as anything is drawn at random, so a win it finds never depends on luck.

use crate::solve::{Plan, Solution, Stopped, Verdict};
use duelyst_kernel::Engine;
use duelyst_kernel::queries::stats_of;
use duelyst_kernel::rules::next_random;
use duelyst_kernel::types::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct Practice<'a> {
    /// Another seed wins other puzzles.
    pub seed: u32,
    pub time: Duration,
    /// The most commands to try.
    pub commands: u64,
    /// Told of every command it tries. Returning true ends the practice.
    pub watch: Option<&'a mut dyn FnMut(&Command) -> bool>,
}
impl Default for Practice<'_> {
    fn default() -> Self {
        Practice { seed: 1, time: Duration::from_secs(60), commands: u64::MAX, watch: None }
    }
}

/// How to practise. No setting is best at every puzzle.
#[derive(Clone, Copy)]
struct Setting {
    /// How much more likely the steps of the best try become each time.
    learn: f64,
    /// How much to prefer the enemy general, and tiles close to it, before anything is learnt.
    bias: f64,
    /// Tries in a round, and rounds before starting over.
    tries: u32,
}
const SETTINGS: [Setting; 4] = [
    Setting { learn: 1.0, bias: 1.0, tries: 40 },
    Setting { learn: 1.0, bias: 0.3, tries: 40 },
    Setting { learn: 0.5, bias: 1.0, tries: 60 },
    Setting { learn: 2.0, bias: 0.6, tries: 25 },
];

/// Places to keep before starting over. Each holds a whole game.
const ROOM: usize = 5000;

/// A position on the way, with what can be done there. Kept, because the same steps are taken often.
struct Place {
    state: GameState,
    choices: Vec<Choice>,
    next: RefCell<HashMap<usize, Next>>,
}
/// Where a step leads. None if anything was drawn at random.
type Next = Option<Rc<Place>>;
struct Choice {
    command: Command,
    /// By which habits know it.
    name: usize,
    bias: f64,
}

/// The same step has the same name wherever in the turn it is taken, so that what is learnt about it carries over.
#[derive(PartialEq, Eq, Hash)]
struct Name {
    kind: std::mem::Discriminant<Command>,
    /// The unit or card that is used, or the spell whose choice it is.
    what: Option<u32>,
    target: Option<Position>,
}

/// How a try ended, best first.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Score {
    Won,
    /// How far from won: the enemy general's health, and a little for each minion beside it.
    Short(f64),
    Lost,
}
#[derive(Clone)]
struct Try {
    score: Score,
    steps: Vec<(Rc<Place>, usize)>,
}

/// How inclined it is to each step, by name. Not at all, if the list isn't that long.
type Habits = Vec<f64>;
fn inclined(habits: &Habits, name: usize) -> f64 {
    habits.get(name).copied().unwrap_or(0.0)
}

pub fn practise(engine: &Engine, start: &GameState, limits: Practice) -> Solution {
    let (began, seed) = (Instant::now(), limits.seed);
    let mut practice = Practising { engine, me: start.current, limits, began, rng: seed, names: HashMap::new(), places: 0, kept: 0, steps: 0 };
    let plan = practice.until_won(start).unwrap_or(None);
    let result = if plan.is_some() { Verdict::Win } else { Verdict::Unknown };
    Solution { result, plan, steps: practice.steps, positions: practice.places, took: began.elapsed() }
}

struct Practising<'a, 'w> {
    engine: &'a Engine,
    me: Player,
    limits: Practice<'w>,
    began: Instant,
    rng: u32,
    names: HashMap<Name, usize>,
    /// Places seen, and those kept since it last started over.
    places: usize,
    kept: usize,
    steps: u64,
}

/// Notes whether anything is drawn at random.
struct Luck(bool);
impl Observer for Luck {
    fn wants_events(&self) -> bool {
        false
    }
    fn choose(&mut self, max: usize) -> Option<usize> {
        self.0 |= max > 1;
        Some(0)
    }
}

impl Practising<'_, '_> {
    /// None if there is nothing to do.
    fn until_won(&mut self, start: &GameState) -> Result<Option<Plan>, Stopped> {
        for round in self.limits.seed as usize.. {
            self.kept = 0;
            let first = Rc::new(self.place_of(start.clone()));
            if first.choices.is_empty() {
                return Ok(None);
            }
            let best = self.round(&first, &mut Habits::new(), SETTINGS[round % SETTINGS.len()], 2)?;
            if best.score == Score::Won {
                let commands = best.steps.iter().rev().map(|(place, chosen)| place.choices[*chosen].command.clone());
                return Ok(Some(commands.fold(Plan::Won, |next, command| Plan::Then(command, Box::new(next)))));
            }
        }
        unreachable!("it goes on until it is stopped")
    }

    /// The best of many tries, learning from the best so far after each.
    fn round(&mut self, first: &Rc<Place>, habits: &mut Habits, setting: Setting, level: u32) -> Result<Try, Stopped> {
        let mut best: Option<Try> = None;
        for _ in 0..setting.tries {
            let one =
                if level == 1 { self.attempt(first, habits, setting.bias)? } else { self.round(first, &mut habits.clone(), setting, level - 1)? };
            let best = match &mut best {
                Some(best) if best.score < one.score => best,
                best => best.insert(one),
            };
            if best.score == Score::Won {
                break;
            }
            adapt(habits, best, setting.learn);
        }
        Ok(best.expect("at least one try"))
    }

    fn attempt(&mut self, first: &Rc<Place>, habits: &Habits, bias: f64) -> Result<Try, Stopped> {
        let mut steps = Vec::new();
        let mut place = first.clone();
        while !place.choices.is_empty() {
            let weights: Vec<f64> = place.choices.iter().map(|choice| (inclined(habits, choice.name) + bias * choice.bias).exp()).collect();
            let chosen = self.pick(&weights);
            let next = self.take(&place, chosen)?;
            steps.push((place, chosen));
            let Some(next) = next else { return Ok(Try { score: Score::Lost, steps }) };
            place = next;
        }
        Ok(Try { score: self.score_of(&place.state), steps })
    }

    fn take(&mut self, place: &Place, chosen: usize) -> Result<Next, Stopped> {
        if let Some(known) = place.next.borrow().get(&chosen) {
            return Ok(known.clone());
        }
        let command = &place.choices[chosen].command;
        if self.steps >= self.limits.commands
            || self.began.elapsed() > self.limits.time
            || self.limits.watch.as_mut().is_some_and(|watch| watch(command))
        {
            return Err(Stopped);
        }
        self.steps += 1;
        let mut luck = Luck(false);
        let (after, _) = self.engine.step_legal(&place.state, command, Some(&mut luck));
        let next = if luck.0 { None } else { Some(Rc::new(self.place_of(after))) };
        if self.kept < ROOM {
            place.next.borrow_mut().insert(chosen, next.clone());
        }
        Ok(next)
    }

    fn place_of(&mut self, state: GameState) -> Place {
        self.places += 1;
        self.kept += 1;
        let mut choices = Vec::new();
        if let Some(enemy) = self.enemy_of(&state).map(|enemy| enemy.at) {
            for command in self.engine.legal_commands(&state) {
                // Too late, nowhere new, and always random.
                if matches!(command, Command::EndTurn | Command::CancelFollowup | Command::Replace { .. }) {
                    continue;
                }
                let count = self.names.len();
                let name = *self.names.entry(name_of(&state, &command)).or_insert(count);
                choices.push(Choice { name, bias: bias_of(&command, enemy), command });
            }
        }
        Place { state, choices, next: RefCell::default() }
    }

    fn enemy_of<'s>(&self, state: &'s GameState) -> Option<&'s Card> {
        state.board.iter().map(|&card| state.card(card)).find(|card| card.kind == Kind::Unit && card.general && card.owner != Some(self.me))
    }
    fn score_of(&self, state: &GameState) -> Score {
        if state.player(self.me).winner {
            return Score::Won;
        }
        let Some(enemy) = self.enemy_of(state).filter(|_| state.status != Status::Over) else { return Score::Lost };
        let theirs = state.board.iter().map(|&card| state.card(card)).filter(|card| card.kind == Kind::Unit && card.owner != Some(self.me));
        Score::Short(f64::from(stats_of(&self.engine.context, enemy).hp) + 0.2 * (theirs.count() - 1) as f64)
    }

    fn pick(&mut self, weights: &[f64]) -> usize {
        let (rng, random) = next_random(self.rng);
        self.rng = rng;
        let mut left = random * weights.iter().sum::<f64>();
        let found = weights.iter().position(|weight| {
            left -= weight;
            left < 0.0
        });
        found.unwrap_or(weights.len() - 1)
    }
}

fn name_of(state: &GameState, command: &Command) -> Name {
    let card = |card: Option<Ix>| card.map(|card| card.0);
    let (what, target) = match command {
        Command::Move { from, to } | Command::Attack { from, to } => (card(state.unit_at(*from)), Some(*to)),
        Command::Play { hand, at } => (card(state.player(state.current).hand[*hand]), Some(*at)),
        Command::Spell { at } => (None, Some(*at)),
        Command::Followup { at } => (state.follow_up.as_ref().map(|pending| pending.choice.spell), Some(*at)),
        _ => (None, None),
    };
    Name { kind: std::mem::discriminant(command), what, target }
}

fn bias_of(command: &Command, enemy: Position) -> f64 {
    let away = |at: &Position| (at.x - enemy.x).abs().max((at.y - enemy.y).abs());
    match command {
        Command::Attack { to, .. } => {
            if away(to) == 0 {
                3.0
            } else {
                1.0
            }
        }
        Command::Move { to, .. } => -0.3 * f64::from(away(to)),
        _ => 0.5,
    }
}

/// Makes each step of a try more likely, and what else could have been done there less.
fn adapt(habits: &mut Habits, one: &Try, learn: f64) {
    let before = habits.clone();
    for (place, chosen) in &one.steps {
        let weights: Vec<f64> = place.choices.iter().map(|choice| inclined(&before, choice.name).exp()).collect();
        let total: f64 = weights.iter().sum();
        for (i, (choice, weight)) in place.choices.iter().zip(weights).enumerate() {
            if habits.len() <= choice.name {
                habits.resize(choice.name + 1, 0.0);
            }
            habits[choice.name] += learn * (f64::from(u8::from(i == *chosen)) - weight / total);
        }
    }
}
