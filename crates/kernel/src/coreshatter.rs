//! Coreshatter's abilities, apart from Intensify. As `coreshatter.ts`.

use crate::behaviour::*;
use crate::board::{create_card, is_blocked, is_doomed, unit_still_at, units_on_board};
use crate::lifecycle::{apply, identity_of};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, Request, act};
use crate::spawning::{free_tiles_around, pick_some};
use crate::types::*;
use crate::what::*;
use crate::when::*;

fn silently(r: &R, card: Ix) -> Request {
    act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card)
}
fn give_affected(r: &mut R, card: Ix, m: &M) {
    for general in affected(r, card, m) {
        r.give(general, &m.gives);
    }
}
/// Silently summons a random one of these cards from the deck beside a unit. The card is picked first, even if there is no room.
fn summon_one_of(r: &mut R, card: Ix, is_wanted: impl Fn(&R, &Card) -> bool) {
    let mut cards = r.state.player(r.player_of(card)).deck.clone();
    cards.retain(|&held| r.is_unit(held) && is_wanted(r, r.card(held)));
    for target in pick_some(r, cards, 1) {
        for to in pick_some(r, free_tiles_around(r, r.at(card)), 1) {
            r.submit(silently(r, card).to(to).on(target).option(Opt::FromDeck));
        }
    }
}

/// As an enemy is stunned, whether or not the stun takes hold.
fn stunning_enemy(run: impl Fn(&mut R, Ix, &M, Act) + S) -> Behaviour {
    let is_stun = |r: &R, card: Ix, _: &M, a: Act| {
        let action = r.action(a);
        action.ty == A::ApplyModifierAction
            && action.modifier.as_ref().is_some_and(|m| matches!(m.ty, T::ModifierStunned | T::ModifierStunnedVanar))
            && !r.is_friend(r.hit(a), card)
    };
    after(Phase::Before, is_stun, run)
}

fn leave(r: &mut R, card: Ix, _: &M) {
    if is_active(r.card(card)) {
        r.submit(act(A::RemoveAction).by(r.owner(card)).on(card).at_once());
    }
}
fn lose_crystal(r: &mut R, card: Ix, m: &M) {
    for general in affected(r, card, m) {
        r.submit(act(A::RemoveManaCoreAction).by(r.owner(general)).from(card).amount(m.amt()));
    }
}

/// Every tile from a unit to the edge of the board, in the direction of a tile in its row or column.
fn line_towards(ctx: &Context, from: Position, to: Position) -> Vec<Position> {
    if from.x != to.x && from.y != to.y {
        return Vec::new();
    }
    let step = if from.x == to.x { at(0, if to.y < from.y { -1 } else { 1 }) } else { at((to.x - from.x).signum(), 0) };
    (1..).map(|i| at(from.x + i * step.x, from.y + i * step.y)).take_while(|&tile| ctx.on_board(tile)).collect()
}

pub fn fill(table: &mut Table) {
    lyonar_and_songhai(table);
    vetruvian_and_abyssian(table);
    magmar_and_vanar(table);
    neutral(table);
}

fn lyonar_and_songhai(table: &mut Table) {
    table.set(T::ModifierBandingFlying, while_there(|r, card, _| beside_my_general(r, card)));
    table.set(T::ModifierBandedFlying, Behaviour::new().active_in(Works::Everywhere).limit(1)); // built on Flying in the original
    // Windcliffe Protector
    let protector = my_unit_dying(|r, card, m, a| {
        if Some(r.card(r.hit(a)).id) == m.card {
            r.submit(act(A::RemoveAction).by(r.owner(card)).on(card));
            r.submit(act(A::PlayCardAsTransformAction).by(r.owner(card)).to(r.at(card)).summon(m.summons()));
        }
    });
    table.set(T::ModifierFriendsguard, protector);
    let immolate = start_of_turn(|r, card, m| {
        let mut hurt = units_on_board(r);
        hurt.retain(|&unit| r.is_friend(unit, card) && !r.is_general(unit) && r.card(unit).damage > 0);
        for unit in hurt {
            r.heal(card, unit, m.amt());
            for enemy in enemies_around(r, unit) {
                r.damage(card, enemy, m.amt());
            }
        }
    });
    table.set(T::ModifierStartTurnWatchImmolateDamagedMinions, immolate);
    // Radiant Standard
    let standard = my_general_attacking(|r, card, m, _| summon_one_of(r, card, |r, c| cost_of(r.ctx, c) == m.amt()));
    table.set(T::ModifierMyGeneralAttackWatchSpawnRandomEntityFromDeck, standard);

    let has_moved = |r: &R, card: Ix, _: &M, a: Act| my_minions_moved(r, card, a).contains(&card);
    table.set(T::ModifierMyMoveWatchAnyReasonDrawCard, after(Phase::Action, has_moved, t(draw_for_me)));
    let ambush = backstabbing(|r, card, m, _| {
        summon_one_of(r, card, |r, c| cost_of(r.ctx, c) <= m.amt() && carries(c, T::ModifierBackstab));
    });
    table.set(T::ModifierBackstabWatchSummonBackstabMinion, ambush);
    table.set(T::ModifierBackstabWatchApplyPlayerModifiers, backstabbing(t(give_affected)));
    let aura = Behaviour::new().active_in(Works::Everywhere).lasting(true).limit(1);
    table.set(T::PlayerModifierTeamAlwaysBackstabbed, aura);
    // Counts as attacked from behind, wherever the attack comes from.
    let marked = Behaviour::new().modify(|r, card, _, a| {
        if is_attack(r.action(a).ty) && r.target_of(a) == Some(card) {
            r.action_mut(a).no_strikeback = true;
        }
    });
    table.set(T::ModifierAlwaysBackstabbed, marked);
    let is_ranged = |r: &R, _: Ix, _: &M, a: Act| has_kind(r.card(r.hit(a)), T::ModifierRanged);
    let buff_ranged = summoning_if(is_ranged, |r, _, m, a| r.give(r.hit(a), &m.gives));
    table.set(T::ModifierSummonWatchApplyModifiersToRanged, buff_ranged);
    table.set(
        T::ModifierMyAttackWatchApplyModifiers,
        attacking(|r, card, m, _| r.give(if m.affects.is_empty() { card } else { r.my_general(card) }, &m.gives)),
    );
    table.set(T::ModifierStartTurnWatchRemoveEntity, start_of_turn(leave).identity(Identity::Yes)); // Pandatentiary's Panddos
}

fn vetruvian_and_abyssian(table: &mut Table) {
    table.marks(&[T::ModifierEnemyCannotCastBBS]); // read by legality.rs
    // Khanuum-ka
    let guide = dying_wish(|r, card, m, _| {
        let player = r.owner(card);
        let is_guide = |r: &R, unit: Ix| {
            let c = r.card(unit);
            c.owner == player && !c.general && !is_doomed(r, unit) && belongs_to(r.ctx, c, m.race.expect("a tribe"))
        };
        let guides = units_on_board(r).into_iter().filter(|&unit| is_guide(r, unit)).collect();
        for target in pick_some(r, guides, 1) {
            r.submit(act(A::RemoveAction).by(player).on(target));
            r.submit(silently(r, card).to(r.at(target)).summon(m.summons()));
        }
    });
    table.set(T::ModifierDyingWishGoldenGuide, guide);
    let scarab = attacking(|r, card, m, a| {
        let target = r.at(r.hit(a));
        for to in line_towards(r.ctx, r.at(card), target) {
            if to != target {
                r.submit(silently(r, card).to(to).summon(m.summons()));
            }
        }
    });
    table.set(T::ModifierMyAttackWatchScarabBlast, scarab);
    let is_equipping = |r: &R, card: Ix, _: &M, a: Act| {
        let equips = matches!(r.action(a).ty, A::PlayCardFromHandAction | A::PlayCardAction | A::PlayCardSilentlyAction);
        equips && r.is_mine(a, card) && r.target_is(a, Kind::Artifact)
    };
    let equip = after(Phase::Action, is_equipping, |r, card, _, a| {
        let cost = cost_of(r.ctx, r.card(r.hit(a)));
        if cost > 0 {
            r.give_buff(card, &[(Stat::Atk, cost)]);
        }
    });
    table.set(T::ModifierEquipFriendlyArtifactWatchGainAttackEqualToCost, equip);
    let restore = start_of_turn(|r, card, _| r.submit(act(A::RestoreChargeToAllArtifactsAction).on(r.my_general(card))));
    table.set(T::ModifierStartTurnWatchRestoreChargeToArtifacts, restore);

    table.set(T::ModifierDyingWishApplyModifiersToGenerals, dying_wish(t(give_affected)));
    let reduce = dying_wish(|r, card, m, _| {
        let player = r.player_of(card);
        let mut held = r.state.hand_of(player);
        held.extend(&r.state.player(player).deck);
        for held in held {
            // A Snowchaser that would have one across the board counts too in Duelyst II.
            let is_return = |spec: &Spec| spec.ty == T::ModifierDyingWishPutCardInHandClean;
            let will_have = |other: &Modifier| m.duelyst2 && other.ty == T::ModifierInfiltrate && other.gives.iter().any(is_return);
            if r.card(held).modifiers.iter().any(|m| is_dying_wish(m) || will_have(m)) {
                r.give(held, &m.gives);
            }
        }
    });
    table.set(T::ModifierDyingWishReduceManaCostOfDyingWish, reduce);
    // Chittering Tiller. A general at the edge "moves" to where it is, but not if it is blocked.
    let tiller = opening_gambit(|r, card, _| {
        let general = r.enemy_general(card);
        let here = r.at(general);
        let front = in_front_of(r.card(general), here);
        let to = if !r.ctx.on_board(front) { Some(here) } else { Some(front).filter(|&front| unit_still_at(r, front).is_none()) };
        if let Some(to) = to {
            r.submit(act(A::TeleportAction).by(r.owner(card)).from(general).to(to));
        }
    });
    table.set(T::ModifierOpeningGambitMoveEnemyGeneralForward, tiller);
    // Gibbet
    let gibbet = attacking(|r, card, _, a| {
        let target = r.hit(a);
        if !r.is_general(target) {
            r.submit(act(A::KillAction).by(r.owner(card)).from(card).on(target));
            let with = identity_of(r, card);
            r.submit(silently(r, card).to(r.at(target)).summon(r.card(card).id).with(with));
        }
    });
    table.set(T::ModifierMyAttackMinionWatchKillTargetSummonThisOnSpace, gibbet.limit(1));
}

fn magmar_and_vanar(table: &mut Table) {
    // Mortar-maw
    let mortar = attacking(|r, card, _, a| {
        for unit in friends_around(r, r.hit(a)) {
            r.damage(card, unit, r.stats(card).atk);
        }
    });
    table.set(T::ModifierMyAttackWatchAreaAttack, mortar);
    // Or by weaker friends.
    let tough = Behaviour::new().limit(1).modify(|r, card, _, a| {
        let is_hit = is_damage(r.action(a).ty) && r.target_of(a) == Some(card);
        let Some(source) = r.source_of(a).filter(|&source| is_hit && r.is_unit(source) && !r.is_general(source)) else { return };
        if r.stats(source).atk < r.stats(card).atk {
            r.action_mut(a).multiplier = 0;
        }
    });
    table.set(T::ModifierImmuneToDamageByWeakerEnemies, tough);
    // Oropsisaur
    let is_other = |r: &R, card: Ix, _: &M, a: Act| {
        let Some(target) = r.target_of(a).filter(|&target| is_damage(r.action(a).ty) && target != card) else { return false };
        r.is_friend(target, card) && !r.is_general(target) && r.action(a).damage.unwrap_or_else(|| damage_of(r, a)) > 0
    };
    let grow_other = after(Phase::AfterCleanup, is_other, |r, _, _, a| grow(r, r.hit(a)));
    table.set(T::ModifierMyOtherMinionsDamagedWatchDamagedMinionGrows, grow_other);
    table.set(T::ModifierTakeDamageWatchOpponentDrawCard, damaged(|r, card, _, _| r.draw(opponent_of(r.owner(card)))));
    // Ready to act once it is there, unless it has already acted.
    let pseudo_rush = Behaviour::new().lasting(true).not_copied(true).limit(1).activated(|r, card, _| {
        if r.card(card).moves_made == 0 && r.card(card).attacks_made == 0 {
            r.submit(act(A::RefreshExhaustionAction).from(card).on(card));
        }
        r.submit(act(A::SetExhaustionAction).from(card).on(card));
    });
    table.set(T::ModifierPseudoRush, pseudo_rush);

    // Cloudcaller: until any turn ends. A second one in the turn leaves the spell to go back to as it was.
    let cloudcaller = opening_gambit(|r, card, m| {
        let general = r.my_general(card);
        let before = spell_of(r.ctx, r.card(general));
        if !has(r.card(general), T::PlayerModifierEndTurnWatchRevertBBS) {
            let revert = ModifierSpec::new(T::PlayerModifierEndTurnWatchRevertBBS);
            apply(r, general, ModifierSpec { duration_end_turn: Some(1), card: before, ..revert });
        }
        r.card_mut(general).spell = m.card;
        r.submit(act(A::GenerateSignatureCardAction).by(r.owner(card)));
    });
    table.set(T::ModifierOpeningGambitChangeSignatureCardForThisTurn, cloudcaller);
    let revert = Behaviour::new().active_in(Works::Everywhere).lasting(true).end_turn(|r, general, m| {
        if m.card.is_some() {
            r.card_mut(general).spell = m.card;
            r.submit(act(A::GenerateSignatureCardAction).by(r.owner(general)));
        }
    });
    table.set(T::PlayerModifierEndTurnWatchRevertBBS, revert);
    table.set(T::ModifierOpeningGambitDestroyManaCrystal, opening_gambit(lose_crystal));
    table.set(T::ModifierDyingWishDestroyManaCrystal, dying_wish(t(lose_crystal)));
    let crystal = opening_gambit(|r, card, _| r.submit(act(A::BonusManaCoreAction).by(r.owner(card)).from(card)));
    table.set(T::ModifierOpeningGambitBonusManaCrystal, crystal);
    table.set(T::ModifierEntersBattlefieldWatchApplyModifiers, Behaviour::new().activated(|r, card, m| r.give(card, &m.gives)));
    let transform = stunning_enemy(|r, card, m, _| take_place_of(r, card, m, card));
    table.set(T::ModifierEnemyStunWatchTransformThis, transform.shares_list(true));
    let recover = stunning_enemy(|r, card, _, _| {
        let hurt = r.card(card).damage;
        if hurt > 0 {
            r.heal_self(card, hurt);
        }
    });
    table.set(T::ModifierEnemyStunWatchFullyHeal, recover);
    // Wither
    let wither = Behaviour::new().start_turn(|r, card, m| {
        if Some(r.state.current) != r.owner(card) {
            leave(r, card, m);
        }
    });
    table.set(T::ModifierStartOpponentsTurnWatchRemoveEntity, wither);
    // Resonance Scythe
    let scythe = killing(|r, card, _, a| {
        if has_kind(r.card(r.hit(a)), T::ModifierStunned) {
            r.submit(act(A::RefreshExhaustionAction).from(card).on(card));
        }
    });
    table.set(T::ModifierKillWatchRefreshExhaustionIfTargetStunned, scythe);
}

/// Everything on a unit that grows does so now.
pub fn grow(r: &mut R, unit: Ix) {
    for index in r.those(unit, |m| m.active) {
        let m = r.m(unit, index);
        if let Some(grow) = &of(m.ty).grow {
            grow(r, unit, &m);
        }
    }
}

fn neutral(table: &mut Table) {
    table.set(T::ModifierEnemySpellWatchHealMyGeneral, enemy_casting_spell(t(heal_my_general)));
    // Alcuin Fugitive: the last one its owner cast, a Bloodbound Spell too, but none that a card cast.
    let fugitive = end_of_turn(|r, card, _| {
        if let Some(&last) = r.spells_cast_this_turn(r.player_of(card)).last() {
            r.put_in_hand(card, r.card(last).id);
        }
    });
    table.set(T::ModifierEndTurnWatchGainLastSpellPlayedThisTurn, fugitive);
    let hurt = dying_wish(|r, card, m, _| r.submit(act(A::DamageAction).by(r.owner(card)).on(r.my_general(card)).amount(m.amt())));
    table.set(T::ModifierDyingWishDamageGeneral, hurt);
    let shuffle = replacing(|r, card, m, _| r.submit(act(A::PutCardInDeckAction).by(r.owner(card)).summon(m.summons())));
    table.set(T::ModifierReplaceWatchShuffleCardIntoDeck, shuffle);
    let intercept = opponent_summoning(|r, card, m, a| {
        let unit = r.card(r.hit(a));
        let to = in_front_of(unit, unit.at);
        if r.ctx.on_board(to) && !is_blocked(r, to) {
            r.submit(silently(r, card).to(to).summon(m.summons()));
        }
    });
    table.set(T::ModifierOpponentSummonWatchSummonMinionInFront, intercept);
    // Mnemovore
    let mnemovore = summoning(|r, card, m, _| {
        for _ in 0..m.count.expect("a number of cards") {
            r.submit(act(A::BurnCardAction).by(opponent_of(r.owner(card))));
        }
    });
    table.set(T::ModifierSummonWatchBurnOpponentCards, mnemovore);
    // Scarzig: once it has killed something and lived, all its owner's Scarzigs grow up, wherever they are.
    let has_killed = |r: &R, card: Ix, _: &M, a: Act| {
        let Some(dead) = r.target_of(a).filter(|_| r.action(a).ty == A::DieAction && r.source_of(a) == Some(card)) else { return false };
        r.is_unit(dead) && dead != card && !r.is_friend(dead, card)
    };
    let scarzig = after(Phase::AfterCleanup, has_killed, |r, card, m, _| {
        let player = r.player_of(card);
        let same = |r: &R, other: Ix| r.card(other).id == r.card(card).id;
        for target in r.state.hand_of(player).into_iter().filter(|&held| same(r, held)).collect::<Vec<_>>() {
            r.submit(act(A::RemoveCardFromHandAction).on(target)); // done by whoever's turn it is, as are both for the deck
            r.submit(act(A::PutCardInHandAction).by(player).summon(m.summons()));
        }
        for target in r.state.player(player).deck.iter().copied().filter(|&held| same(r, held)).collect::<Vec<_>>() {
            r.submit(act(A::RemoveCardFromDeckAction).on(target));
            let grown = create_card(r, m.summons(), player, Vec::new());
            r.submit(act(A::PutCardInDeckAction).on(grown));
        }
        let mut units = units_on_board(r);
        units.retain(|&unit| r.is_friend(unit, card) && !r.is_general(unit) && !is_doomed(r, unit) && same(r, unit));
        for unit in units {
            let tired = as_tired_as(r.card(unit));
            r.submit(act(A::RemoveAction).by(player).on(unit));
            r.submit(act(A::PlayCardAsTransformAction).by(player).to(r.at(unit)).summon(m.summons()).with(vec![tired]));
        }
    });
    table.set(T::ModifierKillWatchAndSurviveScarzig, scarzig);
    // Hsuku: for whoever's turn is ending.
    let hsuku = end_of_every_turn(|r, card, m| {
        let mut others = units_on_board(r);
        others.retain(|&unit| r.owner(unit) == Some(r.state.current) && !r.is_general(unit) && unit != card);
        for target in pick_some(r, others, 1) {
            let buff = m.gives[r.random_int(m.gives.len())].clone();
            let ability = m.or_gives[r.random_int(m.or_gives.len())].clone();
            r.give(target, &[buff, ability]);
        }
    });
    table.set(T::ModifierEndTurnWatchAnyPlayerHsuku, hsuku);
}
