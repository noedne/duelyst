//! Between the model and the engine: what a solution says to do, what it says comes of it, and the same from the engine.

use crate::cards::*;
use crate::model::{FALSE, Lit, Sum};
use crate::position::*;
use crate::random::Random;
use crate::rules::*;
use duelyst_kernel::Engine;
use duelyst_kernel::types::{Command, GameState, Observer, RandomDraw};
use std::collections::{BTreeMap, VecDeque};

/// One step: what a player does until the next free choice.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Order {
    Move(Tile, Tile),
    Attack(Tile, Tile),
    /// With each tile that is chosen. A choice that makes no difference is left out.
    Play(u32, Vec<Tile>),
    /// The turn ends. Of what comes of that, only whether both Generals live is looked at.
    End,
}

/// What can be seen of a position, and matters to a win this turn.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Outcome {
    /// Whether our General lives, and theirs.
    Over(bool, bool),
    Goes(Seen),
    /// The model doesn't know.
    Unknown,
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Seen {
    pub units: Vec<SeenUnit>,
    pub hand: Vec<(u32, i64)>,
    pub mana: i64,
    pub tiles: Vec<Tile>,
    pub creep: Vec<(Tile, u32)>,
    /// Of each artifact of our General what it can still take, and the attack that it has given for deaths.
    pub durability: Vec<(i64, i64)>,
    pub theirs: Vec<(i64, i64)>,
    /// Whether an artifact can still absorb damage to the enemy General.
    pub shield: bool,
    /// Whether our next minion is cheaper.
    pub flash: bool,
    /// Whether our next spell is.
    pub thrift: bool,
    /// By how much our next minion is, without being hurt.
    pub discount: i64,
    /// How often new minions of ours get something.
    pub blessed: i64,
    /// The spell that was cast last.
    pub last: Option<u32>,
    /// The enemy's parts of MECHAZ0R.
    pub parts: i64,
}
/// In place of the tile of a unit that the model knows to be somewhere.
const NOWHERE: Tile = TILES;
impl Seen {
    fn is_sure(&self) -> bool {
        self.units.iter().all(|unit| unit.at != NOWHERE)
    }
}
impl Outcome {
    /// Whether the model knows where everyone is.
    pub fn is_sure(&self) -> bool {
        if let Outcome::Goes(seen) = self { seen.is_sure() } else { true }
    }
    /// Whether this is what the model says, but for the tiles that it doesn't know.
    pub fn fits(&self, model: &Outcome) -> bool {
        let (Outcome::Goes(seen), Outcome::Goes(said)) = (self, model) else { return self == model };
        if said.is_sure() {
            return seen == said;
        }
        let mut seen = seen.clone();
        for unit in seen.units.iter_mut().filter(|unit| !said.units.contains(unit)) {
            unit.at = NOWHERE;
        }
        seen.units.sort();
        seen == *said
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct SeenUnit {
    pub at: Tile,
    pub id: u32,
    pub mine: bool,
    pub atk: i64,
    pub hp: i64,
    pub max_hp: i64,
    pub can_move: bool,
    pub can_attack: bool,
    /// How many cards it still makes cheaper.
    pub fresh: i64,
    /// How many cards it draws for each blow.
    pub scholar: i64,
    /// Blast, Flying, attack that follows health, no fear of Generals, no fear of anyone, another round to come, and
    /// a card still to be made cheaper, a curse, a stun, double damage to minions, no damage to Generals, something
    /// for each death, no damage by spells, a minion still to be made ready, Provoke, Frenzy, and damage that kills.
    pub given: [bool; 17],
}

/// A pair that swaps places is the same either way around.
fn in_order(rule: &Rule, mut tiles: Vec<Tile>) -> Vec<Tile> {
    if rule.swaps_two() {
        tiles.sort_unstable();
    }
    tiles
}

impl Game<'_> {
    /// What a solution does in a step, if anything.
    pub fn order(&self, values: &[i64], step: usize) -> Option<Order> {
        let (s, step) = (&self.states[step], &self.steps[step]);
        let one = |lits: &[Lit]| lits.iter().position(|lit| lit.value(values));
        let at = |unit: usize| one(&s.on[unit]).expect("a unit on the board");
        if let Some(unit) = one(&step.moves) {
            return Some(Order::Move(at(unit), one(&step.to).expect("a tile to move to")));
        }
        if let Some(unit) = one(&step.attacks) {
            return Some(Order::Attack(at(unit), at(one(&step.target).expect("a target"))));
        }
        let kind = one(&step.plays)?;
        let rule = &self.position.kinds[kind].rule;
        let mut tiles = Vec::new();
        if rule.is_unit {
            tiles.extend(one(&step.spot));
        }
        for (stage, picks) in rule.stages.iter().zip(&step.picks[kind]) {
            match stage.pick {
                Pick::Unit { .. } => tiles.extend(one(picks).map(at)),
                Pick::Tile { .. } => tiles.extend(one(&step.to)),
                Pick::Middle => tiles.extend(one(&step.centre)),
                Pick::Spot { .. } | Pick::Square => tiles.extend(one(&step.aim)),
                Pick::Anywhere => {}
                Pick::Place { first: true } => tiles.extend(one(&step.spot)),
                Pick::Place { first: false } => {}
            }
        }
        if let Some((_, times)) = rule.summons() {
            tiles.extend(step.next[..times - 1].iter().filter_map(|next| one(next)));
        }
        if rule.clones() {
            tiles.extend([step.spot, step.next[0]].iter().filter_map(|tiles| one(tiles)));
        }
        Some(Order::Play(rule.id, in_order(rule, tiles)))
    }

    /// All that a solution does. If the enemy General is still alive after that, the turn ends.
    pub fn line(&self, values: &[i64]) -> Vec<Order> {
        let mut line: Vec<Order> = (0..self.steps.len()).map_while(|step| self.order(values, step)).collect();
        if self.states.last().expect("a state").live[self.position.enemy].value(values) {
            line.push(Order::End);
        }
        line
    }

    /// Leaves only the solutions that do this in a step.
    pub fn must_do(&mut self, step: usize, order: &Order) {
        let (s, step) = (&self.states[step], &self.steps[step]);
        let m = &mut self.model;
        // One of these units, and it stands on one of these tiles.
        let mut one_on = |lits: &[Lit], tiles: &[Tile]| {
            m.any(lits.iter().copied());
            for (u, &lit) in lits.iter().enumerate() {
                m.implies(&[lit], tiles.iter().map(|&tile| s.on[u][tile]));
            }
        };
        match order {
            Order::End => panic!("the end of the turn isn't a step"),
            Order::Move(from, to) => {
                one_on(&step.moves, &[*from]);
                m.fix(step.to[*to]);
            }
            Order::Attack(from, to) => {
                one_on(&step.attacks, &[*from]);
                one_on(&step.target, &[*to]);
            }
            Order::Play(id, tiles) => {
                let kind = self.position.kinds.iter().position(|copies| copies.rule.id == *id).expect("a card that can come to hand");
                let rule = &self.position.kinds[kind].rule;
                let is_swap = rule.swaps_two();
                let mut left = tiles.iter().copied();
                let mut fixed = vec![step.plays[kind]];
                if rule.is_unit {
                    fixed.push(step.spot[left.next().expect("a tile to arrive on")]);
                }
                for (place, (stage, picks)) in rule.stages.iter().zip(&step.picks[kind]).enumerate() {
                    if stage.pick == Pick::Anywhere {
                        continue;
                    }
                    let tile = left.next();
                    match (&stage.pick, tile) {
                        (Pick::Unit { .. }, Some(tile)) => one_on(picks, if is_swap { tiles } else { std::slice::from_ref(&tile) }),
                        (Pick::Unit { .. }, None) => fixed.extend(picks.iter().map(|&lit| !lit)),
                        (Pick::Middle, Some(tile)) => fixed.push(step.centre[tile]),
                        (Pick::Spot { .. } | Pick::Square, Some(tile)) => fixed.push(step.aim[tile]),
                        (Pick::Place { .. }, tile) => {
                            // With copies the first choice is the unit.
                            let nth = if rule.clones() { place - 1 } else { place };
                            let tiles = if nth == 0 { step.spot } else { step.next.get(nth - 1).copied().unwrap_or([FALSE; TILES]) };
                            match tile {
                                Some(tile) => fixed.push(tiles[tile]),
                                None => fixed.extend(tiles.map(|lit| !lit)),
                            }
                        }
                        (_, Some(tile)) => fixed.push(step.to[tile]),
                        (_, None) => fixed.extend(step.to.iter().map(|&lit| !lit)),
                    }
                }
                fixed.into_iter().for_each(|lit| m.fix(lit));
            }
        }
    }

    fn last_spell(&self, values: &[i64], after: usize) -> Option<u32> {
        let spells = || self.position.kinds.iter().enumerate().filter(|(_, copies)| copies.rule.is_spell());
        let of = |lits: &[Lit]| spells().find(|(kind, _)| lits[*kind].value(values)).map(|(_, copies)| copies.rule.id);
        if self.position.retrieves() {
            return of(&self.states[after].last);
        }
        self.steps[..after].iter().rev().find_map(|step| of(&step.plays)).or(self.position.last_spell)
    }

    /// What a solution says of the state after so many steps.
    pub fn outcome(&self, values: &[i64], after: usize) -> Outcome {
        let s = &self.states[after];
        let is = |lit: Lit| lit.value(values);
        let lives = [self.position.general, self.position.enemy].map(|unit| is(s.live[unit]));
        if is(s.risk) {
            return Outcome::Unknown;
        }
        if lives != [true, true] {
            return Outcome::Over(lives[0], lives[1]);
        }
        if is(s.lost) {
            return Outcome::Unknown;
        }
        let units = self.position.units.iter().enumerate().filter(|(u, _)| is(s.live[*u]));
        let mut units: Vec<SeenUnit> = units
            .map(|(u, unit)| {
                let mine = is(s.mine[u]);
                let ready = mine && !is(s.attacked[u]) && !is(s.stunned[u]);
                let at = if is(s.adrift[u]) { NOWHERE } else { s.on[u].iter().position(|&lit| is(lit)).expect("a place") };
                let is_deep = !is(s.silenced[u]) && at != NOWHERE && is_on_half_of(!unit.mine, at);
                let (moves, attacks) = left_to_do(&unit.traits, is(s.moved[u]), is(s.again[u]), is_deep);
                SeenUnit {
                    at,
                    id: if is(s.eggs[u]) { self.position.egg } else { unit.id },
                    mine,
                    atk: if unit.traits.still { 0 } else { s.atk[u].value(values) },
                    hp: s.hp[u].value(values),
                    max_hp: s.max_hp[u].value(values),
                    can_move: ready && !unit.traits.stays() && moves && !is(s.eggs[u]),
                    can_attack: ready && attacks,
                    fresh: if mine && !is(s.silenced[u]) { s.fresh[u].value(values) } else { 0 },
                    scholar: s.scholar[u].value(values),
                    given: [
                        is(s.blast[u]),
                        is(s.flying[u]),
                        is(s.bonded[u]),
                        is(s.unafraid[u]),
                        is(s.immune[u]),
                        mine && !is(s.attacked[u]) && is(s.again[u]) && !(unit.traits.infiltrates_twice && is(s.silenced[u])),
                        mine && s.fresh[u].value(values) > 0 && !is(s.silenced[u]),
                        is(s.cursed[u]),
                        is(s.stunned[u]),
                        is(s.doubles[u]),
                        is(s.harmless[u]),
                        is(s.grows[u]) || unit.traits.by_deaths != Buff::default() && !is(s.silenced[u]),
                        is(s.warded[u]),
                        is(s.spurs[u]),
                        is(s.provokes[u]) || self.position.emboldens(unit, |v| is(s.live[v]) && !is(s.silenced[v])),
                        is(s.frenzy[u]),
                        is(s.deadly[u]),
                    ],
                }
            })
            .collect();
        units.sort();
        let hand = self.position.kinds.iter().zip(&s.hand).map(|(copies, held)| (copies.rule.id, held.value(values)));
        let tiles = self.position.mana_tiles.iter().zip(&s.tiles).filter(|(_, lit)| is(**lit)).map(|(&tile, _)| tile);
        let worn = |worn: &[Worn], left: &[Sum], reaped: &Sum| {
            let each = worn.iter().zip(left).map(|(worn, left)| (left.value(values), if worn.gives.reaps > 0 { reaped.value(values) } else { 0 }));
            sorted(each.filter(|&(left, _)| left > 0))
        };
        Outcome::Goes(Seen {
            units,
            hand: sorted(hand.filter(|(_, held)| *held > 0)),
            mana: s.mana.value(values),
            tiles: sorted(tiles),
            creep: sorted(
                (0..TILES).flat_map(|p| {
                    self.position.creeps.iter().zip(&s.creep).filter(move |(_, there)| is(there[p])).map(move |(creep, _)| (p, creep.id))
                }),
            ),
            durability: worn(&self.position.worn, &s.durability, &s.reaped[0]),
            theirs: worn(&self.position.theirs, &s.theirs, &s.reaped[1]),
            shield: is(s.shield) && self.position.theirs.iter().zip(&s.theirs).any(|(worn, left)| worn.gives.absorbs > 0 && left.value(values) > 0),
            flash: is(s.flash),
            thrift: is(s.thrift),
            discount: s.discount.value(values),
            blessed: s.blessed.value(values),
            last: self.last_spell(values, after),
            parts: s.parts.value(values) % PARTS,
        })
    }
}
/// Whether a unit that hasn't had all of its attacks can still move, and attack. One that can only do so twice on the other
/// half needs to be there for the second time.
fn left_to_do(traits: &Traits, moved: bool, again: bool, is_deep: bool) -> (bool, bool) {
    if traits.infiltrates_twice && !is_deep { (again && !moved, again) } else { (!moved || again, true) }
}
fn sorted<T: Ord>(all: impl Iterator<Item = T>) -> Vec<T> {
    let mut all: Vec<T> = all.collect();
    all.sort();
    all
}

impl Position {
    /// Whether it provokes because of one on its side, as in Game::provokers(). A unit can be that one itself.
    fn emboldens(&self, unit: &Unit, works: impl Fn(usize) -> bool) -> bool {
        let by = |(v, by): (usize, &Unit)| by.mine == unit.mine && by.traits.emboldens == unit.race && works(v);
        !unit.general && unit.race.is_some() && self.units.iter().enumerate().any(by)
    }

    pub fn seen(&self) -> Seen {
        let units = self.units.iter().filter_map(|unit| {
            let is_deep = is_on_half_of(!unit.mine, unit.at?);
            let (moves, attacks) = left_to_do(&unit.traits, unit.moved, unit.again, is_deep);
            if unit.egg {
                let (at, id, mine, atk, hp, max_hp) = (unit.at?, self.egg, unit.mine, unit.atk, unit.hp, unit.max_hp);
                let can_attack = unit.mine && !unit.attacked; // only if something made it ready
                let (can_move, fresh, scholar, given) = (false, 0, 0, [false; 17]);
                return Some(SeenUnit { at, id, mine, atk, hp, max_hp, can_move, can_attack, fresh, scholar, given });
            }
            Some(SeenUnit {
                at: unit.at?,
                id: unit.id,
                mine: unit.mine,
                atk: unit.atk,
                hp: unit.hp,
                max_hp: unit.max_hp,
                can_move: unit.mine && moves && !unit.attacked && !unit.traits.stunned && !unit.traits.stays(),
                can_attack: unit.mine && attacks && !unit.attacked && !unit.traits.stunned,
                fresh: if unit.mine { unit.fresh } else { 0 },
                scholar: unit.traits.scholar,
                given: {
                    let t = &unit.traits;
                    [
                        t.blast,
                        t.flying,
                        t.bonded,
                        t.unafraid,
                        t.immune,
                        unit.mine && !unit.attacked && unit.again,
                        unit.mine && unit.fresh > 0,
                        t.curse.damage > 0,
                        t.stunned,
                        t.doubles,
                        t.harmless,
                        t.by_deaths != Buff::default() || t.growth != Buff::default(),
                        t.warded,
                        t.spurs,
                        t.provoke || self.emboldens(unit, |v| self.units[v].at.is_some()),
                        t.frenzy,
                        t.deadly,
                    ]
                },
            })
        });
        let worn = |worn: &[Worn]| sorted(worn.iter().map(|worn| (worn.durability, worn.reaped)).filter(|&(left, _)| left > 0));
        Seen {
            units: sorted(units),
            hand: sorted(self.kinds.iter().filter(|copies| copies.in_hand > 0).map(|copies| (copies.rule.id, copies.in_hand))),
            mana: self.mana,
            tiles: sorted(self.mana_tiles.iter().copied()),
            creep: sorted(self.creep.iter().map(|&(tile, kind)| (tile, self.creeps[kind].id))),
            durability: worn(&self.worn),
            theirs: worn(&self.theirs),
            shield: self.theirs.iter().any(|worn| worn.gives.absorbs > 0 && !worn.used),
            flash: self.units[self.general].traits.flash,
            thrift: self.units[self.general].traits.thrift,
            discount: self.units[self.general].traits.discount,
            blessed: self.units[self.general].traits.blessed,
            last: self.last_spell,
            parts: self.parts,
        }
    }
}

// ---- The engine ----

/// Decides what is drawn, to go through all that chance allows.
#[derive(Default)]
struct Dice {
    wanted: Vec<usize>,
    draws: Vec<(usize, usize)>,
}
impl Observer for Dice {
    fn wants_events(&self) -> bool {
        false
    }
    fn on_draw(&mut self, _: RandomDraw) {}
    fn choose(&mut self, max: usize) -> Option<usize> {
        let pick = self.wanted.get(self.draws.len()).copied().unwrap_or(0);
        self.draws.push((pick, max));
        Some(pick)
    }
}
/// So many ways that chance can go are too many to look at. The rest is left out.
pub const MOST_WAYS: usize = 3000;

/// Every state that a legal command can lead to. Those that take the fewest turns of luck come first until there are too many, as an attack
/// that can be repeated by chance has no end if it hurts nobody. The order is that of the draws.
pub fn results(engine: &Engine, state: &GameState, command: &Command) -> Vec<GameState> {
    let mut all: Vec<(Vec<_>, GameState)> = Vec::new();
    let mut waiting = VecDeque::from([Vec::new()]);
    while let Some(wanted) = waiting.pop_front() {
        let given = wanted.len();
        let mut dice = Dice { wanted, draws: Vec::new() };
        let after = engine.step_legal(state, command, Some(&mut dice)).0;
        let picks: Vec<_> = dice.draws.iter().map(|draw| draw.0).collect();
        // What wasn't asked for was the first of its kind. The others are still to come.
        for (place, &(_, max)) in dice.draws.iter().enumerate().skip(given) {
            for pick in 1..max {
                if all.len() + waiting.len() < MOST_WAYS {
                    waiting.push_back([&picks[..place], &[pick]].concat());
                }
            }
        }
        all.push((picks, after));
        if all.len() >= MOST_WAYS {
            break;
        }
    }
    all.sort_by(|one, other| one.0.cmp(&other.0));
    all.into_iter().map(|(_, state)| state).collect()
}

/// Whether our General lives after the end of our turn, and theirs.
pub fn outcome_of_end(state: &GameState) -> Outcome {
    let is_over = state.status == duelyst_kernel::types::Status::Over;
    let lives = [0, 1].map(|player| !is_over || state.player(player).winner);
    Outcome::Over(lives[0], lives[1])
}
pub fn outcome_of(engine: &Engine, state: &GameState) -> Known<Outcome> {
    let lives = [0, 1].map(|player| {
        let general = state.general(player);
        let removed = general.removed || !state.board_cards().any(|(_, card)| card.index == general.index);
        !removed
    });
    if state.status == duelyst_kernel::types::Status::Over {
        return Ok(Outcome::Over(lives[0], lives[1]));
    }
    Position::read(engine, state).map(|position| Outcome::Goes(position.seen()))
}

/// Whether it makes no difference where it is played.
fn is_free(rule: &Rule) -> bool {
    rule.artifact.is_some() || rule.raids || matches!(rule.stages.first(), Some(Stage { pick: Pick::Anywhere, .. }))
}
/// The tile that it is played on, if that matters.
fn first_tile(rule: &Rule, tile: Tile) -> Vec<Tile> {
    if is_free(rule) && !rule.is_unit { Vec::new() } else { vec![tile] }
}

/// Each order that is possible, with the states that it can lead to. The end of the turn only if it is wanted: when chance
/// decides much there, it can lead to millions.
pub fn orders(engine: &Engine, state: &GameState, with_end: bool) -> Known<BTreeMap<Order, Vec<GameState>>> {
    orders_by(engine, state, engine.legal_commands(state), with_end)
}
/// The same for only some of the commands that are possible. The others aren't worked out.
pub fn orders_by(engine: &Engine, state: &GameState, commands: Vec<Command>, with_end: bool) -> Known<BTreeMap<Order, Vec<GameState>>> {
    let mut all = BTreeMap::new();
    for command in commands {
        match command {
            Command::Move { from, to } => {
                all.insert(Order::Move(on(from), on(to)), results(engine, state, &command));
            }
            Command::Attack { from, to } => {
                all.insert(Order::Attack(on(from), on(to)), results(engine, state, &command));
            }
            Command::EndTurn if with_end => {
                all.insert(Order::End, results(engine, state, &command));
            }
            Command::Play { at, .. } | Command::Spell { at } => {
                let us = state.player(state.current);
                let card = if let Command::Play { hand, .. } = command { us.hand[hand] } else { us.spell };
                let card = card.expect("a card to play");
                let rule = rule_of(&engine.context, held_id(state.card(card)))?;
                let is_free = is_free(&rule);
                let tiles = first_tile(&rule, on(at));
                let mut order = Order::Play(rule.id, in_order(&rule, tiles.clone()));
                if !all.contains_key(&order) || !rule.stages.is_empty() && !is_free {
                    for after in results(engine, state, &command) {
                        finish(engine, &rule, &after, &tiles, &mut order, &mut all);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(all)
}
fn finish(engine: &Engine, rule: &Rule, state: &GameState, tiles: &[Tile], order: &mut Order, all: &mut BTreeMap<Order, Vec<GameState>>) {
    if state.follow_up.as_ref().is_none_or(|pending| pending.card.is_none()) || state.status != duelyst_kernel::types::Status::Active {
        *order = Order::Play(rule.id, in_order(rule, tiles.to_vec()));
        all.entry(order.clone()).or_default().push(state.clone());
        return;
    }
    for command in engine.legal_commands(state) {
        if let Command::Followup { at } = command {
            let mut tiles = tiles.to_vec();
            tiles.push(on(at));
            for after in results(engine, state, &command) {
                finish(engine, rule, &after, &tiles, order, all);
            }
        }
    }
}
pub fn on(at: duelyst_kernel::types::Position) -> Tile {
    tile(at.x, at.y).expect("a tile on the board")
}

/// The commands of an order, for the engine.
pub fn commands(engine: &Engine, state: &GameState, order: &Order) -> Option<Vec<Command>> {
    Some(match order {
        Order::End => vec![Command::EndTurn],
        Order::Move(from, to) => vec![Command::Move { from: at(*from), to: at(*to) }],
        Order::Attack(from, to) => vec![Command::Attack { from: at(*from), to: at(*to) }],
        Order::Play(id, tiles) => {
            let held = &state.player(state.current).hand;
            let hand = held.iter().position(|card| card.is_some_and(|card| held_id(state.card(card)) == *id));
            if hand.is_none() {
                state.player(state.current).spell.filter(|&spell| state.card(spell).id == *id)?;
            }
            let is_it = |command: &Command| match command {
                Command::Play { hand: other, .. } => Some(*other) == hand,
                Command::Spell { .. } => hand.is_none(),
                _ => false,
            };
            let mut tiles = tiles.iter().copied();
            // Its first tile is already that of the choice.
            let raids = rule_of(&engine.context, *id).is_ok_and(|rule| rule.raids);
            let first = match if raids { None } else { tiles.next() } {
                Some(tile) => match hand {
                    Some(hand) => Command::Play { hand, at: at(tile) },
                    None => Command::Spell { at: at(tile) },
                },
                None => engine.legal_commands(state).into_iter().find(is_it)?,
            };
            [first].into_iter().chain(tiles.map(|tile| Command::Followup { at: at(tile) })).collect()
        }
    })
}

/// The steps that a line of commands takes. It can't depend on chance.
pub fn orders_of(engine: &Engine, start: &GameState, line: &[Command]) -> Known<Vec<Order>> {
    let mut all: Vec<Order> = Vec::new();
    let mut state = start.clone();
    for command in line {
        let us = state.player(state.current);
        match command {
            Command::Move { from, to } => all.push(Order::Move(on(*from), on(*to))),
            Command::Attack { from, to } => all.push(Order::Attack(on(*from), on(*to))),
            Command::Play { at, .. } | Command::Spell { at } => {
                let card = if let Command::Play { hand, .. } = command { us.hand[*hand] } else { us.spell };
                let rule = rule_of(&engine.context, held_id(state.card(card.ok_or("no card to play")?)))?;
                all.push(Order::Play(rule.id, first_tile(&rule, on(*at))));
            }
            Command::Followup { at } => match all.last_mut() {
                Some(Order::Play(id, tiles)) => {
                    tiles.push(on(*at));
                    *tiles = in_order(&rule_of(&engine.context, *id)?, std::mem::take(tiles));
                }
                _ => return Err("a choice without a card".into()),
            },
            other => return Err(format!("{other:?} in a line")),
        }
        state = engine.step_legal(&state, command, None).0;
    }
    Ok(all)
}

/// Why `wins` gives no answer: `wins_each_time` can.
pub const TOO_MANY: &str = "too many ways that chance can go";

/// Plays a line in the engine. True if it wins whatever is drawn.
pub fn wins(engine: &Engine, start: &GameState, line: &[Order]) -> Result<bool, String> {
    let mut states = vec![start.clone()];
    for order in line {
        let mut next = Vec::new();
        for state in &states {
            let list = commands(engine, state, order).ok_or(format!("{order:?}: the card isn't in hand"))?;
            let mut here = vec![state.clone()];
            for command in &list {
                let mut after = Vec::new();
                for state in &here {
                    if let Some(why) = engine.why_illegal(state, command) {
                        return Err(format!("{command:?}: {why}"));
                    }
                    let ways = results(engine, state, command);
                    if ways.len() >= MOST_WAYS {
                        return Err(TOO_MANY.into());
                    }
                    after.extend(ways);
                }
                here = after;
            }
            next.extend(here);
        }
        states = next;
        if states.len() > 1000 {
            return Err(TOO_MANY.into());
        }
    }
    Ok(states.iter().all(|state| state.player(start.current).winner))
}

/// Every draw by chance.
struct Draws<'a>(&'a mut Random);
impl Observer for Draws<'_> {
    fn wants_events(&self) -> bool {
        false
    }
    fn on_draw(&mut self, _: RandomDraw) {}
    fn choose(&mut self, max: usize) -> Option<usize> {
        Some(self.0.below(max))
    }
}
/// Plays a line so many times, with what chance gives. For lines that can go in too many ways for `wins`.
pub fn wins_each_time(engine: &Engine, start: &GameState, line: &[Order], times: usize) -> Result<bool, String> {
    let mut random = Random::new(1);
    for _ in 0..times {
        let mut state = start.clone();
        for order in line {
            for command in commands(engine, &state, order).ok_or(format!("{order:?}: the card isn't in hand"))? {
                if let Some(why) = engine.why_illegal(&state, &command) {
                    return Err(format!("{command:?}: {why}"));
                }
                state = engine.step_legal(&state, &command, Some(&mut Draws(&mut random))).0;
            }
        }
        if !state.player(start.current).winner {
            return Ok(false);
        }
    }
    Ok(true)
}

/// For people to read.
pub fn describe(engine: &Engine, position: &Position, game: &Game, values: &[i64], step: usize, order: &Order) -> String {
    let at = |tile: &Tile| format!("{},{}", xy(*tile).0, xy(*tile).1);
    let who = |tile: &Tile| {
        let s = &game.states[step];
        let unit = (0..position.units.len()).find(|&u| s.on[u][*tile].value(values));
        unit.map_or("?".to_string(), |u| position.units[u].name.clone())
    };
    match order {
        Order::End => "end the turn".into(),
        Order::Move(from, to) => format!("move {} {} to {}", who(from), at(from), at(to)),
        Order::Attack(from, to) => format!("attack with {} {} on {} {}", who(from), at(from), who(to), at(to)),
        Order::Play(id, tiles) => {
            format!("play {} {}", engine.context.definition(printed_id(*id)).name, tiles.iter().map(at).collect::<Vec<_>>().join(" then "))
        }
    }
}
