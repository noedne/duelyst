//! What a comparison has really tested: an ability took effect in a position if the model says something else of it
//! without that ability. A comparison finds no mistakes in what never happens.

use crate::cards::*;
use crate::play::*;
use crate::position::*;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub type Results = BTreeMap<Order, Vec<Outcome>>;

/// In how many positions an ability was there, and in how many it took effect.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Count {
    pub there: usize,
    pub worked: usize,
    /// The model couldn't say what happens without it.
    pub unknown: usize,
}
/// What to look at in a comparison. All but nothing takes several times as long.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Measure {
    Nothing,
    All,
    /// Only what this card has.
    Card(u32),
    /// Only creep and mana tiles: a position doesn't say which card a tile is.
    Tiles,
}
impl Measure {
    fn is_card(self, id: u32) -> bool {
        self == Measure::All || self == Measure::Card(id)
    }
    fn is_tiles(self) -> bool {
        matches!(self, Measure::All | Measure::Tiles)
    }
}
#[derive(Default)]
pub struct Coverage(pub BTreeMap<String, Count>);

const CREEP: &str = "creep";
const MANA_TILES: &str = "mana tiles";
const PLAY: &str = "play: ";
/// Nothing is left to choose without these, so they count if somebody goes.
const GOES: [&str; 2] = ["play: GeneralGoes", "play: SourceGoes"];

fn name_of(does: &dyn std::fmt::Debug) -> String {
    format!("{PLAY}{}", format!("{does:?}").split(['(', ' ']).next().unwrap_or_default())
}

/// Each ability in a position, with the position without it.
fn without(position: &Position, what: Measure) -> Vec<(String, Position)> {
    let is_it = |id: u32| what.is_card(id);
    let is_its = |worn: &Worn| worn.id.map_or(what == Measure::All, is_it);
    let mut all: BTreeMap<String, Position> = BTreeMap::new();
    macro_rules! traits {
        ($($name:ident)*) => {$(
            if position.units.iter().any(|unit| is_it(unit.id) && unit.traits.$name != Traits::default().$name) {
                let mut other = position.clone();
                for unit in other.units.iter_mut().filter(|unit| is_it(unit.id) && unit.traits.$name != Traits::default().$name) {
                    unit.traits.$name = Traits::default().$name;
                    match stringify!($name) {
                        "rush" if unit.arrives != Arrives::Already => (unit.moved, unit.attacked) = (true, true),
                        "celerity" | "infiltrates_twice" => unit.again = false,
                        "forges_times" => unit.fresh = 0,
                        _ => {}
                    }
                }
                if stringify!($name) == "equips" {
                    let Position { units, theirs, .. } = &mut other;
                    theirs.iter_mut().filter(|worn| worn.left_by.is_some_and(|u| units[u].traits.equips.is_none())).for_each(|worn| worn.left_by = None);
                }
                all.insert(stringify!($name).into(), other);
            }
        )*};
    }
    traits!(company tends spite jealous stings by_wounds by_hits rages still slow aims hides pierces drains provoke ranged frenzy blast flying bonded unafraid immune trample joined backstab double_to_minions zeal by_attacking
        by_deaths growth by_summons by_spells by_their_spells leeches hushes lures thrift discount infiltrates infiltrates_twice returns mourns forges forges_times tutors rush celerity deadly scholar curse wills sirens laments burns teleports rallies moons baffles emboldens doubles harmless leaves fells shades leaves_unit equips by_heals blessed aloof closed warded cheapens spurs parts wall chills stunned);
    macro_rules! artifacts {
        ($($name:ident)*) => {$(
            if position.worn.iter().chain(&position.theirs).any(|worn| is_its(worn) && worn.gives.$name != Artifact::default().$name) {
                let mut other = position.clone();
                other.worn.iter_mut().chain(&mut other.theirs).filter(|worn| is_its(worn)).for_each(|worn| worn.gives.$name = Artifact::default().$name);
                all.insert(format!("artifact: {}", stringify!($name)), other);
            }
        )*};
    }
    artifacts!(atk backstab backed leads banner blast heals reaps spawns weakens freezes absorbs safe);
    if !position.creep.is_empty() && what.is_tiles() {
        all.insert(CREEP.into(), Position { creep: Vec::new(), ..position.clone() });
    }
    if !position.mana_tiles.is_empty() && what.is_tiles() {
        all.insert(MANA_TILES.into(), Position { mana_tiles: Vec::new(), ..position.clone() });
    }
    let mut change = |name: String, kind: usize, change: &dyn Fn(&mut Rule)| {
        let other = all.entry(name).or_insert_with(|| position.clone());
        change(Rc::make_mut(&mut other.kinds[kind].rule));
    };
    for (kind, copies) in position.kinds.iter().enumerate().filter(|(_, copies)| is_it(copies.rule.id)) {
        let names: BTreeSet<String> = copies.rule.does().map(|does| name_of(does)).collect();
        for name in names.into_iter().filter(|name| !GOES.contains(&name.as_str())) {
            change(name.clone(), kind, &|rule| rule.stages.iter_mut().for_each(|stage| stage.does.retain(|does| name_of(does) != name)));
        }
        if let Some(gambit) = copies.rule.gambit {
            change(name_of(&gambit), kind, &|rule| rule.gambit = None);
        }
        if copies.rule.airdrop {
            change("airdrop".into(), kind, &|rule| rule.airdrop = false);
        }
    }
    all.into_iter().collect()
}

/// The abilities in a position.
pub fn abilities_of(position: &Position, what: Measure) -> BTreeSet<String> {
    let goes = position.kinds.iter().filter(|copies| what.is_card(copies.rule.id)).flat_map(|copies| copies.rule.does().map(|does| name_of(does)));
    let goes = goes.filter(|name| GOES.contains(&name.as_str()));
    without(position, what).into_iter().map(|(name, _)| name).chain(goes).collect()
}

/// Leaves out what only shows that an ability is there.
fn without_marks(results: &Results, name: &str) -> Results {
    let mut results = results.clone();
    for outcome in results.values_mut().flatten() {
        if let Outcome::Goes(seen) = outcome {
            match name {
                CREEP => seen.creep.clear(),
                MANA_TILES => seen.tiles.clear(),
                // A card that gives an ability does something, and so does a unit that stuns.
                _ if name.starts_with(PLAY) || name == "chills" => {}
                _ => seen.units.iter_mut().for_each(|unit| unit.given = Default::default()),
            }
        }
    }
    results
}

/// Whether a unit that was there is somewhere else now.
fn someone_goes(before: &Seen, after: &Outcome) -> bool {
    let Outcome::Goes(after) = after else { return false };
    let alike = |a: &SeenUnit, b: &SeenUnit| (a.id, a.mine) == (b.id, b.mine);
    let count = |seen: &Seen, one: &SeenUnit| seen.units.iter().filter(|unit| alike(unit, one)).count();
    let is_gone = |one: &&SeenUnit| !after.units.iter().any(|unit| unit.at == one.at && alike(unit, one));
    before.units.iter().filter(is_gone).any(|one| count(after, one) >= count(before, one))
}

impl Coverage {
    /// Looks at one position, given what comes of each order there that could be compared with the engine.
    pub fn look(&mut self, position: &Position, what: Measure, results: &Results, ask: impl Fn(&Position) -> Result<Results, String>) {
        for (name, other) in without(position, what) {
            let count = self.0.entry(name.clone()).or_default();
            count.there += 1;
            match ask(&other) {
                Err(_) => count.unknown += 1,
                Ok(other) => count.worked += usize::from(without_marks(&other, &name) != without_marks(results, &name)),
            }
        }
        let before = position.seen();
        for name in GOES {
            let has = |copies: &&Copies| what.is_card(copies.rule.id) && copies.rule.does().any(|does| name_of(does) == name);
            let ids: Vec<u32> = position.kinds.iter().filter(has).map(|copies| copies.rule.id).collect();
            if !ids.is_empty() {
                let count = self.0.entry(name.into()).or_default();
                count.there += 1;
                let mut plays = results.iter().filter(|(order, _)| matches!(order, Order::Play(id, _) if ids.contains(id)));
                count.worked += usize::from(plays.any(|(_, outcomes)| outcomes.iter().any(|outcome| someone_goes(&before, outcome))));
            }
        }
    }

    pub fn add(&mut self, other: Coverage) {
        for (name, more) in other.0 {
            let count = self.0.entry(name).or_default();
            count.there += more.there;
            count.worked += more.worked;
            count.unknown += more.unknown;
        }
    }

    /// What took effect least comes first.
    pub fn print(&self) {
        let mut all: Vec<_> = self.0.iter().collect();
        all.sort_by_key(|(_, count)| count.worked);
        println!("took effect / was there, in positions:");
        for (name, Count { there, worked, unknown }) in all {
            let unknown = if *unknown > 0 { format!(", unknown {unknown}") } else { String::new() };
            println!("{worked:>8} / {there:<8} {name}{unknown}");
        }
    }
}
