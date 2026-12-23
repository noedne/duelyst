//! Intensify: cards that do more each time their owner has put one of them on the board. As `intensify.ts`.

use crate::behaviour::*;
use crate::board::create_card;
use crate::lifecycle::{apply, apply_from, remove_given_to_self};
use crate::names::{ActionType as A, ModifierType as T};
use crate::resolver::{M, R, act, plays};
use crate::spawning::{free_tiles_around, pick_some};
use crate::types::*;
use crate::what::{friends_around, units_around};

/// How often this card's owner has put one like it on the board, the one arriving now included.
fn times_played(r: &R, card: Ix, counts: impl Fn(A) -> bool) -> i32 {
    let me = r.card(card);
    r.state.put_on_board.iter().filter(|put| Some(put.player) == me.owner && counts(put.ty) && r.card(put.card).id == me.id).count() as i32
}
/// A spell counts only when it is cast. A minion counts however it arrives, even as something else's new shape.
pub fn times_cast(r: &R, spell: Ix) -> i32 {
    times_played(r, spell, |ty| matches!(ty, A::PlayCardFromHandAction | A::PlaySignatureCardAction | A::PlayCardAction))
}

/// Acts every time it starts working, not only when its card is played from a hand.
fn intensify(run: impl Fn(&mut R, Ix, &M, i32) + S) -> Behaviour {
    Behaviour::new().activated(move |r, card, m| run(r, card, m, times_played(r, card, plays)))
}
/// A buff this many times over.
fn give_times_over(r: &mut R, unit: Ix, m: &M, times: i32) {
    for spec in &m.gives {
        let buffs = Buffs(spec.buffs.unwrap_or_default().0.map(|by| by.map(|by| by * times)));
        apply(r, unit, ModifierSpec { buffs: Some(buffs), ..ModifierSpec::clone(spec) });
    }
}

fn show_level(r: &mut R, card: Ix, m: &M) {
    remove_given_to_self(r, m);
    let amount = r.modifier(card, m.index).counted();
    apply_from(r, card, ModifierSpec { amount, ..ModifierSpec::new(T::ModifierCounterIntensifyDescription) }, m);
}
fn set_level(r: &mut R, card: Ix, m: &M, level: i32) {
    r.modifier_mut(card, m.index).rare_mut().counted = Some(level);
}

pub fn fill(table: &mut Table) {
    // Shows what the card would do if played now. It looks up the past once, then adds to it. A cancelled choice
    // rebuilds the game, and it goes on from 0.
    let level = Behaviour::new().active_in(Works::In(&[Location::Hand, Location::Spell])).lasting(true).limit(1);
    let level = level.activated(|r, card, m| {
        set_level(r, card, m, 1 + times_played(r, card, plays));
        show_level(r, card, m);
    });
    let level = level.deactivated(|r, card, m| {
        set_level(r, card, m, 0);
        remove_given_to_self(r, m);
    });
    let level = level.after(|r, card, m, act| {
        let is_one = || r.is_mine(act, card) && r.card(r.hit(act)).id == r.card(card).id;
        if r.modifier(card, m.index).active && plays(r.action(act).ty) && is_one() {
            let before = r.modifier(card, m.index).counted().unwrap_or(0);
            set_level(r, card, m, before + 1);
            r.trigger(m, |r| show_level(r, card, m));
        }
    });
    table.set(T::ModifierCounterIntensify, level);
    table.set(T::ModifierCounterIntensifyDescription, Behaviour::new().active_in(Works::Everywhere).limit(1));

    table.set(T::ModifierIntensifyBuffSelf, intensify(give_times_over));
    let hit_general = |r: &mut R, card: Ix, m: &M, times: i32| r.damage(card, r.enemy_general(card), m.amt() * times);
    table.set(T::ModifierIntensifyDamageEnemyGeneral, intensify(hit_general));
    // Friends and generals too.
    let hit_nearby = |r: &mut R, card: Ix, m: &M, times: i32| {
        for target in units_around(r, card) {
            r.damage(card, target, m.amt() * times);
        }
    };
    table.set(T::ModifierIntensifyDamageNearby, intensify(hit_nearby));
    let buff_nearby = |r: &mut R, card: Ix, m: &M, times: i32| {
        let friends = friends_around(r, card).into_iter().filter(|&unit| !r.is_general(unit)).collect();
        for unit in pick_some(r, friends, 1) {
            give_times_over(r, unit, m, times);
        }
    };
    table.set(T::ModifierIntensifyTempBuffNearbyMinion, intensify(buff_nearby));
    let summon_nearby = |r: &mut R, card: Ix, m: &M, times: i32| {
        for to in pick_some(r, free_tiles_around(r, r.at(card)), times as usize) {
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).summon(m.summons()));
        }
    };
    table.set(T::ModifierIntensifySpawnEntitiesNearby, intensify(summon_nearby));
    // Legion: this many Crestfallen for your hand, and another Legion for your deck.
    let legion = |r: &mut R, card: Ix, m: &M, times: i32| {
        for _ in 0..times {
            r.put_in_hand(card, m.summons());
        }
        let another = create_card(r, r.card(card).id, r.player_of(card), Vec::new());
        r.submit(act(A::PutCardInDeckAction).on(another)); // done by whoever's turn it is
    };
    table.set(T::ModifierIntensifyOneManArmy, intensify(legion));
}
