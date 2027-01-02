//! The rules of the game as constraints. Between one state and the next lies one command: a unit moves or attacks, or a
//! card is played with all of its choices. Everything that a command does is worked out from the state before it.
//!
//! One set of rules covers every position. What can't happen in one, such as a unit changing sides, is certain from the
//! start, and `Model` leaves it out.
//!
//! Here are the states, the steps, winning and moving. `combat` has the attacks, `playing` the cards, and `after` the state that
//! comes of it all.

#![allow(clippy::needless_range_loop)] // the numbers of tiles and units are what the rules are about

use crate::cards::*;
use crate::model::*;
use crate::position::*;
use duelyst_kernel::types::Side;
use std::collections::HashMap;

mod after;
mod combat;
mod playing;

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
    /// On the board, but nobody knows where, as chance has decided that. Then it is on none of the tiles.
    pub adrift: Vec<Lit>,
    pub mine: Vec<Lit>,
    pub hp: Vec<Sum>,
    pub max_hp: Vec<Sum>,
    pub atk: Vec<Sum>,
    pub moved: Vec<Lit>,
    pub attacked: Vec<Lit>,
    pub blast: Vec<Lit>,
    pub flying: Vec<Lit>,
    pub provokes: Vec<Lit>,
    pub frenzy: Vec<Lit>,
    /// Whatever it damages dies, but for Generals.
    pub deadly: Vec<Lit>,
    pub bonded: Vec<Lit>,
    pub unafraid: Vec<Lit>,
    pub immune: Vec<Lit>,
    pub silenced: Vec<Lit>,
    /// It is in an egg. Then it is silenced as well, so that it has no abilities.
    pub eggs: Vec<Lit>,
    /// That was silenced, so nothing hatches from it any more, and it can't be chosen for that.
    pub duds: Vec<Lit>,
    /// How many cards it draws for each blow next to its General.
    pub scholar: Vec<Sum>,
    /// It has been given `Position::growth`.
    pub grows: Vec<Lit>,
    pub cursed: Vec<Lit>,
    pub stunned: Vec<Lit>,
    /// Double damage to minions, whether silenced or not.
    pub doubles: Vec<Lit>,
    /// No damage to Generals, whether silenced or not.
    pub harmless: Vec<Lit>,
    /// Another round of moving and attacking to come.
    pub again: Vec<Lit>,
    /// How many cards it still makes cheaper.
    pub fresh: Vec<Sum>,
    pub warded: Vec<Lit>,
    /// It still makes a minion ready.
    pub spurs: Vec<Lit>,
    /// It was made ready in that way, which silence takes back.
    pub hasty: Vec<Lit>,
    /// The enemy's parts of MECHAZ0R, also those that have been used.
    pub parts: Sum,
    /// Not there yet.
    pub waiting: Vec<Lit>,
    /// By kind of card.
    pub hand: Vec<Sum>,
    /// By place in the deck.
    pub drawn: Vec<Lit>,
    pub mana: Sum,
    pub tiles: Vec<Lit>,
    /// By tile, whether a mana tile without its mana is there.
    pub used: [Lit; TILES],
    /// Our Shadow Creep, by kind and then by tile.
    pub creep: Vec<[Lit; TILES]>,
    pub durability: Vec<Sum>,
    /// Who has come next to our General by chance, so that it isn't known where. Without luck nothing may depend on that. With luck it is
    /// chosen, and there are none of these.
    pub unsure: Vec<Lit>,
    /// Where those can be. Empty once all of them are gone.
    pub maybe: [Lit; TILES],
    /// How often anyone was hurt this turn. Only if that matters.
    pub wounds: Sum,
    /// Something has happened after which it isn't known how things stand. Nothing is done then.
    pub lost: Lit,
    /// The same of who wins: a General can have been hurt, healed or saved by it.
    pub risk: Lit,
    /// The same of the enemy General's artifacts.
    pub theirs: Vec<Sum>,
    /// Attack that an artifact has given our General for deaths, and one the enemy's. It counts as long as that isn't broken.
    pub reaped: [Sum; 2],
    /// The enemy General's artifact hasn't absorbed any damage yet.
    pub shield: Lit,
    /// Our next minion costs less, and is hurt.
    pub flash: Lit,
    /// Our next spell costs less.
    pub thrift: Lit,
    /// How much less our next minion costs.
    pub discount: Sum,
    /// How often each new minion of ours gets `BLESSING` and Provoke.
    pub blessed: Sum,
    /// By kind of card, whether it is the spell that was cast last. Only if that matters.
    pub last: Vec<Lit>,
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
    /// Where a spell brings the second unit, the third and so on.
    pub next: Vec<[Lit; TILES]>,
    pub centre: [Lit; TILES],
    /// The tile that is silenced, or the first of them.
    pub aim: [Lit; TILES],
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
    /// Health that a new minion gets by its own Opening Gambit.
    fed: Vec<Sum>,
    /// For our General, after the damage of the step.
    mending: Sum,
    atk: Vec<Sum>,
    hp: Vec<Sum>,
    /// Lits that send a unit to the tile chosen in `Step::to`.
    goes: Vec<Vec<Lit>>,
    /// The first takes the place of the second.
    takes_place: Vec<(usize, usize, Lit)>,
    /// The first arrives where the second stands, which goes where it was played.
    swaps: Vec<(usize, usize, Lit)>,
    /// Whoever dies as it arrives, and is never on the board.
    stillborn: Vec<Lit>,
    turns: Lit,
    /// Whether there is a free tile for whoever a card moves.
    room: Lit,
    blast: Vec<Vec<Lit>>,
    flying: Vec<Vec<Lit>>,
    provokes: Vec<Vec<Lit>>,
    frenzy: Vec<Vec<Lit>>,
    deadly: Vec<Vec<Lit>>,
    bonded: Vec<Vec<Lit>>,
    unafraid: Vec<Vec<Lit>>,
    immune: Vec<Vec<Lit>>,
    scholar: Vec<Vec<Lit>>,
    grows: Vec<Vec<Lit>>,
    /// Whose attack becomes 1.
    weakened: Vec<Vec<Lit>>,
    /// Its attack becomes 0.
    blinded: Vec<Vec<Lit>>,
    /// Whose attack and health change places.
    swapped: Vec<Vec<Lit>>,
    /// How much more of attack than of health whoever watches for spells has given, which comes before that.
    learnt: Vec<Sum>,
    /// The health that comes with that.
    learnt_hp: Vec<Sum>,
    /// Who is transformed.
    becomes: Vec<Vec<Lit>>,
    /// Who is put in an egg, or hatches if it is in one. Then which of the two it is.
    eggs: Vec<Vec<Lit>>,
    lays: Vec<Lit>,
    hatches: Vec<Lit>,
    /// Who is as its card says from now on, by which choices and then whether.
    renewed: Vec<Vec<Lit>>,
    renews: Vec<Lit>,
    /// Which egg is silenced.
    hushes_eggs: Vec<Lit>,
    /// Who comes on our side as an egg, because it was in one before.
    comes_in_egg: Vec<Lit>,
    /// Whom a spell hurts by itself.
    spell_hits: Vec<(usize, Lit)>,
    /// Who dies and comes back on our side.
    taken: Vec<Vec<Lit>>,
    /// Who is gone without having died.
    leaves: Vec<Vec<Lit>>,
    /// After this the model doesn't know how it goes on.
    unknown: Vec<Lit>,
    /// Who strikes and then does something that isn't followed.
    baffled: Vec<Lit>,
    /// The same if that can change who wins.
    risks: Vec<Lit>,
    /// The same if somebody dies of it.
    kills: Vec<Lit>,
    cursed: Vec<Vec<Lit>>,
    stunned: Vec<Vec<Lit>>,
    doubles: Vec<Vec<Lit>>,
    harmless: Vec<Vec<Lit>>,
    warded: Vec<Vec<Lit>>,
    /// Something hits the enemy General without doing any damage: a spell that is kept from it, or a minion that does none to Generals.
    blocked: Lit,
    hasty: Vec<Vec<Lit>>,
    /// Who has made a minion ready.
    spurred: Vec<Vec<Lit>>,
    /// The enemy's hand comes to ours.
    steals: Lit,
    /// How many units were healed.
    healed: Sum,
    /// Two are destroyed, one after the other.
    twice: Lit,
    /// Nobody is told of the deaths until the card has done everything.
    held: Lit,
    /// The same, also where several can die on one side.
    ends: Lit,
    /// An artifact comes from the deck.
    fetches: Vec<(Goods, i64, Lit)>,
    /// Our artifacts are as good as new.
    refreshes: Lit,
    /// The enemy General loses its artifact.
    strips: Lit,
    killed: Vec<Vec<Lit>>,
    ready: Vec<Vec<Lit>>,
    silenced: Vec<Vec<Lit>>,
    equal: Vec<Vec<Lit>>,
    /// With Blast, each that strikes our General back hurts it by itself. Whether it attacks so, and who does.
    strikes: Option<(Lit, Vec<Lit>)>,
    /// Whether the enemy General strikes back.
    enemy_answers: Lit,
    /// How often the attacker is struck back, if several can do so.
    answered: Option<Sum>,
    /// Whoever an attack hits.
    struck: Vec<Lit>,
    /// Where a unit can come next to our General in this step, who does, and where if it isn't known.
    beside: [Lit; TILES],
    unsure: Vec<Lit>,
    maybe: [Lit; TILES],
    sides: Vec<Vec<Lit>>,
    arrives: Vec<Lit>,
    given: Vec<Sum>,
    draws: Sum,
    /// How often our General is hurt matters to an artifact.
    spot_used: Vec<Lit>,
    /// How many units a spell brings, if it is played.
    summons: Vec<(usize, Lit)>,
    aim_used: Vec<Lit>,
    /// By tile, what silences all that is there.
    dispelled: Vec<Vec<Lit>>,
    /// Shadow Creep that a card makes, by kind and then by tile.
    spread: Vec<Vec<Vec<Lit>>>,
}

/// Questions about the state before the step, answered once.
#[derive(Clone)]
struct Seen {
    own: Vec<Lit>,
    foe: Vec<Lit>,
    taken: Vec<Sum>,
    own_at: Vec<Lit>,
    foe_at: Vec<Lit>,
    /// Attack, with what neighbours and artifacts add.
    atk: Vec<Sum>,
    joined: HashMap<(usize, usize), Lit>,
    /// The part of that which comes from others anywhere on its side.
    rally: Vec<Sum>,
    /// The part that an artifact on the enemy General gives its neighbours.
    led: Vec<Sum>,
    /// On the other side's half, with an ability for that.
    deep: Vec<Lit>,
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
        let last = self.states.last().expect("a state");
        let (live, risk) = (last.live[self.position.enemy], last.risk);
        self.model.fix(!live);
        self.model.fix(!risk);
        self.stop_after_the_win();
    }
    /// As `must_win`, but the enemy General can also die as the turn ends.
    pub fn must_win_by_the_end(&mut self) {
        let last = self.states.len() - 1;
        let dies = self.end_kills(last);
        self.model.any([!self.states[last].live[self.position.enemy], dies]);
        self.model.any([!self.states[last].live[self.position.enemy], !self.states[last].lost]);
        self.model.fix(!self.states[last].risk);
        self.stop_after_the_win();
    }
    /// Whether the enemy General would die if the turn ended in this state. Then each of our tiles of Shadow Creep hurts an
    /// enemy on it, and a cursed unit that this kills hurts its neighbours.
    pub fn end_kills(&mut self, at: usize) -> Lit {
        let s = self.states[at].clone();
        let (position, enemy) = (self.position, self.position.enemy);
        let mut hurt: Vec<Sum> = Vec::new();
        let mut burst = Sum::default();
        for u in 0..self.count() {
            let m = &mut self.model;
            let is_foe = m.and([s.live[u], !s.mine[u], !s.immune[u]]); // what lasts for this turn still works then
            let mut by_creep = Sum::default();
            for (creep, there) in position.creeps.iter().zip(&s.creep) {
                let each: Vec<Lit> = (0..TILES).map(|p| m.and([s.on[u][p], there[p]])).collect();
                let stands = m.or(each);
                let stands = m.and([stands, is_foe]);
                by_creep += Sum::from(stands) * creep.damage;
                if creep.for_each > 0 {
                    let others = sum(there.iter().copied()) - 1;
                    by_creep += m.when(stands, &(others * creep.for_each));
                }
            }
            hurt.push(by_creep);
        }
        for u in (0..self.count()).filter(|&u| u != enemy && s.cursed[u] != FALSE) {
            let near = self.next_to(&s, &mut HashMap::new(), u, enemy);
            let m = &mut self.model;
            let dies = m.is_at_least(&(hurt[u].clone() - s.hp[u].clone()), 0);
            burst += Sum::from(m.and([dies, near, s.cursed[u], s.live[u], !s.mine[u]])) * position.curse.damage;
        }
        // Ours that watch for deaths: see `knows_end`.
        if position.any_unit(|unit| unit.traits.mourns > 0) {
            let m = &mut self.model;
            let dead: Vec<Lit> = (0..position.units.len())
                .filter(|&u| u != enemy && hurt[u] != 0.into())
                .map(|u| {
                    let dies = m.is_at_least(&(hurt[u].clone() - s.hp[u].clone()), 0);
                    m.and([dies, s.live[u], !s.mine[u]])
                })
                .collect();
            let dead = m.named(sum(dead));
            for (u, unit) in position.units.iter().enumerate().filter(|(_, unit)| unit.traits.mourns > 0) {
                let watches = m.and([s.live[u], !s.silenced[u], !s.harmless[u]]);
                burst += m.when(watches, &dead) * unit.traits.mourns;
            }
        }
        let m = &mut self.model;
        let dies = m.is_at_least(&(hurt[enemy].clone() + burst - s.hp[enemy].clone()), 0);
        m.and([dies, s.live[enemy], !s.immune[enemy]])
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
            moves: (0..units)
                .map(|u| {
                    maybe(
                        m,
                        !self.position.units[u].traits.stays()
                            && s.mine[u] != FALSE
                            && (s.moved[u] != TRUE || s.again[u] != FALSE)
                            && s.attacked[u] != TRUE,
                    )
                })
                .collect(),
            attacks: (0..units).map(|u| maybe(m, s.mine[u] != FALSE && s.attacked[u] != TRUE)).collect(),
            target: (0..units).map(|u| maybe(m, seen.foe[u] != FALSE)).collect(),
            plays: self.position.kinds.iter().map(|copies| maybe(m, copies.most > 0)).collect(),
            to: std::array::from_fn(|_| m.lit()),
            spot: [FALSE; TILES],
            next: Vec::new(),
            centre: [FALSE; TILES],
            aim: [FALSE; TILES],
            picks: Vec::new(),
        };
        m.exactly_one([step.idle].into_iter().chain(step.moves.clone()).chain(step.attacks.clone()).chain(step.plays.clone()));
        m.any([!s.lost, step.idle]);
        for u in (0..units).filter(|&u| self.position.units[u].traits.infiltrates_twice) {
            // The first of its two rounds can be anywhere, the second only on their half.
            m.any([!step.moves[u], s.again[u], seen.deep[u]]);
            m.any([!step.moves[u], !s.moved[u], seen.deep[u]]);
            m.any([!step.attacks[u], s.again[u], seen.deep[u]]);
        }
        let nothing = || vec![Sum::default(); units];
        let mut c = Changes {
            damage: nothing(),
            healing: nothing(),
            fed: nothing(),
            mending: Sum::default(),
            atk: nothing(),
            hp: nothing(),
            goes: vec![Vec::new(); units],
            takes_place: Vec::new(),
            swaps: Vec::new(),
            stillborn: vec![FALSE; units],
            turns: FALSE,
            room: TRUE,
            blast: vec![Vec::new(); units],
            flying: vec![Vec::new(); units],
            provokes: vec![Vec::new(); units],
            frenzy: vec![Vec::new(); units],
            deadly: vec![Vec::new(); units],
            bonded: vec![Vec::new(); units],
            unafraid: vec![Vec::new(); units],
            immune: vec![Vec::new(); units],
            scholar: vec![Vec::new(); units],
            grows: vec![Vec::new(); units],
            weakened: vec![Vec::new(); units],
            blinded: vec![Vec::new(); units],
            swapped: vec![Vec::new(); units],
            learnt: nothing(),
            learnt_hp: nothing(),
            becomes: vec![Vec::new(); units],
            eggs: vec![Vec::new(); units],
            lays: vec![FALSE; units],
            hatches: vec![FALSE; units],
            renewed: vec![Vec::new(); units],
            renews: vec![FALSE; units],
            hushes_eggs: vec![FALSE; units],
            comes_in_egg: vec![FALSE; units],
            spell_hits: Vec::new(),
            taken: vec![Vec::new(); units],
            leaves: vec![Vec::new(); units],
            unknown: Vec::new(),
            baffled: Vec::new(),
            risks: Vec::new(),
            kills: Vec::new(),
            cursed: vec![Vec::new(); units],
            stunned: vec![Vec::new(); units],
            doubles: vec![Vec::new(); units],
            harmless: vec![Vec::new(); units],
            warded: vec![Vec::new(); units],
            blocked: FALSE,
            hasty: vec![Vec::new(); units],
            spurred: vec![Vec::new(); units],
            steals: FALSE,
            healed: Sum::default(),
            twice: FALSE,
            held: FALSE,
            ends: FALSE,
            fetches: Vec::new(),
            refreshes: FALSE,
            strips: FALSE,
            killed: vec![Vec::new(); units],
            ready: vec![Vec::new(); units],
            silenced: vec![Vec::new(); units],
            equal: vec![Vec::new(); units],
            strikes: None,
            answered: None,
            enemy_answers: FALSE,
            struck: Vec::new(),
            maybe: [FALSE; TILES],
            beside: [FALSE; TILES],
            unsure: vec![FALSE; units],
            sides: vec![Vec::new(); units],
            arrives: vec![FALSE; units],
            given: vec![Sum::default(); self.position.kinds.len()],
            draws: Sum::default(),
            spot_used: Vec::new(),
            summons: Vec::new(),
            aim_used: Vec::new(),
            dispelled: vec![Vec::new(); TILES],
            spread: vec![vec![Vec::new(); TILES]; self.position.creeps.len()],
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
        self.watch_spells(&s, &step, &mut c);
        for kind in 0..self.position.kinds.len() {
            let picks = self.play(kind, &s, &seen, &mut step, &live, &mut c);
            step.picks.push(picks);
        }
        self.beware(&s, &step);
        self.ward(&s, &step, &mut c);
        self.leech(&s, &step, &mut c);
        self.avoid(&s, &step, &c);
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
        // Nothing can rely on where chance has put a unit.
        let mut at = |p: Tile, ours: bool| {
            let each = (0..units).map(|u| if ours { m.and([s.on[u][p], s.mine[u], !s.unsure[u]]) } else { m.and([s.on[u][p], !s.mine[u]]) });
            let each: Vec<Lit> = each.collect();
            m.or(each)
        };
        let own_at = (0..TILES).map(|p| at(p, true)).collect();
        let foe_at = (0..TILES).map(|p| at(p, false)).collect();
        // No unit with Infiltrate changes sides: see Position::check_mixtures().
        let deep = self.position.units.iter().enumerate().map(|(u, unit)| {
            if unit.traits.infiltrates == 0 && !unit.traits.infiltrates_twice && unit.traits.returns.is_none() {
                return FALSE;
            }
            let there = m.or((0..TILES).filter(|&p| is_on_half_of(!unit.mine, p)).map(|p| s.on[u][p]));
            m.and([there, !s.silenced[u]])
        });
        let deep = deep.collect();
        let mut seen = Seen {
            own,
            foe,
            taken,
            own_at,
            foe_at,
            atk: s.atk.clone(),
            joined: HashMap::new(),
            rally: vec![Sum::default(); units],
            led: vec![Sum::default(); units],
            deep,
        };
        // Nobody changes sides then: see Position::check_mixtures().
        for (v, by) in self.position.units.iter().enumerate().filter(|(_, by)| by.traits.rallies > 0) {
            let works = self.model.and([s.live[v], !s.silenced[v]]);
            for (u, unit) in self.position.units.iter().enumerate().filter(|(u, unit)| *u != v && unit.mine == by.mine) {
                let counts = if unit.general { by.traits.rallies_generals } else { true };
                if counts && by.traits.rallies_race.is_none_or(|race| unit.race == Some(race)) {
                    seen.rally[u] += Sum::from(works) * by.traits.rallies;
                }
            }
        }
        for (u, unit) in self.position.units.iter().enumerate() {
            seen.atk[u] += seen.rally[u].clone();
            seen.atk[u] += Sum::from(seen.deep[u]) * unit.traits.infiltrates;
            if unit.traits.bonded || self.position.has(|does| *does == Does::AttackFollowsHealth) {
                let more = s.hp[u].clone() - unit.base.atk;
                seen.atk[u] += self.model.when(s.bonded[u], &more);
            }
            if let Some(company) = unit.traits.company {
                // Nobody changes sides then: see Position::check_mixtures().
                for (v, other) in self.position.units.iter().enumerate().filter(|&(v, other)| v != u && other.mine == unit.mine) {
                    let is = match company {
                        Company::Near => self.next_to(s, &mut seen.joined, u, v),
                        Company::Walls if other.traits.wall => s.live[v],
                        Company::Walls => FALSE,
                    };
                    seen.atk[u] += Sum::from(self.model.and([is, !s.silenced[u]]));
                }
            }
            if unit.traits.zeal > 0 {
                // No unit with Zeal changes sides: see Position::check_mixtures().
                let general = if unit.mine { self.position.general } else { self.position.enemy };
                let near = self.next_to(s, &mut seen.joined, u, general);
                let zealous = self.model.and([near, !s.silenced[u]]);
                seen.atk[u] += Sum::from(zealous) * unit.traits.zeal;
            }
        }
        for (worn, left) in self.position.theirs.iter().zip(&s.theirs) {
            let works = self.model.is_at_least(left, 1);
            seen.atk[self.position.enemy] += Sum::from(works) * worn.gives.atk;
            if worn.gives.reaps > 0 {
                seen.atk[self.position.enemy] += self.model.when(works, &s.reaped[1]);
            }
            if worn.gives.banner != 0 {
                for u in (0..units).filter(|&u| !self.position.units[u].general && seen.foe[u] != FALSE) {
                    let near = self.next_to(s, &mut seen.joined, u, self.position.enemy);
                    let led = self.model.and([near, seen.foe[u], works]);
                    seen.atk[u] += Sum::from(led) * worn.gives.banner;
                    seen.led[u] += Sum::from(led) * worn.gives.banner;
                }
            }
        }
        for (worn, left) in self.position.worn.iter().zip(&s.durability) {
            let works = self.model.is_at_least(left, 1);
            seen.atk[self.position.general] += Sum::from(works) * worn.gives.atk;
            if worn.gives.reaps > 0 {
                seen.atk[self.position.general] += self.model.when(works, &s.reaped[0]);
            }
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
        for u in (0..units).filter(|&u| self.position.units[u].traits.still) {
            seen.atk[u] = 0.into();
        }
        // It can't do less than none, but what was taken away beyond that still counts against whatever it gets.
        if self.position.lessens() {
            for atk in &mut seen.atk {
                let (least, most) = self.model.range(atk);
                if least < 0 {
                    let armed = self.model.is_at_least(atk, 0);
                    let now = self.model.int(0, most.max(0));
                    self.model.equal(now.clone(), atk.clone(), &[armed]);
                    self.model.equal(now.clone(), 0, &[!armed]);
                    *atk = now;
                }
            }
        }
        seen
    }

    /// Who still acts on a minion of this kind once it is there. Whoever its Opening Gambit kills doesn't, but whoever its follow-up
    /// kills does.
    fn still_acts(&self, kind: usize, live: &[Lit]) -> Vec<Lit> {
        let kills = matches!(self.position.kinds[kind].rule.gambit, Some(Gambit::DamageNearby(_) | Gambit::DamageInFront(_) | Gambit::Sacrifice(_)));
        if kills { live.to_vec() } else { vec![TRUE; live.len()] }
    }

    /// How many of ours make our minions cheaper, and hurt each from the hand by 1.
    fn cheapening(&mut self, s: &State, seen: &Seen, live: &[Lit]) -> Sum {
        let each = self.position.units.iter().enumerate().filter(|(_, unit)| unit.mine && unit.traits.cheapens);
        let each: Vec<Lit> = each.map(|(u, _)| self.model.and([seen.own[u], !s.silenced[u], live[u]])).collect();
        sum(each)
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
            m.any([!is, !s.adrift[a]]);
            m.any([!is, !s.adrift[b]]);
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
        let units = &self.position.units;
        // Because of another on its side, which never changes: see Position::check_mixtures().
        let emboldened = units.iter().map(|unit| {
            let by =
                units.iter().enumerate().filter(|(_, by)| by.mine == unit.mine && by.traits.emboldens.is_some() && by.traits.emboldens == unit.race);
            let by: Vec<Lit> = by.filter(|_| !unit.general).map(|(v, _)| m.and([s.live[v], !s.silenced[v]])).collect();
            m.or(by)
        });
        let emboldened: Vec<Lit> = emboldened.collect();
        let provokes: Vec<(usize, Lit)> =
            (0..units.len()).map(|u| (u, m.or([s.provokes[u], emboldened[u]]))).filter(|(_, lit)| *lit != FALSE).collect();
        (0..TILES)
            .map(|p| {
                let each: Vec<Lit> = provokes.iter().map(|&(u, provokes)| m.and([s.on[u][p], !s.mine[u], provokes])).collect();
                m.or(each)
            })
            .collect()
    }

    /// What isn't done as long as nobody knows where one of the units is: all that could depend on it.
    fn beware(&mut self, s: &State, step: &Step) {
        let m = &mut self.model;
        let unknown = m.or(s.adrift.iter().copied());
        if unknown == FALSE {
            return;
        }
        for (u, &adrift) in s.adrift.iter().enumerate().filter(|(_, lit)| **lit != FALSE) {
            m.any([!adrift, !step.target[u]]);
            for picks in step.picks.iter().flatten().filter(|picks| !picks.is_empty()) {
                m.any([!adrift, !picks[u]]);
            }
            // It could stand next to the attacker.
            step.attacks.iter().for_each(|&attacks| m.any([!adrift, !s.provokes[u], !attacks]));
        }
        step.moves.iter().for_each(|&moves| m.any([!unknown, !moves]));
        for (u, &attacks) in step.attacks.iter().enumerate() {
            m.any([!unknown, !attacks, !s.frenzy[u]]);
            m.any([!unknown, !attacks, !s.blast[u]]);
        }
        for (_, &play) in self.position.kinds.iter().zip(&step.plays).filter(|(copies, _)| !copies.rule.needs_no_place()) {
            m.any([!unknown, !play]);
        }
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
            for need in [seen.own[u], !s.attacked[u], !s.stunned[u]] {
                m.implies(&[moves], [need]);
            }
            m.implies(&[moves], [!s.moved[u], s.again[u]]);
            c.goes[u].push(moves);
        }
        self.follow(s, seen, step, &provokers, c);
        let m = &mut self.model;
        let flies: Vec<Lit> = step.moves.iter().zip(&s.flying).map(|(&moves, &flying)| m.and([moves, flying])).collect();
        let flies = m.or(flies);
        let slow: Vec<Lit> =
            (0..step.moves.len()).filter(|&u| self.position.units[u].traits.slow).map(|u| m.and([step.moves[u], !s.silenced[u], !flies])).collect();
        let slow = m.or(slow);
        for p in (0..TILES).filter(|&p| from[p] != FALSE) {
            m.implies(&[from[p]], (0..TILES).filter(|&q| (1..=2).contains(&distance(p, q))).map(|q| step.to[q]).chain([flies]));
            for q in 0..TILES {
                if is_adjacent(p, q) {
                    m.implies(&[from[p]], [!provokers[q]]);
                }
                if distance(p, q) == 2 {
                    m.any([!from[p], !step.to[q], !slow]);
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
        for u in (0..s.on.len()).filter(|&u| u != general && !self.position.units[u].traits.stays()) {
            let mut each = Vec::new();
            for (p, q) in (0..TILES).filter_map(|p| beside(p, -1).map(|q| (p, q))) {
                // None of our units provokes: see Position::check_mixtures().
                let held = m.or(around(q).map(|r| provokers[r]));
                let held = m.and([held, seen.own[u]]);
                let held = m.or([held, s.stunned[u], s.eggs[u]]);
                each.push(m.and([leads, s.on[general][p], s.on[u][q], !held]));
            }
            let follows = m.or(each);
            if follows != FALSE {
                c.takes_place.push((u, general, follows));
            }
        }
    }
}

fn start(position: &Position) -> State {
    let units = &position.units;
    // A copy has it if the other one does at that time.
    let printed = |has: fn(&Traits) -> bool| -> Vec<Lit> {
        units.iter().map(|unit| (has(&unit.traits) && !unit.egg && unit.arrives.like().is_none()).into()).collect()
    };
    // Whoever is a copy of an enemy has this from the start. An enemy that has lost it is refused: see Position::check_mixtures().
    let known = |has: fn(&Traits) -> bool| -> Vec<Lit> {
        units.iter().map(|unit| (has(&unit.traits) && !unit.egg && !matches!(unit.arrives, Arrives::CloneOf { .. })).into()).collect()
    };
    State {
        on: units.iter().map(|unit| std::array::from_fn(|p| (unit.at == Some(p)).into())).collect(),
        live: units.iter().map(|unit| unit.at.is_some().into()).collect(),
        adrift: vec![FALSE; units.len()],
        mine: units.iter().map(|unit| unit.mine.into()).collect(),
        hp: units.iter().map(|unit| unit.hp.into()).collect(),
        max_hp: units.iter().map(|unit| unit.max_hp.into()).collect(),
        atk: units.iter().map(|unit| unit.atk.into()).collect(),
        moved: units.iter().map(|unit| unit.moved.into()).collect(),
        attacked: units.iter().map(|unit| unit.attacked.into()).collect(),
        blast: known(|t| t.blast),
        flying: known(|t| t.flying),
        provokes: printed(|t| t.provoke),
        frenzy: printed(|t| t.frenzy),
        deadly: printed(|t| t.deadly),
        bonded: known(|t| t.bonded),
        unafraid: known(|t| t.unafraid),
        immune: known(|t| t.immune),
        lost: FALSE,
        risk: FALSE,
        maybe: [FALSE; TILES],
        unsure: vec![FALSE; position.units.len()],
        silenced: units.iter().map(|unit| (unit.traits.silenced || unit.egg).into()).collect(),
        eggs: units.iter().map(|unit| unit.egg.into()).collect(),
        duds: vec![FALSE; units.len()],
        scholar: units.iter().map(|unit| unit.traits.scholar.into()).collect(),
        grows: units.iter().map(|unit| (unit.traits.growth != Buff::default()).into()).collect(),
        cursed: units.iter().map(|unit| (unit.traits.curse.damage > 0).into()).collect(),
        // A copy is as stunned as the other one is at that time.
        stunned: units.iter().map(|unit| (unit.traits.stunned && unit.arrives == Arrives::Already).into()).collect(),
        doubles: units.iter().map(|unit| unit.traits.doubles.into()).collect(),
        harmless: units.iter().map(|unit| unit.traits.harmless.into()).collect(),
        again: units.iter().map(|unit| unit.again.into()).collect(),
        fresh: units.iter().map(|unit| unit.fresh.into()).collect(),
        warded: known(|t| t.warded),
        spurs: units.iter().map(|unit| unit.traits.spurs.into()).collect(),
        hasty: units.iter().map(|_| FALSE).collect(),
        parts: position.parts.into(),
        waiting: units.iter().map(|unit| unit.at.is_none().into()).collect(),
        hand: position.kinds.iter().map(|copies| copies.in_hand.into()).collect(),
        drawn: position.deck.iter().map(|_| FALSE).collect(),
        mana: position.mana.into(),
        tiles: position.mana_tiles.iter().map(|_| TRUE).collect(),
        used: std::array::from_fn(|p| position.used_tiles.contains(&p).into()),
        creep: (0..position.creeps.len()).map(|kind| std::array::from_fn(|p| position.creep.contains(&(p, kind)).into())).collect(),
        durability: position.worn.iter().map(|worn| worn.durability.into()).collect(),
        theirs: position.theirs.iter().map(|worn| worn.durability.into()).collect(),
        reaped: [&position.worn, &position.theirs].map(|worn| worn.iter().map(|worn| worn.reaped).sum::<i64>().into()),
        shield: position.theirs.iter().any(|worn| worn.gives.absorbs > 0 && !worn.used).into(),
        flash: units[position.general].traits.flash.into(),
        thrift: units[position.general].traits.thrift.into(),
        discount: units[position.general].traits.discount.into(),
        wounds: position.hits.into(),
        blessed: units[position.general].traits.blessed.into(),
        last: position.kinds.iter().map(|copies| (position.retrieves() && position.last_spell == Some(copies.rule.id)).into()).collect(),
    }
}
