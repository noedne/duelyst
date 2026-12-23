//! Abilities that pick from wide pools of the original's cards, such as any minion of a faction, and the
//! two minions that leave how much they do to chance. As `pools.ts`.

use crate::behaviour::*;
use crate::board::{unit_still_at, units_on_board};
use crate::lifecycle::{all_gained, apply_from};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, act, is_from_hand};
use crate::spawning::{free_tiles_around, minions_costing, pick_from_pool, pick_some};
use crate::types::*;
use crate::what::{summon_next, t};
use crate::when::*;

/// These filters, with the faction of the card's general where none is named.
fn from_my_faction(r: &R, card: Ix, m: &M) -> Vec<PoolFilter> {
    let mine = r.ctx.faction_of(r.card(r.my_general(card)));
    m.summon_from.iter().map(|filter| PoolFilter { faction: filter.faction.or(Some(mine)), ..filter.clone() }).collect()
}
/// Random cards for your hand.
fn find_among(r: &mut R, card: Ix, m: &M, filters: &[PoolFilter]) {
    for _ in 0..m.count.unwrap_or(1) {
        let found = pick_from_pool(r, filters, None);
        r.submit(act(A::PutCardInHandAction).by(r.owner(card)).summon(found).with(all_gained(&m.gives)));
    }
}
fn find_cards(r: &mut R, card: Ix, m: &M) {
    find_among(r, card, m, &m.summon_from);
}
fn find_faction_cards(r: &mut R, card: Ix, m: &M) {
    find_among(r, card, m, &from_my_faction(r, card, m));
}
fn summon_near(r: &mut R, card: Ix, summon: u32) {
    for to in pick_some(r, free_tiles_around(r, r.at(card)), 1) {
        r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).summon(summon));
    }
}
/// The minion is picked before looking for a tile, so that is a roll even when there is no room.
fn summon_any_beside(r: &mut R, card: Ix, m: &M) {
    let summon = pick_from_pool(r, &m.summon_from, None);
    summon_near(r, card, summon);
}
fn cheapen(r: &mut R, card: Ix, m: &M) {
    for spec in &m.gives {
        apply_from(r, card, spec.clone(), m);
    }
}

pub fn fill(table: &mut Table) {
    // ---- Cards for your hand ----
    table.set(T::ModifierOpeningGambitDrawFactionCards, opening_gambit(find_faction_cards)); // Sworn Sister L'Kian
    table.set(T::ModifierOpeningGambitGrincher, opening_gambit(find_cards));
    table.set(T::ModifierDyingWishXho, dying_wish(t(find_cards)));
    table.set(T::ModifierDyingWishDrawMechazorCard, dying_wish(t(find_cards))); // Z0r
    table.set(T::ModifierMyAttackWatchGetSonghaiSpells, attacking(t(find_cards))); // Calligrapher
    table.set(T::ModifierSpellWatchDrawRandomArcanyst, casting_spell(t(find_cards))); // Blue Conjurer
    // Matter Shaper: nothing for you unless the enemy general loses something.
    let trade = opening_gambit(|r, card, m| {
        let target = r.enemy_general(card);
        if !worn_artifacts(&r.state, r.card(target)).is_empty() {
            r.submit(act(A::RemoveRandomArtifactAction).on(target));
            find_faction_cards(r, card, m);
        }
    });
    table.set(T::ModifierOpeningGambitRemoveArtifactToDrawArtifactFromFaction, trade);
    // Orbo
    let transform_hand = opening_gambit(|r, card, m| {
        for held in r.state.hand_of(r.player_of(card)) {
            if !has(r.card(held), T::ModifierCannotBeRemovedFromHand) {
                r.submit(act(A::RemoveCardFromHandAction).by(r.owner(card)).on(held));
                find_faction_cards(r, card, m);
            }
        }
    });
    table.set(T::ModifierOpeningGambitTransformHandIntoLegendaries, transform_hand);

    // ---- Minions in play ----
    // Allomancer. The original also picks a card just to see whether there is one.
    let allomancer = dying_wish(|r, card, m, _| {
        r.random_int(m.summon_one_of.len());
        summon_next(r, card, m);
    });
    table.set(T::ModifierDyingWishSpawnRandomEntity, allomancer);
    table.set(T::ModifierOpeningGambitSpawnTribal, opening_gambit(summon_any_beside)); // Grimes
    table.set(T::ModifierDyingWishSpawnTribal, dying_wish(t(summon_any_beside)));
    // Kensho Vortex, on your general: a minion that costs up to this much more than the spell.
    let vortex = casting_spell(|r, card, m, a| {
        let most = cost_of(r.ctx, r.card(r.hit(a))) + m.amt();
        let options = minions_costing(r.ctx, &from_my_faction(r, card, m), most, None);
        if !options.is_empty() {
            let summon = r.pick(&options);
            summon_near(r, card, summon);
        }
    });
    table.set(T::PlayerModifierSpellWatchHollowVortex, vortex.lasting(true));

    // Kensho Vortex, while it is held: once for each spell its owner has cast, before it was made or since.
    let held = Behaviour::new().active_in(Works::In(&[Location::Hand, Location::Deck, Location::Spell]));
    let held = held.activated(|r, card, m| {
        let mine = r.state.put_on_board.iter().filter(|put| Some(put.player) == r.owner(card) && is_from_hand(put.ty));
        for _ in 0..mine.filter(|put| r.card(put.card).kind == Kind::Spell).count() {
            cheapen(r, card, m);
        }
    });
    let held = held.after(|r, card, m, a| {
        if r.modifier(card, m.index).active && is_casting(r, r.action(a)) && r.is_mine(a, card) {
            r.trigger(m, |r| cheapen(r, card, m));
        }
    });
    table.set(T::ModifierSpellWatchAnywhereApplyModifiers, held);

    // ---- Left to chance ----
    // Bloodsworn Gambler: half the time it attacks again, at random. It reacts to those attacks too, so it can go on.
    let gamble = attacking(|r, card, _, _| {
        if r.random() <= 0.5 {
            return;
        }
        let units = r.ctx.all_tiles().filter_map(|tile| unit_still_at(r, tile));
        let enemies: Vec<Ix> = units.filter(|&unit| !r.is_friend(unit, card)).collect();
        if !enemies.is_empty() {
            let target = r.pick(&enemies);
            r.submit(act(A::ForcedAttackAction).by(r.owner(card)).from(card).on(target));
        }
    });
    table.set(T::ModifierMyAttackWatchGamble, gamble.reacts_to_itself(Some(A::ForcedAttackAction)));
    // Lodestar: at least one unit that isn't next to it, generals too. The last flip counts for nothing if there are no more.
    let lodestar = end_of_every_turn(|r, card, _| {
        let mut far = units_on_board(r);
        far.retain(|&unit| !is_near(r, card, unit));
        if far.is_empty() {
            return;
        }
        let mut count = 1;
        while r.random() > 0.5 && count < far.len() {
            count += 1;
        }
        for unit in pick_some(r, far, count) {
            let here = Some(r.at(card));
            r.submit(crate::resolver::Request { around: here, ..act(A::RandomTeleportAction).by(r.owner(card)).from(unit) });
        }
    });
    table.set(T::ModifierEndTurnWatchAnyPlayerPullRandomUnits, lodestar);
}
