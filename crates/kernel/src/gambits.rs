//! Opening Gambits: what a minion does when it is played, not summoned. As `gambits.ts`.

use crate::behaviour::*;
use crate::board::*;
use crate::building::progress_buildings;
use crate::lifecycle::{apply, identity_of};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, Request, act};
use crate::rules::{EGG, SHADOW_CREEP};
use crate::spawning::*;
use crate::types::*;
use crate::what::*;
use crate::when::opening_gambit;
use std::sync::Arc;

fn silence(r: &mut R, unit: Ix) {
    r.give(unit, &[Arc::new(ModifierSpec::new(T::ModifierSilence))]);
}
fn is_my_creep(r: &R, tile: Position, card: Ix) -> bool {
    tile_at(r, tile).is_some_and(|tile| r.card(tile).id == SHADOW_CREEP && r.is_friend(tile, card))
}
fn clone_onto(r: &mut R, card: Ix, tiles: Vec<Position>) {
    for to in tiles {
        let clone = clone_unit(r, card, r.player_of(card));
        r.submit(act(A::CloneEntityAction).by(r.owner(card)).from(card).to(to).on(clone));
    }
}
fn silently(r: &R, card: Ix) -> Request {
    act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card)
}
fn free_tiles(r: &R) -> Vec<Position> {
    r.ctx.all_tiles().filter(|&tile| !is_blocked(r, tile)).collect()
}
fn count_of(m: &M) -> usize {
    m.count.unwrap_or(1).max(0) as usize
}
/// The original shuffles some lists, then forgets the result.
fn shuffle(r: &mut R, count: usize) {
    for i in 0..count {
        r.random_int(i + 1);
    }
}
fn give_affected(r: &mut R, card: Ix, m: &M) {
    for general in affected(r, card, m) {
        r.give(general, &m.gives);
    }
}

pub fn fill(table: &mut Table) {
    // Dagona takes the place of a minion, and gives back a fresh one like it when it dies.
    table.set(T::ModifierCustomSpawnOnOtherUnit, Behaviour::new().active_in(Works::Everywhere)); // read by can_summon_at

    let mut gambit = |ty: T, run: fn(&mut R, Ix, &M)| table.set(ty, opening_gambit(run));
    gambit(T::ModifierOpeningGambitApplyPlayerModifiers, give_affected);
    // Desolator: the heal first, and the damage has no source.
    gambit(T::ModifierOpeningGambitStealEnemyGeneralHealth, |r, card, m| {
        heal_my_general(r, card, m);
        r.submit(act(A::DamageAction).by(r.owner(card)).on(r.enemy_general(card)).amount(m.amt()));
    });
    // Komodo Hunter: the original picks up to eight free tiles around the enemy general at random, then
    // picks among those.
    gambit(T::ModifierOpeningGambitSpawnEnemyMinionNearOpponent, |r, card, m| {
        let enemy = r.enemy_general(card);
        let tiles = pick_some(r, free_tiles_around(r, r.at(enemy)), 8);
        for to in pick_some(r, tiles, count_of(m)) {
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(enemy)).from(card).to(to).summon(m.summons()));
        }
    });
    gambit(T::ModifierOpeningGambitApplyMechazorPlayerModifiers, |r, card, m| r.give(r.my_general(card), &m.gives));
    // Your own hand, so far.
    gambit(T::ModifierOpeningGambitApplyModifiersToHand, |r, card, m| {
        for held in r.state.hand_of(r.player_of(card)) {
            let c = r.card(held);
            if m.kind.is_none_or(|kind| c.kind == kind) && m.race.is_none_or(|race| belongs_to(r.ctx, c, race)) {
                r.give(held, &m.gives);
            }
        }
    });
    // Those of Duelyst II can reach the other side, and generals.
    gambit(T::ModifierOpeningGambitApplyModifiers, |r, card, m| {
        let Some(reaching) = m.reaching.as_deref() else { return buff_my_minions_near(r, card, m) };
        let mut units = covered_by(r, card, reaching);
        units.retain(|&unit| !is_hidden(r.card(unit)));
        for unit in units {
            r.give(unit, &m.gives);
        }
    });
    gambit(T::ModifierOpeningGambitApplyModifiersRandomly, |r, card, m| {
        for unit in pick_some(r, my_minions_near(r, card, m), count_of(m)) {
            r.give(unit, &m.gives);
        }
    });
    gambit(T::ModifierOpeningGambitBuffSelfByOpponentHandCount, |r, card, m| {
        for _ in r.state.hand_of(opponent_of(r.owner(card))) {
            buff_self(r, card, m);
        }
    });
    gambit(T::ModifierOpeningGambitDamageBothGenerals, |r, card, m| {
        damage_my_general(r, card, m);
        damage_enemy_general(r, card, m);
    });
    gambit(T::ModifierOpeningGambitDamageEverything, |r, card, m| {
        for unit in units_on_board(r) {
            r.damage(card, unit, m.amt());
        }
    });
    // Whoever's side it is on.
    gambit(T::ModifierOpeningGambitDamageInFront, |r, card, m| {
        let front = in_front_of(r.card(card), r.at(card));
        if let Some(unit) = unit_still_at(r, front).filter(|&unit| !r.is_general(unit)) {
            r.damage(card, unit, m.amt());
        }
    });
    gambit(T::ModifierOpeningGambitDamageInFrontRow, |r, card, m| {
        let mut tile = in_front_of(r.card(card), r.at(card));
        while r.ctx.on_board(tile) {
            if let Some(unit) = unit_still_at(r, tile).filter(|&unit| !r.is_friend(unit, card)) {
                r.damage(card, unit, m.amt());
            }
            tile = in_front_of(r.card(card), tile);
        }
    });
    gambit(T::ModifierOpeningGambitDamageMyGeneral, damage_my_general);
    gambit(T::ModifierOpeningGambitDamageNearby, |r, card, m| {
        for unit in units_around(r, card) {
            r.damage(card, unit, m.amt());
        }
    });
    // Each hits itself.
    gambit(T::ModifierOpeningGambitDamageNearbyForAttack, |r, card, _| {
        for unit in units_around(r, card) {
            if !r.is_general(unit) {
                r.submit(act(A::DamageAction).by(r.owner(card)).from(unit).on(unit).amount(r.stats(unit).atk));
            }
        }
    });
    gambit(T::ModifierOpeningGambitDamageNearbyMinions, |r, card, m| {
        for unit in enemies_around(r, card) {
            if !r.is_general(unit) {
                r.damage(card, unit, m.amt());
            }
        }
    });
    // Friends, generals and tiles included.
    gambit(T::ModifierOpeningGambitDispel, |r, card, _| {
        let here = r.at(card);
        for tile in r.ctx.all_tiles().filter(|&tile| is_adjacent(here, tile)) {
            for found in [any_unit_still_at(r, tile), tile_at(r, tile)].into_iter().flatten() {
                silence(r, found);
            }
        }
    });
    gambit(T::ModifierOpeningGambitDrawRandomBattlePet, |r, card, m| {
        let id = pick_from_pool(r, &m.summon_from, None);
        r.put_in_hand(card, id);
    });
    gambit(T::ModifierOpeningGambitDrawCardBothPlayers, |r, card, _| {
        r.draw(r.owner(card));
        r.draw(opponent_of(r.owner(card)));
    });
    gambit(T::ModifierOpeningGambitHealBothGenerals, |r, card, m| {
        heal_my_general(r, card, m);
        r.heal(card, r.enemy_general(card), m.amt());
    });
    gambit(T::ModifierOpeningGambitHealMyGeneral, heal_my_general);
    gambit(T::ModifierOpeningGambitSacrificeNearbyBuffSelf, |r, card, m| {
        let mut victims = friends_around(r, card);
        victims.retain(|&unit| !r.is_general(unit));
        for &unit in &victims {
            r.submit(act(A::KillAction).by(r.owner(card)).from(card).on(unit));
        }
        for _ in victims {
            buff_self(r, card, m);
        }
    });
    gambit(T::ModifierOpeningGambitSpawnEntity, summon_next);
    gambit(T::ModifierOpeningGambitDrawCard, draw_for_me);
    // Rokadoptera. Duelyst II's can give several, or with a count of 0 as many as there is room for.
    gambit(T::ModifierOpeningGambitPutCardInHand, |r, card, m| {
        let room = r.state.player(r.player_of(card)).hand.iter().filter(|slot| slot.is_none()).count();
        for _ in 0..if m.count == Some(0) { room } else { count_of(m) } {
            r.put_in_hand(card, m.summons());
        }
    });
    // Alabaster Titan: a full set of armor, if there are no spells in your deck.
    gambit(T::ModifierOpeningGambitAlabasterTitan, |r, card, m| {
        if !r.state.player(r.player_of(card)).deck.iter().any(|&held| r.card(held).kind == Kind::Spell) {
            for &summon in &m.cards {
                r.submit(silently(r, card).to(r.at(card)).summon(summon));
            }
        }
    });
    // Theobule: every card in your hand that can be replaced. These don't count as your replaces for the turn.
    gambit(T::ModifierOpeningGambitReplaceHand, |r, card, _| {
        let player = r.state.player(r.player_of(card));
        if player.deck.is_empty() || has(r.card(r.my_general(card)), T::PlayerModifierCannotReplace) {
            return;
        }
        for (slot, held) in player.hand.clone().into_iter().enumerate() {
            if held.is_some_and(|held| !has(r.card(held), T::ModifierCannotBeReplaced)) {
                r.submit(Request { slots: vec![slot], ..act(A::ReplaceCardFromHandAction).by(r.owner(card)).option(Opt::Forced) });
            }
        }
    });
    // Spriggin: three of one kind of animal beside your general, and three of another beside the enemy's.
    // The original puts all the free tiles in a random order first, then picks among those.
    gambit(T::ModifierOpeningGambitSpawnPartyAnimals, |r, card, m| {
        let mut animals = m.summon_one_of.clone();
        for general in [r.my_general(card), r.enemy_general(card)] {
            let summon = animals.remove(r.random_int(animals.len()));
            let tiles = pick_some(r, free_tiles_around(r, r.at(general)), 8);
            for to in pick_some(r, tiles, count_of(m)) {
                r.submit(act(A::PlayCardSilentlyAction).by(r.owner(general)).from(card).to(to).summon(summon));
            }
        }
    });
    gambit(T::ModifierOpeningGambitApplyModifiersToGeneral, give_affected);
    gambit(T::ModifierOpeningGambitDamageEnemiesNearShadowCreep, |r, card, m| {
        let is_close = |r: &R, unit: Ix| {
            let here = r.at(unit);
            is_my_creep(r, here, card) || r.ctx.all_tiles().any(|tile| is_adjacent(here, tile) && is_my_creep(r, tile, card))
        };
        let mut units = enemy_units(r, card);
        units.retain(|&unit| is_close(r, unit));
        for unit in units {
            r.damage(card, unit, m.amt());
        }
    });
    gambit(T::ModifierOpeningGambitBuffSelfByBattlePetsHandStats, |r, card, m| {
        let mut pets = r.state.hand_of(r.player_of(card));
        pets.retain(|&held| belongs_to(r.ctx, r.card(held), m.race.expect("a tribe")));
        let atk = pets.iter().map(|&pet| r.stats(pet).atk).sum();
        let max_hp = pets.iter().map(|&pet| r.stats(pet).max_hp).sum();
        apply(r, card, ModifierSpec::buff(Buffs::without_zeros(atk, max_hp)));
    });
    gambit(T::ModifierOpeningGambitSpawnEntityInEachCorner, |r, card, m| summon_among(r, card, m.summons(), 4, corners(r.ctx)));
    gambit(T::OpeningGambitTeleportAllNearby, |r, card, _| {
        for unit in units_around(r, card) {
            r.submit(act(A::RandomTeleportAction).by(r.owner(card)).from(unit));
        }
    });
    gambit(T::ModifierOpeningGambitDagona, |r, card, _| {
        let Some(eaten) = unit_still_at(r, r.at(card)).filter(|&unit| unit != card) else { return };
        if let Some(wish) = r.find(card, T::ModifierDyingWishDagona) {
            let summon_with = identity_of(r, eaten);
            let (summon, summon_for) = (Some(r.card(eaten).id), r.owner(eaten));
            let spec = Arc::make_mut(&mut r.modifier_mut(card, wish.index).spec);
            (spec.summon, spec.summon_with, spec.summon_for) = (summon, summon_with, summon_for);
        }
        r.submit(act(A::RemoveAction).by(r.owner(card)).on(eaten));
    });
    gambit(T::ModifierOpeningGambitDrawArtifactFromDeck, |r, card, m| {
        for artifact in pick_from_deck(r, r.player_of(card), Kind::Artifact, count_of(m), None) {
            r.submit(act(A::DrawCardAction).by(r.owner(card)).on(artifact));
        }
    });
    gambit(T::ModifierOpeningGambitRefreshArtifacts, |r, card, _| {
        r.submit(act(A::RefreshArtifactChargesAction).by(r.owner(card)).from(card).on(r.my_general(card)));
    });
    gambit(T::ModifierOpeningGambitRemoveRandomArtifact, |r, card, _| {
        let general = r.enemy_general(card);
        if !worn_artifacts(&r.state, r.card(general)).is_empty() {
            r.submit(act(A::RemoveRandomArtifactAction).on(general));
        }
    });
    // Anyone's, Bloodbound Spells included.
    gambit(T::ModifierOpeningGambitRetrieveMostRecentSpell, |r, card, m| {
        // Duelyst II's leaves out what another card cast silently, as Dark Bargain does with what it lets you choose.
        let is_silent = |spell: Ix| r.state.put_on_board.iter().any(|put| put.card == spell && put.ty == A::PlayCardSilentlyAction);
        let last = r.state.spells_cast.iter().rev().copied().find(|&spell| !(m.duelyst2 && is_silent(spell)));
        if let Some(last) = last {
            r.put_in_hand(card, r.card(last).id);
        }
    });
    gambit(T::ModifierOpeningGambitRetrieveRandomSpell, |r, card, _| {
        let mine = r.state.spells_cast.iter().copied().filter(|&spell| r.is_friend(spell, card)).collect();
        for spell in pick_some(r, mine, 1) {
            r.put_in_hand(card, r.card(spell).id);
        }
    });
    gambit(T::ModifierOpeningGambitMindwarp, |r, card, _| {
        let mut theirs = r.state.hand_of(opponent_of(r.owner(card)));
        theirs.retain(|&held| r.card(held).kind == Kind::Spell);
        for spell in pick_some(r, theirs, 1) {
            r.put_in_hand(card, r.card(spell).id);
        }
    });
    gambit(T::ModifierOpeningGambitPutCardInOpponentHand, |r, card, m| {
        r.submit(act(A::PutCardInHandAction).by(opponent_of(r.owner(card))).summon(m.summons()));
    });
    gambit(T::ModifierOpeningGambitSpawnCopiesOfEntityAnywhere, |r, card, m| {
        let tiles = pick_some(r, free_tiles(r), count_of(m));
        clone_onto(r, card, tiles);
    });
    gambit(T::ModifierOpeningGambitSpawnCopiesOfEntityNearby, |r, card, m| {
        let tiles = pick_some(r, free_tiles_around(r, r.at(card)), count_of(m));
        clone_onto(r, card, tiles);
    });
    gambit(T::ModifierOpeningGambitEquipArtifact, |r, card, m| r.submit(silently(r, card).to(r.at(card)).summon(m.summons())));
    // One for each minion of the tribe its owner has played from a hand, on free tiles anywhere.
    gambit(T::ModifierOpeningGambitSirocco, |r, card, m| {
        let played = of_its_tribe(r, card, m, &r.state.minions_played).len();
        for to in pick_some(r, free_tiles(r), played) {
            r.submit(silently(r, card).to(to).summon(m.summons()));
        }
    });
    // Dispels every other unit and takes the artifacts off both generals. The original asks for every
    // targetable card in play, and no tile can be targeted.
    gambit(T::ModifierOpeningGambitGoleminate, |r, card, _| {
        let mut units = units_on_board(r);
        units.retain(|&unit| unit != card && is_active(r.card(unit)));
        for unit in units {
            silence(r, unit);
            if r.is_general(unit) {
                r.submit(act(A::RemoveArtifactsAction).on(unit));
            }
        }
    });
    // Your dead minions of the tribe, latest turn first, as many as there are free tiles around it.
    gambit(T::ModifierOpeningGambitDeathKnell, |r, card, m| {
        let mut dead = r.fallen_minions(r.player_of(card));
        dead.retain(|&minion| belongs_to(r.ctx, r.card(minion), m.race.expect("a tribe")));
        shuffle(r, dead.len());
        for (to, minion) in pick_some(r, free_tiles_around(r, r.at(card)), dead.len()).into_iter().zip(dead) {
            r.submit(silently(r, card).to(to).summon(r.card(minion).id));
        }
    });
    gambit(T::ModifierOpeningGambitChangeSignatureCard, |r, card, m| {
        let general = r.my_general(card);
        r.card_mut(general).spell = m.card; // what a card in play makes of it still comes first
        let spell = spell_of(r.ctx, r.card(general));
        r.submit(Request { spell, ..act(A::GenerateSignatureCardAction).by(r.owner(card)) });
    });
    gambit(T::ModifierOpeningGambitRefreshSignatureCard, |r, card, _| {
        if spell_of(r.ctx, r.card(r.my_general(card))).is_some() {
            r.submit(act(A::ActivateSignatureCardAction).by(r.owner(card)));
        }
    });
    gambit(T::ModifierOpeningGambitGrandmasterVariax, |r, card, m| {
        let general = r.my_general(card);
        let spell = m.spells.get(&r.card(general).id).or(m.spells.get(&0)).copied();
        r.card_mut(general).spell = spell;
        r.submit(act(A::GenerateSignatureCardAction).by(r.owner(card)));
    });
    // Duelyst II's also brings back tokens and what died this turn, the latest first.
    gambit(T::ModifierOpeningGambitLifeGive, |r, card, m| {
        let theirs = r.state.turns_of.iter().rposition(|&whose| Some(whose) != r.owner(card)).map_or(-1, |turn| turn as i32);
        let of = |list: &[Vec<Ix>], turn: i32| usize::try_from(turn).ok().and_then(|turn| list.get(turn)).cloned().unwrap_or_default();
        let mut dead: Vec<Ix> = if m.duelyst2 {
            (theirs..=r.state.turn).rev().flat_map(|turn| of(&r.state.fallen, turn).into_iter().rev()).collect()
        } else {
            of(&r.state.fallen_by_cause, theirs)
        };
        dead.retain(|&minion| r.card(minion).removed && r.is_friend(minion, card));
        shuffle(r, dead.len());
        for (to, minion) in pick_some(r, free_tiles(r), dead.len()).into_iter().zip(dead) {
            r.submit(silently(r, card).to(to).summon(r.card(minion).id));
        }
    });
    gambit(T::ModifierOpeningGambitSpawnVanarTokensAroundGeneral, |r, card, m| {
        for to in pick_some(r, free_tiles_around(r, r.at(r.enemy_general(card))), 8) {
            let summon = r.pick(&m.summon_one_of);
            r.submit(silently(r, card).to(to).summon(summon));
        }
    });
    // Replicant: the first there is, at once.
    gambit(T::ModifierOpeningGambitDrawCopyFromDeck, |r, card, _| {
        let deck = &r.state.player(r.player_of(card)).deck;
        if let Some(&target) = deck.iter().find(|&&held| r.card(held).id == r.card(card).id) {
            r.submit(act(A::DrawCardAction).by(r.owner(card)).on(target).at_once());
        }
    });
    gambit(T::ModifierOpeningGambitProgressBuild, |r, card, _| progress_buildings(r, card));
    // Grapnel Paradigm: enemies in its row with 2 Attack or less.
    gambit(T::ModifierOpeningGambitSniperZen, |r, card, _| {
        let mut units = enemy_units(r, card);
        units.retain(|&unit| r.at(unit).y == r.at(card).y && !r.is_general(unit) && r.stats(unit).atk <= 2);
        for target in units {
            r.submit(act(A::SwapUnitAllegianceAction).on(target));
        }
    });
    // Progenitor: an Egg of each of your other minions behind it, if there is room.
    gambit(T::ModifierOpeningGambitProgenitor, |r, card, _| {
        let mut units = friends_of(r, card);
        units.retain(|&unit| r.card(unit).id != EGG && !r.is_general(unit) && r.at(unit) != r.at(card));
        for unit in units {
            let to = at(r.at(unit).x + if r.owner(card) == Some(0) { -1 } else { 1 }, r.at(unit).y);
            if r.ctx.on_board(to) && !is_blocked(r, to) {
                let egg = egg_of(r.card(unit).id, identity_of(r, unit));
                r.submit(silently(r, card).to(to).summon(EGG).with(vec![egg]));
            }
        }
    });
    // Qorrhlmaa: minions that cost this little now, from its owner's deck, then the opponent's.
    gambit(T::ModifierOpeningGambitRemoveCardsFromDecksByCost, |r, card, m| {
        for player in [r.player_of(card), opponent_of(r.owner(card))] {
            for target in r.state.player(player).deck.clone() {
                if r.is_unit(target) && cost_of(r.ctx, r.card(target)) <= m.amt() {
                    r.submit(act(A::RemoveCardFromDeckAction).on(target));
                }
            }
        }
    });
}
