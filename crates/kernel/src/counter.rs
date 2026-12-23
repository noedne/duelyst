//! Counts the original shows on a card, such as how much shadow creep a player has. States are compared, so ours has
//! them too.

use crate::behaviour::{Behaviour, S, Works};
use crate::lifecycle::{apply_from, remove_given_to_self};
use crate::names::ModifierType as T;
use crate::resolver::{M, R};
use crate::types::*;

/// Shows a number on a card, as a label that is replaced whenever it changes.
pub fn counter(label: T, count: impl Fn(&R, Ix) -> i32 + S) -> Behaviour {
    let recount = move |r: &mut R, card: Ix, m: &M| show_count(r, card, m, label, &count);
    Behaviour::new().active_in(Works::Everywhere).lasting(true).limit(1).recount(recount)
}

pub fn show_count(r: &mut R, card: Ix, m: &M, label: T, count: &impl Fn(&R, Ix) -> i32) {
    if !r.modifier(card, m.index).active {
        return;
    }
    let now = count(r, card);
    let before = r.modifier(card, m.index).counted();
    if before != Some(now) {
        r.modifier_mut(card, m.index).rare_mut().counted = Some(now);
    }
    if now != before.unwrap_or(0) {
        remove_given_to_self(r, m);
        apply_from(r, card, ModifierSpec::new(label), m);
    }
}
