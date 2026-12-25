//! Dying Wishes: what a minion does when it dies. As `wishes.ts`.

use crate::behaviour::*;
use crate::board::{create_card, create_tile, is_blocked, is_doomed};
use crate::lifecycle::identity_of;
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, Request, act};
use crate::spawning::*;
use crate::types::*;
use crate::what::*;
use crate::when::{dying, dying_wish};
use std::sync::Arc;

fn silence(r: &mut R, unit: Ix) {
    r.give(unit, &[Arc::new(ModifierSpec::new(T::ModifierSilence))]);
}
/// One card on its own tile.
fn summon_here(r: &R, card: Ix) -> Request {
    act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(r.at(card))
}
fn count_of(m: &M) -> usize {
    m.count.unwrap_or(1).max(0) as usize
}

pub fn fill(table: &mut Table) {
    let mut wish = |ty: T, run: fn(&mut R, Ix, &M)| table.set(ty, dying_wish(t(run)));
    wish(T::ModifierDyingWishSpawnEntity, |r, card, m| {
        if !m.duelyst2 {
            return summon_next(r, card, m);
        }
        // Mana Artificer: a mana tile that is nobody's.
        for to in plan_beside(r, card, m) {
            let tile = create_tile(r, m.summons(), ModifierSpec::new(T::ModifierCollectableBonusMana));
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).on(tile));
        }
    });
    wish(T::ModifierDyingWishDagona, |r, card, m| {
        if m.summon.is_some() {
            summon_beside(r, card, m, true);
        }
    });
    // Duskweaver
    wish(T::ModifierDyingWishDrawWishCard, |r, card, m| {
        let id = r.pick(&m.summon_one_of);
        r.put_in_hand(card, id);
    });
    // Nekomata: minions in your deck with a Dying Wish of their own.
    wish(T::ModifierDyingWishDrawMinionsWithDyingWish, |r, card, m| {
        let mut wishful = r.state.player(r.player_of(card)).deck.clone();
        wishful.retain(|&held| r.is_unit(held) && r.card(held).modifiers.iter().any(|m| is_dying_wish(m)));
        for minion in pick_some(r, wishful, count_of(m)) {
            r.submit(act(A::DrawCardAction).by(r.owner(card)).on(minion));
        }
    });
    wish(T::ModifierDyingWishPutCardInHand, |r, card, m| r.put_in_hand(card, m.summons()));
    wish(T::ModifierDyingWishApplyModifiers, buff_my_minions_near);
    wish(T::ModifierDyingWishDamageEnemyGeneralHealGeneral, |r, card, m| {
        damage_enemy_general(r, card, m);
        heal_my_general(r, card, m);
    });
    wish(T::ModifierDyingWishDispelAllEnemies, |r, card, _| {
        for unit in enemy_units(r, card) {
            if !r.is_general(unit) {
                silence(r, unit);
            }
        }
    });
    wish(T::ModifierDyingWishDrawCard, draw_for_me);
    wish(T::ModifierDyingWishDispelNearestEnemy, |r, card, _| {
        let here = r.at(card);
        let distance = |r: &R, unit: Ix| (here.x - r.at(unit).x).abs() + (here.y - r.at(unit).y).abs();
        let mut candidates = enemy_units(r, card);
        candidates.retain(|&unit| !r.is_general(unit) && is_active(r.card(unit)));
        let nearest = candidates.iter().map(|&unit| distance(r, unit)).min();
        candidates.retain(|&unit| Some(distance(r, unit)) == nearest);
        for unit in pick_some(r, candidates, 1) {
            silence(r, unit);
        }
    });
    wish(T::ModifierDyingWishSpawnTileAnywhere, |r, card, m| summon_tiles_among(r, card, m.summons(), count_of(m), everywhere_else(r, card)));
    wish(T::ModifierDyingWishDrawRandomBattlePet, |r, card, m| {
        let id = pick_from_pool(r, &m.summon_from, None);
        r.put_in_hand(card, id);
    });
    // Inkhorn Gaze's: the pet goes to whoever cast it.
    wish(T::ModifierInkhornGaze, |r, _, m| {
        let id = pick_from_pool(r, &m.summon_from, None);
        r.submit(act(A::PutCardInHandAction).by(m.summon_for).summon(id));
    });
    wish(T::ModifierDyingWishReSpawnEntityAnywhere, |r, card, m| {
        summon_among(r, card, r.card(card).id, count_of(m), everywhere_else(r, card));
    });
    wish(T::ModifierDyingWishSpawnEntityAnywhere, |r, card, m| summon_among(r, card, m.summons(), count_of(m), everywhere_else(r, card)));
    wish(T::ModifierDyingWishSpawnEntityInCorner, |r, card, m| summon_among(r, card, m.summons(), 1, corners(r.ctx)));
    wish(T::ModifierDyingWishSpawnEntityNearbyGeneral, |r, card, m| summon_among(r, card, m.summons(), 1, around_general(r, card)));
    wish(T::ModifierDyingWishEquipArtifactFromDeck, |r, card, m| {
        let room = r.ctx.rules.max_artifacts - worn_artifacts(&r.state, r.card(r.my_general(card))).len();
        for artifact in pick_from_deck(r, r.player_of(card), Kind::Artifact, count_of(m).min(room), None) {
            r.submit(summon_here(r, card).on(artifact));
        }
    });
    wish(T::ModifierDyingWishSpawnUnitFromOpponentsDeck, |r, card, _| {
        let stolen = pick_from_deck(r, opponent_of(r.owner(card)), Kind::Unit, 1, None);
        for stolen in stolen {
            let here = r.at(card);
            let free = if is_blocked(r, here) { Vec::new() } else { vec![here] };
            for _ in pick_some(r, free, 1) {
                r.submit(summon_here(r, card).on(stolen));
            }
        }
    });
    wish(T::ModifierUnseven, |r, card, _| {
        // Once for each kind of Dying Wish it has, so one with two is twice as likely.
        let mut wishes = Vec::new();
        for held in r.state.hand_of(r.player_of(card)) {
            let mut kinds: Vec<T> = r.card(held).modifiers.iter().filter(|m| is_dying_wish(m)).map(|m| m.ty).collect();
            kinds.sort_unstable();
            kinds.dedup();
            wishes.extend(kinds.iter().map(|_| held));
        }
        for next in pick_some(r, wishes, 1) {
            r.submit(summon_here(r, card).on(next));
        }
    });
    wish(T::ModifierDyingWishTransformRandomMinion, |r, card, m| {
        let mut mine = friends_of(r, card);
        mine.retain(|&unit| is_active(r.card(unit)) && !r.is_general(unit) && !is_doomed(r, unit));
        for unit in pick_some(r, mine, 1) {
            let tired = as_tired_as(r.card(unit));
            r.submit(act(A::RemoveAction).by(r.owner(card)).on(unit));
            r.submit(act(A::PlayCardAsTransformAction).by(r.owner(card)).to(r.at(unit)).summon(m.summons()).with(vec![tired]));
        }
    });
    wish(T::ModifierDyingWishDamageNearbyAllies, |r, card, m| {
        for unit in friends_around(r, card) {
            r.damage(card, unit, m.amt());
        }
    });
    wish(T::ModifierDyingWishBonusManaCrystal, |r, card, m| {
        let player = if m.affects.first() == Some(&Who::Opponent) { opponent_of(r.owner(card)) } else { r.player_of(card) };
        r.submit(act(A::BonusManaCoreAction).by(player).from(card));
    });
    wish(T::ModifierDyingWishDamageNearbyEnemies, |r, card, m| {
        for unit in enemies_around(r, card) {
            r.damage(card, unit, m.amt());
        }
    });
    wish(T::ModifierDyingWishAddCardToDeck, |r, card, m| {
        let player = if m.affects.contains(&Who::Opponent) { opponent_of(r.owner(card)) } else { r.player_of(card) };
        let id = m.summon.unwrap_or(r.card(card).id); // itself, if it names no other
        let added = create_card(r, id, player, Vec::new());
        r.submit(act(A::PutCardInDeckAction).on(added));
    });
    // Skyppy
    wish(T::ModifierDyingWishDrawEnemyLegendaryArtifact, |r, card, m| {
        let faction = Some(r.ctx.faction_of(r.card(r.enemy_general(card))));
        let theirs: Vec<_> = m.summon_from.iter().map(|filter| PoolFilter { faction, ..filter.clone() }).collect();
        let id = pick_from_pool(r, &theirs, None);
        r.put_in_hand(card, id);
    });
    wish(T::ModifierDyingWishDestroyRandomEnemyNearby, |r, card, _| {
        let enemies = enemies_around(r, card).into_iter().filter(|&unit| !r.is_general(unit)).collect();
        for target in pick_some(r, enemies, 1) {
            r.submit(act(A::KillAction).by(r.owner(card)).on(target));
        }
    });
    // Auroraboros: whatever stands there by then.
    wish(T::ModifierDyingWishRespawnEntity, |r, card, _| {
        let with = identity_of(r, card);
        r.submit(summon_here(r, card).summon(r.card(card).id).with(with));
    });

    // The original doesn't count this one as having Dying Wish.
    table.set(T::ModifierDyingWishPutCardInHandClean, dying(|r, card, m, _| r.put_in_hand(card, m.summons())));
    // Infest: spreads to the minions next to it.
    let infest = dying(|r, card, m, _| {
        r.damage(card, r.my_general(card), 2);
        for unit in friends_around(r, card) {
            if !r.is_general(unit) {
                r.give(unit, &[Arc::new(ModifierSpec::new(m.ty))]);
            }
        }
    });
    table.set(T::ModifierOnDyingInfest, infest);
}
