//! Finds a way to win this turn by looking for what is new. It can't prove that there is none: `solve` does that.
//!
//! Best-first width search, by Lipovetzky and Geffner: positions with a fact never seen before come first, then those
//! with a new pair of facts, then the rest, counted apart for each health of the enemy general. Among equals the one that
//! practice would rate best comes first. Nothing is cut off until there are too many to keep.

use crate::check::{Check, Checked};
use crate::key::{Key, Keys};
use crate::practise::{Luck, enemy_of, rate, wait_for};
use crate::solve::{Solution, Verdict};
use duelyst_kernel::Engine;
use duelyst_kernel::names::ModifierType;
use duelyst_kernel::queries::stats_of;
use duelyst_kernel::rules::next_random;
use duelyst_kernel::types::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};
use xxhash_rust::xxh3::xxh3_128;

pub struct Novel<'a> {
    /// Only decides between equals and what is drawn, so another seed seldom wins another puzzle.
    pub seed: u32,
    /// The rest is as for `Practice`.
    pub time: Duration,
    pub commands: u64,
    pub ends_turn: bool,
    /// How many positions to keep for later, at about 400 bytes each. When there are more it drops the worse half.
    pub room: usize,
    pub checking: Option<&'a AtomicUsize>,
    pub watch: Option<&'a mut dyn FnMut(&Command) -> bool>,
}
impl Default for Novel<'_> {
    fn default() -> Self {
        Novel { seed: 1, time: Duration::from_secs(60), commands: u64::MAX, ends_turn: false, room: 1_000_000, checking: None, watch: None }
    }
}

/// Facts to tell apart. Any more count as the last one.
const MOST: usize = 6000;
/// The most commands for checking one line that has random results.
const FEW: u64 = 50_000;

/// Who a fact is about: a unit there from the start, or any made since from the same card.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Who {
    First(u32),
    Made(u32),
}
#[derive(PartialEq, Eq, Hash)]
enum Fact {
    Tile(u32, Position, Option<Player>),
    At(Who, Position, Option<Player>),
    Health(Who, i32),
    Attack(Who, i32),
    Ready { who: Who, attack: bool, to_move: bool },
    Has(Who, ModifierType),
    Gone(u32),
    Hand(u32),
    Mana(i32),
    Choosing(u32, Option<Position>),
}

/// The facts and pairs of facts seen so far.
struct Seen {
    one: HashSet<u16>,
    two: Vec<u64>,
}
impl Default for Seen {
    fn default() -> Self {
        Seen { one: HashSet::new(), two: vec![0; MOST * MOST / 64 + 1] }
    }
}
impl Seen {
    /// 1 if a fact is new, 2 if a pair is, else 3. Pairs that the position before had too needn't be looked at.
    fn novelty(&mut self, facts: &[u16], before: Option<&[u16]>) -> u8 {
        let mut novelty = 3;
        for &fact in facts {
            if self.one.insert(fact) {
                novelty = 1;
            }
        }
        let is_new: Vec<bool> = facts.iter().map(|fact| before.is_none_or(|before| before.binary_search(fact).is_err())).collect();
        for (i, &fact) in facts.iter().enumerate() {
            for (j, &other) in facts[..i].iter().enumerate() {
                if !is_new[i] && !is_new[j] {
                    continue;
                }
                let pair = fact as usize * MOST + other as usize;
                let (word, bit) = (&mut self.two[pair / 64], 1 << (pair % 64));
                if *word & bit == 0 {
                    *word |= bit;
                    novelty = novelty.min(2);
                }
            }
        }
        novelty
    }
}

/// Which commands on the way drew something at random, and where, as one number. 0 if none did.
type Draws = u128;
fn with_draw(before: Draws, position: Key, command: &Command) -> Draws {
    xxh3_128(format!("{before} {position} {command:?}").as_bytes())
}

/// The commands that led somewhere, last first.
struct Line(Option<(Rc<Line>, Command)>);
impl Line {
    fn commands(&self) -> Vec<Command> {
        let (mut all, mut line) = (Vec::new(), self);
        while let Some((before, command)) = &line.0 {
            all.push(command.clone());
            line = before;
        }
        all.reverse();
        all
    }
}
struct Node {
    /// The position, or the one before and the command to it, to save room.
    from: Rc<GameState>,
    by: Option<Command>,
    line: Rc<Line>,
    draws: Draws,
    facts: Vec<u16>,
    health: i32,
}

struct Facts<'a> {
    engine: &'a Engine,
    me: Player,
    /// The units there from the start.
    first: Vec<Ix>,
    known: HashMap<Fact, u16>,
}
impl Facts<'_> {
    fn of(&mut self, state: &GameState) -> Vec<u16> {
        let mut facts = Vec::new();
        for &index in &state.board {
            let card = state.card(index);
            if card.kind != Kind::Unit {
                facts.push(Fact::Tile(card.id, card.at, card.owner));
                continue;
            }
            let who = if self.first.contains(&index) { Who::First(index.0) } else { Who::Made(card.id) };
            let stats = stats_of(&self.engine.context, card);
            facts.extend([Fact::At(who, card.at, card.owner), Fact::Health(who, stats.hp), Fact::Attack(who, stats.atk)]);
            if card.owner == Some(self.me) {
                let attack = !card.exhausted && stats.attacks > card.attacks_made;
                facts.push(Fact::Ready { who, attack, to_move: !card.exhausted && stats.moves > card.moves_made });
            }
            facts.extend(card.modifiers.iter().filter(|m| !m.from_aura && !m.inherent).map(|m| Fact::Has(who, m.ty)));
        }
        facts.extend(self.first.iter().filter(|index| !state.board.contains(index)).map(|index| Fact::Gone(index.0)));
        let player = state.player(self.me);
        facts.extend(player.hand.iter().flatten().map(|&card| Fact::Hand(state.card(card).id)));
        facts.push(Fact::Mana(player.mana));
        if let Some(pending) = &state.follow_up {
            facts.push(Fact::Choosing(pending.choice.spell, pending.card.map(|card| state.card(card).at)));
        }
        let mut numbers: Vec<u16> = facts
            .into_iter()
            .map(|fact| {
                let next = self.known.len().min(MOST - 1) as u16;
                *self.known.entry(fact).or_insert(next)
            })
            .collect();
        numbers.sort_unstable();
        numbers.dedup();
        numbers
    }
}

pub fn explore(engine: &Engine, start: &GameState, mut limits: Novel) -> Solution {
    let began = Instant::now();
    let me = start.current;
    let mut solution = Solution { result: Verdict::Unknown, plan: None, steps: 0, positions: 0, took: Duration::ZERO, unchecked: false };
    let units = || start.board.iter().copied().filter(|&index| start.card(index).kind == Kind::Unit);
    let Some(enemy) = enemy_of(start, me) else { return solution };
    let health_of = |enemy: &Card| stats_of(&engine.context, enemy).hp;
    let mut rng = limits.seed.wrapping_mul(7919).wrapping_add(1);
    let mut keys = Keys::default();
    let mut facts = Facts { engine, me, first: units().collect(), known: HashMap::new() };
    let mut seen: HashMap<(i32, bool), Seen> = HashMap::new();
    // The same position with other draws behind it may be certain where this one was lucky, so both count.
    let mut known: HashSet<(Key, Draws)> = HashSet::from([(keys.of(start), 0)]);
    let first =
        Node { from: Rc::new(start.clone()), by: None, line: Rc::new(Line(None)), draws: 0, facts: facts.of(start), health: health_of(enemy) };
    seen.entry((first.health, false)).or_default().novelty(&first.facts, None);
    let mut nodes = HashMap::from([(0, first)]);
    let mut made = 1;
    // By novelty, then rating, then commands so far, then at random.
    let mut open = BinaryHeap::from([Reverse((1, 0, 0, 0, 0))]);
    'search: while let Some(Reverse((_, _, depth, _, place))) = open.pop() {
        let Node { from, by, line, draws: earlier, facts: before, health } = nodes.remove(&place).expect("opened once");
        solution.positions += 1;
        let (state, line) = match by {
            None => (from, line),
            Some(command) => {
                let (after, _) = engine.step_legal(&from, &command, None);
                (Rc::new(after), Rc::new(Line(Some((line, command)))))
            }
        };
        for command in engine.legal_commands(&state) {
            let is_worth_trying = match command {
                Command::EndTurn => limits.ends_turn,
                Command::CancelFollowup => false,
                Command::Replace { .. } => engine.context.rules.decks_in_order,
                _ => true,
            };
            if !is_worth_trying {
                continue;
            }
            limits.checking.inspect(|checking| wait_for(checking));
            if solution.steps >= limits.commands || began.elapsed() > limits.time || limits.watch.as_mut().is_some_and(|watch| watch(&command)) {
                break 'search;
            }
            solution.steps += 1;
            let mut luck = Luck { rng, used: false };
            let (after, _) = engine.step_legal(&state, &command, Some(&mut luck));
            rng = luck.rng;
            if after.player(me).winner {
                let mut whole = line.commands();
                whole.push(command);
                let most = FEW.min(limits.commands - solution.steps);
                let check = Check { engine, me, line: &whole, cores: 1, most, until: began.checked_add(limits.time) };
                let (checked, steps) = check.run(start, &mut |command| limits.watch.as_mut().is_some_and(|watch| watch(command)));
                solution.steps += steps;
                if let Checked::Wins(plan) = checked {
                    (solution.result, solution.plan) = (Verdict::Win, Some(plan));
                    break 'search;
                }
                continue;
            }
            let Some(enemy) = enemy_of(&after, me).filter(|_| after.status != Status::Over && after.current == me) else { continue };
            let draws = if luck.used { with_draw(earlier, keys.of(&state), &command) } else { earlier };
            let key = keys.of(&after);
            if known.contains(&(key, 0)) || !known.insert((key, draws)) {
                continue;
            }
            let (now, facts) = (health_of(enemy), facts.of(&after));
            let novelty =
                seen.entry((now, draws != 0)).or_default().novelty(&facts, (now == health && (earlier != 0) == (draws != 0)).then_some(&before));
            let rating = (rate(engine, &after, me, enemy) * 20.0) as i64;
            let (next, _) = next_random(rng);
            rng = next;
            open.push(Reverse((novelty, rating, depth + 1, rng, made)));
            let node = if luck.used {
                Node { from: Rc::new(after), by: None, line: Rc::new(Line(Some((line.clone(), command)))), draws, facts, health: now }
            } else {
                Node { from: state.clone(), by: Some(command), line: line.clone(), draws, facts, health: now }
            };
            nodes.insert(made, node);
            made += 1;
            if open.len() > limits.room {
                let mut best = open.into_sorted_vec(); // the worst first, as they are reversed
                for Reverse((.., place)) in best.drain(..limits.room / 2) {
                    nodes.remove(&place);
                }
                open = best.into();
            }
        }
    }
    solution.took = began.elapsed();
    solution
}
