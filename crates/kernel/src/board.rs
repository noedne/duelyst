//! Cards and where they are: making them, moving them between deck, hand and board, and finding what is on a tile.
//! As `board.ts`. A unit that is queued to leave counts as gone.

use crate::lifecycle::{apply_modifier, copies_of, remove_modifier, sync};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{R, plays};
use crate::types::*;
use std::sync::{Arc, LazyLock};

static STRIKEBACK: LazyLock<Spec> = LazyLock::new(|| Arc::new(ModifierSpec::new(T::ModifierStrikeback)));

pub fn create_card(r: &mut R, id: u32, owner: Player, extra: Vec<Spec>) -> Ix {
    let definition = r.ctx.definition(id);
    let strikeback = (definition.kind == Kind::Unit).then(|| STRIKEBACK.clone());
    let abilities = strikeback.into_iter().chain(definition.abilities.iter().cloned()).chain(extra).collect();
    new_card(r, id, Some(owner), definition.kind, abilities)
}

/// A copy of a unit as it is now: just as hurt, with its buffs and without whatever it has lost.
pub fn clone_unit(r: &mut R, unit: Ix, owner: Player) -> Ix {
    let mut abilities = vec![STRIKEBACK.clone()];
    abilities.extend(copies_of(r, unit));
    let copy = new_card(r, r.card(unit).id, Some(owner), Kind::Unit, abilities);
    r.card_mut(copy).damage = r.card(unit).damage;
    copy
}

/// A copy of a card in a hand or deck, with what it has gained.
pub fn clone_card(r: &mut R, card: Ix, owner: Player) -> Ix {
    let abilities = copies_of(r, card);
    new_card(r, r.card(card).id, Some(owner), r.card(card).kind, abilities)
}

pub fn create_tile(r: &mut R, id: u32, ability: ModifierSpec) -> Ix {
    new_card(r, id, None, Kind::Tile, vec![Arc::new(ability)])
}

pub fn new_card(r: &mut R, id: u32, owner: Option<Player>, kind: Kind, abilities: Vec<Spec>) -> Ix {
    let card = Card {
        index: r.next_index(),
        id,
        kind,
        owner,
        location: Location::Void,
        misfiled: false,
        at: at(-1, -1),
        general: false,
        was_general: false,
        played: false,
        removed: false,
        exhausted: true,
        awaiting_cleanup: None,
        spell: None,
        base_hp: None,
        damage: 0,
        moves_made: 0,
        attacks_made: 0,
        modifiers: Vec::new(),
        dropped: Vec::new(),
        unattached: abilities,
        arrived: None,
        played_by: None,
        played_in: None,
        gives: None,
        follow_up_of: None,
        bargain: None,
    };
    r.state.cards.push(Arc::new(card));
    Ix(r.state.cards.len() as u32 - 1)
}

/// Takes a card out of wherever it currently is.
pub fn detach(r: &mut R, card: Ix) {
    for player in &mut r.state.players {
        if player.spell == Some(card) {
            player.spell = None;
        }
        if let Some(slot) = player.hand.iter_mut().find(|slot| **slot == Some(card)) {
            *slot = None;
        }
        if let Some(place) = player.deck.iter().position(|&held| held == card) {
            player.deck.remove(place);
            player.deck_before = None;
        }
    }
    remove_from(&mut r.state.board, card);
}
pub fn remove_from(list: &mut Vec<Ix>, card: Ix) {
    if let Some(place) = list.iter().position(|&other| other == card) {
        list.remove(place);
    }
}

/// Notices that a player's deck has changed, as the original also does whenever that player gets a card that is new.
pub fn notice_deck(r: &mut R, card: Ix) {
    let Some(owner) = r.owner(card) else { return };
    let index = r.card(card).index;
    r.state.player_mut(owner).deck_before.take_if(|before| index >= before.since);
}

/// Puts a fresh Bloodbound Spell in its place, replacing any that is still there.
pub fn ready_spell(r: &mut R, owner: Player, spell: Option<u32>) {
    let Some(id) = spell.or_else(|| spell_of(r.ctx, r.state.general(owner))) else { return };
    let card = create_card(r, id, owner, Vec::new());
    r.state.player_mut(owner).spell = Some(card);
    arrive_in(r, card, Location::Spell);
}

/// Brings a card's modifiers up to date with a new location, attaching them if needed.
pub fn arrive(r: &mut R, card: Ix) {
    notice_deck(r, card);
    r.while_arriving(card, |r| {
        let specs = if r.card(card).unattached.is_empty() { Vec::new() } else { std::mem::take(&mut r.card_mut(card).unattached) };
        // The original gives a unit its Strikeback before it wakes what the unit already carries,
        // such as a buff given while it was only queued to arrive, and the rest of its abilities after.
        let is_basic = |spec: &Spec| matches!(spec.ty, T::PlayerModifierBattlePetManager | T::ModifierStrikeback);
        let early = specs.iter().position(|spec| !is_basic(spec)).unwrap_or(specs.len());
        for spec in &specs[..early] {
            apply_modifier(r, card, spec, None, true);
        }
        for index in r.those(card, |_| true) {
            sync(r, card, index);
        }
        for spec in &specs[early..] {
            apply_modifier(r, card, spec, None, true);
        }
    });
}

/// Brings a card to life in a hand, a deck or as a Bloodbound Spell.
pub fn arrive_in(r: &mut R, card: Ix, location: Location) {
    let is_new = r.card(card).location == Location::Void;
    let c = r.card_mut(card);
    c.location = location;
    c.removed = false;
    if is_new { r.while_new(card, |r| arrive(r, card)) } else { arrive(r, card) }
}

pub fn place_on_board(r: &mut R, card: Ix, place: Position, on_arrival: impl FnOnce(&mut R)) {
    detach(r, card);
    r.state.board.push(card);
    let arrived = r.running.then(|| turn_now(r));
    let c = r.card_mut(card);
    c.misfiled = false;
    c.location = Location::Board;
    c.at = place;
    c.played = true;
    c.removed = false;
    c.awaiting_cleanup = None;
    c.arrived = arrived;
    r.while_arriving(card, |r| {
        arrive(r, card);
        receiver_list(r, card).push(card);
        if !r.is_general(card) {
            r.card_mut(card).exhausted = true;
        }
        on_arrival(r);
    });
}

pub fn receiver_list<'r>(r: &'r mut R, card: Ix) -> &'r mut Vec<Ix> {
    match r.owner(card) {
        None => &mut r.state.neutral_receivers,
        Some(owner) => &mut r.state.player_mut(owner).receivers,
    }
}

/// Dead cards stop reacting and lose their modifiers, newest first.
pub fn clean_up(r: &mut R, card: Ix, action_index: i32) {
    if r.card(card).awaiting_cleanup.is_none_or(|since| action_index < since) {
        return;
    }
    let c = r.card_mut(card);
    c.awaiting_cleanup = None;
    c.location = Location::Void;
    remove_from(&mut r.state.neutral_receivers, card);
    for player in &mut r.state.players {
        remove_from(&mut player.receivers, card);
    }
    for index in r.those(card, |_| true).into_iter().rev() {
        remove_modifier(r, card, index);
    }
}

/// The turn being played. The count goes up as a turn ends, before the next one starts.
pub fn turn_now(r: &R) -> i32 {
    r.state.turn - i32::from(r.state.turn_ended)
}
/// This turn, and those before it back to the player's own last one, latest first.
pub fn turns_since_own(r: &R, player: Player) -> impl Iterator<Item = usize> {
    let own = r.state.turns_of.iter().rposition(|&whose| whose == player);
    let since = own.map_or(0, |own| own + 1)..r.state.turns_of.len();
    std::iter::once(turn_now(r) as usize).chain(since.rev())
}

/// On the board since this turn, and not about to leave it.
pub fn arrived_this_turn(r: &R, card: Ix) -> bool {
    r.card(card).arrived == Some(turn_now(r)) && is_active(r.card(card)) && !is_doomed(r, card)
}

/// Every unit, with those that can't be targeted. See `is_hidden`.
pub fn all_units(r: &R) -> Vec<Ix> {
    r.state.board_cards().filter(|(_, c)| c.kind == Kind::Unit).map(|(ix, _)| ix).collect()
}
pub fn units_on_board(r: &R) -> Vec<Ix> {
    r.state.board_cards().filter(|(_, c)| c.kind == Kind::Unit && !is_hidden(c)).map(|(ix, _)| ix).collect()
}

/// Already queued to leave the board. The original treats such units as gone.
pub fn is_doomed(r: &R, card: Ix) -> bool {
    r.queue.iter().any(|&a| {
        let action = r.action(a);
        action.target == Some(card) && matches!(action.ty, A::DieAction | A::KillAction | A::RemoveAction) && Some(a) != r.executing
    })
}

/// A unit on this tile that is not queued to leave. `unit_at` in queries.rs counts those too.
pub fn unit_still_at(r: &R, place: Position) -> Option<Ix> {
    r.state.board_cards().find(|&(ix, c)| c.at == place && c.kind == Kind::Unit && !is_hidden(c) && !is_doomed(r, ix)).map(|(ix, _)| ix)
}
/// As `unit_still_at`, but one that can't be targeted counts too.
pub fn any_unit_still_at(r: &R, place: Position) -> Option<Ix> {
    r.state.board_cards().find(|&(ix, c)| c.at == place && c.kind == Kind::Unit && !is_doomed(r, ix)).map(|(ix, _)| ix)
}
pub fn tile_at(r: &R, place: Position) -> Option<Ix> {
    r.state.board_cards().find(|&(ix, c)| c.at == place && c.kind == Kind::Tile && !is_doomed(r, ix)).map(|(ix, _)| ix)
}

/// The first card of a kind queued to arrive on this tile that `test` is true for.
fn queued_at(r: &R, place: Position, test: impl Fn(&Card) -> bool) -> Option<Ix> {
    r.queue.iter().find_map(|&a| {
        let action = r.action(a);
        let coming = plays(action.ty) && action.to == Some(place) && Some(a) != r.executing;
        action.target.filter(|&card| coming && test(r.card(card)))
    })
}
/// Whether this player has a tile, such as shadow creep, queued for this spot.
pub fn is_tile_coming(r: &R, place: Position, owner: Option<Player>) -> bool {
    queued_at(r, place, |c| c.kind == Kind::Tile && c.owner == owner).is_some()
}
/// The first unit queued to arrive on this tile.
pub fn queued_unit_at(r: &R, place: Position) -> Option<Ix> {
    queued_at(r, place, |c| c.kind == Kind::Unit)
}
/// Occupied, or about to be by something queued.
pub fn is_blocked(r: &R, place: Position) -> bool {
    any_unit_still_at(r, place).is_some() || queued_unit_at(r, place).is_some()
}

/// The side of the board a unit's owner plays against. It is settled at once, even if the unit then changes sides.
pub fn other_half(r: &R, unit: Ix) -> Opt {
    if r.owner(unit) == Some(0) { Opt::Right } else { Opt::Left }
}
