//! What each action does when it executes. As `actions.ts`. These only change state or queue more actions; timing
//! belongs to the resolver.

use crate::behaviour::{self, damage_of};
use crate::board::*;
use crate::events::{announce, stop_buffering};
use crate::lifecycle::*;
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{R, act, transforms};
use crate::spawning::{corners, free_tiles_around};
use crate::spells::cast;
use crate::types::*;
use std::sync::Arc;

fn refresh(card: &mut Card) {
    (card.exhausted, card.moves_made, card.attacks_made) = (false, 0, 0);
}

fn deal_damage(r: &mut R, action: Act) {
    let damage = damage_of(r, action);
    r.action_mut(action).damage = Some(damage);
    // Random damage can have nobody to hit, as can a spell for a general that can't be found.
    let Some(target) = r.target_of(action).filter(|&target| is_active(r.card(target))) else { return };
    if damage != 0 && r.stats(target).hp > 0 {
        r.card_mut(target).damage += damage;
    }
    if r.stats(target).hp <= 0 {
        r.submit(act(A::DieAction).from(r.source_of(action)).on(target));
    }
}

/// Puts a card in a hand slot (the first free one by default). Burns it if there is none.
fn put_in_hand(r: &mut R, action: Act, card: Ix, slot: Option<usize>) {
    detach(r, card); // first, so a card drawn twice, as by two Nekomatas, can go back in the slot it was in
    let player = r.state.actions[action.0 as usize].player;
    if r.owner(card) != Some(player) {
        r.card_mut(card).owner = Some(player); // it can come out of the other player's deck
    }
    let hand = &mut r.state.players[player as usize].hand;
    let Some(slot) = slot.or_else(|| hand.iter().position(Option::is_none)) else {
        vanish(r, action, card);
        return notice_deck(r, card);
    };
    hand[slot] = Some(card);
    arrive_in(r, card, Location::Hand);
}

fn put_in_deck(r: &mut R, card: Ix, player: Player) {
    detach(r, card);
    let player = r.state.player_mut(player);
    player.deck.push(card);
    player.deck_before = None;
    arrive_in(r, card, Location::Deck);
}

fn remove(r: &mut R, action: Act) {
    let card = r.hit(action);
    detach(r, card);
    let index = r.action(action).index;
    let card = r.card_mut(card);
    card.removed = true;
    card.awaiting_cleanup = Some(index);
}

/// Marks a card as gone without ever having been on the board. Nothing reaches it any more, so it keeps its abilities,
/// unless it was stolen from a deck that is out of date. Then its old owner's events have it cleaned up.
fn vanish(r: &mut R, action: Act, card: Ix) {
    let index = r.action(action).index;
    let is_heard = r.state.players.iter().any(|p| p.deck_before.as_ref().is_some_and(|before| before.cards.contains(&card)));
    let card = r.card_mut(card);
    (card.removed, card.location) = (true, Location::Void);
    if is_heard {
        card.awaiting_cleanup = Some(index);
    }
}

/// Takes a card out of a hand or deck, for good.
fn discard(r: &mut R, action: Act) {
    let card = r.hit(action);
    detach(r, card);
    vanish(r, action, card);
    notice_deck(r, card);
    // Its abilities stop, but without noticing: a Riddle thrown out of a hand leaves its curse behind for good.
    for modifier in &mut r.card_mut(card).modifiers {
        modifier.active = false;
    }
}

fn move_to(r: &mut R, card: Ix, to: Position) {
    r.card_mut(card).at = to;
}

/// The tile was chosen before execution. If it is no longer free, nothing happens.
fn teleport(r: &mut R, action: Act) {
    let unit = r.source_of(action).expect("a unit to teleport");
    let to = r.action(action).to.expect("a tile to teleport to");
    if is_active(r.card(unit)) && r.ctx.on_board(to) && !is_blocked(r, to) {
        move_to(r, unit, to);
    } else {
        let action = r.action_mut(action);
        action.to = action.from;
    }
}

fn play(r: &mut R, action: Act) {
    let card = r.hit(action);
    let a = r.action(action);
    let (ty, player, index, root) = (a.ty, a.player, a.index, a.root);
    let place = a.to.expect("a tile to play on");
    r.state.put_on_board.push(Put { card, player, ty });
    if is_active(r.card(card)) {
        // Two abilities picked the same one. The second copies where the card was from when it was picked, and a card
        // remembers that as where it is.
        if r.action(action).option == Some(Opt::FromDeck) {
            r.card_mut(card).misfiled = true;
        }
        return;
    }
    let kind = r.card(card).kind;
    if kind == Kind::Unit {
        if !transforms(ty) {
            r.state.units_summoned.push(By { card, player });
        }
        let lands_on_others = ty == A::PlayCardFromHandAction && carries(r.card(card), T::ModifierCustomSpawnOnOtherUnit);
        if is_blocked(r, place) && !lands_on_others {
            // Something got there first. It is lost, even if it came from a deck or a hand.
            detach(r, card);
            return vanish(r, action, card);
        }
    }
    if kind == Kind::Tile
        && let Some(old) = tile_at(r, place)
    {
        r.submit(act(A::DieAction).from(card).on(old));
    }
    let c = r.card_mut(card);
    c.played_by = Some(index);
    c.played_in = Some(root.unwrap_or(index));
    place_on_board(r, card, place, |r| match kind {
        Kind::Spell => cast(r, action, card),
        Kind::Artifact => equip(r, card),
        _ => {}
    });
    if matches!(kind, Kind::Spell | Kind::Artifact) {
        remove(r, action); // these leave as soon as they have taken effect
    }
}

// ---- Artifacts ----

/// Gives the general what the artifact grants. The oldest of too many artifacts is lost.
pub fn equip(r: &mut R, card: Ix) {
    let definition = r.ctx.definition(r.card(card).id);
    if definition.kind != Kind::Artifact {
        return;
    }
    let general = r.state.general_of(r.player_of(card));
    let worn = worn_artifacts(&r.state, r.card(general));
    if worn.len() >= r.ctx.rules.max_artifacts {
        for &modifier in &worn[0].1 {
            remove_modifier(r, general, modifier);
        }
    }
    let gives = r.card(card).gives.clone().unwrap_or_else(|| definition.gives.clone());
    for spec in gives {
        let durability = Some(r.ctx.rules.artifact_durability);
        apply(r, general, ModifierSpec { removable: Some(false), durability, ..ModifierSpec::clone(&spec) });
    }
}
fn set_durability(r: &mut R, action: Act, to: impl Fn(i32) -> i32) {
    let general = r.hit(action);
    for modifier in r.card_mut(general).modifiers.iter_mut().filter(|m| m.durability.is_some()) {
        let spec = Arc::make_mut(&mut modifier.spec);
        spec.durability = spec.durability.map(&to);
    }
}

pub fn execute(r: &mut R, action: Act) {
    let a = r.action(action);
    let (ty, player, source, target, amount) = (a.ty, a.player, a.source, a.target, a.amount);
    match ty {
        A::DrawStartingHandAction => mulligan(r, action),

        A::PlayCardFromHandAction => {
            let card = r.hit(action);
            if r.is_unit(card) {
                r.state.minions_played.push(By { card, player });
            }
            if let Some(original) = r.action(action).played_as {
                detach(r, original);
                vanish(r, action, original);
            }
            play(r, action);
        }
        // The spell has to become ready again before its next use.
        A::PlaySignatureCardAction => {
            play(r, action);
            r.state.player_mut(player).spell_active = false;
            r.submit(act(A::GenerateSignatureCardAction).by(player));
        }
        A::GenerateSignatureCardAction => ready_spell(r, player, r.action(action).spell),

        A::PlayCardAction | A::PlayCardSilentlyAction | A::CloneEntityAction | A::CloneEntityAsTransformAction | A::PlayCardAsTransformAction => {
            play(r, action);
        }

        A::ReplaceCardFromHandAction => replace(r, action),

        // The next card, unless another was chosen beforehand.
        A::DrawCardAction => {
            let held = r.state.player(player);
            if !r.ctx.rules.overdraw_burns && !held.hand.contains(&None) {
                let action = r.action_mut(action);
                (action.to, action.target) = (None, None); // even if a card was chosen: it stays where it is
                return;
            }
            let Some(card) = target.or_else(|| next_from_deck(r, player)) else {
                if r.ctx.rules.decks_in_order {
                    return;
                }
                let general = r.state.general_of(player);
                return r.submit(if r.ctx.rules.true_fatigue {
                    act(A::HurtingDamageAction).by(player).on(general)
                } else {
                    act(A::DamageAction).by(player).on(general).amount(r.ctx.rules.fatigue_damage)
                });
            };
            r.action_mut(action).target = Some(card);
            r.card_mut(card).owner = Some(player);
            put_in_hand(r, action, card, None);
        }
        // As a draw, but the card is lost, and an empty deck does no harm.
        A::BurnCardAction => {
            let Some(card) = next_from_deck(r, player) else { return };
            r.action_mut(action).target = Some(card);
            detach(r, card);
            vanish(r, action, card);
        }

        A::MoveAction => {
            let to = r.action(action).to.expect("a tile to move to");
            let is_free = r.action(action).option == Some(Opt::Free);
            let unit = r.card_mut(source.expect("a unit to move"));
            unit.at = to;
            if is_free {
                return;
            }
            unit.moves_made += 1;
            // Extra moves and attacks come in pairs, so a second move uses up an attack.
            unit.attacks_made = unit.attacks_made.max(unit.moves_made - 1);
        }
        A::AttackAction => {
            deal_damage(r, action);
            if r.action(action).parent.is_none() {
                let attacker = r.card_mut(source.expect("an attacker"));
                attacker.attacks_made += 1;
                attacker.moves_made = attacker.moves_made.max(attacker.attacks_made); // no moving after attacking
            }
        }
        // A forced attack doesn't use up an attack.
        A::ForcedAttackAction | A::DamageAction | A::DamageAsAttackAction | A::RandomDamageAction | A::HurtingDamageAction => deal_damage(r, action),
        // Each strikes the other for its Attack, the source first.
        A::FightAction => {
            let (source, target) = (source.expect("a fighter"), r.hit(action));
            r.submit(act(A::DamageAsAttackAction).by(r.player_of(source)).from(source).on(target));
            r.submit(act(A::DamageAsAttackAction).by(r.player_of(target)).from(target).on(source));
        }

        A::HealAction => {
            let Some(unit) = target else { return };
            let before = r.stats(unit).hp; // health stops at 0, so healing a corpse can come to nothing
            if is_active(r.card(unit)) {
                let healed = (r.card(unit).damage - amount.expect("an amount to heal")).max(0);
                r.card_mut(unit).damage = healed;
            }
            let healed = r.stats(unit).hp - before;
            r.action_mut(action).healed = healed;
            if healed > 0 {
                r.state.heals[player as usize] += 1;
                r.state.healed_this_turn = true;
            }
        }
        A::SetDamageAction => r.card_mut(target.expect("a unit")).damage = amount.expect("an amount"),
        A::KillAction => {
            // There is nobody after random damage with nobody to hit.
            if let Some(target) = target.filter(|_| !r.action(action).ignored) {
                r.submit(act(A::DieAction).from(source).on(target));
            }
        }
        A::PutCardInHandAction => {
            let card = r.hit(action);
            // The original wrote down a stolen card's abilities when it queued this. One gained since is still there,
            // but only until the card next gains or loses another.
            if let Some(newest) = r.action(action).newest_then {
                for modifier in r.card_mut(card).modifiers.iter_mut().filter(|m| i64::from(m.index) > newest) {
                    modifier.fleeting = true;
                }
            }
            put_in_hand(r, action, card, None);
        }
        A::PutCardInDeckAction => {
            let card = r.hit(action);
            let into = source.filter(|_| r.action(action).option == Some(Opt::IntoSourcesDeck));
            put_in_deck(r, card, r.player_of(into.unwrap_or(card)));
        }
        // The original only marks a card leaving a deck as removed. One that goes on to a hand keeps its
        // abilities working on the way, so they don't start again.
        A::RemoveCardFromDeckAction if r.action(action).option == Some(Opt::ChangingHands) => {
            let card = r.hit(action);
            detach(r, card);
            r.card_mut(card).removed = true;
        }
        A::RemoveCardFromDeckAction if target.is_none() => {} // see Silvertongue Corsair
        // One that was drawn in the meantime stays.
        A::RemoveCardFromDeckAction if r.card(r.hit(action)).location != Location::Deck => {}
        A::RemoveCardFromHandAction | A::RemoveCardFromDeckAction => discard(r, action),

        A::RefreshArtifactChargesAction => {
            let full = r.ctx.rules.artifact_durability;
            set_durability(r, action, |_| full);
        }
        A::RestoreChargeToAllArtifactsAction => {
            let full = r.ctx.rules.artifact_durability;
            set_durability(r, action, |left| if left < full { left + 1 } else { left });
        }
        A::RemoveRandomArtifactAction => {
            let Some(general) = target else { return };
            let worn = destructible_artifacts(r.ctx, &r.state, r.card(general));
            if !worn.is_empty() {
                for &modifier in worn[r.random_int(worn.len())].1.iter().rev() {
                    remove_modifier(r, general, modifier);
                }
            }
        }
        A::RemoveArtifactsAction => {
            let Some(general) = target else { return };
            for modifier in r.those(general, |m| m.durability.is_some()).into_iter().rev() {
                remove_modifier(r, general, modifier);
            }
        }

        A::SwapGeneralAction => {
            // Another unit takes over from a fallen general, along with everything that acts on the player.
            let (old, heir) = (source.expect("a fallen general"), r.hit(action));
            // (One of the heir's own gifts to its general would go instead. No unit has both yet.)
            let is_moving = |&index: &u32| {
                r.modifier(old, index).ty.as_str().starts_with("PlayerModif")
                    || parent_of(r, old, index).is_some_and(|p| p.ty == T::ModifierCardControlledPlayerModifiers)
            };
            let moving: Vec<_> = r.those(old, |_| true).into_iter().filter(is_moving).collect();
            let spell = base_spell_of(r.ctx, r.card(old));
            let c = r.card_mut(old);
            (c.general, c.was_general) = (false, true);
            let c = r.card_mut(heir);
            (c.general, c.spell) = (true, spell);
            let receivers = &mut r.state.players[c.owner.expect("an owner") as usize].receivers;
            remove_from(receivers, heir);
            receivers.insert(0, heir);
            for index in moving {
                let parent = parent_of(r, old, index);
                move_modifier(r, index, old, heir, parent.as_ref());
            }
        }

        A::DieAction | A::RemoveAction => remove(r, action),

        A::RandomTeleportAction | A::TeleportAction => teleport(r, action),
        // Where the units were when it was made, unless one of them had yet to arrive.
        A::SwapUnitsAction => {
            let (source, target) = (source.expect("a unit"), r.hit(action));
            let a = r.action(action);
            let (mut to, mut from) = (a.to.expect("a tile"), a.from.expect("a tile"));
            let ctx = r.ctx;
            let is_off = |to, from| !ctx.on_board(to) || !ctx.on_board(from);
            if is_off(to, from) {
                (to, from) = (r.at(target), r.at(source));
                let a = r.action_mut(action);
                (a.to, a.from) = (Some(to), Some(from));
            }
            if !is_off(to, from) {
                move_to(r, source, to);
                move_to(r, target, from);
            }
        }
        // All at once, so that they can take each other's place.
        A::RotateSpacesAction => {
            let around = r.action(action).around.expect("a tile");
            let steps = if r.action(action).option == Some(Opt::OneStep) { &SWAP[..] } else { &RING[..] };
            let places: Vec<Position> = steps.iter().map(|&(dx, dy)| at(around.x + dx, around.y + dy)).collect();
            let turn = if steps.len() == 2 { 1 } else { 2 }; // of the ring, a quarter
            let there: Vec<Option<Ix>> = places.iter().map(|&place| unit_still_at(r, place)).collect();
            for (i, card) in there.into_iter().enumerate() {
                let to = places[(i + turn) % places.len()];
                if let Some(card) = card.filter(|_| r.ctx.on_board(places[i]) && r.ctx.on_board(to)) {
                    move_to(r, card, to);
                    r.action_mut(action).moved.push((card, places[i]));
                }
            }
        }
        A::TeleportInFrontOfUnitAction | A::TeleportBehindUnitAction => {
            let a = r.action(action);
            let ahead = if ty == A::TeleportInFrontOfUnitAction { 1 } else { -1 };
            let unit = r.card(a.in_front_of.or(a.behind).expect("a unit to go to"));
            let to = at(unit.at.x + if unit.owner == Some(0) { ahead } else { -ahead }, unit.at.y);
            r.action_mut(action).to = Some(to);
            teleport(r, action);
        }

        A::SwapUnitAllegianceAction => {
            let unit = r.hit(action);
            let c = r.card_mut(unit);
            (c.owner, c.exhausted) = (Some(opponent_of(c.owner)), true);
            if has(r.card(unit), T::ModifierFirstBlood) {
                r.submit(act(A::RefreshExhaustionAction).from(unit).on(unit));
            }
            for index in r.those(unit, |_| true) {
                let m = r.m(unit, index);
                if let Some(owner_changed) = &behaviour::of(m.ty).owner_changed {
                    owner_changed(r, unit, &m);
                }
                swap_generals(r, &m);
                if behaviour::of(m.ty).hidden {
                    remove_modifier(r, unit, index);
                    apply(r, unit, r.m(unit, index).spec);
                }
            }
        }

        A::EndTurnAction => {
            r.state.turn_ended = true;
            r.state.turn += 1;
            r.state.turns_of.push(r.state.current);
            r.state.player_mut(r.state.current).replaces_made = 0;
            announce(r, true);
        }
        A::StartTurnAction => start_turn(r),
        A::TakeAnotherTurnAction => r.state.extra_turn = Some(true),

        A::RefreshExhaustionAction => refresh(r.card_mut(target.expect("a unit"))),
        A::SetExhaustionAction => {
            let exhaustion = r.action(action).exhaustion;
            let unit = r.card_mut(target.expect("a unit"));
            refresh(unit);
            if let Some(Exhaustion { exhausted, moves_made, attacks_made }) = exhaustion {
                (unit.exhausted, unit.moves_made, unit.attacks_made) = (exhausted, moves_made, attacks_made);
            }
        }
        A::ApplyExhaustionAction => r.card_mut(target.expect("a unit")).exhausted = true,

        A::ActivateSignatureCardAction => r.state.player_mut(player).spell_active = true,

        A::BonusManaAction => {
            let Some(owner) = r.owner(target.expect("a card")) else { return };
            let bonus_mana = Some(amount.unwrap_or(1).min(mana_limit(r.ctx, &r.state, owner) - available_mana(&r.state, owner)));
            let spec = ModifierSpec { bonus_mana, duration_end_turn: Some(1), ..ModifierSpec::new(T::PlayerModifierManaModifier) };
            apply(r, r.state.general_of(owner), spec);
        }
        A::BonusManaCoreAction => {
            if mana_crystals(&r.state, player) < mana_limit(r.ctx, &r.state, player) {
                r.state.player_mut(player).max_mana += 1;
            }
        }
        A::RemoveManaCoreAction => {
            for _ in 0..amount.expect("an amount") {
                if mana_crystals(&r.state, player) > 0 {
                    r.state.player_mut(player).max_mana -= 1;
                }
            }
        }

        A::DrawToXCardsAction => {
            for _ in r.state.hand_of(player).len() as i32..amount.expect("an amount") {
                r.submit(act(A::DrawCardAction).by(player));
            }
        }

        A::ApplyModifierAction => {
            let card = r.hit(action);
            if r.card(card).removed {
                return;
            }
            let action = r.action_mut(action);
            let index = action.index;
            let mut modifier = action.modifier.as_mut().and_then(|m| m.new.take()).expect("a new modifier");
            modifier.applied_by = index;
            attach(r, card, *modifier);
        }
        A::RemoveModifierAction => {
            let index = r.action(action).modifier.as_ref().expect("a modifier to remove").index;
            unattach(r, r.hit(action), index);
        }

        A::Action => {}
        A::RevealHiddenCardAction => {} // only tells the opponent's client what the card was
        A::EndFollowupAction | A::StopBufferingEventsAction => stop_buffering(r),
        A::RollbackToSnapshotAction => r.request_rollback(),
        #[allow(unreachable_patterns)]
        _ => panic!("{} is never executed", ty.as_str()),
    }
}

fn next_from_deck(r: &mut R, player: Player) -> Option<Ix> {
    let place = r.next_in_deck(r.state.player(player).deck.len());
    r.state.player(player).deck.get(place).copied()
}

fn mulligan(r: &mut R, action: Act) {
    let player = r.action(action).player;
    r.state.player_mut(player).has_starting_hand = true;
    let slots = std::mem::take(&mut r.action_mut(action).slots);
    if slots.is_empty() {
        return;
    }
    let held = r.state.player(player);
    let returned: Vec<Ix> = slots.iter().map(|&slot| held.hand[slot].expect("a card in that slot")).collect();
    let copies = r.ctx.rules.mulligan_copies;
    let is_returned = |&card: &Ix| returned.iter().any(|&other| r.card(other).id == r.card(card).id);
    let mut pool: Vec<Ix> = held.deck.iter().copied().filter(|card| copies || !is_returned(card)).collect();
    if returned.len() > pool.len() {
        // Without copies, it still draws from these and the returned cards, and then keeps the hand.
        if !copies {
            for i in 0..slots.len() {
                r.next_in_deck(pool.len() + returned.len() - i);
            }
        }
        return;
    }
    let mut drawn: Vec<(usize, Ix)> = slots.iter().map(|&slot| (slot, pool.remove(r.next_in_deck(pool.len())))).collect();
    for card in returned {
        put_in_deck(r, card, player);
    }
    drawn.sort_by_key(|&(slot, _)| slot);
    for (slot, card) in drawn {
        put_in_hand(r, action, card, Some(slot));
    }
}

/// Swaps in a card with a different name, if the deck has one.
fn replace(r: &mut R, action: Act) {
    let a = r.action(action);
    let (player, slot, forced) = (a.player, a.slots[0], a.option == Some(Opt::Forced));
    let old = r.state.player(player).hand[slot].expect("a card in that slot");
    if !forced {
        r.state.player_mut(player).replaces_made += 1;
    }
    // Mindwarper: both players trade with each other's deck.
    let from = replaces_from(&r.state, player);
    let deck = r.state.player(from).deck.clone();
    let mut positions: Vec<usize> = (0..deck.len()).collect();
    let mut card = *deck.last().expect("a card to draw");
    while !positions.is_empty() {
        let position = positions.remove(r.next_in_deck(positions.len()));
        if r.card(deck[position]).id != r.card(old).id {
            card = deck[position];
            break;
        }
    }
    put_in_deck(r, old, from); // even if it is still the other player's, as a card a trial gave back is
    put_in_hand(r, action, card, Some(slot));
    let a = r.action_mut(action);
    (a.target, a.replaced) = (Some(card), Some(old));
}

fn start_turn(r: &mut R) {
    r.state.healed_this_turn = false; // the original's turn starts here, so heals as it starts count
    if r.state.extra_turn == Some(true) {
        r.state.extra_turn = Some(false);
    } else {
        r.state.current = opponent_of(r.state.current);
    }
    let (current, other) = (r.state.current, opponent_of(r.state.current));
    for card in r.state.board.clone() {
        let c = r.card(card);
        if c.exhausted || c.moves_made != 0 || c.attacks_made != 0 {
            refresh(r.card_mut(card));
        }
    }
    let left = available_mana(&r.state, other);
    let (max_mana, turn) = (mana_limit(r.ctx, &r.state, current), r.state.turn);
    let player = r.state.player_mut(current);
    // Player 2 starts with an extra mana, so nobody gains any on the first turn change.
    if player.max_mana < max_mana && turn > 1 {
        player.max_mana += 1;
    }
    player.mana = player.max_mana;
    let player = r.state.player_mut(other);
    player.mana = left.min(player.max_mana);
    announce(r, false);
}

/// Where a random teleport may land.
fn tiles_for(r: &R, action: Act) -> Vec<Position> {
    let a = r.action(action);
    if let Some(centre) = a.around {
        return free_tiles_around(r, centre);
    }
    let columns = r.ctx.rules.board.columns;
    let all = r.ctx.all_tiles();
    match a.option {
        Some(Opt::Corners) => corners(r.ctx),
        Some(Opt::OneStep) => {
            let here = r.at(a.source.expect("a unit to teleport"));
            all.filter(|t| (t.x - here.x).abs() + (t.y - here.y).abs() <= 1).collect()
        }
        Some(Opt::Left) => all.filter(|t| t.x < columns / 2).collect(),
        Some(Opt::Right) => all.filter(|t| t.x >= (columns + 1) / 2).collect(),
        _ => all.collect(),
    }
}

/// The tiles around one, clockwise as the original counts them.
const RING: [(i32, i32); 8] = [(-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1), (1, 0), (1, -1), (0, -1)];
const SWAP: [(i32, i32); 2] = [(1, 0), (-1, 0)];

/// Choices an action makes just before it executes, ahead of any modifier.
pub fn prepare(r: &mut R, action: Act) {
    match r.action(action).ty {
        A::RandomTeleportAction => {
            let mut free = tiles_for(r, action);
            free.retain(|&tile| !is_blocked(r, tile));
            let to = if free.is_empty() { r.action(action).from } else { Some(r.pick(&free)) };
            r.action_mut(action).to = to;
        }
        A::RandomDamageAction => {
            let owner = r.owner(r.source_of(action).expect("a source"));
            let option = r.action(action).option;
            let can_be = |unit: Ix| {
                if r.is_general(unit) { matches!(option, Some(Opt::Generals | Opt::OnlyGenerals)) } else { option != Some(Opt::OnlyGenerals) }
            };
            let units = r.ctx.all_tiles().filter_map(|tile| unit_still_at(r, tile));
            let enemies: Vec<Ix> = units.filter(|&unit| r.owner(unit) != owner && can_be(unit)).collect();
            let unit = if enemies.is_empty() { None } else { Some(r.pick(&enemies)) };
            let to = unit.map(|unit| r.at(unit));
            let a = r.action_mut(action);
            (a.target, a.to) = (unit, to);
        }
        _ => {}
    }
}
