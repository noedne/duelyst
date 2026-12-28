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
#[derive(Default)]
pub struct Coverage(pub BTreeMap<String, Count>);

/// Nothing is left to choose without these, so all that the card changes counts as theirs.
const GOES: [&str; 2] = ["play: GeneralGoes", "play: SourceGoes"];

fn name_of(does: &dyn std::fmt::Debug) -> String {
    format!("play: {}", format!("{does:?}").split(['(', ' ']).next().unwrap_or_default())
}

/// Each ability in a position, with the position without it.
fn without(position: &Position) -> Vec<(String, Position)> {
    let mut all: BTreeMap<String, Position> = BTreeMap::new();
    macro_rules! traits {
        ($($name:ident)*) => {$(
            if position.units.iter().any(|unit| unit.traits.$name != Traits::default().$name) {
                let mut other = position.clone();
                for unit in other.units.iter_mut().filter(|unit| unit.traits.$name != Traits::default().$name) {
                    unit.traits.$name = Traits::default().$name;
                    match stringify!($name) {
                        "rush" if unit.arrives != Arrives::Already => (unit.moved, unit.attacked) = (true, true),
                        "celerity" => unit.again = false,
                        "forges_once" => unit.fresh = false,
                        _ => {}
                    }
                }
                all.insert(stringify!($name).into(), other);
            }
        )*};
    }
    traits!(provoke ranged frenzy blast flying bonded unafraid trample joined backstab double_to_minions zeal by_attacking
        by_deaths by_summons mourns forges forges_once rush celerity deadly scholar curse leaves);
    macro_rules! artifacts {
        ($($name:ident)*) => {$(
            if position.worn.iter().any(|worn| worn.gives.$name != Artifact::default().$name) {
                let mut other = position.clone();
                other.worn.iter_mut().for_each(|worn| worn.gives.$name = Artifact::default().$name);
                all.insert(format!("artifact: {}", stringify!($name)), other);
            }
        )*};
    }
    artifacts!(atk backstab backed leads banner safe);
    if !position.creep.is_empty() {
        all.insert("creep".into(), Position { creep: Vec::new(), ..position.clone() });
    }
    if !position.mana_tiles.is_empty() {
        all.insert("mana tiles".into(), Position { mana_tiles: Vec::new(), ..position.clone() });
    }
    let mut change = |name: String, kind: usize, change: &dyn Fn(&mut Rule)| {
        let other = all.entry(name).or_insert_with(|| position.clone());
        change(Rc::make_mut(&mut other.kinds[kind].rule));
    };
    for (kind, copies) in position.kinds.iter().enumerate() {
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

/// Leaves out what only shows that a unit has an ability.
fn without_marks(results: &Results) -> Results {
    let mut results = results.clone();
    for outcome in results.values_mut().flatten() {
        if let Outcome::Goes(seen) = outcome {
            seen.units.iter_mut().for_each(|unit| unit.given = Default::default());
        }
    }
    results
}

impl Coverage {
    /// Looks at one position, given what comes of each order there.
    pub fn look(&mut self, position: &Position, results: &Results, ask: impl Fn(&Position) -> Result<Results, String>) {
        let unmarked = without_marks(results);
        for (name, other) in without(position) {
            let count = self.0.entry(name.clone()).or_default();
            count.there += 1;
            match ask(&other) {
                Err(_) => count.unknown += 1,
                // A card that gives an ability does something.
                Ok(other) if name.starts_with("play: ") => count.worked += usize::from(other != *results),
                Ok(other) => count.worked += usize::from(without_marks(&other) != unmarked),
            }
        }
        let before = Outcome::Goes(position.seen());
        for name in GOES {
            let has = |copies: &&Copies| copies.rule.does().any(|does| name_of(does) == name);
            let ids: Vec<u32> = position.kinds.iter().filter(has).map(|copies| copies.rule.id).collect();
            if !ids.is_empty() {
                let count = self.0.entry(name.into()).or_default();
                count.there += 1;
                let mut plays = results.iter().filter(|(order, _)| matches!(order, Order::Play(id, _) if ids.contains(id)));
                count.worked += usize::from(plays.any(|(_, outcomes)| outcomes.iter().any(|outcome| *outcome != before)));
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
