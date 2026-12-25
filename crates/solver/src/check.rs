//! Checks that the same commands win whatever is drawn. It goes through every result of a command before it turns to the
//! next one, so that several cores can share the work, and so that a position reached in many ways is looked at once.

use crate::key::{Key, Keys};
use crate::solve::{Dice, Plan, next_draws};
use duelyst_kernel::Engine;
use duelyst_kernel::types::*;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

/// Positions to hold at once, and steps in a plan. With more than this it gives up on a line.
const ROOM: usize = 20_000;
const LONGEST_PLAN: u64 = 1_000_000;

pub(crate) struct Check<'a> {
    pub engine: &'a Engine,
    pub me: Player,
    pub line: &'a [Command],
    pub cores: usize,
    /// The most commands to try, and when to stop.
    pub most: u64,
    pub until: Option<Instant>,
}
pub(crate) enum Checked {
    Wins(Plan),
    /// With the positions that it can end in without a win.
    Fails(Vec<GameState>),
    /// More positions than there is room for.
    TooMany,
    /// It ran out of time or commands, or was told to stop.
    Stopped,
}

/// What comes after a position.
enum Next {
    Won,
    /// The command isn't possible any more, so it is left out.
    Same(usize),
    Sure(usize),
    Random(Vec<(Key, usize)>),
}
/// The same before the results have their places in the list of positions.
struct Results {
    keys: Vec<Key>,
    kind: Kind,
}
#[derive(Clone, Copy)]
enum Kind {
    Same,
    Sure,
    Random,
}

impl Check<'_> {
    /// Says what comes of it and how many commands it tried. Asks before each of its own whether to stop.
    pub fn run(&self, start: &GameState, stop: &mut dyn FnMut(&Command) -> bool) -> (Checked, u64) {
        let steps = AtomicU64::new(0);
        let checked = self.go_through(start, &steps, stop);
        (checked, steps.into_inner().min(self.most))
    }

    fn go_through(&self, start: &GameState, steps: &AtomicU64, stop: &mut dyn FnMut(&Command) -> bool) -> Checked {
        let mut positions = vec![(Keys::default().of(start), start.clone())];
        let mut layers: Vec<Vec<Next>> = Vec::new();
        let is_won = |state: &GameState| state.player(self.me).winner;
        for command in self.line {
            if positions.iter().any(|(_, state)| state.status == Status::Over && !is_won(state)) {
                break;
            }
            let (open, mut found) = match self.results_of(&positions, command, steps, stop) {
                Ok(results) => results,
                Err(why) => return why,
            };
            let mut places: HashMap<Key, usize> = HashMap::new();
            let mut next = Vec::new();
            let mut open = open.into_iter();
            let layer = positions.iter().map(|(_, state)| {
                if is_won(state) {
                    return Next::Won;
                }
                let Results { keys, kind } = open.next().flatten().expect("results for each that isn't won");
                let mut place_of = |key: Key| {
                    *places.entry(key).or_insert_with(|| {
                        next.push((key, found.remove(&key).expect("a state for each key")));
                        next.len() - 1
                    })
                };
                match kind {
                    Kind::Same => Next::Same(place_of(keys[0])),
                    Kind::Sure => Next::Sure(place_of(keys[0])),
                    Kind::Random => Next::Random(keys.into_iter().map(|key| (key, place_of(key))).collect()),
                }
            });
            let layer = layer.collect();
            layers.push(layer);
            positions = next;
        }
        let failed: Vec<GameState> = positions.into_iter().map(|(_, state)| state).filter(|state| !is_won(state)).collect();
        if failed.is_empty() { self.plan_from(&layers) } else { Checked::Fails(failed) }
    }

    /// What the command leads to from each position that isn't won, in their order, and a state for each key.
    #[allow(clippy::type_complexity)]
    fn results_of(
        &self,
        positions: &[(Key, GameState)],
        command: &Command,
        steps: &AtomicU64,
        stop: &mut dyn FnMut(&Command) -> bool,
    ) -> Result<(Vec<Option<Results>>, HashMap<Key, GameState>), Checked> {
        let open: Vec<&GameState> = positions.iter().map(|(_, state)| state).filter(|state| !state.player(self.me).winner).collect();
        let found = Mutex::new(HashMap::new());
        let done = Mutex::new(open.iter().map(|_| None).collect::<Vec<Option<Results>>>());
        let (at, is_stopped, is_full) = (AtomicUsize::new(0), AtomicBool::new(false), AtomicBool::new(false));
        let work = |stop: &mut dyn FnMut(&Command) -> bool| {
            let mut keys = Keys::default();
            loop {
                let place = at.fetch_add(1, Ordering::Relaxed);
                let Some(state) = open.get(place) else { return };
                let mut results = Results { keys: Vec::new(), kind: Kind::Sure };
                let mut seen = HashSet::new();
                let mut wanted = Vec::new();
                loop {
                    let is_late = self.until.is_some_and(|until| Instant::now() > until);
                    if is_late || stop(command) || steps.fetch_add(1, Ordering::Relaxed) >= self.most {
                        is_stopped.store(true, Ordering::Relaxed);
                    }
                    if is_stopped.load(Ordering::Relaxed) || is_full.load(Ordering::Relaxed) {
                        return;
                    }
                    let mut dice = Dice { wanted: &wanted, draws: Vec::new() };
                    let (after, draws) = match self.engine.step(state, command, Some(&mut dice)) {
                        Ok((after, _)) => (after, dice.draws),
                        Err(_) => {
                            results.kind = Kind::Same;
                            (GameState::clone(state), Vec::new())
                        }
                    };
                    let key = keys.of(&after);
                    if !draws.is_empty() {
                        results.kind = Kind::Random;
                    }
                    if seen.insert(key) {
                        results.keys.push(key);
                        let mut found = found.lock().unwrap();
                        found.entry(key).or_insert(after);
                        is_full.fetch_or(found.len() > ROOM, Ordering::Relaxed);
                    }
                    let Some(next) = next_draws(&draws) else { break };
                    wanted = next;
                }
                done.lock().unwrap()[place] = Some(results);
            }
        };
        thread::scope(|scope| {
            for _ in 1..self.cores.min(open.len()) {
                scope.spawn(|| work(&mut |_| false));
            }
            work(stop);
        });
        if is_stopped.into_inner() {
            return Err(Checked::Stopped);
        }
        if is_full.into_inner() {
            return Err(Checked::TooMany);
        }
        Ok((done.into_inner().unwrap(), found.into_inner().unwrap()))
    }

    /// The plan, put together from its end.
    fn plan_from(&self, layers: &[Vec<Next>]) -> Checked {
        let mut plans: Vec<(Plan, u64)> = Vec::new(); // with their lengths, for the positions after a command
        let after = |plans: &[(Plan, u64)], place: usize| plans.get(place).cloned().unwrap_or((Plan::Won, 0));
        for (layer, command) in layers.iter().zip(self.line).rev() {
            let mut before = Vec::new();
            for next in layer {
                let length = match next {
                    Next::Won => 0,
                    Next::Same(place) | Next::Sure(place) => plans.get(*place).map_or(0, |plan| plan.1) + 1,
                    Next::Random(results) => results.iter().map(|(_, place)| plans.get(*place).map_or(0, |plan| plan.1) + 1).sum(),
                };
                if length > LONGEST_PLAN {
                    return Checked::TooMany;
                }
                let plan = match next {
                    Next::Won => Plan::Won,
                    Next::Same(place) => after(&plans, *place).0,
                    Next::Sure(place) => Plan::Then(command.clone(), Box::new(after(&plans, *place).0)),
                    Next::Random(results) => {
                        Plan::Random(command.clone(), results.iter().map(|&(key, place)| (key, after(&plans, place).0)).collect())
                    }
                };
                before.push((plan, length));
            }
            plans = before;
        }
        Checked::Wins(after(&plans, 0).0)
    }
}
