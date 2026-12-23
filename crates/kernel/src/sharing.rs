//! Cards that hand one unit's keywords to another: SILVER, Abhorrent Unbirth and Neurolink. As `sharing.ts`.

use crate::board::all_units;
use crate::keywords::*;
use crate::lifecycle::apply;
use crate::names::ModifierType as T;
use crate::queries::*;
use crate::resolver::R;
use crate::rules::EGG;
use crate::types::*;
use std::sync::Arc;

/// The most Grow or Backstab SILVER adds up to.
const MOST: i32 = 999;

/// In the order the original looks for them.
fn keywords() -> Vec<Spec> {
    let rebirth = ModifierSpec { summon: Some(EGG), ..ModifierSpec::new(T::ModifierRebirth) };
    vec![blast(), celerity(), flying(), forcefield(), frenzy(), provoke(), ranged(), Arc::new(rebirth), rush()]
}
fn makes(ty: T, by: i32) -> Spec {
    if ty == T::ModifierBackstab {
        return backstab(by);
    }
    let gives = vec![Arc::new(ModifierSpec::buff(Buffs::without_zeros(by, by)))];
    Arc::new(ModifierSpec { gives, ..ModifierSpec::new(T::ModifierGrow) })
}

/// Each working Grow or Backstab on a unit.
fn amounts_of(unit: &Card, ty: T) -> impl Iterator<Item = i32> {
    let is_grow = ty == T::ModifierGrow;
    let found = unit.modifiers.iter().filter(move |m| m.active && (m.ty == ty || (is_grow && m.ty == T::ModifierGrowPermanent)));
    found.map(move |m| if is_grow { m.gives.first().and_then(|given| given.buff_of(Stat::Atk)).unwrap_or(0) } else { m.backstab_bonus })
}

/// One of each keyword these units have, in the order it is found, then their Grow and their Backstab added up.
pub fn keywords_of(r: &R, units: &[Ix], with_airdrop: bool) -> Vec<Spec> {
    let mut found: Vec<Spec> = Vec::new();
    let mut wanted = keywords();
    if with_airdrop {
        wanted.push(airdrop());
    }
    for &unit in units {
        for keyword in &wanted {
            if has_kind(r.card(unit), keyword.ty) && !found.iter().any(|f| f.ty == keyword.ty) {
                found.push(keyword.clone());
            }
        }
    }
    for ty in [T::ModifierGrow, T::ModifierBackstab] {
        let amounts: Vec<i32> = units.iter().flat_map(|&unit| amounts_of(r.card(unit), ty)).collect();
        if !amounts.is_empty() {
            found.push(makes(ty, amounts.iter().sum()));
        }
    }
    found
}

/// Every minion of a tribe on a card's side gets the keywords any of them has.
pub fn share_keywords(r: &mut R, card: Ix, race: u32) {
    let mut units = all_units(r);
    units.retain(|&unit| r.owner(unit) == r.owner(card) && !r.is_general(unit) && belongs_to(r.ctx, r.card(unit), race));
    let total = |ty| units.iter().flat_map(|&unit| amounts_of(r.card(unit), ty)).fold(0, |sum, n| MOST.min(sum + n));
    let (backstabs, grows) = (total(T::ModifierBackstab), total(T::ModifierGrow));
    let mut shared = keywords();
    shared.push(airdrop());
    let is_there: Vec<bool> = shared.iter().map(|keyword| units.iter().any(|&unit| has_kind(r.card(unit), keyword.ty))).collect();
    let give = |r: &mut R, unit: Ix, places: std::ops::Range<usize>| {
        for i in places {
            if is_there[i] && !has_kind(r.card(unit), shared[i].ty) {
                apply(r, unit, shared[i].clone());
            }
        }
    };
    let add_up = |r: &mut R, unit: Ix, ty: T, to: i32| {
        let missing = to - amounts_of(r.card(unit), ty).sum::<i32>();
        if missing > 0 {
            apply(r, unit, makes(ty, missing));
        }
    };
    for &unit in &units {
        add_up(r, unit, T::ModifierBackstab, backstabs);
        give(r, unit, 0..5); // as far as Frenzy
        add_up(r, unit, T::ModifierGrow, grows);
        give(r, unit, 5..shared.len());
    }
}
