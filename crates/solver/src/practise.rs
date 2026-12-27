//! Finds a way to win this turn by practice. It can't prove that there is none: `solve` does that.
//!
//! It plays the turn again and again, at first almost at random, and grows ever more likely to do what the best try so
//! far did. Then it forgets everything and starts over, with other settings. This is nested rollout policy adaptation,
//! by Rosin, with a bias as in Cazenave's generalized version. It suits the puzzles that the search is slow at, where an
//! early step only pays off much later.
//!
//! A try counts as good as its best point, and only the steps up to there are learnt from: what came after could have
//! been left undone. Where something is drawn at random it goes on from one result, another each time. Such a try counts
//! as good as the worst of several, and a win only if the same steps win whatever is drawn.

use crate::check::{Check, Checked};
use crate::key::{Key, Keys};
use crate::solve::{Plan, STYLES, Solution, Stopped, Verdict, threat_of};
use duelyst_kernel::Engine;
use duelyst_kernel::queries::stats_of;
use duelyst_kernel::rules::next_random;
use duelyst_kernel::types::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub struct Practice<'a> {
    /// Another seed wins other puzzles.
    pub seed: u32,
    pub time: Duration,
    /// The most commands to try.
    pub commands: u64,
    /// Whether ending the turn counts as something to do, for what happens at its end.
    pub ends_turn: bool,
    /// How many to use for checking that a win is certain. The rest is done on one.
    pub cores: usize,
    /// How many are going through all that can be drawn, if others practise too. The rest wait meanwhile, as that takes every
    /// core and seldom fails.
    pub checking: Option<&'a AtomicUsize>,
    /// Told of the commands it tries, but for those on other cores. Returning true ends the practice.
    pub watch: Option<&'a mut dyn FnMut(&Command) -> bool>,
    /// Told of every place a try gets to, by luck or not.
    pub reached: Option<&'a mut dyn FnMut(&GameState)>,
}
impl Default for Practice<'_> {
    fn default() -> Self {
        Practice {
            seed: 1,
            time: Duration::from_secs(60),
            commands: u64::MAX,
            ends_turn: false,
            cores: 1,
            checking: None,
            watch: None,
            reached: None,
        }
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

/// How often to play a try with random results again, to see how good it is without luck.
const AGAIN: u32 = 8;
/// And how often if it still wins, but a check with this few commands doesn't settle whether it always does.
const MANY: u32 = 300;
const FEW: u64 = 3000;

/// A position on the way, with what can be done there. Kept, because the same steps are taken often.
struct Place {
    state: GameState,
    /// How good it is to stop here.
    score: Score,
    choices: Vec<Choice>,
    /// Where the steps lead that aren't random.
    next: RefCell<HashMap<usize, Rc<Place>>>,
}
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

/// How good a place is to stop at, best first.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Score {
    Won,
    /// How far from won, in health of the enemy general. That often doesn't move until the last blows, so what leads up to
    /// them counts too: harm that is ready to be done, and enemy minions hurt or gone.
    Short(f64),
    /// Or the turn can't stop here, because a choice is open.
    Lost,
}
#[derive(Clone)]
struct Try {
    score: Score,
    /// Whether anything on the way was drawn at random.
    lucky: bool,
    /// Only for a win.
    plan: Option<Plan>,
    steps: Vec<(Rc<Place>, usize)>,
}

/// How inclined it is to each step, by name. Not at all, if the list isn't that long.
type Habits = Vec<f64>;
fn inclined(habits: &Habits, name: usize) -> f64 {
    habits.get(name).copied().unwrap_or(0.0)
}

pub fn practise(engine: &Engine, start: &GameState, limits: Practice) -> Solution {
    let (began, seed) = (Instant::now(), limits.seed);
    let mut practice = Practising {
        engine,
        me: start.current,
        limits,
        began,
        rng: seed,
        names: HashMap::new(),
        places: 0,
        kept: 0,
        steps: 0,
        unchecked: false,
        keys: Keys::default(),
        known: HashMap::new(),
    };
    let plan = practice.until_won(start).unwrap_or(None);
    let result = if plan.is_some() { Verdict::Win } else { Verdict::Unknown };
    Solution { result, plan, steps: practice.steps, positions: practice.places, took: began.elapsed(), unchecked: practice.unchecked }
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
    /// Whether it was stopped while it went through all that can be drawn.
    unchecked: bool,
    keys: Keys,
    /// The places kept, since the same one is often reached in another order.
    known: HashMap<Key, Rc<Place>>,
}

/// Draws at random, and notes whether it had to.
pub(crate) struct Luck {
    pub rng: u32,
    pub used: bool,
}
impl Observer for Luck {
    fn wants_events(&self) -> bool {
        false
    }
    fn choose(&mut self, max: usize) -> Option<usize> {
        if max < 2 {
            return Some(0);
        }
        let (rng, random) = next_random(self.rng);
        (self.rng, self.used) = (rng, true);
        Some((random * max as f64) as usize)
    }
}

impl Practising<'_, '_> {
    /// None if there is nothing to do.
    fn until_won(&mut self, start: &GameState) -> Result<Option<Plan>, Stopped> {
        for round in self.limits.seed as usize.. {
            self.kept = 0;
            self.known.clear();
            let first = Rc::new(self.place_of(start.clone()));
            if first.choices.is_empty() {
                return Ok(None);
            }
            let best = self.round(&first, &mut Habits::new(), SETTINGS[round % SETTINGS.len()], 2)?;
            if best.score == Score::Won {
                return Ok(best.plan);
            }
        }
        unreachable!("it goes on until it is stopped")
    }

    /// The best of many tries, learning from the best so far after each.
    fn round(&mut self, first: &Rc<Place>, habits: &mut Habits, setting: Setting, level: u32) -> Result<Try, Stopped> {
        let mut best: Option<Try> = None;
        for _ in 0..setting.tries {
            let one = if level == 1 {
                let one = self.attempt(first, habits, setting.bias)?;
                self.without_luck(first, one, best.as_ref().map(|best| best.score))?
            } else {
                self.round(first, &mut habits.clone(), setting, level - 1)?
            };
            let best = match &mut best {
                Some(best) if best.score < one.score => best,
                best => best.insert(one),
            };
            if best.score == Score::Won {
                break;
            }
            adapt(habits, best, setting);
        }
        Ok(best.expect("at least one try"))
    }

    fn attempt(&mut self, first: &Rc<Place>, habits: &Habits, bias: f64) -> Result<Try, Stopped> {
        let mut steps = Vec::new();
        let mut place = first.clone();
        let mut lucky = false;
        let mut best = (first.score, 0, false); // and how many steps lead to it, and whether any was random
        while !place.choices.is_empty() {
            let weights: Vec<f64> = place.choices.iter().map(|choice| (inclined(habits, choice.name) + bias * choice.bias).exp()).collect();
            let chosen = self.pick(&weights);
            let next = self.take(&place, chosen)?;
            steps.push((place, chosen));
            lucky |= next.1;
            place = next.0;
            if place.score <= best.0 {
                best = (place.score, steps.len(), lucky);
            }
            if let Some(reached) = &mut self.limits.reached {
                reached(&place.state);
            }
        }
        steps.truncate(best.1);
        Ok(Try { score: best.0, steps, lucky: best.2, plan: None })
    }

    /// The try with the score it deserves. That is only worked out as far as it matters: one that is worse than the best
    /// may be worse still.
    fn without_luck(&mut self, first: &Place, mut one: Try, best: Option<Score>) -> Result<Try, Stopped> {
        let is_worse = |score: Score| best.is_some_and(|best| best < score);
        if is_worse(one.score) {
            return Ok(one);
        }
        let line: Vec<Command> = one.steps.iter().map(|(place, chosen)| place.choices[*chosen].command.clone()).collect();
        if !one.lucky {
            if one.score == Score::Won {
                one.plan = Some(line.into_iter().rev().fold(Plan::Won, |next, command| Plan::Then(command, Box::new(next))));
            }
            return Ok(one);
        }
        for _ in 0..AGAIN {
            let again = self.play_again(&first.state, &line)?;
            if one.score < again {
                one.score = again;
            }
            if is_worse(one.score) {
                return Ok(one);
            }
        }
        if one.score == Score::Won {
            match self.prove(&first.state, &line)? {
                Ok(plan) => one.plan = Some(plan),
                Err(score) => one.score = score,
            }
        }
        Ok(one)
    }

    /// How good the same steps are with other luck. Those that aren't possible any more are left out.
    fn play_again(&mut self, start: &GameState, line: &[Command]) -> Result<Score, Stopped> {
        let mut state = start.clone();
        for command in line {
            if state.status == Status::Over {
                break;
            }
            if let Some((after, _)) = self.run(&state, command)? {
                state = after;
            }
        }
        Ok(self.score_of(&state))
    }

    /// How these steps win whatever is drawn, or else the score of a case in which they don't. Going through all that can be
    /// drawn may take millions of commands. So if a few don't settle it, more replays come first.
    fn prove(&mut self, start: &GameState, line: &[Command]) -> Result<Result<Plan, Score>, Stopped> {
        if let Some(settled) = self.check(start, line, FEW)? {
            return Ok(settled);
        }
        for _ in 0..MANY {
            let again = self.play_again(start, line)?;
            if again != Score::Won {
                return Ok(Err(again));
            }
        }
        let checking = self.limits.checking;
        checking.inspect(|checking| _ = checking.fetch_add(1, Ordering::Relaxed));
        let checked = self.check(start, line, u64::MAX);
        checking.inspect(|checking| _ = checking.fetch_sub(1, Ordering::Relaxed));
        self.unchecked = checked.is_err();
        Ok(checked?.expect("no limit but that of the practice"))
    }
    /// None if it takes more commands than that.
    fn check(&mut self, start: &GameState, line: &[Command], most: u64) -> Result<Option<Result<Plan, Score>>, Stopped> {
        let left = self.limits.commands - self.steps;
        let until = self.began.checked_add(self.limits.time);
        let check = Check { engine: self.engine, me: self.me, line, cores: self.limits.cores, most: most.min(left), until };
        let mut is_told_to = false;
        let (checked, steps) = check.run(start, &mut |command| {
            is_told_to |= self.limits.watch.as_mut().is_some_and(|watch| watch(command));
            is_told_to
        });
        self.steps += steps;
        match checked {
            Checked::Wins(plan) => Ok(Some(Ok(plan))),
            Checked::Fails(ends) => {
                let worse = |one: Score, other: Score| if one < other { other } else { one };
                Ok(Some(Err(ends.iter().map(|end| self.score_of(end)).reduce(worse).expect("a case"))))
            }
            Checked::TooMany => Ok(Some(Err(Score::Lost))),
            Checked::Stopped if is_told_to || most >= left || self.began.elapsed() > self.limits.time => Err(Stopped),
            Checked::Stopped => Ok(None),
        }
    }

    /// Counts a command that is about to be tried.
    fn count(&mut self, command: &Command) -> Result<(), Stopped> {
        if let Some(checking) = self.limits.checking {
            wait_for(checking);
        }
        if self.steps >= self.limits.commands
            || self.began.elapsed() > self.limits.time
            || self.limits.watch.as_mut().is_some_and(|watch| watch(command))
        {
            return Err(Stopped);
        }
        self.steps += 1;
        Ok(())
    }
    /// A result of a command and whether it was drawn at random, or None if the command isn't legal.
    fn run(&mut self, state: &GameState, command: &Command) -> Result<Option<(GameState, bool)>, Stopped> {
        self.count(command)?;
        let mut luck = Luck { rng: self.rng, used: false };
        let after = self.engine.step(state, command, Some(&mut luck)).ok();
        let Luck { rng, used } = luck;
        self.rng = rng;
        Ok(after.map(|(after, _)| (after, used)))
    }

    /// Where a step leads, and whether that was drawn at random.
    fn take(&mut self, place: &Place, chosen: usize) -> Result<(Rc<Place>, bool), Stopped> {
        if let Some(known) = place.next.borrow().get(&chosen) {
            return Ok((known.clone(), false));
        }
        let (after, random) = self.run(&place.state, &place.choices[chosen].command)?.expect("a legal command");
        let next = self.known_place(after);
        if self.kept < ROOM && !random {
            place.next.borrow_mut().insert(chosen, next.clone());
        }
        Ok((next, random))
    }

    fn known_place(&mut self, state: GameState) -> Rc<Place> {
        let key = self.keys.of(&state);
        if let Some(known) = self.known.get(&key) {
            return known.clone();
        }
        let place = Rc::new(self.place_of(state));
        if self.kept < ROOM {
            self.known.insert(key, place.clone());
        }
        place
    }

    fn place_of(&mut self, state: GameState) -> Place {
        self.places += 1;
        self.kept += 1;
        let mut choices = Vec::new();
        if let Some(enemy) = enemy_of(&state, self.me).map(|enemy| enemy.at).filter(|_| state.current == self.me) {
            for command in self.engine.legal_commands(&state) {
                let is_worth_trying = match command {
                    Command::EndTurn => self.limits.ends_turn,
                    Command::CancelFollowup => false,                                    // nowhere new
                    Command::Replace { .. } => self.engine.context.rules.decks_in_order, // else always random
                    _ => true,
                };
                if !is_worth_trying {
                    continue;
                }
                let count = self.names.len();
                let name = *self.names.entry(name_of(&state, &command)).or_insert(count);
                choices.push(Choice { name, bias: bias_of(&command, enemy), command });
            }
        }
        let score = self.score_of(&state);
        Place { state, score, choices, next: RefCell::default() }
    }

    fn score_of(&self, state: &GameState) -> Score {
        if state.player(self.me).winner {
            return Score::Won;
        }
        match enemy_of(state, self.me) {
            Some(enemy) if state.status != Status::Over && state.follow_up.is_none() => Score::Short(rate(self.engine, state, self.me, enemy)),
            _ => Score::Lost,
        }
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

/// The other player's general. Looked up each time, since another unit can take over as one.
pub(crate) fn enemy_of(state: &GameState, me: Player) -> Option<&Card> {
    state.board.iter().map(|&card| state.card(card)).find(|card| card.kind == Kind::Unit && card.general && card.owner != Some(me))
}

/// How far from won a position looks, in health of the enemy general.
pub(crate) fn rate(engine: &Engine, state: &GameState, me: Player, enemy: &Card) -> f64 {
    let hp = |card: &Card| f64::from(stats_of(&engine.context, card).hp);
    let others = state.board.iter().map(|&card| state.card(card)).filter(|card| card.kind == Kind::Unit && card.index != enemy.index);
    others.fold(hp(enemy), |score, card| {
        if card.owner != Some(me) {
            score + (0.2 + 0.1 * hp(card))
        } else if state.current == me {
            score - 0.5 * threat_of(engine, state, card, enemy, &STYLES[0])
        } else {
            score // too late to do harm
        }
    })
}

/// Until nobody is going through all that can be drawn.
pub fn wait_for(checking: &AtomicUsize) {
    while checking.load(Ordering::Relaxed) > 0 {
        thread::sleep(Duration::from_millis(1));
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

/// Makes each step of a try more likely, and what else could have been done there less. How likely each was counts the
/// bias too, as `attempt` does: without it, what the bias likes is pushed too far and what it doesn't is learnt slowly.
fn adapt(habits: &mut Habits, one: &Try, Setting { learn, bias, .. }: Setting) {
    let before = habits.clone();
    for (place, chosen) in &one.steps {
        let weights: Vec<f64> = place.choices.iter().map(|choice| (inclined(&before, choice.name) + bias * choice.bias).exp()).collect();
        let total: f64 = weights.iter().sum();
        for (i, (choice, weight)) in place.choices.iter().zip(weights).enumerate() {
            if habits.len() <= choice.name {
                habits.resize(choice.name + 1, 0.0);
            }
            habits[choice.name] += learn * (f64::from(u8::from(i == *chosen)) - weight / total);
        }
    }
}
