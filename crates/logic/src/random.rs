//! Random positions made of every card that the model accepts, to compare it with the engine. Puzzles only bring together
//! the cards that somebody thought of, and rules can be wrong for the rest.

use crate::cards::{Does, Gambit, Pick, Traits, rule_of, traits_of};
use crate::check::write_line;
use crate::compare::{Tally, along, random_lines, states_of};
use crate::coverage::Measure;
use crate::play::{Order, orders_by, results};
use crate::position::{Position, TILES, Tile, xy};
use duelyst_kernel::Engine;
use duelyst_kernel::queries::{creep_damage, stats_of};
use duelyst_kernel::rules::MANA_TILE_ID;
use duelyst_kernel::types::{Command, GameState, Kind, Player, Status};
use duelyst_solver::Puzzle;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// How many places of its random lines are looked at in one position. Another position shows more than a longer look.
const PLACES: usize = 5;

/// In the names of abilities that can do something when creep kills or hurts someone as the turn ends. The model knows no end with those
/// that always act then.
const AT_THE_END: [&str; 6] = ["Respawn", "consume", "Dying", "Death", "TakeDamage", "Heal"];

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
    /// On our side, on theirs and in our hand: cards that matter as the turn ends, by `AT_THE_END`, and those that have to do with creep.
    at_the_end: [ByAbility; 3],
    /// As printed.
    health: BTreeMap<u32, i64>,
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
                | Does::CopyToHand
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
fn tile_of(one: &Value) -> Option<Tile> {
    let part = |name: &str| one["at"][name].as_i64().map(|part| part as i32);
    let at = (part("x")?, part("y")?);
    (0..TILES).find(|&tile| xy(tile) == at)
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
        let by_id: BTreeMap<u32, &Value> = cards.iter().filter_map(|card| Some((id_of(card).ok()?, card))).collect();
        let creeps: Vec<String> = creep.iter().map(u32::to_string).collect();
        let at_the_end = by.each_ref().map(|by| {
            let is_named = |ability: &str, word: &str| ability.replace("Health", "").contains(word);
            let about =
                |word: &str| by.iter().filter(|(ability, _)| is_named(ability, word)).flat_map(|(_, all)| all.clone()).collect::<BTreeSet<u32>>();
            let mut alike: ByAbility = AT_THE_END.iter().map(|word| about(word).into_iter().collect()).collect();
            let all: BTreeSet<u32> = by.values().flatten().copied().collect();
            let is_of_creep = |id: &u32| {
                let text = by_id[id].to_string();
                creeps.iter().any(|creep| text.contains(creep))
            };
            alike.push(all.into_iter().filter(is_of_creep).collect());
            alike.retain(|alike| !alike.is_empty());
            alike
        });
        let health = by_id.iter().filter_map(|(&id, card)| Some((id, card["hp"].as_i64()?))).collect();
        let [ours, theirs, in_hand] = by.map(|by| by.into_values().collect());
        Ok(Accepted {
            artifacts,
            their_artifacts,
            steals,
            aims,
            silences,
            busy,
            generals,
            spells,
            ours,
            theirs,
            in_hand,
            creep,
            untracked,
            at_the_end,
            health,
            count,
        })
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

    /// Gives a unit on the board something that its card doesn't say.
    fn change(&self, random: &mut Random, unit: &mut Value) {
        let id = unit["id"].as_u64().expect("an id") as u32;
        if random.below(3) > 0 {
            let (atk, health) = (*random.one(&[-2, -1, 0, 1, 2]), *random.one(&[0, 0, 1, 2]));
            unit["buffs"] = json!({"atk": atk, "health": health});
        }
        // Some count their health, so it can only be less than printed.
        if let Some(&most) = self.health.get(&id).filter(|_| random.below(3) == 0) {
            unit["health"] = json!(1 + random.below(most.max(1) as usize));
        }
        match random.below(8) {
            0 => unit["provoke"] = json!(true),
            1 => unit["frenzy"] = json!(true),
            _ => {}
        }
    }

    /// A crowded corner or middle of the board, as a puzzle. One card can be wanted in it, wherever it is accepted.
    pub fn position(&self, random: &mut Random, wanted: Option<u32>) -> Value {
        let is_followed = random.below(4) > 0;
        self.position_of(random, wanted, is_followed)
    }
    /// The same, if need be without the cards after which the model stops following a line, unless one of them is wanted.
    pub fn position_of(&self, random: &mut Random, wanted: Option<u32>, is_followed: bool) -> Value {
        self.made(random, wanted, is_followed, false)
    }
    /// The same, with creep under enemies and more of the cards that matter as the turn ends.
    pub(crate) fn position_at_the_end(&self, random: &mut Random, wanted: Option<u32>) -> Value {
        self.made(random, wanted, true, true)
    }
    fn made(&self, random: &mut Random, wanted: Option<u32>, is_followed: bool, ends: bool) -> Value {
        let avoid = is_followed.then_some(&self.untracked);
        const AROUND: i32 = 2;
        let (x, y) = xy(random.below(TILES));
        let is_near = |&tile: &Tile| (xy(tile).0 - x).abs() <= AROUND && (xy(tile).1 - y).abs() <= AROUND;
        let mut near: Vec<Tile> = (0..TILES).filter(is_near).collect();
        let around = near.clone();
        // Creep hurts by how much of it there is, so health near that shows whether the damage is right.
        let wants_mana = wanted == Some(MANA_TILE_ID);
        let has_creep = !self.creep.is_empty() && (wanted.is_some_and(|id| self.creep.contains(&id)) || ends || random.below(4) == 0);
        let mut free = |random: &mut Random| near.swap_remove(random.below(near.len()));
        let can_be = [&self.ours, &self.theirs, &self.in_hand].map(|by| wanted.filter(|id| by.iter().flatten().any(|card| card == id)));
        let places: Vec<usize> = (0..can_be.len()).filter(|&place| can_be[place].is_some()).collect();
        let place = if places.is_empty() { None } else { Some(*random.one(&places)) };
        let their_artifact = wanted.filter(|id| self.their_artifacts.contains(id));
        let mut wanted = [0, 1, 2].map(|here| wanted.filter(|_| place == Some(here)));
        let mut card = |random: &mut Random, here: usize, by: &ByAbility| {
            if let Some(wanted) = wanted[here].take() {
                return wanted;
            }
            if ends && random.below(3) > 0 && !self.at_the_end[here].is_empty() {
                return random.card(&self.at_the_end[here], avoid);
            }
            random.card(by, avoid)
        };
        // The smallest corner has 9 tiles, for at most 3 + 4 units and the Generals.
        let mut board = Vec::new();
        // The model knows the end of few turns with many cards, so there are fewer then.
        let [most_ours, most_theirs, least_held, most_more] = if ends { [2, 2, 1, 2] } else { [3, 4, 2, 3] };
        for _ in 0..1 + random.below(most_ours) {
            board.push(unit(card(random, 0, &self.ours), 1, free(random)));
        }
        for _ in 0..1 + random.below(most_theirs) {
            board.push(unit(card(random, 1, &self.theirs), 2, free(random)));
        }
        // As in puzzles: other stats than printed, hurt, or with a keyword more.
        if random.below(4) == 0 {
            for one in &mut board {
                self.change(random, one);
            }
        }
        // For what comes of creep as the turn ends.
        let stands: Vec<Tile> = board.iter().filter(|one| one["player"] == 2).filter_map(tile_of).collect();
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
            if ends {
                tiles.extend(stands.iter().filter(|_| random.below(2) == 0));
            }
            // The enemy's is only there to be aimed at.
            board.extend(tiles.into_iter().map(|tile| unit(*random.one(&self.creep), if random.below(6) == 0 { 2 } else { 1 }, tile)));
        }
        let mut hand: Vec<u32> = (0..least_held + random.below(most_more)).map(|_| card(random, 2, &self.in_hand)).collect();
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
    const ENDS: u64 = 4;
    if seed.is_multiple_of(ENDS) && measure == Measure::Nothing && !accepted.creep.is_empty() {
        let mut random = Random::new(seed);
        if let Some(outcome) = compare_edge(engine, accepted, wanted, &mut random) {
            return outcome;
        }
    }
    compare_puzzle(engine, accepted.position(&mut Random::new(seed), wanted), seed, measure)
}
/// All that the model says of the end of a turn is whether the enemy General dies then, so a mistake shows only where its health is on the
/// edge. The engine looks for a line after which more than plain damage by creep happens to a General as the turn ends. Then the health
/// is set so that the General just dies of that, or just doesn't.
fn compare_edge(engine: &Engine, accepted: &Accepted, wanted: Option<u32>, random: &mut Random) -> Option<Outcome> {
    const TRIES: usize = 60;
    const MUCH: i64 = 60;
    /// So that healing does as much at any health.
    const MOST: i64 = 200;
    /// One of so many with plain damage is compared too.
    const PLAIN: usize = 50;
    for _ in 0..TRIES {
        let mut puzzle = accepted.position_at_the_end(random, wanted);
        let health = |puzzle: &mut Value, player: usize, health: i64| {
            let general = &mut puzzle["position"]["players"][player];
            (general["health"], general["maxHealth"]) = (json!(health), json!(MOST));
        };
        for player in [0, 1] {
            health(&mut puzzle, player, MUCH);
        }
        let Ok(start) = puzzle_start(engine, &puzzle) else { continue };
        if !Position::read(engine, &start).is_ok_and(|position| position.knows_end) {
            continue;
        }
        let Some((line, states)) = line_to_the_end(engine, random, start) else { continue };
        let last = states.last().expect("a start");
        let ended = results(engine, last, &Command::EndTurn);
        let [ended] = &ended[..] else { continue };
        let left = |state: &GameState, player: Player| i64::from(stats_of(&engine.context, state.general(player)).hp);
        let (me, enemy) = (last.current, 1 - last.current);
        let lost = [me, enemy].map(|player| left(last, player) - left(ended, player));
        let plain = plain_damage(last, enemy);
        if lost == [0, plain] && random.below(PLAIN) > 0 {
            continue;
        }
        // Creep can kill it before it is healed, so that is an edge too.
        let edges: Vec<i64> = [lost[1], plain].into_iter().filter(|&edge| edge > 0).collect();
        if edges.is_empty() && lost[0] <= 0 {
            continue;
        }
        // What is left of each as the turn ends. What the line itself does to them stays the same.
        let mut wanted = [None, None];
        if !edges.is_empty() {
            wanted[1] = Some(*random.one(&edges) + random.below(2) as i64);
        }
        if lost[0] > 0 && (edges.is_empty() || random.below(2) == 0) {
            wanted[0] = Some(lost[0] + random.below(2) as i64);
        }
        for (player, wanted) in wanted.iter().enumerate() {
            if let Some(wanted) = wanted {
                health(&mut puzzle, player, (MUCH - left(last, [me, enemy][player]) + wanted).max(1));
            }
        }
        let Ok(start) = puzzle_start(engine, &puzzle) else { continue };
        let Some(states) = states_of(engine, start, &line) else { continue };
        // Something can depend on the health itself.
        let last = states.last().expect("a start");
        if [me, enemy].iter().zip(wanted).any(|(&player, wanted)| wanted.is_some_and(|wanted| left(last, player) != wanted)) {
            continue;
        }
        return Some(match along(engine, &line, &states, true) {
            Ok(None) => Outcome::Same(Tally { positions: states.len(), ends: 1, ..Tally::default() }),
            // Random lines would hardly find that again.
            Ok(Some(why)) => {
                let line = write_line(engine, &line, &states).map_or(String::new(), |line| format!("for logic compare: --line=\"{line}\"\n"));
                Outcome::Different(puzzle, line + &why)
            }
            Err(why) => Outcome::Refused(why),
        });
    }
    None
}
/// What our creep under a General does to it.
fn plain_damage(state: &GameState, enemy: Player) -> i64 {
    let at = state.general(enemy).at;
    let under = state.board_cards().filter(|(_, card)| card.kind == Kind::Tile && card.at == at && card.owner == Some(1 - enemy));
    under.map(|(_, card)| i64::from(creep_damage(state, card))).sum()
}
/// Up to three orders without chance, as often a card as an attack or a move.
fn line_to_the_end(engine: &Engine, random: &mut Random, start: GameState) -> Option<(Vec<Order>, Vec<GameState>)> {
    let (mut line, mut states) = (Vec::new(), vec![start]);
    for _ in 0..random.below(4) {
        let state = states.last().expect("a start");
        let kind = |command: &Command| match command {
            Command::Play { .. } | Command::Spell { .. } => 0,
            Command::Attack { .. } => 1,
            Command::Move { .. } => 2,
            _ => 3,
        };
        let wanted = random.below(3);
        let found: Vec<Command> = engine.legal_commands(state).into_iter().filter(|command| kind(command) == wanted).collect();
        if found.is_empty() {
            continue;
        }
        let found = orders_by(engine, state, vec![random.one(&found).clone()], false).ok()?;
        let sure: Vec<(Order, GameState)> =
            found.into_iter().filter_map(|(order, states)| <[_; 1]>::try_from(states).ok().map(|[one]| (order, one))).collect();
        if sure.is_empty() {
            continue;
        }
        let (order, next) = random.one(&sure).clone();
        if next.status == Status::Over {
            return None;
        }
        line.push(order);
        states.push(next);
    }
    Some((line, states))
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
