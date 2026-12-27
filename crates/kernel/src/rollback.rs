//! Cancelling a choice: the game goes back to how it was before the card was played. As `rollback.ts`. The original
//! does this by rebuilding itself from JSON, so lists that were shared stop being shared and some counts start over.

use crate::behaviour::{self, covered_by};
use crate::board::receiver_list;
use crate::lifecycle::{check_condition, saved_list_of, should_be_active, specs_in, uses_lists, with_new_lists};
use crate::names::ModifierType as T;
use crate::queries::opponent_of;
use crate::resolver::R;
use crate::types::*;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Restores the game from before the card was played. Randomness is not rewound.
pub fn restore_snapshot(r: &mut R) {
    if r.state.follow_up.is_none() {
        return;
    }
    throw_away(r); // before taking the random stream along
    let pending = r.state.follow_up.take().expect("just seen");
    let mut state = GameState::clone(&pending.snapshot);
    state.rng = r.state.rng;
    state.actions = std::mem::take(&mut r.state.actions);
    state.extra_turn = state.extra_turn.or(r.state.extra_turn); // see `types.ts`
    state.follow_up = None;
    state.buffering = false;
    state.buffer.clear();
    state.unresolved.clear();
    // The original forgets the amounts healed when it rebuilds itself, so no heal so far counts,
    // for this turn or for Excelsious.
    state.healed_this_turn = false;
    state.heals = [0, 0];
    // It also forgets what damage came to, though not that it was dealt.
    for record in &mut state.damage_this_turn {
        record.total = None;
    }
    state.forgotten = state.handed_to.clone();
    // The original rebuilds its lists from the board, so event order can change here.
    state.neutral_receivers.clear();
    for player in &mut state.players {
        player.receivers.clear();
        player.deck_before = None;
    }
    r.state = state;
    for card in r.state.board.clone() {
        receiver_list(r, card).push(card);
    }

    let mut lists = BTreeMap::new();
    for card in r.state.all_cards() {
        let c = r.card_mut(card);
        c.modifiers.retain(|m| !m.fleeting);
        c.dropped.clear();
        for i in 0..r.card(card).modifiers.len() {
            forget(r, card, i, &mut lists);
        }
    }
    r.state.lists = lists;
    for card in r.state.all_cards() {
        for index in r.those(card, |_| true) {
            wake(r, card, index);
        }
    }
}

/// What the original doesn't save with a modifier.
fn forget(r: &mut R, card: Ix, i: usize, lists: &mut BTreeMap<u32, SharedList>) {
    let modifier = &mut r.card_mut(card).modifiers[i];
    modifier.active = false;
    let index = modifier.index;
    let mut rare = modifier.rare.take().map(|rare| *rare).unwrap_or_default();
    let mut summon_with = modifier.summon_with.clone();
    // Duelyst II does save how many spells Manaforger has made cheaper this turn.
    let kept = rare.counted.filter(|_| modifier.ty == T::PlayerModifierManaModifierXPerTurn);
    (rare.counted, rare.cost, rare.pets, rare.fulfilled, rare.tally, rare.saved_from) = (kept, None, None, false, None, None);
    let modifier = r.modifier(card, index);
    if modifier.duelyst2 {
        // Duelyst II works out again how much it had counted, from what that gave.
        let given = r.given_to_self(card, index).len() / modifier.gives.len().max(1);
        (rare.counted, rare.counted_before) = (Some(given as i32), Some(given as i32));
    }
    if let Some(from) = rare.list_from.take() {
        rare.list = Some(r.state.lists[&from].clone()); // no longer shared
    }
    if uses_lists(&summon_with) {
        summon_with = with_new_lists(r, &summon_with, lists);
        Arc::make_mut(&mut r.card_mut(card).modifiers[i].spec).summon_with = summon_with;
    }
    if let Some(with) = &mut rare.saved_with
        && uses_lists(with)
    {
        *with = with_new_lists(r, with, lists);
    }
    r.card_mut(card).modifiers[i].rare = Some(Box::new(rare));
    if let Some(shared) = r.state.lists.get(&index).cloned() {
        let modifier = &mut r.card_mut(card).modifiers[i];
        if modifier.rare_mut().list.is_none() {
            let own = saved_list_of(modifier); // its own was never touched by its copies
            modifier.rare_mut().list = Some(own);
        }
        modifier.rare_mut().saved_list = Some(shared);
    }
    // A list can hold abilities with lists of their own.
    let mut rare = r.card_mut(card).modifiers[i].rare.take().expect("just put there");
    for list in [&mut rare.list, &mut rare.saved_list].into_iter().flatten() {
        let specs = specs_in(list);
        if uses_lists(&specs) {
            *list = with_new_lists(r, &specs, lists).into_iter().map(Listed::Spec).collect();
        }
    }
    r.card_mut(card).modifiers[i].rare = Some(rare);
}

fn wake(r: &mut R, card: Ix, index: u32) {
    // Armorsmith's looks at a card that doesn't know its place again yet.
    let is_early = r.modifier(card, index).ty == T::PlayerModifierManaModifierUseModifier;
    let active = !is_early && should_be_active(r, card, index);
    let modifier = r.modifier_mut(card, index);
    (modifier.active, modifier.was_active) = (active, active);
    check_condition(r, card, index);
    let m = r.m(card, index);
    let behaviour = behaviour::of(m.ty);
    if let Some(recount) = &behaviour.recount {
        recount(r, card, &m);
    }
    if let Some(counting) = behaviour.counting.as_ref().filter(|_| active) {
        counting(r, card, &m);
    }
    if let Some(aura) = &m.aura {
        let cards = if r.modifier(card, index).active { covered_by(r, card, aura) } else { Vec::new() };
        r.modifier_mut(card, index).coverage = Some(Box::new(Coverage { cards, leaving: Vec::new(), stale: true }));
    }
}

/// Before rebuilding, and when the game is over, the original throws away the cards on the board: the
/// current player's, then the other's, then those of nobody. Each takes its modifiers off, last first.
pub fn throw_away(r: &mut R) {
    let current = r.state.current;
    let mut cards = r.state.player(current).receivers.clone();
    cards.extend(&r.state.player(opponent_of(current)).receivers);
    cards.extend(&r.state.neutral_receivers);
    for (i, &card) in cards.iter().enumerate() {
        for index in r.those(card, |m| behaviour::of(m.ty).thrown_away.is_some()).into_iter().rev() {
            let m = r.m(card, index);
            let thrown_away = behaviour::of(m.ty).thrown_away.as_ref().expect("just seen");
            thrown_away(r, card, &m, &cards[..=i]);
        }
    }
}
