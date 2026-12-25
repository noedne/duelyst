//! The *what* of abilities: things they do to units and players, and ways to find those. As `what.ts`.

use crate::behaviour::{Keyword, S, covered_by, of};
use crate::board::{create_card, unit_still_at, units_on_board};
use crate::lifecycle::{apply, apply_from, copies_list, list_mut, specs_in};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, act};
use crate::spawning::summon_beside;
use crate::types::*;
use std::sync::Arc;

/// For a *what* that doesn't care which action set it off.
pub fn t(run: impl Fn(&mut R, Ix, &M) + S) -> impl Fn(&mut R, Ix, &M, Act) + S {
    move |r, card, m, _| run(r, card, m)
}

impl R<'_> {
    pub fn my_general(&self, card: Ix) -> Ix {
        self.state.general_of(self.player_of(card))
    }
    pub fn enemy_general(&self, card: Ix) -> Ix {
        self.state.general_of(opponent_of(self.owner(card)))
    }
    /// Another card, for the same player.
    pub fn is_friend(&self, card: Ix, other: Ix) -> bool {
        self.owner(card) == self.owner(other)
    }

    pub fn damage(&mut self, card: Ix, target: Ix, amount: i32) {
        self.submit(act(A::DamageAction).by(self.owner(card)).from(card).on(target).amount(amount));
    }
    pub fn heal(&mut self, card: Ix, target: Ix, amount: i32) {
        self.submit(act(A::HealAction).by(self.owner(card)).on(target).amount(amount));
    }
    pub fn draw(&mut self, player: impl Into<Option<Player>>) {
        self.submit(act(A::DrawCardAction).by(player));
    }
    pub fn give(&mut self, unit: Ix, specs: &[Spec]) {
        for spec in specs {
            apply(self, unit, spec.clone());
        }
    }
    pub fn give_buff(&mut self, unit: Ix, stats: &[(Stat, i32)]) {
        apply(self, unit, ModifierSpec::buff(Buffs::of(stats)));
    }
    pub fn damage_random_enemy(&mut self, card: Ix, amount: i32, generals: bool) {
        let hit = act(A::RandomDamageAction).by(self.owner(card)).from(card).amount(amount);
        self.submit(if generals { hit.option(Opt::Generals) } else { hit });
    }
    pub fn put_in_hand(&mut self, card: Ix, id: u32) {
        self.submit(act(A::PutCardInHandAction).by(self.owner(card)).summon(id));
    }
    pub fn return_to_hand(&mut self, card: Ix) {
        self.submit(act(A::RemoveAction).by(self.owner(card)).on(card));
        self.put_in_hand(card, self.card(card).id);
    }
    /// The original heals its own card as whoever's turn it is, which can be the opponent.
    pub fn heal_self(&mut self, card: Ix, amount: i32) {
        self.submit(act(A::HealAction).on(card).amount(amount));
    }
}

/// Units on the eight tiles around a card.
pub fn units_around(r: &R, card: Ix) -> Vec<Ix> {
    let here = r.at(card);
    r.ctx.all_tiles().filter(|&tile| is_adjacent(here, tile)).filter_map(|tile| unit_still_at(r, tile)).collect()
}
pub fn friends_around(r: &R, card: Ix) -> Vec<Ix> {
    units_around(r, card).into_iter().filter(|&unit| r.is_friend(card, unit)).collect()
}
pub fn enemies_around(r: &R, card: Ix) -> Vec<Ix> {
    units_around(r, card).into_iter().filter(|&unit| !r.is_friend(card, unit)).collect()
}
/// Your minions within reach, itself only if asked for and not about to leave. Unlike an aura, this misses what can't be targeted.
/// The original leaves out the card's own tile, so once it has died the unit that took its place is left out too.
pub fn my_minions_near(r: &R, card: Ix, m: &ModifierSpec) -> Vec<Ix> {
    let near = Aura { to: Side::Ally, radius: m.radius.unwrap_or(1), itself: m.with_self, ..Aura::default() };
    let mut units = covered_by(r, card, &near);
    let here = r.at(card);
    units.retain(|&unit| {
        let is_there = if unit == card { unit_still_at(r, here) == Some(card) } else { m.with_self || r.at(unit) != here };
        !is_hidden(r.card(unit)) && is_there
    });
    units
}
pub fn enemy_units(r: &R, card: Ix) -> Vec<Ix> {
    units_on_board(r).into_iter().filter(|&unit| !r.is_friend(card, unit)).collect()
}
/// Those in a list of units played or summoned that its owner did, other than itself. The tribe is as it is now.
pub fn of_its_tribe(r: &R, card: Ix, m: &ModifierSpec, list: &[By]) -> Vec<Ix> {
    let (owner, race) = (r.owner(card), m.race.expect("a tribe"));
    let mine = list.iter().filter(|by| Some(by.player) == owner && by.card != card);
    mine.map(|by| by.card).filter(|&other| belongs_to(r.ctx, r.card(other), race)).collect()
}
/// The list a copy made of this ability shares, by number.
pub fn list_for_copies(r: &mut R, m: &M) -> u32 {
    let from = r.modifier(m.on, m.index).list_from();
    if from.is_none() {
        copies_list(r, m);
    }
    from.unwrap_or(m.index)
}
/// An egg from an ability that lays them. All its eggs share one list of labels for what hatches, as copies of
/// one egg do, because the original gives them all the card data the ability holds.
pub fn egg_from(r: &mut R, m: &M) -> Spec {
    let list = Some(list_for_copies(r, m));
    Arc::new(ModifierSpec { summon: m.summon, copy_of: Some(CopyOf { list, ..CopyOf::default() }), ..ModifierSpec::new(T::ModifierEgg) })
}
/// An egg with a unit in it.
pub fn egg_of(summon: u32, summon_with: Vec<Spec>) -> Spec {
    Arc::new(ModifierSpec { summon: Some(summon), summon_with, ..ModifierSpec::new(T::ModifierEgg) })
}
pub fn d2_egg_of(summon: u32, summon_with: Vec<Spec>) -> Spec {
    Arc::new(ModifierSpec { summon: Some(summon), summon_with, ..ModifierSpec::new(T::ModifierD2Egg) })
}
/// How tired a unit is, for one that takes its place.
pub fn as_tired_as(unit: &Card) -> Spec {
    let exhaustion = Exhaustion { exhausted: unit.exhausted, moves_made: unit.moves_made, attacks_made: unit.attacks_made };
    Arc::new(ModifierSpec { exhaustion: Some(exhaustion), ..ModifierSpec::new(T::ModifierTransformed) })
}
/// The card an ability names takes a unit's place. Like Eternity Painter, the ability adds how tired each unit was
/// to that one card, so later ones get the whole list, and are as tired as the first was.
pub fn take_place_of(r: &mut R, card: Ix, m: &M, unit: Ix) {
    let player = r.player_of(card);
    r.submit(act(A::RemoveAction).by(player).on(unit));
    let label = as_tired_as(r.card(unit));
    let labels = copies_list(r, m);
    labels.push(Listed::Spec(label.clone()));
    let labels = specs_in(labels);
    for other in r.hatching.get(&m.index).cloned().unwrap_or_default() {
        if !r.card(other).played {
            r.card_mut(other).unattached.push(label.clone());
        }
    }
    let target = create_card(r, m.summons(), player, labels);
    r.hatching.entry(m.index).or_default().push(target);
    r.submit(act(A::PlayCardAsTransformAction).by(player).to(r.at(unit)).on(target));
}
/// Its owner's other units, generals too, in the order they arrived.
pub fn friends_of(r: &R, card: Ix) -> Vec<Ix> {
    units_on_board(r).into_iter().filter(|&unit| unit != card && r.is_friend(card, unit)).collect()
}

/// Gives its own card something for as long as this ability lasts.
pub fn buff_self(r: &mut R, card: Ix, m: &M) {
    for spec in &m.gives {
        apply_from(r, card, spec.clone(), m);
    }
}
pub fn buff_my_minions_near(r: &mut R, card: Ix, m: &M) {
    for unit in my_minions_near(r, card, m) {
        r.give(unit, &m.gives);
    }
}
pub fn damage_my_general(r: &mut R, card: Ix, m: &M) {
    r.damage(card, r.my_general(card), m.amt());
}
pub fn damage_enemy_general(r: &mut R, card: Ix, m: &M) {
    r.damage(card, r.enemy_general(card), m.amt());
}
pub fn heal_my_general(r: &mut R, card: Ix, m: &M) {
    r.heal(card, r.my_general(card), m.amt());
}
pub fn draw_for_me(r: &mut R, card: Ix, m: &M) {
    for _ in 0..m.count.unwrap_or(1) {
        r.draw(r.owner(card));
    }
}
pub fn summon_next(r: &mut R, card: Ix, m: &M) {
    summon_beside(r, card, m, true);
}
pub fn play_next(r: &mut R, card: Ix, m: &M) {
    summon_beside(r, card, m, false);
}

pub fn affected(r: &R, card: Ix, m: &ModifierSpec) -> Vec<Ix> {
    m.affects.iter().map(|&who| if who == Who::Me { r.my_general(card) } else { r.enemy_general(card) }).collect()
}

/// One it hasn't had yet, out of those it can gain. Duelyst II's also passes over any that it has from elsewhere.
pub fn gain_ability(r: &mut R, card: Ix, m: &M) {
    let left = list_mut(r, m).clone();
    let is_new = |one: &Listed| !m.duelyst2 || !matches!(one, Listed::Spec(spec) if carries(r.card(card), spec.ty));
    let places: Vec<usize> = left.iter().enumerate().filter(|(_, one)| is_new(one)).map(|(i, _)| i).collect();
    if !places.is_empty() {
        let place = places[r.random_int(places.len())];
        if let Listed::Spec(spec) = list_mut(r, m).remove(place) {
            apply(r, card, spec);
        }
    }
}
pub fn is_dying_wish(m: &ModifierSpec) -> bool {
    of(m.ty).keyword == Some(Keyword::DyingWish)
}
pub fn is_opening_gambit(m: &ModifierSpec) -> bool {
    of(m.ty).keyword == Some(Keyword::OpeningGambit)
}
