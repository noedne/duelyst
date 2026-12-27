//! The rules of the game as constraints. Between one state and the next lies one command: a unit moves or attacks, or a
//! card is played with all of its choices. Everything that a command does is worked out from the state before it.
//!
//! One set of rules covers every position. What can't happen in one, such as a unit changing sides, is certain from the
//! start, and `Model` leaves it out.

#![allow(clippy::needless_range_loop)] // the numbers of tiles and units are what the rules are about

use crate::cards::*;
use crate::model::*;
use crate::position::*;
use duelyst_kernel::types::Side;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Luck {
    /// The solver may choose what chance decides. If even that doesn't win, nothing does.
    Chosen,
    /// Nothing may be left to chance. What wins then wins for sure.
    None,
}

#[derive(Clone)]
pub struct State {
    /// By unit and tile.
    pub on: Vec<[Lit; TILES]>,
    pub live: Vec<Lit>,
    pub mine: Vec<Lit>,
    pub hp: Vec<Sum>,
    pub max_hp: Vec<Sum>,
    pub atk: Vec<Sum>,
    pub moved: Vec<Lit>,
    pub attacked: Vec<Lit>,
    pub blast: Vec<Lit>,
    pub flying: Vec<Lit>,
    pub bonded: Vec<Lit>,
    pub unafraid: Vec<Lit>,
    pub silenced: Vec<Lit>,
    pub scholar: Vec<Lit>,
    pub cursed: Vec<Lit>,
    /// Another round of moving and attacking to come.
    pub again: Vec<Lit>,
    /// It hasn't made a card cheaper yet.
    pub fresh: Vec<Lit>,
    /// Not there yet.
    pub waiting: Vec<Lit>,
    /// By kind of card.
    pub hand: Vec<Sum>,
    /// By place in the deck.
    pub drawn: Vec<Lit>,
    pub mana: Sum,
    pub tiles: Vec<Lit>,
    /// Our Shadow Creep, by tile.
    pub creep: [Lit; TILES],
    pub durability: Vec<Sum>,
}

/// What can be chosen in a step.
pub struct Step {
    pub idle: Lit,
    pub moves: Vec<Lit>,
    pub attacks: Vec<Lit>,
    pub target: Vec<Lit>,
    pub plays: Vec<Lit>,
    /// Where a unit goes, or a new one arrives.
    pub to: [Lit; TILES],
    pub spot: [Lit; TILES],
    pub centre: [Lit; TILES],
    /// By kind of card, then by its choices.
    pub picks: Vec<Vec<Vec<Lit>>>,
}

pub struct Game<'a> {
    pub model: Model,
    pub position: &'a Position,
    pub states: Vec<State>,
    pub steps: Vec<Step>,
    luck: Luck,
    /// Whether our General has to live. If not, a step can end with it dead.
    general_lives: bool,
}

fn distance(a: Tile, b: Tile) -> i32 {
    let ((ax, ay), (bx, by)) = (xy(a), xy(b));
    (ax - bx).abs() + (ay - by).abs()
}
fn is_adjacent(a: Tile, b: Tile) -> bool {
    let ((ax, ay), (bx, by)) = (xy(a), xy(b));
    a != b && (ax - bx).abs() <= 1 && (ay - by).abs() <= 1
}
fn around(tile: Tile) -> impl Iterator<Item = Tile> + Clone {
    (0..TILES).filter(move |&other| is_adjacent(tile, other))
}
fn beside(of: Tile, by: i32) -> Option<Tile> {
    let (x, y) = xy(of);
    tile(x + by, y)
}
const WAYS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
fn line(from: Tile, (dx, dy): (i32, i32)) -> impl Iterator<Item = Tile> {
    let (x, y) = xy(from);
    (1..COLUMNS).map_while(move |n| tile(x + n * dx, y + n * dy))
}
/// Clockwise.
fn turned(centre: Tile, of: Tile) -> Tile {
    let ((cx, cy), (x, y)) = (xy(centre), xy(of));
    if centre == of || is_adjacent(centre, of) { tile(cx + y - cy, cy - (x - cx)).expect("room to turn") } else { of }
}

/// What a step adds up before the next state is made from it.
struct Changes {
    damage: Vec<Sum>,
    healing: Vec<Sum>,
    atk: Vec<Sum>,
    hp: Vec<Sum>,
    /// Lits that send a unit to the tile chosen in `Step::to`.
    goes: Vec<Vec<Lit>>,
    /// The first takes the place of the second.
    takes_place: Vec<(usize, usize, Lit)>,
    turns: Lit,
    /// Whether there is a free tile for whoever a card moves.
    room: Lit,
    blast: Vec<Vec<Lit>>,
    flying: Vec<Vec<Lit>>,
    bonded: Vec<Vec<Lit>>,
    unafraid: Vec<Vec<Lit>>,
    scholar: Vec<Vec<Lit>>,
    cursed: Vec<Vec<Lit>>,
    killed: Vec<Vec<Lit>>,
    ready: Vec<Vec<Lit>>,
    silenced: Vec<Vec<Lit>>,
    equal: Vec<Vec<Lit>>,
    sides: Vec<Vec<Lit>>,
    arrives: Vec<Lit>,
    given: Vec<Sum>,
    draws: Sum,
    /// How often our General is hurt matters to an artifact.
    spot_used: Vec<Lit>,
}

/// Questions about the state before the step, answered once.
struct Seen {
    own: Vec<Lit>,
    foe: Vec<Lit>,
    taken: Vec<Sum>,
    own_at: Vec<Lit>,
    foe_at: Vec<Lit>,
    /// Attack, with what neighbours and artifacts add.
    atk: Vec<Sum>,
    joined: HashMap<(usize, usize), Lit>,
}

impl<'a> Game<'a> {
    pub fn new(position: &'a Position, steps: usize, luck: Luck, general_lives: bool) -> Game<'a> {
        let mut game = Game { model: Model::default(), position, states: vec![start(position)], steps: Vec::new(), luck, general_lives };
        for _ in 0..steps {
            game.step();
        }
        game
    }
    /// The enemy General is dead at the end, and nothing is done after that.
    pub fn must_win(&mut self) {
        self.model.fix(!self.states.last().expect("a state").live[self.position.enemy]);
        self.stop_after_the_win();
    }
    /// As `must_win`, but the enemy General can also die as the turn ends.
    pub fn must_win_by_the_end(&mut self) {
        let last = self.states.len() - 1;
        let dies = self.end_kills(last);
        self.model.any([!self.states[last].live[self.position.enemy], dies]);
        self.stop_after_the_win();
    }
    /// Whether the enemy General would die if the turn ended in this state. Then each of our tiles of Shadow Creep hurts an
    /// enemy on it by 1, and a cursed unit that this kills hurts its neighbours.
    pub fn end_kills(&mut self, at: usize) -> Lit {
        let s = self.states[at].clone();
        let (position, enemy) = (self.position, self.position.enemy);
        let mut hurt: Vec<Sum> = Vec::new();
        let mut burst = Sum::default();
        for u in 0..self.count() {
            let m = &mut self.model;
            let is_foe = m.and([s.live[u], !s.mine[u]]);
            let each: Vec<Lit> = (0..TILES).map(|p| m.and([s.on[u][p], s.creep[p]])).collect();
            let stands = m.or(each);
            let stands = m.and([stands, is_foe]);
            hurt.push(Sum::from(stands));
        }
        for u in (0..self.count()).filter(|&u| u != enemy && s.cursed[u] != FALSE && !position.units[u].mine) {
            let near = self.next_to(&s, &mut HashMap::new(), u, enemy);
            let m = &mut self.model;
            let dies = m.is_at_least(&(hurt[u].clone() - s.hp[u].clone()), 0);
            burst += Sum::from(m.and([dies, near, s.cursed[u], s.live[u]])) * position.curse;
        }
        let m = &mut self.model;
        let dies = m.is_at_least(&(hurt[enemy].clone() + burst - s.hp[enemy].clone()), 0);
        m.and([dies, s.live[enemy]])
    }
    fn stop_after_the_win(&mut self) {
        let enemy = self.position.enemy;
        let m = &mut self.model;
        for pair in self.steps.windows(2) {
            m.any([!pair[0].idle, pair[1].idle]);
        }
        for (state, step) in self.states.iter().zip(&self.steps) {
            m.any([state.live[enemy], step.idle]);
        }
    }
    fn count(&self) -> usize {
        self.position.units.len()
    }

    fn step(&mut self) {
        let s = self.states.last().expect("a state").clone();
        let seen = self.look(&s);
        let units = self.count();
        let m = &mut self.model;
        let maybe = |m: &mut Model, can: bool| if can { m.lit() } else { FALSE };
        let mut step = Step {
            idle: m.lit(),
            moves: (0..units).map(|u| maybe(m, s.mine[u] != FALSE && (s.moved[u] != TRUE || s.again[u] != FALSE) && s.attacked[u] != TRUE)).collect(),
            attacks: (0..units).map(|u| maybe(m, s.mine[u] != FALSE && s.attacked[u] != TRUE)).collect(),
            target: (0..units).map(|u| maybe(m, seen.foe[u] != FALSE)).collect(),
            plays: self.position.kinds.iter().map(|copies| maybe(m, copies.most > 0)).collect(),
            to: std::array::from_fn(|_| m.lit()),
            spot: [FALSE; TILES],
            centre: [FALSE; TILES],
            picks: Vec::new(),
        };
        m.exactly_one([step.idle].into_iter().chain(step.moves.clone()).chain(step.attacks.clone()).chain(step.plays.clone()));
        let nothing = || vec![Sum::default(); units];
        let mut c = Changes {
            damage: nothing(),
            healing: nothing(),
            atk: nothing(),
            hp: nothing(),
            goes: vec![Vec::new(); units],
            takes_place: Vec::new(),
            turns: FALSE,
            room: TRUE,
            blast: vec![Vec::new(); units],
            flying: vec![Vec::new(); units],
            bonded: vec![Vec::new(); units],
            unafraid: vec![Vec::new(); units],
            scholar: vec![Vec::new(); units],
            cursed: vec![Vec::new(); units],
            killed: vec![Vec::new(); units],
            ready: vec![Vec::new(); units],
            silenced: vec![Vec::new(); units],
            equal: vec![Vec::new(); units],
            sides: vec![Vec::new(); units],
            arrives: vec![FALSE; units],
            given: vec![Sum::default(); self.position.kinds.len()],
            draws: Sum::default(),
            spot_used: Vec::new(),
        };
        // Who lives is needed for some of the rules, before it is known why.
        let live: Vec<Lit> = (0..units)
            .map(|u| match () {
                () if u == self.position.general && self.general_lives => TRUE,
                () if s.live[u] == FALSE && s.waiting[u] == FALSE => FALSE,
                () => self.model.lit(),
            })
            .collect();
        self.movement(&s, &seen, &step, &mut c);
        self.combat(&s, &seen, &step, &live, &mut c);
        for kind in 0..self.position.kinds.len() {
            let picks = self.play(kind, &s, &seen, &mut step, &live, &mut c);
            step.picks.push(picks);
        }
        let next = self.after(&s, &seen, &step, live, c);
        self.states.push(next);
        self.steps.push(step);
    }

    fn look(&mut self, s: &State) -> Seen {
        let units = self.count();
        let m = &mut self.model;
        let own: Vec<Lit> = (0..units).map(|u| m.and([s.live[u], s.mine[u]])).collect();
        let foe: Vec<Lit> = (0..units).map(|u| m.and([s.live[u], !s.mine[u]])).collect();
        let taken: Vec<Sum> = (0..TILES).map(|p| sum((0..units).map(|u| s.on[u][p]))).collect();
        let mut at = |p: Tile, ours: bool| {
            let each: Vec<Lit> = (0..units).map(|u| m.and([s.on[u][p], if ours { s.mine[u] } else { !s.mine[u] }])).collect();
            m.or(each)
        };
        let own_at = (0..TILES).map(|p| at(p, true)).collect();
        let foe_at = (0..TILES).map(|p| at(p, false)).collect();
        let mut seen = Seen { own, foe, taken, own_at, foe_at, atk: s.atk.clone(), joined: HashMap::new() };
        for (u, unit) in self.position.units.iter().enumerate() {
            if unit.traits.bonded || self.position.has(|does| *does == Does::AttackFollowsHealth) {
                let more = s.hp[u].clone() - unit.base.atk;
                seen.atk[u] += self.model.when(s.bonded[u], &more);
            }
            if unit.traits.zeal > 0 {
                // No unit with Zeal changes sides: see Position::check_mixtures().
                let general = if unit.mine { self.position.general } else { self.position.enemy };
                let near = self.next_to(s, &mut seen.joined, u, general);
                let zealous = self.model.and([near, !s.silenced[u]]);
                seen.atk[u] += Sum::from(zealous) * unit.traits.zeal;
            }
        }
        for (worn, left) in self.position.worn.iter().zip(&s.durability) {
            let works = self.model.is_at_least(left, 1);
            seen.atk[self.position.general] += Sum::from(works) * worn.gives.atk;
            if worn.gives.banner != 0 {
                for u in (0..units).filter(|&u| !self.position.units[u].general && seen.own[u] != FALSE) {
                    let near = self.next_to(s, &mut seen.joined, u, self.position.general);
                    let led = self.model.and([near, seen.own[u], works]);
                    seen.atk[u] += Sum::from(led) * worn.gives.banner;
                }
            }
            if worn.gives.backed != 0 {
                let m = &mut self.model;
                let general = &s.on[self.position.general];
                let each: Vec<Lit> = (0..TILES)
                    .filter_map(|p| beside(p, -1).map(|q| (p, q)))
                    .map(|(p, q)| {
                        let someone = m.or([seen.own_at[q], seen.foe_at[q]]);
                        m.and([general[p], someone, works])
                    })
                    .collect();
                seen.atk[self.position.general] += Sum::from(m.or(each)) * worn.gives.backed;
            }
        }
        seen
    }

    /// Whether two living units stand next to each other.
    fn next_to(&mut self, s: &State, joined: &mut HashMap<(usize, usize), Lit>, a: usize, b: usize) -> Lit {
        let pair = (a.min(b), a.max(b));
        if let Some(&known) = joined.get(&pair) {
            return known;
        }
        let m = &mut self.model;
        let is = if s.live[a] == FALSE || s.live[b] == FALSE {
            FALSE
        } else {
            let is = m.lit();
            m.any([!is, s.live[a]]);
            m.any([!is, s.live[b]]);
            for q in 0..TILES {
                if s.on[b][q] != FALSE {
                    m.implies(&[is, s.on[b][q]], around(q).map(|p| s.on[a][p]));
                    for p in around(q) {
                        m.implies(&[s.on[b][q], s.on[a][p]], [is]);
                    }
                }
            }
            is
        };
        joined.insert(pair, is);
        is
    }

    /// The tile of the one unit chosen by these lits, as a lit for each tile. None is chosen if `any` is false.
    fn place_of(&mut self, s: &State, chosen: &[Lit], any: Lit) -> [Lit; TILES] {
        let m = &mut self.model;
        let can = |p: Tile| (0..chosen.len()).any(|u| chosen[u] != FALSE && s.on[u][p] != FALSE);
        let place: [Lit; TILES] = std::array::from_fn(|p| if can(p) { m.lit() } else { FALSE });
        m.exactly_one(place.into_iter().chain([!any]));
        for (u, &chosen) in chosen.iter().enumerate().filter(|(_, lit)| **lit != FALSE) {
            for p in 0..TILES {
                m.implies(&[chosen, s.on[u][p]], [place[p]]);
            }
        }
        place
    }

    /// Next to the chosen unit, for each tile: an enemy that provokes it.
    fn provokers(&mut self, s: &State) -> Vec<Lit> {
        let m = &mut self.model;
        let units = self.position.units.iter().enumerate().filter(|(_, unit)| unit.traits.provoke);
        let units: Vec<usize> = units.map(|(u, _)| u).collect();
        (0..TILES)
            .map(|p| {
                let each: Vec<Lit> = units.iter().map(|&u| m.and([s.on[u][p], !s.mine[u], !s.silenced[u]])).collect();
                m.or(each)
            })
            .collect()
    }

    fn movement(&mut self, s: &State, seen: &Seen, step: &Step, c: &mut Changes) {
        let any = self.model.or(step.moves.iter().copied());
        if any == FALSE {
            return;
        }
        let from = self.place_of(s, &step.moves, any);
        let provokers = self.provokers(s);
        let m = &mut self.model;
        for (u, &moves) in step.moves.iter().enumerate() {
            for need in [seen.own[u], !s.attacked[u]] {
                m.implies(&[moves], [need]);
            }
            m.implies(&[moves], [!s.moved[u], s.again[u]]);
            c.goes[u].push(moves);
        }
        self.follow(s, seen, step, &provokers, c);
        let m = &mut self.model;
        let flies: Vec<Lit> = step.moves.iter().zip(&s.flying).map(|(&moves, &flying)| m.and([moves, flying])).collect();
        let flies = m.or(flies);
        for p in (0..TILES).filter(|&p| from[p] != FALSE) {
            m.implies(&[from[p]], (0..TILES).filter(|&q| (1..=2).contains(&distance(p, q))).map(|q| step.to[q]).chain([flies]));
            for q in 0..TILES {
                if is_adjacent(p, q) {
                    m.implies(&[from[p]], [!provokers[q]]);
                }
                if distance(p, q) == 2 {
                    let between = (0..TILES).filter(|&r| distance(p, r) == 1 && distance(r, q) == 1);
                    m.implies(&[from[p], step.to[q]], between.map(|r| !seen.foe_at[r]).chain([flies]));
                }
            }
        }
    }

    /// Mask of Dominion: whoever stands behind our General takes its place when it moves.
    fn follow(&mut self, s: &State, seen: &Seen, step: &Step, provokers: &[Lit], c: &mut Changes) {
        let m = &mut self.model;
        let general = self.position.general;
        let leads = self.position.worn.iter().zip(&s.durability).filter(|(worn, _)| worn.gives.leads);
        let leads: Vec<Lit> = leads.map(|(_, left)| m.is_at_least(left, 1)).collect();
        let leads = m.or(leads);
        let leads = m.and([leads, step.moves[general]]);
        if leads == FALSE {
            return;
        }
        for u in (0..s.on.len()).filter(|&u| u != general) {
            let mut each = Vec::new();
            for (p, q) in (0..TILES).filter_map(|p| beside(p, -1).map(|q| (p, q))) {
                // None of our units provokes: see Position::check_mixtures().
                let held = m.or(around(q).map(|r| provokers[r]));
                let held = m.and([held, seen.own[u]]);
                each.push(m.and([leads, s.on[general][p], s.on[u][q], !held]));
            }
            let follows = m.or(each);
            if follows != FALSE {
                c.takes_place.push((u, general, follows));
            }
        }
    }

    fn combat(&mut self, s: &State, seen: &Seen, step: &Step, live: &[Lit], c: &mut Changes) {
        let units = self.count();
        let traits: Vec<Traits> = self.position.units.iter().map(|unit| unit.traits).collect();
        let hits = self.model.or(step.attacks.iter().copied());
        self.model.exactly_one(step.target.iter().copied().chain([!hits]));
        if hits == FALSE {
            return;
        }
        let from = self.place_of(s, &step.attacks, hits);
        let to = self.place_of(s, &step.target, hits);
        let provokers = self.provokers(s);
        let m = &mut self.model;
        for u in 0..units {
            m.implies(&[step.attacks[u]], [seen.own[u]]);
            m.implies(&[step.attacks[u]], [!s.attacked[u]]);
            m.implies(&[step.target[u]], [seen.foe[u]]);
        }
        let attacker_with = |m: &mut Model, has: &dyn Fn(usize) -> bool| m.or((0..units).filter(|&u| has(u)).map(|u| step.attacks[u]));

        // Who can be reached.
        let ranged = attacker_with(m, &|u| traits[u].ranged);
        let blasts: Vec<Lit> = (0..units).map(|u| m.and([step.attacks[u], s.blast[u]])).collect();
        let blast = m.or(blasts);
        let (mut in_line, mut line_of) = (FALSE, [FALSE; 4]);
        if blast != FALSE {
            line_of = std::array::from_fn(|_| m.lit());
            in_line = m.or(line_of);
            m.at_most_one(line_of);
            m.implies(&[in_line], [hits]);
            for p in 0..TILES {
                for (way, &is_way) in WAYS.iter().zip(&line_of) {
                    m.implies(&[from[p], is_way], line(p, *way).map(|q| to[q]));
                    for q in line(p, *way) {
                        m.implies(&[from[p], to[q]], [is_way]);
                    }
                }
            }
        }
        let sweeps = m.and([blast, in_line]);
        // A provoked unit has to attack one next to it that provokes it.
        let provoked = if provokers.iter().all(|&lit| lit == FALSE) { FALSE } else { m.lit() };
        if provoked != FALSE {
            m.implies(&[provoked], [hits]);
            for p in 0..TILES {
                m.implies(&[from[p], provoked], around(p).map(|q| provokers[q]));
                for q in around(p) {
                    m.implies(&[from[p], provokers[q]], [provoked]);
                }
            }
        }
        for p in 0..TILES {
            m.implies(&[from[p]], around(p).map(|q| to[q]).chain([ranged, sweeps]));
            m.implies(&[from[p], provoked], around(p).map(|q| to[q]));
            m.implies(&[to[p], provoked], [provokers[p]]);
        }

        // Who is hit. Only a Ranged or a Blast attack can hit someone who isn't next to the attacker.
        let frenzy = attacker_with(m, &|u| traits[u].frenzy);
        let far = ranged != FALSE || blast != FALSE;
        let mut close = vec![FALSE; units];
        let mut struck = step.target.to_vec();
        for v in (0..units).filter(|&v| step.target[v] != FALSE) {
            if far || frenzy != FALSE {
                let near = m.lit();
                m.implies(&[near], [hits]);
                m.implies(&[near], [s.live[v]]);
                for p in 0..TILES {
                    m.implies(&[from[p], near], around(p).map(|q| s.on[v][q]));
                    for q in around(p) {
                        m.implies(&[from[p], s.on[v][q]], [near]);
                    }
                }
                close[v] = near;
            }
            if frenzy != FALSE {
                let swept = m.and([frenzy, close[v], seen.foe[v]]);
                struck[v] = m.or([struck[v], swept]);
            }
            if blast != FALSE {
                let there = m.lit();
                m.implies(&[there], [in_line]);
                for p in 0..TILES {
                    for (way, &is_way) in WAYS.iter().zip(&line_of) {
                        m.implies(&[from[p], is_way, there], line(p, *way).map(|q| s.on[v][q]));
                        for q in line(p, *way) {
                            m.implies(&[from[p], is_way, s.on[v][q]], [there]);
                        }
                    }
                }
                let swept = m.and([sweeps, there, seen.foe[v]]);
                struck[v] = m.or([struck[v], swept]);
            }
        }

        // From behind: one tile to the right of an enemy.
        let general = self.position.general;
        let works: Vec<Lit> = s.durability.iter().map(|left| m.is_at_least(left, 1)).collect();
        let mut stab = FALSE;
        let has_stab = |u: usize| {
            step.attacks[u] != FALSE && (traits[u].backstab > 0 || u == general && self.position.worn.iter().any(|worn| worn.gives.backstab > 0))
        };
        let fearless: Vec<Lit> = (0..units).map(|u| m.and([step.attacks[u], s.unafraid[u]])).collect();
        let fearless = m.or(fearless);
        // What each adds if it strikes back from behind our attacker, one tile to the left of it.
        let mut from_behind = vec![Sum::default(); units];
        for v in (0..units).filter(|&v| traits[v].backstab > 0 && step.target[v] != FALSE) {
            let each: Vec<Lit> = (0..TILES).filter_map(|p| beside(p, -1).map(|q| m.and([from[p], s.on[v][q]]))).collect();
            let each = m.or(each);
            let works = m.and([each, !s.silenced[v]]);
            from_behind[v] = Sum::from(works) * traits[v].backstab;
        }
        let mut behind = FALSE;
        if (0..units).any(has_stab) {
            let each: Vec<Lit> = (0..TILES).filter_map(|p| beside(p, 1).map(|q| m.and([to[p], from[q]]))).collect();
            behind = m.or(each);
            let each: Vec<Lit> = (0..units)
                .filter(|&u| has_stab(u))
                .map(|u| {
                    let stabs = self.position.worn.iter().zip(&works).filter(|(worn, _)| worn.gives.backstab > 0);
                    let has = if traits[u].backstab > 0 { TRUE } else { m.or(stabs.map(|(_, &works)| works)) };
                    m.and([step.attacks[u], behind, has])
                })
                .collect();
            stab = m.or(each);
        }

        // How hard.
        let most = (0..units).filter(|&u| step.attacks[u] != FALSE).map(|u| m.range(&seen.atk[u]).1 + traits[u].backstab).max().unwrap_or(0);
        let blow = m.int(0, most + self.position.worn.iter().map(|worn| worn.gives.backstab).sum::<i64>());
        m.equal(blow.clone(), 0, &[!hits]);
        for u in (0..units).filter(|&u| step.attacks[u] != FALSE) {
            m.at_least(&seen.atk[u], 1, &[step.attacks[u]]);
            let mut force = seen.atk[u].clone() + Sum::from(behind) * traits[u].backstab;
            if u == general {
                for (worn, &works) in self.position.worn.iter().zip(&works) {
                    let adds = m.and([behind, works]);
                    force += Sum::from(adds) * worn.gives.backstab;
                }
            }
            m.equal(blow.clone(), force, &[step.attacks[u]]);
            c.atk[u] += Sum::from(step.attacks[u]) * traits[u].by_attacking.atk;
            c.hp[u] += Sum::from(step.attacks[u]) * traits[u].by_attacking.hp;
        }
        let mut hurts = vec![FALSE; units];
        for v in 0..units {
            let harmless = m.and([step.attacks[general], s.unafraid[v]]);
            hurts[v] = m.and([struck[v], !harmless]);
            c.damage[v] += m.when(hurts[v], &blow);
        }

        // A blow that kills whatever it does, and one that draws a card.
        for u in (0..units).filter(|&u| step.attacks[u] != FALSE && traits[u].deadly) {
            for v in (0..units).filter(|&v| struck[v] != FALSE && !self.position.units[v].general) {
                c.killed[v].push(m.and([step.attacks[u], struck[v], !s.silenced[u]]));
            }
        }
        for u in (0..units).filter(|&u| step.attacks[u] != FALSE && s.scholar[u] != FALSE) {
            let zealous = self.next_to(s, &mut seen.joined.clone(), u, general);
            let m = &mut self.model;
            let draws = m.and([step.attacks[u], s.scholar[u], zealous]);
            let blows = if frenzy == FALSE && blast == FALSE { draws.into() } else { m.when(draws, &sum(struck.iter().copied())) };
            c.draws += blows;
        }
        let m = &mut self.model;

        // Who strikes back, and how hard. A silenced unit has no abilities to do it with.
        let minion = m.or((0..units).filter(|&u| !self.position.units[u].general).map(|u| step.attacks[u]));
        let answers: Vec<Lit> = (0..units)
            .map(|v| {
                let shoots = if traits[v].ranged { !s.silenced[v] } else { FALSE };
                let reaches = if far { m.or([close[v], shoots]) } else { TRUE };
                let dares = if self.position.units[v].general { !fearless } else { TRUE };
                m.and([struck_back(struck[v], step.target[v], blast), reaches, dares, !stab])
            })
            .collect();
        for v in (0..units).filter(|&v| answers[v] != FALSE && traits[v].deadly) {
            for u in (0..units).filter(|&u| step.attacks[u] != FALSE && !self.position.units[u].general) {
                c.killed[u].push(m.and([answers[v], !s.silenced[v], step.attacks[u]]));
            }
        }
        // Attack that follows health has already dropped with it.
        let mut back_atk = seen.atk.clone();
        for v in (0..units).filter(|&v| s.bonded[v] != FALSE && answers[v] != FALSE) {
            let lost = m.min(&[blow.clone(), s.hp[v].clone()]);
            let lost = m.when(hurts[v], &lost);
            back_atk[v] = seen.atk[v].clone() - m.when(s.bonded[v], &lost);
        }
        let mut answer = Sum::default();
        let mut strikes = vec![Sum::default(); units];
        if blast == FALSE {
            // Only the chosen target does, so one number is enough.
            let most = (0..units)
                .filter(|&v| answers[v] != FALSE)
                .map(|v| m.range(&seen.atk[v]).1 * (1 + i64::from(traits[v].double_to_minions)) + traits[v].backstab);
            let back = m.int(0, most.max().unwrap_or(0));
            let any = m.or(answers.iter().copied());
            m.equal(back.clone(), 0, &[!any]);
            for v in (0..units).filter(|&v| answers[v] != FALSE) {
                let mut force = back_atk[v].clone() + from_behind[v].clone();
                if traits[v].double_to_minions {
                    let doubles = m.and([minion, !s.silenced[v]]);
                    force += m.when(doubles, &seen.atk[v]);
                }
                m.equal(back.clone(), force, &[answers[v]]);
                if traits[v].trample {
                    strikes[v] = m.when(answers[v], &back);
                }
            }
            answer = back;
        } else {
            for v in 0..units {
                strikes[v] = m.when(answers[v], &(seen.atk[v].clone() + from_behind[v].clone()));
                if traits[v].double_to_minions {
                    let doubled = m.and([answers[v], minion, !s.silenced[v]]);
                    strikes[v] += m.when(doubled, &seen.atk[v]);
                }
                answer += strikes[v].clone();
            }
            answer = m.named(answer);
        }
        for u in (0..units).filter(|&u| step.attacks[u] != FALSE) {
            c.damage[u] += m.when(step.attacks[u], &answer);
        }

        // Trample, and that of one of theirs that strikes back.
        let tramples = attacker_with(m, &|u| traits[u].trample);
        for v in (0..units).filter(|&v| !self.position.units[v].general) {
            if tramples != FALSE && struck[v] != FALSE {
                let over = m.max(&[blow.clone() - s.hp[v].clone(), 0.into()]);
                let is = m.and([tramples, struck[v]]);
                c.damage[self.position.enemy] += m.when(is, &over);
            }
            if traits[v].trample && answers[v] != FALSE {
                let attackers = (0..units).filter(|&u| step.attacks[u] != FALSE);
                let most = attackers.clone().map(|u| m.range(&s.hp[u]).1 + traits[u].by_attacking.hp).max().unwrap_or(0);
                let health = m.int(0, most);
                m.equal(health.clone(), 0, &[!hits]);
                for u in attackers {
                    // What it gains by attacking comes first.
                    m.equal(health.clone(), s.hp[u].clone() + traits[u].by_attacking.hp, &[step.attacks[u]]);
                }
                let over = m.max(&[strikes[v].clone() - health, 0.into()]);
                let over_us = m.and([minion, !s.silenced[v]]);
                c.damage[general] += m.when(over_us, &over);
            }
        }
        self.joined_attack(s, seen, step, live, &from, c);
    }

    /// Pummy the Stormchaser: 2 damage to all that are joined to its target, and it swaps places with the farthest minion.
    fn joined_attack(&mut self, s: &State, seen: &Seen, step: &Step, live: &[Lit], from: &[Lit; TILES], c: &mut Changes) {
        const DAMAGE: i64 = 2;
        let units = self.count();
        let has = |u: usize| self.position.units[u].traits.joined && step.attacks[u] != FALSE;
        let attackers: Vec<usize> = (0..units).filter(|&u| has(u)).collect();
        let pummy = self.model.or(attackers.iter().map(|&u| step.attacks[u]));
        if pummy == FALSE {
            return;
        }
        let others: Vec<usize> = (0..units).filter(|&v| seen.foe[v] != FALSE).collect();
        let mut joined = seen.joined.clone();
        let mut near: HashMap<(usize, usize), Lit> = HashMap::new();
        for &v in &others {
            for &w in others.iter().filter(|&&w| w != v) {
                near.insert((v, w), self.next_to(s, &mut joined, v, w));
            }
        }
        let m = &mut self.model;
        let mut ring: HashMap<usize, Lit> = others.iter().map(|&v| (v, m.and([pummy, step.target[v]]))).collect();
        for _ in 1..others.len() {
            let before = ring.clone();
            for &v in &others {
                let through = others.iter().filter(|&&w| w != v).map(|&w| m.and([before[&w], near[&(v, w)], seen.foe[v]]));
                let through: Vec<Lit> = through.collect();
                ring.insert(v, m.or(through.into_iter().chain([before[&v]])));
            }
        }
        // How far each is, and which of them is the farthest.
        let far = m.int(0, i64::from(COLUMNS + ROWS - 2));
        m.equal(far.clone(), 0, &[!pummy]);
        let mut farthest = HashMap::new();
        for &v in &others {
            let away = m.int(0, i64::from(COLUMNS + ROWS - 2));
            m.equal(away.clone(), 0, &[!ring[&v]]);
            for p in (0..TILES).filter(|&p| from[p] != FALSE) {
                for q in (0..TILES).filter(|&q| s.on[v][q] != FALSE) {
                    m.equal(away.clone(), i64::from(distance(p, q)), &[ring[&v], from[p], s.on[v][q]]);
                }
            }
            m.at_least(&(far.clone() - away.clone()), 0, &[]);
            let is = m.lit();
            m.implies(&[is], [ring[&v]]);
            m.equal(away.clone(), far.clone(), &[is]);
            m.at_least(&(far.clone() - away), 1, &[ring[&v], !is]);
            farthest.insert(v, is);
            let hurt = m.and([ring[&v], !step.target[v]]);
            c.damage[v] += Sum::from(hurt) * DAMAGE;
        }
        m.implies(&[pummy], others.iter().map(|v| farthest[v]));
        let minions: Vec<usize> = others.iter().copied().filter(|&v| !self.position.units[v].general).collect();
        let some = m.or(minions.iter().map(|v| farthest[v]));
        if self.luck == Luck::None {
            m.at_most_one(minions.iter().map(|v| farthest[v]));
        }
        let picked: Vec<Lit> = minions.iter().map(|_| m.lit()).collect();
        m.exactly_one(picked.iter().copied().chain([!some]));
        for (&v, &pick) in minions.iter().zip(&picked) {
            m.implies(&[pick], [farthest[&v]]);
            for &u in &attackers {
                // Not with a target that the blow itself kills.
                let survives = m.or([!step.target[v], live[v]]);
                let swap = m.and([step.attacks[u], pick, survives]);
                c.takes_place.extend([(u, v, swap), (v, u, swap)]);
            }
        }
    }

    /// A card with its choices, all in one step. Gives what was picked for each choice of a unit.
    fn play(&mut self, kind: usize, s: &State, seen: &Seen, step: &mut Step, live: &[Lit], c: &mut Changes) -> Vec<Vec<Lit>> {
        let play = step.plays[kind];
        let position = self.position;
        let copies = &position.kinds[kind];
        let rule = copies.rule.clone();
        if play == FALSE {
            return rule.stages.iter().map(|_| Vec::new()).collect();
        }
        self.model.at_least(&s.hand[kind], 1, &[play]);
        for (id, count) in rule.gives() {
            let given = position.kinds.iter().position(|copies| copies.rule.id == id).expect("a kind for each card given");
            c.given[given] += Sum::from(play) * count;
        }
        c.draws += Sum::from(play) * rule.draws();
        if rule.is_unit {
            self.arrive(kind, s, seen, step, c);
        }
        let nobody = Vec::new();
        if let Some(Gambit::DamageNearby(amount)) = rule.gambit {
            for v in 0..self.count() {
                let near = self.near_spot(s, step, play, v);
                c.damage[v] += Sum::from(near) * amount;
            }
        }
        let mut picks: Vec<Vec<Lit>> = Vec::new();
        for (place, stage) in rule.stages.iter().enumerate() {
            let picked = self.pick(&stage.pick, place, play, &picks, s, seen, step, rule.is_unit);
            c.room = TRUE;
            if let Pick::Tile { within: Some(within) } = stage.pick {
                c.room = self.stay_within(within, play, stage.does[0] == Does::GeneralGoes, picks.last(), s, seen, step);
                if place == 0 && !rule.is_unit {
                    // The tile is what the card is played on.
                    self.model.any([!play, c.room]);
                }
            }
            for (does, &only) in stage.does.iter().zip(&stage.only) {
                let group = stage.group.map(|group| self.members(group, only, play, s, seen));
                self.effect(does, play, group.as_ref().unwrap_or(&picked), picks.last().unwrap_or(&nobody), &rule, s, seen, step, live, c);
            }
            picks.push(picked);
        }
        picks
    }

    /// The units that something happens to without a choice.
    fn members(&mut self, group: Group, only: Side, play: Lit, s: &State, seen: &Seen) -> Vec<Lit> {
        let units = self.position.units.iter().enumerate();
        let m = &mut self.model;
        units
            .map(|(u, unit)| {
                if if unit.general { !group.generals } else { !group.minions } {
                    return FALSE;
                }
                let on = |side: Side| match side {
                    Side::Ally => seen.own[u],
                    Side::Enemy => seen.foe[u],
                    Side::Any => s.live[u],
                };
                m.and([play, on(group.side), on(only)])
            })
            .collect()
    }

    /// A minion comes from the hand onto a free tile next to one of ours.
    fn arrive(&mut self, kind: usize, s: &State, seen: &Seen, step: &mut Step, c: &mut Changes) {
        let m = &mut self.model;
        if c.spot_used.is_empty() {
            step.spot = std::array::from_fn(|_| m.lit());
            for p in 0..TILES {
                m.at_most(&(seen.taken[p].clone() + step.spot[p]), 1, &[]);
            }
        }
        if !self.position.kinds[kind].rule.airdrop {
            for p in 0..TILES {
                m.implies(&[step.plays[kind], step.spot[p]], around(p).map(|q| seen.own_at[q]));
            }
        }
        c.spot_used.push(step.plays[kind]);
        // Copies are used in order. With only one there is nothing to choose.
        let units = &self.position.kinds[kind].units;
        for (copy, &u) in units.iter().enumerate() {
            c.arrives[u] = if units.len() == 1 {
                step.plays[kind]
            } else {
                let before = if copy == 0 { TRUE } else { !s.waiting[units[copy - 1]] };
                m.and([step.plays[kind], s.waiting[u], before])
            };
        }
    }
    /// Whether a unit stands next to where the minion played now arrives.
    fn near_spot(&mut self, s: &State, step: &Step, play: Lit, v: usize) -> Lit {
        let m = &mut self.model;
        if s.live[v] == FALSE {
            return FALSE;
        }
        let near = m.lit();
        m.implies(&[near], [play]);
        m.implies(&[near], [s.live[v]]);
        for p in 0..TILES {
            m.implies(&[near, step.spot[p]], around(p).map(|q| s.on[v][q]));
            for q in around(p) {
                m.implies(&[play, step.spot[p], s.on[v][q]], [near]);
            }
        }
        near
    }

    #[allow(clippy::too_many_arguments)]
    fn pick(
        &mut self,
        pick: &Pick,
        place: usize,
        play: Lit,
        before: &[Vec<Lit>],
        s: &State,
        seen: &Seen,
        step: &mut Step,
        is_unit: bool,
    ) -> Vec<Lit> {
        let position = self.position;
        match pick {
            Pick::Anywhere | Pick::Tile { .. } => Vec::new(),
            Pick::Middle => {
                let m = &mut self.model;
                let is_inside = |p: Tile| (1..COLUMNS - 1).contains(&xy(p).0) && (1..ROWS - 1).contains(&xy(p).1);
                if step.centre.iter().all(|&lit| lit == FALSE) {
                    step.centre = std::array::from_fn(|p| if is_inside(p) { m.lit() } else { FALSE });
                    m.exactly_one(step.centre.into_iter().chain([!play]));
                    Vec::new()
                } else {
                    unreachable!("two cards that turn the board are refused with the position")
                }
            }
            &Pick::Unit { side, generals, race, near, weakest, most_atk, side_of_source, into_front } => {
                let mut joined = seen.joined.clone();
                let can: Vec<Lit> = (0..self.count())
                    .map(|u| {
                        let unit = &position.units[u];
                        if unit.general && !generals || race.is_some_and(|race| unit.race != Some(race)) {
                            return FALSE;
                        }
                        let there = match side {
                            Side::Ally => seen.own[u],
                            Side::Enemy => seen.foe[u],
                            Side::Any => s.live[u],
                        };
                        let near = match near {
                            None => TRUE,
                            Some(Beside::Source) => self.near_spot(s, step, play, u),
                            Some(Beside::OurGeneral) => self.next_to(s, &mut joined, u, position.general),
                        };
                        let again: Vec<Lit> = before.iter().filter_map(|picks| picks.get(u)).map(|&lit| !lit).collect();
                        self.model.and(again.into_iter().chain([play, there, near]))
                    })
                    .collect();
                let m = &mut self.model;
                let picked: Vec<Lit> = can.iter().map(|&can| if can == FALSE { FALSE } else { m.lit() }).collect();
                for (&pick, &can) in picked.iter().zip(&can) {
                    m.implies(&[pick], [can]);
                }
                for u in (0..picked.len()).filter(|&u| picked[u] != FALSE) {
                    if let Some(most) = most_atk {
                        m.at_most(&seen.atk[u], most, &[picked[u]]);
                    }
                    for v in (0..picked.len()).filter(|&v| weakest && v != u) {
                        m.at_least(&(seen.atk[v].clone() - seen.atk[u].clone()), 0, &[picked[u], can[v]]);
                    }
                }
                // The first choice of a spell and the second of a pair have to be made, others only if they can be.
                let is_needed = place == 0 && !is_unit || side_of_source;
                let any = if is_needed { play } else { m.or(can.iter().copied()) };
                m.exactly_one(picked.iter().copied().chain([!any]));
                if side_of_source {
                    for a in 0..picked.len() {
                        for b in 0..picked.len() {
                            if a < b {
                                m.implies(&[before[0][a], picked[b], s.mine[a]], [s.mine[b]]);
                                m.implies(&[before[0][a], picked[b], s.mine[b]], [s.mine[a]]);
                            } else {
                                m.any([!before[0][a], !picked[b]]); // the other way around is the same
                            }
                        }
                    }
                }
                if into_front {
                    for p in 0..TILES {
                        let to = beside(p, 1).map(|q| step.to[q]);
                        m.implies(&[play, s.on[position.general][p]], to);
                    }
                }
                picked
            }
        }
    }

    /// The chosen tile is no farther than this from the unit that goes there.
    /// If none is free, nobody goes, and the answer is false. The card can be played all the same.
    #[allow(clippy::too_many_arguments)]
    fn stay_within(&mut self, within: i32, play: Lit, is_general: bool, before: Option<&Vec<Lit>>, s: &State, seen: &Seen, step: &Step) -> Lit {
        let one = [play];
        let who: Vec<(usize, Lit)> = match before {
            Some(picks) if !is_general => picks.iter().copied().enumerate().collect(),
            _ => one.iter().map(|&play| (self.position.general, play)).collect(),
        };
        let room = self.model.lit();
        self.model.any([play, room]);
        for (u, goes) in who.into_iter().filter(|(_, lit)| *lit != FALSE) {
            for p in (0..TILES).filter(|&p| s.on[u][p] != FALSE) {
                let near: Vec<Tile> = (0..TILES).filter(|&q| q != p && distance(p, q) <= within).collect();
                let m = &mut self.model;
                let free: Vec<Lit> = near.iter().map(|&q| m.and([!seen.own_at[q], !seen.foe_at[q]])).collect();
                let free = m.or(free);
                m.implies(&[goes, s.on[u][p], room], [free]);
                m.implies(&[goes, s.on[u][p], !room], [!free]);
                m.implies(&[goes, s.on[u][p], room], near.iter().map(|&q| step.to[q]));
            }
        }
        room
    }

    #[allow(clippy::too_many_arguments)]
    fn effect(
        &mut self,
        does: &Does,
        play: Lit,
        picked: &[Lit],
        first: &[Lit],
        rule: &Rule,
        s: &State,
        seen: &Seen,
        step: &Step,
        live: &[Lit],
        c: &mut Changes,
    ) {
        let position = self.position;
        let targets: Vec<(usize, Lit)> = picked.iter().copied().enumerate().filter(|(_, lit)| *lit != FALSE).collect();
        match *does {
            Does::Damage(amount) => targets.iter().for_each(|&(u, is)| c.damage[u] += Sum::from(is) * amount),
            Does::Buff(buff) => {
                for (u, is) in targets {
                    c.atk[u] += Sum::from(is) * buff.atk;
                    c.hp[u] += Sum::from(is) * buff.hp;
                }
            }
            Does::Heal(amount) => {
                for (u, is) in targets {
                    let m = &mut self.model;
                    let lost = s.max_hp[u].clone() - s.hp[u].clone();
                    let lost = m.when(s.live[u], &lost);
                    let healed = m.min(&[lost, amount.into()]);
                    c.healing[u] += m.when(is, &healed);
                }
            }
            Does::Silence => targets.iter().for_each(|&(u, is)| c.silenced[u].push(is)),
            Does::Blast => targets.iter().for_each(|&(u, is)| c.blast[u].push(is)),
            Does::Fly => targets.iter().for_each(|&(u, is)| c.flying[u].push(is)),
            Does::AttackFollowsHealth => targets.iter().for_each(|&(u, is)| c.bonded[u].push(is)),
            Does::Unafraid => targets.iter().for_each(|&(u, is)| c.unafraid[u].push(is)),
            Does::Scholar => targets.iter().for_each(|&(u, is)| c.scholar[u].push(is)),
            Does::Ready => targets.iter().for_each(|&(u, is)| c.ready[u].push(is)),
            Does::Curse(_) => targets.iter().for_each(|&(u, is)| c.cursed[u].push(is)),
            Does::Kill | Does::Consume => targets.iter().for_each(|&(u, is)| c.killed[u].push(is)),
            Does::AddHealthToAttack => targets.iter().for_each(|&(u, is)| c.atk[u] += self.model.when(is, &s.hp[u])),
            Does::Martyr => {
                for general in [position.general, position.enemy] {
                    let m = &mut self.model;
                    let mut given = Sum::default();
                    for &(u, is) in &targets {
                        if position.units[u].mine == position.units[general].mine {
                            given += m.when(is, &s.hp[u]);
                        }
                    }
                    let lost = s.max_hp[general].clone() - s.hp[general].clone();
                    let lost = m.when(s.live[general], &lost);
                    c.healing[general] += m.min(&[given, lost]);
                }
                targets.iter().for_each(|&(u, is)| c.killed[u].push(is));
            }
            Does::SourceBecomesCopy => {
                let own = position.kinds.iter().find(|copies| copies.rule.id == rule.id).expect("its own kind").units[0];
                let chosen = self.model.or(picked.iter().copied());
                c.arrives[own] = self.model.and([play, !chosen]);
                for (new, unit) in position.units.iter().enumerate() {
                    if let Arrives::CopyOf { unit: like, .. } = unit.arrives {
                        c.arrives[new] = picked[like];
                    }
                }
            }
            Does::HealthBecomesAttack => targets.iter().for_each(|&(u, is)| c.equal[u].push(is)),
            Does::DamageAround(amount) => {
                let mut joined = seen.joined.clone();
                for v in (0..self.count()).filter(|&v| seen.foe[v] != FALSE) {
                    let mut each = Vec::new();
                    for &(u, is) in targets.iter().filter(|(u, _)| *u != v) {
                        let near = self.next_to(s, &mut joined, u, v);
                        each.push(self.model.and([is, near]));
                    }
                    let any = self.model.or(each);
                    let hurt = self.model.and([any, seen.foe[v]]);
                    c.damage[v] += Sum::from(hurt) * amount;
                }
            }
            Does::Exchange => {
                let mut joined = seen.joined.clone();
                for &(u, is) in &targets {
                    c.sides[u].push(is);
                    for v in 0..self.count() {
                        if v == u || position.units[v].general || seen.foe[v] == FALSE {
                            continue;
                        }
                        let near = self.next_to(s, &mut joined, u, v);
                        let m = &mut self.model;
                        let weaker = m.is_at_least(&(seen.atk[u].clone() - seen.atk[v].clone()), 1);
                        let turned = m.and([is, near, seen.foe[v], weaker]);
                        c.sides[v].push(turned);
                    }
                }
            }
            Does::SwapWithSource => {
                for (a, &first) in first.iter().enumerate() {
                    for &(b, second) in targets.iter().filter(|(b, _)| a < *b) {
                        let swap = self.model.and([first, second]);
                        c.takes_place.extend([(a, b, swap), (b, a, swap)].into_iter().filter(|(_, _, lit)| *lit != FALSE));
                    }
                }
            }
            Does::ToFrontOfGeneral => targets.iter().for_each(|&(u, is)| c.goes[u].push(is)),
            Does::ToBehindGeneral => {
                // It stays where it is if there is no such tile, or someone on it.
                let m = &mut self.model;
                let mut free = Vec::new();
                for p in 0..TILES {
                    let here = s.on[position.general][p];
                    if let Some(q) = beside(p, -1).filter(|_| here != FALSE) {
                        let is_free = m.or([seen.own_at[q], seen.foe_at[q]]);
                        free.push(m.and([here, !is_free]));
                        m.implies(&[play, here, !is_free], [step.to[q]]);
                    }
                }
                let free = m.or(free);
                for (u, is) in targets {
                    c.goes[u].push(m.and([is, free]));
                }
            }
            Does::GeneralGoes => {
                let goes = self.model.and([play, c.room]);
                c.goes[position.general].push(goes);
            }
            Does::SourceGoes => {
                let is_hurt = rule.stages[0].does.iter().any(|does| matches!(does, Does::Damage(_)));
                for (u, &is) in first.iter().enumerate().filter(|(_, lit)| **lit != FALSE) {
                    let goes = self.model.and([is, c.room, if is_hurt { live[u] } else { TRUE }]);
                    c.goes[u].push(goes);
                }
            }
            Does::Rotate(amount) => {
                c.turns = play;
                for u in 0..self.count() {
                    if s.live[u] == FALSE {
                        continue;
                    }
                    let m = &mut self.model;
                    let inside = m.lit();
                    m.implies(&[inside], [play]);
                    m.implies(&[inside], [s.live[u]]);
                    for centre in (0..TILES).filter(|&p| step.centre[p] != FALSE) {
                        for p in (0..TILES).filter(|&p| s.on[u][p] != FALSE) {
                            let is_in = p == centre || is_adjacent(p, centre);
                            m.implies(&[step.centre[centre], s.on[u][p]], [if is_in { inside } else { !inside }]);
                        }
                    }
                    c.damage[u] += Sum::from(inside) * amount;
                }
            }
            Does::SummonInFrontOfEnemies(_) => {
                let m = &mut self.model;
                for (new, unit) in position.units.iter().enumerate() {
                    let Arrives::InFrontOf { kind, unit: v } = unit.arrives else { continue };
                    if position.kinds[kind].rule.id != rule.id {
                        continue;
                    }
                    let arrives = m.lit();
                    m.implies(&[arrives], [play]);
                    m.implies(&[arrives], [seen.foe[v]]);
                    for p in (0..TILES).filter(|&p| s.on[v][p] != FALSE) {
                        match beside(p, -1) {
                            None => m.any([!arrives, !s.on[v][p]]),
                            Some(q) => {
                                let taken = m.or([seen.own_at[q], seen.foe_at[q]]);
                                m.any([!arrives, !s.on[v][p], !taken]);
                                m.implies(&[play, s.on[v][p]], [arrives, taken]);
                            }
                        }
                    }
                    c.arrives[new] = arrives;
                }
            }
            Does::PutInHand(_) | Does::Draw(_) => {} // counted in play()
        }
    }

    fn after(&mut self, s: &State, seen: &Seen, step: &Step, live: Vec<Lit>, c: Changes) -> State {
        let units = self.count();
        let position = self.position;
        // A cursed unit that dies hurts its neighbours. Only one is ever cursed: see Position::check_mixtures().
        let mut bursts: Vec<(usize, usize, Lit)> = Vec::new();
        for u in (0..units).filter(|&u| s.cursed[u] != FALSE) {
            for v in (0..units).filter(|&v| v != u && position.units[v].mine == position.units[u].mine) {
                let near = self.next_to(s, &mut seen.joined.clone(), u, v);
                bursts.push((u, v, self.model.and([s.cursed[u], near])));
            }
        }
        let m = &mut self.model;
        let spot_used = m.or(c.spot_used.iter().copied());
        if spot_used != FALSE {
            m.exactly_one(step.spot.into_iter().chain([!spot_used]));
        }

        // Where everybody is.
        let goes: Vec<Lit> = c.goes.iter().map(|lits| m.or(lits.iter().copied())).collect();
        let someone = m.or(goes.iter().copied());
        m.exactly_one(step.to.into_iter().chain([!someone]));
        for p in 0..TILES {
            m.at_most(&(seen.taken[p].clone() + step.to[p]), 1, &[]);
            m.any([!step.to[p], !step.spot[p]]);
        }
        let mut on = Vec::new();
        for u in 0..units {
            let places: Vec<&(usize, usize, Lit)> = c.takes_place.iter().filter(|(who, _, _)| *who == u).collect();
            let can_shift = goes[u] != FALSE || !places.is_empty() || c.turns != FALSE;
            let can_shift = can_shift && s.live[u] != FALSE;
            let arrives = c.arrives[u];
            let known: Vec<Tile> = (0..TILES).filter(|&p| s.on[u][p] != FALSE).collect();
            let place: [Lit; TILES] = if live[u] == FALSE {
                [FALSE; TILES]
            } else if can_shift || arrives != FALSE {
                std::array::from_fn(|_| m.lit())
            } else if let [only] = known[..] {
                std::array::from_fn(|p| if p == only { live[u] } else { FALSE })
            } else {
                std::array::from_fn(|p| if s.on[u][p] == FALSE { FALSE } else { m.lit() })
            };
            m.exactly_one(place.into_iter().chain([!live[u]]));
            let shifts: Vec<Lit> = places.iter().map(|(_, _, lit)| *lit).chain([goes[u], c.turns]).collect();
            for p in 0..TILES {
                m.implies(&[s.on[u][p], live[u]], shifts.iter().copied().chain([place[p]]));
                m.implies(&[goes[u], step.to[p], live[u]], [place[p]]);
                for (_, other, swap) in &places {
                    m.implies(&[*swap, s.on[*other][p], live[u]], [place[p]]);
                }
                if c.turns != FALSE {
                    for centre in (0..TILES).filter(|&q| step.centre[q] != FALSE) {
                        m.implies(&[step.centre[centre], s.on[u][p], live[u]], [place[turned(centre, p)]]);
                    }
                }
                match position.units[u].arrives {
                    Arrives::Played { .. } | Arrives::CopyOf { .. } => m.implies(&[arrives, step.spot[p]], [place[p]]),
                    Arrives::InFrontOf { unit, .. } => {
                        if let Some(q) = beside(p, -1) {
                            m.implies(&[arrives, s.on[unit][p]], [place[q]]);
                        }
                    }
                    Arrives::Already => {}
                }
            }
            on.push(place);
        }
        for p in 0..TILES {
            m.at_most_one(on.iter().map(|place| place[p]));
        }

        // Who has died, and what comes of it.
        let died: Vec<Lit> = (0..units).map(|u| m.and([s.live[u], !live[u]])).collect();
        let is_minion = |u: &usize| !position.units[*u].general;
        let deaths_besides = |u: usize| sum((0..units).filter(is_minion).filter(|&v| v != u).map(|v| died[v]));
        let summoned = sum(c.arrives.iter().copied());
        let mut damage = c.damage;
        let mut relief = Sum::default();
        for (u, v, near) in bursts {
            damage[v] += Sum::from(m.and([died[u], near])) * position.curse;
        }
        // Shadow Creep where a unit dies that leaves it.
        let creep = std::array::from_fn(|p| {
            let leavers = (0..units).filter(|&u| position.units[u].traits.leaves.is_some() && s.on[u][p] != FALSE);
            let left: Vec<Lit> = leavers.map(|u| m.and([died[u], s.on[u][p], !s.silenced[u]])).collect();
            m.or(left.into_iter().chain([s.creep[p]]))
        });
        let silenced: Vec<Lit> = (0..units).map(|u| m.or(c.silenced[u].iter().copied().chain([s.silenced[u]]))).collect();
        for (u, unit) in position.units.iter().enumerate() {
            if unit.traits.mourns > 0 {
                // Not for those that die together with it, and not once the game is over.
                let mourns = m.and([seen.foe[u], live[u], live[position.enemy], !s.silenced[u]]);
                let grief = m.when(mourns, &(deaths_besides(u) * unit.traits.mourns));
                damage[position.general] += grief.clone();
                relief += grief;
            }
        }

        let (mut hp, mut max_hp, mut atk) = (Vec::new(), Vec::new(), Vec::new());
        for (u, unit) in position.units.iter().enumerate() {
            let arrives = c.arrives[u];
            let traits = &unit.traits;
            let hush = m.or(c.silenced[u].iter().copied());
            let equal = m.or(c.equal[u].iter().copied());
            let grown = if traits.by_deaths == Buff::default() {
                Sum::default()
            } else {
                let watches = m.and([live[u], !silenced[u]]);
                m.when(watches, &deaths_besides(u))
            };
            let cheered = if traits.by_summons == Buff::default() {
                Sum::default()
            } else {
                let watches = m.and([seen.own[u], !s.silenced[u]]);
                m.when(watches, &summoned)
            };
            let (grown_hp, grown_atk) = (grown.clone() * traits.by_deaths.hp, grown * traits.by_deaths.atk);
            let given_hp = c.hp[u].clone() + cheered.clone() * traits.by_summons.hp;
            let given_atk = c.atk[u].clone() + cheered * traits.by_summons.atk;

            // Health before what it gains from the deaths around it, which comes too late to save it.
            let plain = s.hp[u].clone() + given_hp.clone() + c.healing[u].clone() - damage[u].clone();
            let left = if hush == FALSE && equal == FALSE {
                plain
            } else {
                let without = s.hp[u].clone() - s.max_hp[u].clone() + unit.base.hp;
                let ranges = [&plain, &without, &seen.atk[u]].map(|sum| m.range(sum));
                let left = m.int(ranges.iter().map(|r| r.0).min().unwrap(), ranges.iter().map(|r| r.1).max().unwrap());
                m.equal(left.clone(), plain, &[!hush, !equal]);
                m.equal(left.clone(), without, &[hush]);
                m.equal(left.clone(), seen.atk[u].clone(), &[equal]);
                left
            };
            let killed = m.or(c.killed[u].iter().copied());
            m.any([!killed, !live[u]]);
            m.at_most(&left, 0, &[s.live[u], !live[u], !killed]);
            m.at_least(&left, 1, &[s.live[u], live[u]]);
            m.implies(&[live[u]], [s.live[u], arrives]);
            m.implies(&[arrives], [live[u]]);
            m.implies(&[arrives], [!s.live[u]]);

            let same_hp = m.range(&(left.clone() - s.hp[u].clone())) == (0, 0) && grown_hp == 0.into() && live[u] == s.live[u];
            hp.push(if same_hp {
                s.hp[u].clone()
            } else if live[u] == FALSE {
                0.into()
            } else {
                let now = m.int(0, unit.most_hp);
                let end = if u == position.enemy && relief != 0.into() {
                    let healed = left.clone() + relief.clone();
                    m.min(&[healed, s.max_hp[u].clone()])
                } else {
                    left + grown_hp.clone()
                };
                m.equal(now.clone(), end, &[live[u], !arrives]);
                let arriving = if let Arrives::CopyOf { unit: like, .. } = unit.arrives { s.hp[like].clone() } else { unit.base.hp.into() };
                m.equal(now.clone(), arriving, &[arrives]);
                m.equal(now.clone(), 0, &[!live[u]]);
                m.at_least(&now, 1, &[live[u]]);
                now
            });
            let mut keep = |before: &Sum, more: Sum, base: i64, equal_to: &Sum, most: i64, all: &[Sum]| {
                if let Arrives::CopyOf { unit: like, .. } = unit.arrives {
                    // As that of the unit that it becomes a copy of.
                    let now = m.int(0, most);
                    m.equal(now.clone(), before.clone() + more, &[!arrives, !hush, !equal]);
                    m.equal(now.clone(), all[like].clone(), &[arrives]);
                    m.equal(now.clone(), base, &[!arrives, hush]);
                    m.equal(now.clone(), equal_to.clone(), &[!arrives, equal]);
                    return now;
                }
                if more == 0.into() && hush == FALSE && equal == FALSE {
                    return before.clone();
                }
                let now = m.int(0, most);
                m.equal(now.clone(), before.clone() + more, &[!hush, !equal]);
                m.equal(now.clone(), base, &[hush]);
                m.equal(now.clone(), equal_to.clone(), &[equal]);
                now
            };
            max_hp.push(keep(&s.max_hp[u], given_hp + grown_hp, unit.base.hp, &seen.atk[u], unit.most_hp, &s.max_hp));
            atk.push(keep(&s.atk[u], given_atk + grown_atk, unit.base.atk, &s.atk[u], unit.most_atk, &s.atk));
        }

        // What is used up.
        let sides: Vec<Lit> = c.sides.iter().map(|lits| m.or(lits.iter().copied())).collect();
        let mine: Vec<Lit> = (0..units)
            .map(|u| {
                if sides[u] == FALSE {
                    return s.mine[u];
                }
                let (gone, come) = (m.and([s.mine[u], !sides[u]]), m.and([!s.mine[u], sides[u]]));
                m.or([gone, come])
            })
            .collect();
        // A copy of a silenced unit is silenced too, and so it has no Rush.
        let copied = |m: &mut Model, u: usize, of: &[Lit]| match position.units[u].arrives {
            Arrives::CopyOf { unit: like, .. } => m.and([c.arrives[u], of[like]]),
            _ => FALSE,
        };
        let mut spent = |before: &[Lit], now: &[Lit]| -> Vec<Lit> {
            (0..units)
                .map(|u| {
                    let tired = copied(m, u, &silenced);
                    let spent = m.or([before[u], now[u], sides[u], tired]);
                    // Rush also works for whoever has just changed sides. Silence isn't mixed with that.
                    let rushes = if position.units[u].traits.rush { sides[u] } else { FALSE };
                    let ready = m.or(c.ready[u].iter().copied().chain([rushes]));
                    let renewed = m.and([step.attacks[u], s.again[u]]);
                    m.and([spent, !ready, !renewed])
                })
                .collect()
        };
        let (moved, attacked) = (spent(&s.moved, &step.moves), spent(&s.attacked, &step.attacks));
        let again = (0..units)
            .map(|u| {
                let second = m.and([step.moves[u], s.moved[u]]);
                let kept = m.and([s.again[u], !step.attacks[u], !second]);
                let ready = if position.units[u].traits.celerity { m.or(c.ready[u].iter().copied()) } else { FALSE };
                m.or([kept, ready])
            })
            .collect();
        let mut gained = |before: &[Lit], now: &[Vec<Lit>]| -> Vec<Lit> {
            (0..units)
                .map(|u| {
                    let from = copied(m, u, before);
                    let printed = position.units[u].arrives != Arrives::Already && before[u] == TRUE;
                    if printed && matches!(position.units[u].arrives, Arrives::CopyOf { .. }) {
                        return TRUE;
                    }
                    let hush = m.or(c.silenced[u].iter().copied());
                    let kept = m.and([before[u], !hush]);
                    m.or(now[u].iter().copied().chain([kept, from]))
                })
                .collect()
        };
        let blast = gained(&s.blast, &c.blast);
        let flying = gained(&s.flying, &c.flying);
        let bonded = gained(&s.bonded, &c.bonded);
        let unafraid = gained(&s.unafraid, &c.unafraid);
        let scholar = gained(&s.scholar, &c.scholar);
        let cursed = gained(&s.cursed, &c.cursed);
        let silenced: Vec<Lit> = (0..units)
            .map(|u| {
                let from = copied(m, u, &silenced);
                m.or([silenced[u], from])
            })
            .collect();
        let waiting = (0..units).map(|u| m.and([s.waiting[u], !c.arrives[u]])).collect();
        let durability = s.durability.iter().zip(&position.worn).map(|(left, artifact)| {
            if let Some(kind) = artifact.kind {
                // One that isn't there yet can't wear down.
                let played = step.plays[kind];
                let hurt = m.is_at_least(&damage[position.general], 1);
                let there = m.is_at_least(left, 1);
                let worn = if artifact.gives.safe { FALSE } else { m.and([hurt, there]) };
                let now = m.int(0, position.full_durability);
                m.equal(now.clone(), position.full_durability, &[played]);
                m.equal(now.clone(), left.clone() - worn, &[!played]);
                return now;
            }
            if artifact.gives.safe {
                return left.clone();
            }
            let hurt = m.is_at_least(&damage[position.general], 1);
            let works = m.is_at_least(left, 1);
            let worn = m.and([hurt, works]);
            if worn == FALSE { left.clone() } else { m.named(left.clone() - worn) }
        });
        let durability = durability.collect();

        // Cards and mana.
        let mut given = c.given;
        let mut drawn = Vec::new();
        for (place, &kind) in position.deck.iter().enumerate() {
            // Drawn already, or now: with n draws, one that had fewer than n still before it.
            let already = sum(s.drawn.iter().copied());
            let reached = m.is_at_least(&(already + c.draws.clone()), place as i64 + 1);
            let now = m.and([reached, !s.drawn[place]]);
            given[kind] += now;
            drawn.push(reached);
        }
        let hand: Vec<Sum> = (0..position.kinds.len())
            .map(|kind| {
                let change = given[kind].clone() - step.plays[kind];
                if change == 0.into() {
                    return s.hand[kind].clone();
                }
                let now = m.int(0, position.kinds[kind].most);
                m.equal(now.clone(), s.hand[kind].clone() + change, &[]);
                now
            })
            .collect();
        let mut cost = Sum::default();
        // Once a turn, for a spell from the hand. One that costs nothing uses it up as well.
        let from_hand = |kind: usize| position.kinds[kind].rule.is_spell() && position.bloodbound != Some(kind);
        let casts = m.or((0..step.plays.len()).filter(|&kind| from_hand(kind)).map(|kind| step.plays[kind]));
        let mut fresh = s.fresh.clone();
        for u in (0..units).filter(|&u| s.fresh[u] != FALSE) {
            let helps = m.and([seen.own[u], !s.silenced[u], s.fresh[u]]);
            for kind in (0..step.plays.len()).filter(|&kind| from_hand(kind) && position.kinds[kind].rule.cost > 0) {
                let cheaper = m.and([step.plays[kind], helps]);
                cost += -Sum::from(cheaper);
            }
            let used = m.and([casts, helps]);
            fresh[u] = m.and([s.fresh[u], !used]);
        }
        for (copies, &play) in position.kinds.iter().zip(&step.plays) {
            cost += Sum::from(play) * copies.rule.cost;
            if copies.rule.is_spell() && copies.rule.cost > 0 {
                for u in (0..units).filter(|&u| position.units[u].traits.forges) {
                    let cheaper = m.and([play, seen.own[u], !s.silenced[u]]);
                    cost += -Sum::from(cheaper);
                }
            }
        }
        m.at_least(&(s.mana.clone() - cost.clone()), 0, &[]);
        let (mut tiles, mut found) = (Vec::new(), Sum::default());
        for (&there, &p) in s.tiles.iter().zip(&position.mana_tiles) {
            let ours: Vec<Lit> = (0..units).map(|u| m.and([on[u][p], mine[u]])).collect();
            let ours = m.or(ours);
            let theirs: Vec<Lit> = (0..units).map(|u| m.and([on[u][p], !mine[u]])).collect();
            let theirs = m.or(theirs);
            tiles.push(m.and([there, !ours, !theirs]));
            found += m.and([there, ours]);
        }
        // The cost is paid before a tile is collected.
        let mut mana = s.mana.clone() - cost;
        if found != 0.into() {
            mana = m.min(&[mana + found, position.most_mana.into()]);
        } else if mana != s.mana {
            let now = m.int(0, position.most_mana);
            m.equal(now.clone(), mana, &[]);
            mana = now;
        }
        State {
            on,
            live,
            mine,
            hp,
            max_hp,
            atk,
            moved,
            attacked,
            blast,
            flying,
            bonded,
            unafraid,
            silenced,
            scholar,
            cursed,
            again,
            fresh,
            waiting,
            hand,
            drawn,
            mana,
            tiles,
            creep,
            durability,
        }
    }
}

/// With a Blast all that are struck strike back, else only the chosen target.
fn struck_back(struck: Lit, chosen: Lit, blast: Lit) -> Lit {
    if blast == FALSE { chosen } else { struck }
}

fn start(position: &Position) -> State {
    let units = &position.units;
    State {
        on: units.iter().map(|unit| std::array::from_fn(|p| (unit.at == Some(p)).into())).collect(),
        live: units.iter().map(|unit| unit.at.is_some().into()).collect(),
        mine: units.iter().map(|unit| unit.mine.into()).collect(),
        hp: units.iter().map(|unit| unit.hp.into()).collect(),
        max_hp: units.iter().map(|unit| unit.max_hp.into()).collect(),
        atk: units.iter().map(|unit| unit.atk.into()).collect(),
        moved: units.iter().map(|unit| unit.moved.into()).collect(),
        attacked: units.iter().map(|unit| unit.attacked.into()).collect(),
        blast: units.iter().map(|unit| unit.traits.blast.into()).collect(),
        flying: units.iter().map(|unit| unit.traits.flying.into()).collect(),
        bonded: units.iter().map(|unit| unit.traits.bonded.into()).collect(),
        unafraid: units.iter().map(|unit| unit.traits.unafraid.into()).collect(),
        silenced: units.iter().map(|unit| unit.traits.silenced.into()).collect(),
        scholar: units.iter().map(|unit| unit.traits.scholar.into()).collect(),
        cursed: units.iter().map(|unit| (unit.traits.curse > 0).into()).collect(),
        again: units.iter().map(|unit| unit.again.into()).collect(),
        fresh: units.iter().map(|unit| unit.fresh.into()).collect(),
        waiting: units.iter().map(|unit| unit.at.is_none().into()).collect(),
        hand: position.kinds.iter().map(|copies| copies.in_hand.into()).collect(),
        drawn: position.deck.iter().map(|_| FALSE).collect(),
        mana: position.mana.into(),
        tiles: position.mana_tiles.iter().map(|_| TRUE).collect(),
        creep: std::array::from_fn(|p| position.creep.contains(&p).into()),
        durability: position.worn.iter().map(|worn| worn.durability.into()).collect(),
    }
}
