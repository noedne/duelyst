//! Random positions made of every card that the model accepts, to compare it with the engine. Puzzles only bring together
//! the cards that somebody thought of, and rules can be wrong for the rest.

use crate::cards::{Does, Gambit, Pick, Traits, rule_of, traits_of};
use crate::compare::{Tally, random_lines};
use crate::coverage::Measure;
use crate::position::{Position, TILES, Tile, xy};
use duelyst_kernel::Engine;
use duelyst_kernel::rules::MANA_TILE_ID;
use duelyst_kernel::types::{GameState, Kind};
use duelyst_solver::Puzzle;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// How many places of its random lines are looked at in one position. Another position shows more than a longer look.
const PLACES: usize = 5;

/// Cards by what they do, so that a rare ability comes as often as a common one.
type ByAbility = Vec<Vec<u32>>;

/// The cards that the model accepts when they are alone.
pub struct Accepted {
    generals: Vec<(u32, u32)>,
    /// The Generals whose Bloodbound Spell is accepted too.
    spells: BTreeSet<u32>,
    ours: ByAbility,
    theirs: ByAbility,
    in_hand: ByAbility,
    /// Our Shadow Creep.
    creep: Vec<u32>,
    artifacts: Vec<u32>,
    /// Those that the enemy General can wear.
    their_artifacts: Vec<u32>,
    /// Cards that bring us what is in the enemy's hand.
    steals: Vec<u32>,
    /// The unit that a card can be played on, if there is only one.
    aims: BTreeMap<u32, u32>,
    /// Those that silence something.
    silences: Vec<u32>,
    /// Those that change how much can be done in a turn.
    busy: Vec<u32>,
    /// Those after which the model stops following a line. There would be little left to compare with many of them.
    untracked: BTreeSet<u32>,
    pub count: usize,
}

/// Whether a card changes how much can be done: it makes others cheaper, brings cards back, or lets units act again.
fn is_busy(engine: &Engine, id: u32) -> bool {
    let acts = |t: Traits| {
        t.forges
            || t.forges_times > 0
            || t.cheapens
            || t.flash
            || t.thrift
            || t.discount > 0
            || t.celerity
            || t.infiltrates_twice
            || t.spurs
            || t.returns.is_some()
    };
    let does = |does: &Does| {
        matches!(
            does,
            Does::Ready
                | Does::ReturnToHand
                | Does::Flash
                | Does::Thrift { .. }
                | Does::Discount(_)
                | Does::Exchange
                | Does::Convert
                | Does::Fetch(..)
                | Does::Transform(_)
                | Does::Take(_)
                | Does::StealHand
                | Does::Scholar
        )
    };
    let card = engine.context.definition(id);
    card.kind == Kind::Unit && traits_of(card).is_ok_and(acts)
        || rule_of(&engine.context, id).is_ok_and(|rule| rule.does().any(does) || rule.gambit == Some(Gambit::RetrieveSpell))
}

pub struct Random(u64);
impl Random {
    pub fn new(seed: u64) -> Random {
        Random(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % limit
    }
    fn one<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
    /// One of those, but none that is to be avoided.
    fn card(&mut self, of: &ByAbility, avoid: Option<&BTreeSet<u32>>) -> u32 {
        const TRIES: usize = 50;
        let mut card = 0;
        for _ in 0..TRIES {
            let alike = self.one(of);
            card = *self.one(alike);
            if avoid.is_none_or(|avoid| !avoid.contains(&card)) {
                break;
            }
        }
        card
    }
}

pub(crate) fn at(tile: Tile) -> Value {
    let (x, y) = xy(tile);
    json!({"x": x, "y": y})
}
fn unit(id: u32, player: u8, tile: Tile) -> Value {
    json!({"id": id, "player": player, "at": at(tile)})
}
fn general(id: u32, tile: Tile, health: i32) -> Value {
    json!({"general": id, "at": at(tile), "health": health, "maxHealth": 25, "mana": 9})
}
fn puzzle(players: [Value; 2], board: Vec<Value>) -> Value {
    json!({"name": "random", "position": {"players": players, "board": board}})
}
pub(crate) fn puzzle_start(engine: &Engine, puzzle: &Value) -> Result<GameState, String> {
    let puzzle: Puzzle = serde_json::from_value(puzzle.clone()).map_err(|why| why.to_string())?;
    engine.create_position(&puzzle.position, None)
}

/// Every "type" in what the card list says of a card.
fn abilities(card: &Value, found: &mut BTreeSet<String>) {
    match card {
        Value::Object(fields) => {
            found.extend(fields.get("type").and_then(Value::as_str).map(String::from));
            fields.values().for_each(|value| abilities(value, found));
        }
        Value::Array(values) => values.iter().for_each(|value| abilities(value, found)),
        _ => {}
    }
}

const MIDDLE: Tile = TILES / 2;
/// A position with nothing but the Generals and these cards.
fn alone(engine: &Engine, (us, them): (u32, u32), hand: &[u32], board: Vec<Value>, spell: bool) -> Result<Position, String> {
    let mut me = general(us, 0, 20);
    me["hand"] = json!(hand);
    me["spellReady"] = json!(spell);
    Position::read(engine, &puzzle_start(engine, &puzzle([me, general(them, TILES - 1, 20)], board))?)
}
/// A position with nothing but the Generals and an artifact on the enemy's.
fn worn_by_them(engine: &Engine, (us, them): (u32, u32), id: u32) -> Result<Position, String> {
    let mut enemy = general(them, TILES - 1, 20);
    enemy["artifacts"] = json!([{"id": id, "durability": 3}]);
    Position::read(engine, &puzzle_start(engine, &puzzle([general(us, 0, 20), enemy], Vec::new()))?)
}

impl Accepted {
    pub fn read(engine: &Engine, cards: &str) -> Result<Accepted, String> {
        let game: Value = serde_json::from_str(cards).map_err(|why| why.to_string())?;
        let cards = game["cards"].as_array().ok_or("no list of cards")?;
        let id_of = |card: &Value| card["id"].as_u64().map(|id| id as u32).ok_or("a card without an id");
        let accepts = |us: u32, them: u32, hand: &[u32], board: Vec<Value>, spell: bool| alone(engine, (us, them), hand, board, spell).is_ok();
        let mut untracked = BTreeSet::new();
        let mut all = Vec::new();
        for card in cards.iter().filter(|card| card["general"] == true) {
            all.push(id_of(card)?);
        }
        let pairs = all.iter().flat_map(|&us| all.iter().map(move |&them| (us, them)));
        let generals: Vec<(u32, u32)> = pairs.filter(|&(us, them)| us != them && accepts(us, them, &[], Vec::new(), false)).collect();
        let &(us, them) = generals.first().ok_or("no Generals that the model accepts")?;
        let spells = generals.iter().filter(|&&(us, them)| accepts(us, them, &[], Vec::new(), true)).map(|&(us, _)| us).collect();

        let mut by: [BTreeMap<String, Vec<u32>>; 3] = Default::default();
        let (mut count, mut creep) = (0, Vec::new());
        for card in cards.iter().filter(|card| card["general"] != true) {
            let id = id_of(card)?;
            if engine.context.definition(id).kind == Kind::Tile {
                if accepts(us, them, &[], vec![unit(id, 1, MIDDLE)], false) {
                    (count, creep) = (count + 1, [creep, vec![id]].concat());
                }
                continue;
            }
            let mut does = BTreeSet::new();
            abilities(card, &mut does);
            if does.is_empty() {
                does.insert(String::new());
            }
            let places = [(vec![], vec![unit(id, 1, MIDDLE)]), (vec![], vec![unit(id, 2, MIDDLE)]), (vec![id], vec![])];
            let there = places.map(|(hand, board)| alone(engine, (us, them), &hand, board, false));
            if there.iter().flatten().any(Position::loses_track) {
                untracked.insert(id);
            }
            let is = there.map(|position| position.is_ok());
            count += usize::from(is.contains(&true));
            for (by, _) in by.iter_mut().zip(is).filter(|(_, is)| *is) {
                does.iter().for_each(|ability| by.entry(ability.clone()).or_default().push(id));
            }
        }
        if by.iter().any(BTreeMap::is_empty) {
            return Err("no cards that the model accepts".into());
        }
        let silences = by[2].get("ModifierSilence").cloned().unwrap_or_default();
        let held: BTreeSet<u32> = by[2].values().flatten().copied().collect();
        let artifacts: Vec<u32> = held.into_iter().filter(|&id| engine.context.definition(id).kind == Kind::Artifact).collect();
        let aim = |id: u32| {
            let rule = rule_of(&engine.context, id).ok()?;
            rule.stages.iter().find_map(|stage| if let Pick::Unit { only: Some(only), .. } = stage.pick { Some((id, only)) } else { None })
        };
        let aims = by[2].values().flatten().filter_map(|&id| aim(id)).collect();
        // Some are only known on their side.
        let all = cards.iter().filter_map(|card| id_of(card).ok()).filter(|&id| engine.context.definition(id).kind == Kind::Artifact);
        let their_artifacts = all.filter(|&id| rule_of(&engine.context, id).is_ok() && worn_by_them(engine, (us, them), id).is_ok()).collect();
        let steals = by[2].get("").into_iter().flatten().copied();
        let steals = steals.filter(|&id| rule_of(&engine.context, id).is_ok_and(|rule| rule.does().any(|does| *does == Does::StealHand))).collect();
        let all: BTreeSet<u32> = by[0].values().chain(by[2].values()).flatten().copied().collect();
        let busy = all.into_iter().filter(|&id| is_busy(engine, id)).collect();
        let [ours, theirs, in_hand] = by.map(|by| by.into_values().collect());
        Ok(Accepted { artifacts, their_artifacts, steals, aims, silences, busy, generals, spells, ours, theirs, in_hand, creep, untracked, count })
    }

    /// A card by itself in each place where it can be, or why the model doesn't take it there.
    pub fn places_of(&self, engine: &Engine, id: u32) -> Vec<(&'static str, Result<Position, String>)> {
        let generals = self.generals[0];
        let kind = engine.context.definition(id).kind;
        let mut places = Vec::new();
        if kind != Kind::Tile {
            places.push(("in hand", alone(engine, generals, &[id], Vec::new(), false)));
        }
        if kind == Kind::Artifact {
            places.push(("worn by them", worn_by_them(engine, generals, id)));
        }
        if matches!(kind, Kind::Unit | Kind::Tile) {
            let there = if id == MANA_TILE_ID { json!({"id": id, "at": at(MIDDLE)}) } else { unit(id, 1, MIDDLE) };
            places.push((if id == MANA_TILE_ID { "on the board" } else { "on our side" }, alone(engine, generals, &[], vec![there], false)));
        }
        if kind == Kind::Unit || kind == Kind::Tile && id != MANA_TILE_ID {
            places.push(("on theirs", alone(engine, generals, &[], vec![unit(id, 2, MIDDLE)], false)));
        }
        places
    }

    /// One of the cards that change how much can be done in a turn, if there are any.
    pub(crate) fn busy_card(&self, random: &mut Random) -> Option<u32> {
        (!self.busy.is_empty()).then(|| *random.one(&self.busy))
    }

    /// Whether a card is one of them, in hand or on the board.
    pub fn has(&self, id: u32) -> bool {
        self.creep.contains(&id)
            || self.their_artifacts.contains(&id)
            || [&self.ours, &self.theirs, &self.in_hand].iter().any(|by| by.iter().flatten().any(|&card| card == id))
    }

    /// A crowded corner or middle of the board, as a puzzle. One card can be wanted in it, wherever it is accepted.
    pub fn position(&self, random: &mut Random, wanted: Option<u32>) -> Value {
        let is_followed = random.below(4) > 0;
        self.position_of(random, wanted, is_followed)
    }
    /// The same, if need be without the cards after which the model stops following a line, unless one of them is wanted.
    pub fn position_of(&self, random: &mut Random, wanted: Option<u32>, is_followed: bool) -> Value {
        let avoid = is_followed.then_some(&self.untracked);
        const AROUND: i32 = 2;
        let (x, y) = xy(random.below(TILES));
        let is_near = |&tile: &Tile| (xy(tile).0 - x).abs() <= AROUND && (xy(tile).1 - y).abs() <= AROUND;
        let mut near: Vec<Tile> = (0..TILES).filter(is_near).collect();
        let around = near.clone();
        // Creep hurts by how much of it there is, so health near that shows whether the damage is right.
        let wants_mana = wanted == Some(MANA_TILE_ID);
        let has_creep = !self.creep.is_empty() && (wanted.is_some_and(|id| self.creep.contains(&id)) || random.below(4) == 0);
        let mut free = |random: &mut Random| near.swap_remove(random.below(near.len()));
        let can_be = [&self.ours, &self.theirs, &self.in_hand].map(|by| wanted.filter(|id| by.iter().flatten().any(|card| card == id)));
        let places: Vec<usize> = (0..can_be.len()).filter(|&place| can_be[place].is_some()).collect();
        let place = if places.is_empty() { None } else { Some(*random.one(&places)) };
        let their_artifact = wanted.filter(|id| self.their_artifacts.contains(id));
        let mut wanted = [0, 1, 2].map(|here| wanted.filter(|_| place == Some(here)));
        let mut card = |random: &mut Random, here: usize, by: &ByAbility| wanted[here].take().unwrap_or_else(|| random.card(by, avoid));
        // The smallest corner has 9 tiles, for at most 3 + 4 units and the Generals.
        let mut board = Vec::new();
        for _ in 0..1 + random.below(3) {
            board.push(unit(card(random, 0, &self.ours), 1, free(random)));
        }
        for _ in 0..1 + random.below(4) {
            board.push(unit(card(random, 1, &self.theirs), 2, free(random)));
        }
        let &(us, them) = random.one(&self.generals);
        const HEALTH: [i32; 3] = [3, 8, 20];
        let mut me = general(us, free(random), *random.one(&HEALTH));
        let (home, health) = (free(random), if has_creep { 1 + random.below(5) as i32 } else { *random.one(&HEALTH) });
        let mut enemy = general(them, home, health);
        // Puzzles can give Generals another maximum than their cards do, and silence goes back to that.
        for general in [&mut me, &mut enemy] {
            let health = general["health"].as_i64().expect("health");
            general["maxHealth"] = json!(*random.one(&[25, health, 40]));
        }
        if has_creep {
            let mut tiles: BTreeSet<Tile> = (0..1 + random.below(4)).map(|_| *random.one(&around)).collect();
            if random.below(2) == 0 {
                tiles.insert(home);
            }
            // The enemy's is only there to be aimed at.
            board.extend(tiles.into_iter().map(|tile| unit(*random.one(&self.creep), if random.below(6) == 0 { 2 } else { 1 }, tile)));
        }
        let mut hand: Vec<u32> = (0..2 + random.below(3)).map(|_| card(random, 2, &self.in_hand)).collect();
        for &id in hand.iter().filter_map(|id| self.aims.get(id)) {
            near.retain(|&tile| board.iter().all(|one| one["at"] != at(tile)));
            if !near.is_empty() {
                board.push(unit(id, 1, near.swap_remove(random.below(near.len()))));
            }
        }
        let deck: Vec<u32> = (0..random.below(3)).map(|_| random.card(&self.in_hand, avoid)).collect();
        // Whoever is silenced or has worn an artifact for a while is rarely reached by the lines alone.
        if !self.silences.is_empty() && random.below(6) == 0 {
            hand.push(*random.one(&self.silences));
        }
        if !self.artifacts.is_empty() && random.below(5) == 0 {
            me["artifacts"] = json!([{"id": random.one(&self.artifacts), "durability": 1 + random.below(3)}]);
        }
        if !self.their_artifacts.is_empty() && random.below(if their_artifact.is_some() { 2 } else { 6 }) == 0 {
            let id = their_artifact.unwrap_or_else(|| *random.one(&self.their_artifacts));
            enemy["artifacts"] = json!([{"id": id, "durability": 1 + random.below(3)}]);
        }
        if random.below(4) == 0 || wants_mana {
            // With less mana than there can be, or the tiles would bring nothing. They aren't on creep.
            me["mana"] = json!(2 + random.below(7));
            near.retain(|&tile| board.iter().all(|one| one["at"] != at(tile)));
            for _ in 0..(1 + random.below(2)).min(near.len()) {
                board.push(json!({"id": MANA_TILE_ID, "at": at(near.swap_remove(random.below(near.len())))}));
            }
        }
        if random.below(8) == 0 {
            me["spellCost"] = json!(1 + random.below(2));
        }
        if hand.iter().chain(&deck).any(|id| self.steals.contains(id)) {
            let theirs: Vec<u32> = (0..random.below(4)).map(|_| random.card(&self.in_hand, avoid)).collect();
            enemy["hand"] = json!(theirs);
        }
        if random.below(3) == 0 {
            enemy["mechaz0rParts"] = json!(random.below(5));
        }
        (me["hand"], me["deck"]) = (json!(hand), json!(deck));
        me["spellReady"] = json!(self.spells.contains(&us) && random.below(2) == 0);
        puzzle([me, enemy], board)
    }
}

/// What came of one random position.
pub enum Outcome {
    Refused(String),
    Same(Tally),
    /// The position, as a puzzle that `logic compare` can read, and what is different.
    Different(Value, String),
}

/// The same seed gives the same position and the same lines.
pub fn compare_one(engine: &Engine, accepted: &Accepted, wanted: Option<u32>, seed: u64, measure: Measure) -> Outcome {
    compare_puzzle(engine, accepted.position(&mut Random::new(seed), wanted), seed, measure)
}
fn compare_puzzle(engine: &Engine, puzzle: Value, seed: u64, measure: Measure) -> Outcome {
    let start = match puzzle_start(engine, &puzzle) {
        Ok(start) => start,
        Err(why) => return Outcome::Different(puzzle, format!("the engine refuses the position: {why}")),
    };
    if let Err(why) = Position::read(engine, &start) {
        return Outcome::Refused(why);
    }
    match random_lines(engine, &start, seed, Duration::from_secs(60), PLACES, measure) {
        Ok(tally) if tally.wrong.is_empty() => Outcome::Same(tally),
        Ok(tally) => Outcome::Different(puzzle, tally.wrong.join("\n")),
        Err(why) => Outcome::Different(puzzle, why),
    }
}

/// A position with a difference, without the units and cards that it doesn't take. The lines are random, so a few are tried.
pub fn smaller(engine: &Engine, mut puzzle: Value, mut why: String) -> (Value, String) {
    const TRIES: u64 = 8;
    for part in ["/position/board", "/position/players/0/hand", "/position/players/0/deck", "/position/players/0/artifacts"] {
        let count = |puzzle: &Value| puzzle.pointer(part).and_then(Value::as_array).map_or(0, Vec::len);
        for place in (0..count(&puzzle)).rev() {
            let mut other = puzzle.clone();
            other.pointer_mut(part).and_then(Value::as_array_mut).expect("a list").remove(place);
            let found = (0..TRIES).find_map(|seed| match compare_puzzle(engine, other.clone(), seed, Measure::Nothing) {
                Outcome::Different(puzzle, why) => Some((puzzle, why)),
                _ => None,
            });
            if let Some(found) = found {
                (puzzle, why) = found;
            }
        }
    }
    (puzzle, why)
}
