//! Abilities that only Duelyst II has. As `duelyst2.ts`, for those that are there.

use crate::behaviour::*;
use crate::board::*;
use crate::combat::NEUTRAL;
use crate::lifecycle::{apply, apply_from, identity_of, remove_given_to_self, remove_modifier};
use crate::modifiers::changed_cost_of;
use crate::names::{ActionType as A, ModifierType as T};
use crate::ongoing::as_many_as;
use crate::queries::*;
use crate::resolver::{M, R, Request, act};
use crate::rules::{MANA_TILE_ID, MECH};
use crate::spawning::*;
use crate::types::*;
use crate::what::*;
use crate::when::*;
use std::sync::Arc;

/// The unit a Shield Oracle takes damage for: a friend on the tile it faces.
fn in_front_of(r: &R, card: Ix) -> Option<Ix> {
    let here = r.at(card);
    let unit = unit_still_at(r, at(here.x + if r.owner(card) == Some(0) { 1 } else { -1 }, here.y))?;
    r.is_friend(unit, card).then_some(unit)
}

pub fn fill(table: &mut Table) {
    let single = || Behaviour::new().limit(1);
    table.set(T::ModifierImmuneToAttackIfNotDamaged, single()); // enforced by legality.rs
    table.set(T::ModifierImmuneToSpells, single()); // likewise
    table.marks(&[T::ModifierPreventAllHealing]); // enforced by the resolver
    when_hurt(table);
    deaths(table);
    gambits(table);
    mana(table);
    attacks(table);
    moves(table);
    turns(table);
    ongoing(table);
    healing_and_spells(table);
    mechaz0r(table);
    replacing_cards(table);
    patterns(table);
    shields(table);
    units(table);
    for_players(table);
    sisters(table);
    artifacts(table);
    odd_ones(table);
}

fn when_hurt(table: &mut Table) {
    let rhythmweaver = damaged(|r, card, _, _| {
        let player = r.player_of(card);
        for spell in pick_from_deck(r, player, Kind::Spell, 1, None) {
            r.submit(act(A::DrawCardAction).by(player).on(spell).at_once());
        }
    });
    table.set(T::ModifierTakeDamageWatchDrawSpell, rhythmweaver);

    // Shield Oracle: the damage is worked out before anything can react to it, and dealt to the Oracle instead.
    let oracle = Behaviour::new().modify(|r, card, _, a| {
        let action = r.action(a);
        if !is_damage(action.ty) || action.ty == A::HurtingDamageAction || action.target.is_none() || in_front_of(r, card) != action.target {
            return;
        }
        let amount = damage_of(r, a);
        if amount != 0 {
            let action = r.action_mut(a);
            (action.redirected, action.multiplier) = (amount, 0);
        }
    });
    let oracle = oracle.before(|r, card, _, a| {
        let action = r.action(a);
        if action.redirected != 0 && in_front_of(r, card) == action.target {
            r.submit(act(A::DamageAction).by(action.player).from(action.source).on(card).amount(action.redirected));
        }
    });
    table.set(T::modifierRedirectDamageInfront, oracle);

    let decapotheosis = damaged(|r, card, m, _| {
        if r.stats(card).hp <= 0 {
            return;
        }
        for to in plan_beside(r, card, m) {
            if any_unit_still_at(r, to).is_none() {
                let copy = clone_unit(r, card, r.player_of(card));
                r.submit(act(A::CloneEntityAction).by(r.owner(card)).from(card).to(to).on(copy));
            }
        }
    });
    table.set(T::ModifierTakeDamageWatchCloneSelf, decapotheosis);
}

fn deaths(table: &mut Table) {
    let siren = dying_wish(t(
        |r, card, m| if Some(r.state.current) == r.owner(card) { heal_my_general(r, card, m) } else { damage_enemy_general(r, card, m) },
    ));
    table.set(T::ModifierDyingWishHealOrDealDamage, siren);
    let reaper = dying_wish(|r, card, _, _| r.submit(act(A::TeleportAction).by(r.owner(card)).from(r.enemy_general(card)).to(r.at(card))));
    table.set(T::ModifierDyingWishTeleportGeneral, reaper);
    let rebirth = dying(|r, card, m, _| {
        let here = r.at(card);
        if !is_blocked(r, here) {
            let egg = ModifierSpec { summon: Some(r.card(card).id), ..ModifierSpec::new(T::ModifierD2Egg) };
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).to(here).summon(m.summons()).with(vec![Arc::new(egg)]));
        }
    });
    table.set(T::ModifierD2Rebirth, rebirth);
    let shrike = dying_wish(|r, card, m, _| r.submit(silently(r, card).to(r.at(card)).summon(m.summons())));
    table.set(T::ModifierDyingWishEquipArtifact, shrike);
    // Sarlac: stays dead if an aura there killed it, as it would again.
    let sarlac = dying_wish(|r, card, _, a| {
        let general = r.at(r.my_general(card));
        let behind = at(general.x + if r.owner(card) == Some(0) { -1 } else { 1 }, general.y);
        if r.ctx.on_board(behind) && !(behind == r.at(card) && r.is_by_aura(a)) {
            r.submit(act(A::PlayCardAction).by(r.owner(card)).from(card).to(behind).summon(r.card(card).id));
        }
    });
    table.set(T::ModifierDyingWishRespawnBehindGeneral, sarlac);
}

fn gambits(table: &mut Table) {
    let moebius = opening_gambit(|r, card, m| {
        let mana = available_mana(&r.state, r.player_of(card));
        for _ in 0..mana {
            buff_self(r, card, m);
        }
        r.submit(Request { cost: mana, ..act(A::Action) });
    });
    table.set(T::ModifierOpeningGambitBuffBySpendingMana, moebius);
    let tethermancer = opening_gambit(|r, card, _| {
        let tiles: Vec<Position> = r.state.board_cards().filter(|(_, c)| c.id == MANA_TILE_ID).map(|(_, c)| c.at).collect();
        for to in tiles {
            let tile = create_tile(r, MANA_TILE_ID, ModifierSpec::new(T::ModifierCollectableBonusMana));
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).on(tile));
        }
    });
    table.set(T::ModifierOpeningGambitReplenishManaTiles, tethermancer);
    // Aphotic Devourer: puts something in the place of each.
    let devourer = opening_gambit(|r, card, m| {
        let mut victims = friends_around(r, card);
        victims.retain(|&unit| !r.is_general(unit));
        for &unit in &victims {
            r.submit(act(A::KillAction).by(r.owner(card)).from(card).on(unit));
            r.submit(act(A::PlayCardAction).by(r.owner(card)).from(card).to(r.at(unit)).summon(m.summons()));
        }
        for _ in victims {
            buff_self(r, card, m);
        }
    });
    table.set(T::ModifierOpeningGambitSacrificeNearbyBuffSelfSpawnEntity, devourer);
    let matron = opening_gambit(|r, card, m| {
        for unit in units_beside(r, r.at(card)) {
            if r.is_friend(unit, card) {
                r.damage(card, unit, m.amt());
                r.give(unit, &m.gives);
            }
        }
    });
    table.set(T::ModifierOpeningGambitDamageAndApplyModifiers, matron);
    let sojourner = opening_gambit(|r, card, m| {
        let id = pick_from_pool(r, &m.summon_from, None);
        r.put_in_hand(card, id);
    });
    table.set(T::ModifierOpeningGambitAddRandomCardToHand, sojourner);
    let defender = opening_gambit(|r, card, m| {
        for _ in enemies_around(r, card) {
            r.give(card, &m.gives);
        }
    });
    table.set(T::ModifierOpeningGambitApplyModifiersToSelfByDynamicBoardCount, defender);
    let high_hand = opening_gambit(|r, card, m| {
        for _ in r.state.hand_of(opponent_of(r.owner(card))) {
            buff_self(r, card, m);
        }
    });
    table.set(T::ModifierOpeningGambitBuffSelfByHandCount, high_hand);
    let mogwai = opening_gambit(|r, card, m| {
        let friends = units_on_board(r).into_iter().filter(|&unit| r.is_friend(unit, card));
        let highest = friends.map(|unit| r.stats(unit).atk).max().unwrap_or(0);
        apply_from(r, card, Arc::new(ModifierSpec::buff(Buffs::without_zeros(highest, 0))), m);
    });
    table.set(T::ModifierOpeningGambitGainHighestAttack, mogwai);
    let refurbysher =
        opening_gambit(|r, card, _| r.submit(act(A::RestoreChargeToAllArtifactsAction).by(r.owner(card)).from(card).on(r.my_general(card))));
    table.set(T::ModifierOpeningGambitRestoreChargeToArtifacts, refurbysher);
}

fn mana(table: &mut Table) {
    // Worldcore Golem: dearer for each of your minions, and cheaper for each of theirs.
    let golem = Behaviour::new().limit(1).active_in(Works::In(&[Location::Hand, Location::Board])).counting(|r, card, m| {
        let minions = r.state.board_cards().filter(|(_, c)| c.kind == Kind::Unit && !c.general);
        let cost = minions.map(|(_, c)| if c.owner == r.owner(card) { 1 } else { -1 }).sum();
        if r.modifier(card, m.index).buff_of(Stat::ManaCost) != Some(cost) {
            Arc::make_mut(&mut r.modifier_mut(card, m.index).spec).buffs = Some(Buffs::of(&[(Stat::ManaCost, cost)]));
        }
    });
    table.set(T::ModifierAdjustManaCostByMinionsOnBoard, golem);
    let flash = start_of_turn(|r, card, m| {
        apply(r, card, ModifierSpec { bonus_mana: Some(m.amt()), duration_end_turn: Some(1), ..ModifierSpec::new(T::PlayerModifierManaModifier) });
    });
    table.set(T::PlayerModifierStartTurnGainBonusMana, flash.active_in(Works::Everywhere).lasting(true));
}

fn silently(r: &R, card: Ix) -> Request {
    act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card)
}
/// Whether this hasn't been used yet this turn. From now on it has.
fn first_time(r: &mut R, card: Ix, m: &M) -> bool {
    !std::mem::replace(&mut r.modifier_mut(card, m.index).used, true)
}
/// The unit that did this damage, if one did.
fn blow_from(r: &R, card: Ix, a: Act) -> Option<Ix> {
    let action = r.action(a);
    action.source.filter(|&source| is_damage(action.ty) && action.target == Some(card) && r.is_unit(source))
}

fn attacks(table: &mut Table) {
    // Thief of Moments: your general's attacks count too, and only the first of the turn.
    let thief = Behaviour::new().start_turn(|r, card, m| r.modifier_mut(card, m.index).used = false);
    let thief = thief.action(|r, card, m, a| {
        let action = r.action(a);
        let is_mine = action.source.is_some_and(|source| r.is_friend(source, card));
        if action.ty == A::AttackAction && action.parent.is_none() && is_mine && first_time(r, card, m) {
            r.put_in_hand(card, m.summons());
        }
    });
    table.set(T::ModifierAttackWatchThiefOfMoments, thief);
    let shade = Behaviour::new().active_in(Works::Everywhere).after(|r, card, _, a| {
        if is_attack(r.action(a).ty) && r.target_of(a) == Some(card) {
            r.submit(act(A::RemoveAction).by(r.owner(card)).from(card).on(card));
        }
    });
    table.set(T::ModifierDisappearIfAttacked, shade);
    let oserix = Behaviour::new().modify(|r, card, _, a| {
        let is_my_general = |source: Ix| r.is_general(source) && r.is_friend(source, card);
        if is_damage(r.action(a).ty) && r.source_of(a).is_some_and(is_my_general) {
            r.action_mut(a).multiplier *= 2;
        }
    });
    table.set(T::ModifierGeneralDealsDoubleDamage, oserix);
    // War Talon: what is left over goes to the enemy general.
    let talon = dealing_damage(|r, card, _, a| {
        let target = r.hit(a);
        let left_over = r.card(target).damage - r.stats(target).max_hp;
        if is_attack(r.action(a).ty) && left_over > 0 && !r.is_general(target) {
            r.damage(card, r.enemy_general(card), left_over);
        }
    });
    table.set(T::ModifierDealDamageWhileAttackingWatchTrampleGeneral, talon);
    table.set(T::ModifierDealDamageWatchHealMyGeneralDynamic, dealing_damage(|r, card, _, a| r.heal(card, r.my_general(card), damage_of(r, a))));
    let trail = dealing_damage(|r, card, m, a| r.submit(silently(r, card).to(r.at(r.hit(a))).summon(m.summons())));
    table.set(T::ModifierDealDamageWatchSpawnEntityOnTarget, trail);
    table.marks(&[T::ModifierCanOnlyAttackGeneral]); // enforced by legality.rs
    table.set(T::ModifierMyAttackWatchHealGeneral, attacking(t(heal_my_general)));
    let is_strike_back = |r: &R, card: Ix, _: &M, a: Act| {
        let action = r.action(a);
        action.ty == A::AttackAction && action.source == Some(card) && action.trigger == Some(T::ModifierStrikeback)
    };
    let purgatos = after(Phase::Action, is_strike_back, |r, card, m, _| {
        r.submit(act(A::DamageAction).by(r.owner(card)).on(r.enemy_general(card)).amount(m.amt()));
    });
    table.set(T::ModiferMyCounterattackWatchDamageGeneral, purgatos);
    // Wolfraven
    let wolfraven = Behaviour::new().limit(1).modify(|r, card, m, a| {
        if blow_from(r, card, a).is_some_and(|unit| r.stats(unit).atk >= m.amt()) {
            r.action_mut(a).multiplier = 0;
        }
    });
    table.set(T::ModifierImmuneToDamageFromHigherAttack, wolfraven);
    let ice = Behaviour::new().limit(1).action(|r, card, _, a| {
        if let Some(unit) = blow_from(r, card, a).filter(|&unit| !r.is_general(unit) && units_around(r, card).contains(&unit)) {
            apply(r, unit, ModifierSpec::new(T::ModifierStunnedVanar));
        }
    });
    table.set(T::ModifierStunWhenDamaged, ice);
    table.set(T::ModifierTakeDamageWatchApplyModifiers, damaged(|r, card, m, _| r.give(card, &m.gives)));
    // Blaze Hound: cheaper for the turn once the enemy general has been hurt.
    let hound = Behaviour::new().active_in(Works::In(&[Location::Hand, Location::Deck])).action(|r, card, m, a| {
        let is_enemy_general = |target: Ix| r.is_general(target) && !r.is_friend(target, card);
        if hurts(r.action(a)) && r.target_of(a).is_some_and(is_enemy_general) && r.given_to_self(card, m.index).is_empty() {
            buff_self(r, card, m);
        }
    });
    table.set(T::ModifierApplyModifiersToSelfIfGeneralDamagedThisTurn, hound);
}

fn moves(table: &mut Table) {
    fn moving_at_all(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
        after(Phase::Action, |r, card, _, a| units_moved(r, a).any(|unit| unit == card), t(run))
    }
    let crane = moving_at_all(|r, card, _| {
        if r.stats(card).atk <= 2 {
            r.give_buff(card, &[(Stat::Atk, 2)]);
        } else {
            r.give_buff(card, &[(Stat::Atk, -2)]);
            r.draw(r.owner(card));
        }
    });
    table.set(T::ModifierMyMoveWatchAnyReasonCrane, crane);
    table.set(T::ModifierMyMoveWatchAnyReasonApplyModifiers, moving_at_all(buff_my_minions_near));
    // Timecloak Coiler's: a buff until it moves.
    let still = moving_at_all(|r, card, m| remove_modifier(r, card, m.index)).activated(|r, card, m| {
        for spec in &m.gives {
            apply_from(r, r.my_general(card), spec.clone(), m);
        }
    });
    table.set(T::ModifierMyMoveWatchAnyReasonRemoveModifier, still);
}

fn turns(table: &mut Table) {
    table.set(
        T::ModifierOpeningGambitExecuteSpellEffect,
        opening_gambit(|r, card, m| {
            r.submit(act(A::PlayCardAction).by(r.owner(card)).from(card).to(r.at(card)).summon(m.summons()));
        }),
    );
    table.set(T::ModifierOpeningGambitActivateFollowupsOnlyIfSpellsPlayed, opening_gambit(|_, _, _| {}));
    table.set(T::ModifierGateway, start_of_turn(play_next));
    // Gone from your hand or deck as your turn ends. Can't be replaced either: see legality.rs.
    let fading = end_of_turn(|r, card, _| {
        let ty = if r.card(card).location == Location::Hand { A::RemoveCardFromHandAction } else { A::RemoveCardFromDeckAction };
        r.submit(act(ty).on(card));
    });
    table.set(T::ModifierFading, fading.active_in(Works::In(&[Location::Hand, Location::Deck])).limit(1).lasting(true));
    let xerroloth = start_of_turn(|r, card, m| {
        r.submit(act(A::DamageAction).by(r.owner(card)).on(r.my_general(card)).amount(m.amt()));
        r.heal(card, card, m.amt());
    });
    table.set(T::ModifierStartTurnWatchStealGeneralHealth, xerroloth);
    // Cinderbeast, on both players' turns.
    let cinders = Behaviour::new().start_turn(|r, card, m| {
        damage_my_general(r, card, m);
        damage_enemy_general(r, card, m);
    });
    table.set(T::ModifierStartTurnWatchDamageBothGenerals, cinders);
    // Unstable Leviathan: anyone, itself included.
    let leviathan = end_of_turn(|r, card, m| {
        let units = units_on_board(r);
        let unit = r.pick(&units);
        r.damage(card, unit, m.amt());
        if r.is_friend(unit, card) {
            r.give(unit, &m.gives);
        }
    });
    table.set(T::ModifierEndTurnWatchDamageAndBuffRandom, leviathan);
    let monument = end_of_every_turn(|r, card, m| {
        for player in [0, 1] {
            r.heal(card, r.state.general_of(player), m.amt());
        }
    });
    table.set(T::ModifierEndTurnWatchHealGenerals, monument);
    let recombobulus = end_of_turn(|r, card, m| {
        if available_mana(&r.state, r.player_of(card)) > 0 {
            r.give(card, &m.gives);
        }
    });
    table.set(T::ModifierEndTurnWatchUnspentManaApplyModifiers, recombobulus);
    // Astral Crusader, on both players' turns.
    let crusader = Behaviour::new()
        .start_turn(|r, card, _| r.submit(act(A::SwapUnitsAction).by(r.owner(card)).from(r.my_general(card)).on(r.enemy_general(card))));
    table.set(T::ModifierStartTurnWatchSwapGenerals, crusader);
    table.set(T::ModifierEndTurnWatchSpawnD2Egg, end_of_turn(summon_next));
    table.set(T::ModifierEndTurnWatchApplyModifiersToGeneral, end_of_turn(|r, card, m| r.give(r.my_general(card), &m.gives)));
}

/// Units on these tiles, seen from one of them.
fn units_in(r: &R, centre: Position, tiles: &[Position]) -> Vec<Ix> {
    tiles.iter().filter_map(|tile| any_unit_still_at(r, at(centre.x + tile.x, centre.y + tile.y))).collect()
}

fn mechaz0r(table: &mut Table) {
    // Only for show.
    table.set(T::ModifierScreenshakeOnSummon, Behaviour::new().active_in(Works::Everywhere));
    table.set(T::ModifierAttackWithBigX, Behaviour::new().limit(1));
    let part = dying_wish(|r, card, m, _| {
        let general = r.my_general(card);
        r.give(general, &m.gives);
        for _ in 0..mechaz0r_progress(r.card(general), false) / 5 {
            if r.state.player(r.player_of(card)).hand.iter().any(Option::is_none) {
                r.put_in_hand(card, m.summons());
                apply(r, general, ModifierSpec::new(T::PlayerModifierMechazorSummoned));
            }
        }
    });
    table.set(T::ModifierDyingWishApplyD2MechazorPlayerModifiers, part);
}

fn replacing_cards(table: &mut Table) {
    // White Widow
    let widow = replacing(|r, card, m, _| {
        for option in [Some(Opt::OnlyGenerals), None] {
            r.submit(Request { option, ..act(A::RandomDamageAction).by(r.owner(card)).from(card).amount(m.amt()) });
        }
    });
    table.set(T::ModifierReplaceWatchExecuteActions, widow);
    let dreamgazer = replacing(|r, card, _, a| {
        if r.action(a).replaced != Some(card) {
            return;
        }
        let general = r.my_general(card);
        let behind = at(r.at(general).x + if r.owner(card) == Some(0) { -1 } else { 1 }, r.at(general).y);
        if r.ctx.on_board(behind) && !is_blocked(r, behind) {
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).to(behind).on(card));
            r.damage(card, general, 2);
        }
    });
    let held = Works::In(&[Location::Hand, Location::Deck]);
    table.set(T::ModifierSummonSelfBehindOnReplaceAndDamageGeneral, dreamgazer.active_in(held));
}

fn patterns(table: &mut Table) {
    let hurt_enemies_in_column = |r: &mut R, card: Ix, m: &M| {
        let x = r.at(card).x;
        for unit in (0..5).filter_map(|y| any_unit_still_at(r, at(x, y))).collect::<Vec<_>>() {
            if !r.is_friend(unit, card) {
                r.damage(card, unit, m.amt());
            }
        }
    };
    table.set(T::ModifierReplaceWatchDamagePattern, replacing(t(hurt_enemies_in_column)));
    table.set(T::ModifierSpellWatchDamagePattern, casting_spell(t(hurt_enemies_in_column)));
    // Capricious Marauder: every enemy minion diagonally from what it attacks.
    let marauder = attacking(|r, card, m, a| {
        for unit in units_in(r, r.at(r.hit(a)), &m.tiles) {
            if !r.is_general(unit) && !r.is_friend(unit, card) {
                r.submit(act(A::KillAction).by(r.owner(card)).from(card).on(unit));
            }
        }
    });
    table.set(T::ModifierMyAttackWatchKillPattern, marauder);
    let aratha = attacking(|r, card, m, a| {
        for unit in units_beside(r, r.at(r.hit(a))) {
            if !r.is_friend(unit, card) {
                r.submit(act(A::DamageAction).by(r.owner(card)).on(unit).amount(m.amt()));
            }
        }
    });
    table.set(T::ModifierMyAttachWatchDamageUnits, aratha);
    // Riftwalker: the first unit in each direction, whoever's it is.
    let riftwalker = opening_gambit(|r, card, m| {
        let here = r.at(card);
        let first = |(dx, dy): (i32, i32)| {
            (1..).map(|i| at(here.x + i * dx, here.y + i * dy)).take_while(|&tile| r.ctx.on_board(tile)).find_map(|tile| unit_still_at(r, tile))
        };
        let struck: Vec<Ix> = [(-1, 0), (1, 0), (0, 1), (0, -1)].into_iter().filter_map(first).collect();
        for unit in struck {
            r.submit(act(A::DamageAction).by(r.owner(card)).on(unit).amount(m.amt()));
        }
    });
    table.set(T::ModifierOpeningGambitDamageClosestAdjacent, riftwalker);
    // Boulder Breacher: each of your other Golems, and all that stand next to it, which are hit by the Golem.
    let breacher = opening_gambit(|r, card, m| {
        for golem in all_units(r) {
            if golem == card || !r.is_friend(golem, card) || !belongs_to(r.ctx, r.card(golem), m.race.expect("a tribe")) {
                continue;
            }
            r.damage(card, golem, m.amt());
            for unit in units_around(r, golem) {
                r.submit(act(A::DamageAction).by(r.owner(card)).from(golem).on(unit).amount(m.amt()));
            }
        }
    });
    table.set(T::ModifierOpeningGambitDealDamageAndSplash, breacher);
    // Temporal Sage, Lily: pushes away what it faces, or hurts both if something is in the way.
    let lily = opening_gambit(|r, card, m| {
        let ahead = in_front_of_tile(r, card, 1);
        let Some(unit) = unit_still_at(r, ahead) else { return };
        let beyond = in_front_of_tile(r, card, 2);
        let Some(other) = any_unit_still_at(r, beyond).or_else(|| queued_unit_at(r, beyond)) else {
            return r.submit(act(A::TeleportAction).by(r.owner(card)).from(unit).to(beyond));
        };
        for struck in [unit, other] {
            r.submit(act(A::DamageAction).by(r.owner(card)).on(struck).amount(m.amt()));
        }
    });
    table.set(T::ModifierOpeningGambitFate, lily);
    let abomination = Behaviour::new().action(|r, card, _, _| {
        let units = units_around(r, card);
        if units.len() == 8 {
            for unit in units {
                r.submit(act(A::KillAction).by(r.owner(card)).from(card).on(unit));
            }
        }
    });
    table.set(T::ModifierSurroundedWatchKillAll, abomination);
}
/// The tile so many steps ahead of where a card stands.
fn in_front_of_tile(r: &R, card: Ix, steps: i32) -> Position {
    let here = r.at(card);
    at(here.x + if r.owner(card) == Some(0) { steps } else { -steps }, here.y)
}

fn ongoing(table: &mut Table) {
    table.set(
        T::ModifierSituationalBuffSelfIfHaveTribe,
        while_there(|r, card, m| friends_of(r, card).into_iter().any(|unit| belongs_to(r.ctx, r.card(unit), m.race.expect("a tribe")))),
    );
    table.set(
        T::ModifierBuffSelfOnManaAmount,
        while_there(|r, card, m| mana_crystals(&r.state, r.player_of(card)) >= m.amt()).active_in(Works::Everywhere),
    );
    let set_cost = |r: &mut R, card: Ix, m: &M| {
        let cost = (mana_crystals(&r.state, r.player_of(card)) >= 9).then_some(1);
        if r.modifier(card, m.index).rare.as_ref().and_then(|rare| rare.cost) != cost {
            r.modifier_mut(card, m.index).rare_mut().cost = cost;
        }
    };
    let krazed = Behaviour::new().limit(1).active_in(Works::Everywhere).counting(set_cost).start_turn(set_cost);
    table.set(T::ModifierCostBasedOnAvailableMana, krazed);
    // An ability it looks for counts even while it isn't working.
    let as_reached = as_many_as(|r, card, m| {
        let whom = m.reaching.as_ref().expect("whom it counts");
        let units = covered_by(r, card, &Aura { having: None, ..Aura::clone(whom) });
        units.into_iter().filter(|&unit| whom.having.is_none_or(|ty| carries(r.card(unit), ty))).count()
    });
    table.set(T::ModifierApplyModifiersToSelfByDynamicBoardCount, as_reached);
}

fn healing_and_spells(table: &mut Table) {
    let mending = |run: fn(&mut R, Ix, &M)| {
        healing(move |r, card, m, a| {
            if !r.is_general(r.hit(a)) {
                run(r, card, m);
            }
        })
    };
    table.set(T::ModifierHealMinionWatchPutCardInHand, mending(|r, card, m| r.put_in_hand(card, m.summons())));
    // Avatar of the Zenith: the original picks up to eight free tiles at random, then picks among those.
    let zenith = mending(|r, card, m| {
        let tiles = pick_some(r, free_tiles_around(r, r.at(card)), 8);
        for to in pick_some(r, tiles, 1) {
            r.submit(silently(r, card).to(to).summon(m.summons()));
        }
    });
    table.set(T::ModifierHealMinionWatchSummonNearby, zenith);
    let owlbeast = casting_spell(|r, card, m, _| {
        for unit in friends_of(r, card) {
            if belongs_to(r.ctx, r.card(unit), m.race.expect("a tribe")) {
                r.give(unit, &m.gives);
            }
        }
    });
    table.set(T::ModifierSpellWatchBuffOtherAlliesByRace, owlbeast);
    // Komodo Scavenger: however the artifact came.
    let scavenger = Behaviour::new().action(|r, card, m, a| {
        if is_play(r.action(a).ty) && r.target_is(a, Kind::Artifact) && r.is_mine(a, card) {
            let cost = cost_of(r.ctx, r.card(r.hit(a)));
            apply(r, card, ModifierSpec::buff(Buffs::without_zeros(cost, 0)));
            remove_modifier(r, card, m.index);
        }
    });
    table.set(T::ModifierGiveStatsOnPlayArtifactSingleUse, scavenger);
    // Divine Bond's: read as a rebased stat, so all this does is keep up.
    fn follow_health(r: &mut R, card: Ix, m: &M) {
        let hp = r.stats(card).hp.max(0);
        let modifier = r.modifier(card, m.index);
        if modifier.counted() != Some(hp) {
            r.modifier_mut(card, m.index).rare_mut().counted = Some(hp);
        }
        let modifier = r.modifier(card, m.index);
        if modifier.rebased.contains(&Stat::Atk) && modifier.buff_of(Stat::Atk) != Some(hp) {
            Arc::make_mut(&mut r.modifier_mut(card, m.index).spec).buffs = Some(Buffs::of(&[(Stat::Atk, hp)]));
        }
    }
    let bond = after(Phase::Action, |r, card, _, a| is_damage(r.action(a).ty) && r.action(a).target == Some(card), t(follow_health));
    table.set(T::ModifierAttackEqualsHealth, bond.limit(1).active_in(Works::In(&[Location::Board])).counting(follow_health));
    table.set(T::ModifierCannotBePlayedCataclysm, Behaviour::new().active_in(Works::Everywhere)); // read by legality.rs
    let pact = after(
        Phase::Action,
        |r, card, _, a| r.action(a).ty == A::PlayCardFromHandAction && r.is_mine(a, card) && r.target_is(a, Kind::Unit),
        |r, card, _, _| r.draw(r.owner(card)),
    );
    table.set(T::PlayerModifierAncestralPact, pact.active_in(Works::Everywhere).lasting(true));
    // Songweaver: once you have played a minion, a spell and an artifact in one turn.
    let songweaver = Behaviour::new().end_turn(|r, card, m| r.modifier_mut(card, m.index).rare_mut().cards_left = None);
    let songweaver = songweaver.action(|r, card, m, a| {
        if r.action(a).ty != A::PlayCardFromHandAction || !r.is_mine(a, card) {
            return;
        }
        let kind = r.card(r.hit(a)).kind as u32;
        let played = r.modifier_mut(card, m.index).rare_mut().cards_left.get_or_insert_default();
        if !played.contains(&kind) {
            played.push(kind);
        }
        if played.len() == 3 {
            played.clear();
            draw_for_me(r, card, m);
        }
    });
    table.set(T::ModifierSongweaver, songweaver);
    // Emissary of Chaos: shuffles what the cards in a player's hand cost as printed.
    let emissary = Behaviour::new().active_in(Works::Everywhere).attached(|r, card, _| {
        let hand = r.state.hand_of(r.player_of(card));
        let costs: Vec<i32> = hand.iter().map(|&held| r.ctx.definition(r.card(held).id).cost).collect();
        let costs = pick_some(r, costs, hand.len());
        for (held, cost) in hand.into_iter().zip(costs) {
            let change = ModifierSpec { rebased: vec![Stat::ManaCost], ..ModifierSpec::buff(Buffs::of(&[(Stat::ManaCost, cost)])) };
            apply(r, held, ModifierSpec { ty: T::ModifierManaCostChange, ..change });
        }
    });
    table.set(T::ModifierPermuteHandCosts, emissary);
    // Vindicator. Despite the name it only ever does so once.
    let vindicator = summoning_if(
        |r, card, _, a| r.action(a).to.is_some_and(|to| is_adjacent(r.at(card), to)),
        |r, card, m, a| {
            r.give(r.hit(a), &m.gives);
            remove_modifier(r, card, m.index);
        },
    );
    table.set(T::ModifierSummonWatchNearbyApplyModifiersOncePerTurn, vindicator);
}

/// What a card was made with beyond what is printed on it.
fn made_with(r: &R, card: Ix) -> Vec<Spec> {
    let printed = &r.ctx.definition(r.card(card).id).abilities;
    let is_basic = |ty: T| matches!(ty, T::ModifierStrikeback | T::PlayerModifierBattlePetManager);
    let is_extra = |m: &&Modifier| m.inherent && !is_basic(m.ty) && !printed.iter().any(|ability| ability.ty == m.ty);
    r.card(card).modifiers.iter().filter(is_extra).map(|m| m.spec.clone()).collect()
}
/// The unit whose ability gave a modifier.
pub fn giver_of(r: &R, given: &Modifier) -> Option<Ix> {
    let parent = given.parent?;
    r.state.board_cards().find(|(_, c)| c.modifiers.iter().any(|m| m.index == parent)).map(|(ix, _)| ix)
}

fn shields(table: &mut Table) {
    fn absorbed(r: &R, card: Ix, m: &M) -> Option<i32> {
        r.modifier(card, m.index).rare.as_ref()?.absorbed
    }
    // Barrier: the first time it would be damaged or destroyed, it isn't.
    let shield = Behaviour::new().limit(1).not_copied(true).modify(|r, card, m, a| {
        let ty = r.action(a).ty;
        if (is_damage(ty) || ty == A::KillAction) && r.target_of(a) == Some(card) && absorbed(r, card, m).is_none() {
            let action = r.action_mut(a);
            (action.multiplier, action.ignored) = (0, true);
            let index = action.index;
            r.modifier_mut(card, m.index).rare_mut().absorbed = Some(index);
        }
    });
    let shield = shield.after_cleanup(|r, card, m, a| {
        if absorbed(r, card, m) == Some(r.action(a).index) {
            for index in r.those(card, |m| m.ty == T::ModifierShield) {
                remove_modifier(r, card, index);
            }
        }
    });
    table.set(T::ModifierShield, shield);
    let armored = Behaviour::new().limit(1).active_in(Works::Everywhere).activated(|r, card, _| apply(r, card, ModifierSpec::new(T::ModifierShield)));
    table.set(T::ModifierArmored, armored);
    let armorsmith = Behaviour::new().active_in(Works::Everywhere).lasting(true).action(|r, card, m, a| {
        if !changed_cost_of(r, m, a) {
            return;
        }
        let Some(giver) = giver_of(r, r.modifier(card, m.index)) else { return };
        for index in r.those(giver, |m| m.ty == T::ModifierShield) {
            remove_modifier(r, giver, index);
        }
    });
    table.set(T::PlayerModifierManaModifierUseModifier, armorsmith);
    // Bubblesmith's bubble: all but 1 of the first damage.
    let bubble = Behaviour::new().modify(|r, card, m, a| {
        let damage = damage_of(r, a);
        if is_damage(r.action(a).ty) && r.target_of(a) == Some(card) && damage > 0 && absorbed(r, card, m).is_none() {
            let action = r.action_mut(a);
            action.absorbed += damage - 1;
            let index = action.index;
            r.modifier_mut(card, m.index).rare_mut().absorbed = Some(index);
        }
    });
    let bubble = bubble.after_cleanup(|r, card, m, a| {
        if absorbed(r, card, m) == Some(r.action(a).index) {
            if r.action(a).damage.unwrap_or(0) > 0 {
                remove_modifier(r, card, m.index);
            } else {
                r.modifier_mut(card, m.index).rare_mut().absorbed = None; // something else kept the damage out
            }
        }
    });
    table.set(T::ModifierReduceDamageToOne, bubble);
    let adjust = Behaviour::new().modify(|r, card, m, a| {
        if is_damage(r.action(a).ty) && r.source_of(a) == Some(card) && r.target_of(a).is_some_and(|unit| r.is_unit(unit) && !r.is_general(unit)) {
            r.action_mut(a).absorbed -= m.amt();
        }
    });
    table.set(T::ModifierDamageDealtAdjustment, adjust);
}

fn units(table: &mut Table) {
    // Echo Mage: once a turn, another of the spell you cast, for 1 mana and gone at the end of the turn.
    let echo = while_there(|r, card, _| beside_my_general(r, card)).start_turn(|r, card, m| r.modifier_mut(card, m.index).used = false);
    let echo = echo.after(|r, card, m, a| {
        let modifier = r.modifier(card, m.index);
        if modifier.used || !modifier.active || !beside_my_general(r, card) || !is_casting(r, r.action(a)) || !r.is_mine(a, card) {
            return;
        }
        r.modifier_mut(card, m.index).used = true;
        let cost = ModifierSpec { rebased: vec![Stat::ManaCost], ..ModifierSpec::buff(Buffs::of(&[(Stat::ManaCost, 1)])) };
        let spell = r.hit(a);
        let mut with = made_with(r, spell); // comes along
        with.push(Arc::new(ModifierSpec::new(T::ModifierFading)));
        with.push(Arc::new(ModifierSpec { ty: T::ModifierManaCostChange, ..cost }));
        let id = r.card(spell).id;
        r.submit(act(A::PutCardInHandAction).by(r.owner(card)).from(card).summon(id).with(with));
    });
    table.set(T::ModifierBandingSpellWatchInstantReplay, echo);
    table.set(T::ModifierBandingWrapper, while_there(|r, card, _| beside_my_general(r, card)));
    let daybreaker = end_of_turn(|r, card, _| {
        if r.cards_played() >= 3 {
            for unit in units_on_board(r) {
                if r.is_friend(unit, card) && !r.is_general(unit) {
                    r.give_buff(unit, &[(Stat::Atk, 1), (Stat::MaxHp, 1)]);
                }
            }
        }
    });
    table.set(T::ModifierEndTurnWatchCadenceCorporal, daybreaker);
    let zendo = end_of_turn(|r, card, m| {
        for unit in enemy_units(r, card) {
            let behind = in_front_of_tile(r, unit, -1);
            if r.ctx.on_board(behind) && !is_blocked(r, behind) {
                r.submit(silently(r, card).to(behind).summon(m.summons()));
            }
        }
    });
    table.set(T::ModifierEndTurnWatchSummonMinionInFrontAndBehind, zendo);
    // Until it attacks, or your next turn.
    let meditate = Behaviour::new().action(|r, card, m, a| {
        if units_moved(r, a).any(|unit| unit == card) {
            buff_self(r, card, m);
        } else if is_chosen_attack(r.action(a), card) || is_forced_attack(r.action(a), card) {
            remove_given_to_self(r, m);
        }
    });
    let meditate = meditate.start_turn(|r, card, m| {
        if Some(r.state.current) == r.owner(card) {
            remove_given_to_self(r, m);
        }
    });
    table.set(T::ModifierMeditate, meditate);
    let bomber = opening_gambit(|r, card, m| {
        let tiles: Vec<Ix> = r.state.board_cards().filter(|(_, c)| c.kind == Kind::Tile).map(|(ix, _)| ix).collect();
        for tile in tiles {
            if Some(r.card(tile).id) != m.card || !r.is_friend(tile, card) {
                continue;
            }
            for unit in units_in(r, r.at(tile), &m.tiles) {
                if !r.is_friend(unit, card) {
                    r.submit(act(A::DamageAction).by(r.owner(card)).on(unit).amount(2));
                }
            }
        }
    });
    table.set(T::ModifierOpeningGambitAbyssalBomber, bomber);
    // Rook: runs ahead until something is in the way, and hits it as hard as it has run far.
    let rook = opening_gambit(|r, card, _| {
        let is_provoking = |&unit: &Ix| !r.is_friend(unit, card) && has(r.card(unit), T::ModifierProvoke);
        if units_beside(r, r.at(card)).iter().any(is_provoking) {
            return;
        }
        let ahead = (1..).map(|steps| in_front_of_tile(r, card, steps)).take_while(|&tile| r.ctx.on_board(tile));
        let ahead: Vec<Option<Ix>> = ahead.map(|tile| unit_still_at(r, tile)).collect();
        let steps = ahead.iter().position(Option::is_some).unwrap_or(ahead.len()) as i32;
        r.submit(act(A::MoveAction).by(r.owner(card)).from(card).on(card).to(in_front_of_tile(r, card, steps)).option(Opt::Free));
        if let Some(unit) = ahead.into_iter().flatten().next().filter(|_| steps > 0) {
            r.damage(card, unit, steps);
        }
    });
    table.set(T::ModifierOpeningGambitSnek, rook);
    let chewie = killing(|r, card, _, a| {
        let dead = r.hit(a);
        let atk = stats_without_auras(r.ctx, r.card(dead)).atk;
        apply(r, card, ModifierSpec::buff(Buffs::without_zeros(atk, 0)));
        let stats = r.stats(card);
        r.heal_self(card, stats.max_hp - stats.hp);
        let mut meal = r.ctx.definition(r.card(dead).id).abilities.clone();
        meal.extend(made_with(r, dead));
        r.give(card, &meal);
    });
    table.set(T::ModifierKillWatchOmNom, chewie);
    let pummy = attacking(|r, card, m, a| {
        fn spread(r: &mut R, card: Ix, from: Ix, amount: i32, struck: &mut Vec<Ix>) {
            for unit in friends_around(r, from) {
                if !struck.contains(&unit) {
                    r.damage(card, unit, amount);
                    struck.push(unit);
                    spread(r, card, unit, amount, struck);
                }
            }
        }
        let target = r.hit(a);
        if r.is_friend(target, card) {
            return;
        }
        let mut struck = vec![target];
        spread(r, card, target, m.amount.unwrap_or(2), &mut struck);
        let steps = |unit: Ix| (r.at(unit).x - r.at(card).x).abs() + (r.at(unit).y - r.at(card).y).abs();
        let farthest = struck.iter().map(|&unit| steps(unit)).max();
        let farthest: Vec<Ix> = struck.iter().copied().filter(|&unit| Some(steps(unit)) == farthest && !r.is_general(unit)).collect();
        let chosen = if farthest.len() > 1 { r.random_int(farthest.len()) } else { 0 };
        if let Some(&unit) = farthest.get(chosen) {
            r.submit(act(A::SwapUnitsAction).by(r.owner(card)).from(card).on(unit));
        }
    });
    table.set(T::ModifierMyAttackWatchDamageJoinedEnemiesAndSwapPositions, pummy);
    let agent = opening_gambit(|r, card, _| {
        let player = r.player_of(card);
        let theirs = r.state.player(1 - player).deck.clone();
        if !theirs.is_empty() {
            let picked = r.pick(&theirs);
            r.submit(act(A::RevealHiddenCardAction).by(player).from(card));
            let mine = if r.is_unit(picked) { clone_unit(r, picked, player) } else { clone_card(r, picked, player) };
            r.submit(act(A::PutCardInHandAction).by(player).on(mine));
        }
    });
    table.set(T::ModifierOpeningGambitDrawCardFromOpponentDeck, agent);
    let fatebinder = end_of_turn(|r, card, _| {
        let here = r.at(card);
        if let Some(unit) = unit_still_at(r, at(8 - here.x, here.y)).filter(|&unit| !r.is_general(unit)) {
            r.give_buff(unit, &[(Stat::Atk, -2), (Stat::MaxHp, -2)]);
        }
    });
    table.set(T::ModifierEndTUrnWatchDebuffFromAfar, fatebinder);
    let omega = end_of_every_turn(|r, card, m| {
        let mine = r.stats(card);
        let race = r.ctx.definition(r.card(card).id).race.unwrap_or(0);
        let is_stronger = |&unit: &Ix| belongs_to(r.ctx, r.card(unit), race) && (r.stats(unit).atk > mine.atk || r.stats(unit).hp > mine.hp);
        if friends_of(r, card).iter().any(is_stronger) {
            let buffs = Buffs::of(&[(Stat::Atk, mine.atk.min(999 - mine.atk)), (Stat::MaxHp, mine.hp.min(999 - mine.hp))]);
            apply_from(r, card, ModifierSpec::buff(buffs), m);
        }
    });
    table.set(T::ModifierStrongestOfTribe, omega);
    let dispel = end_of_turn(|r, card, _| {
        let tiles = r.ctx.all_tiles().filter(|&tile| is_adjacent(tile, r.at(card)));
        let near: Vec<Ix> = tiles.flat_map(|tile| [any_unit_still_at(r, tile), tile_at(r, tile)]).flatten().collect();
        for there in near {
            apply(r, there, ModifierSpec::new(T::ModifierSilence));
        }
    });
    table.set(T::ModifierEndTurnWatchDispelNearbySpaces, dispel);
}

fn for_players(table: &mut Table) {
    fn anywhere() -> Behaviour {
        Behaviour::new().active_in(Works::Everywhere).lasting(true)
    }
    let cultist = anywhere().action(|r, card, m, a| {
        if changed_cost_of(r, m, a) {
            remove_modifier(r, card, m.index);
        }
    });
    table.set(T::PlayerModifierManaModifierFourOrMoreCostUnits, cultist);
    // A few times a turn. Like the original's that works once.
    let forger = anywhere().action(|r, card, m, a| {
        if changed_cost_of(r, m, a) {
            let modifier = r.modifier_mut(card, m.index);
            let made = modifier.counted().unwrap_or(0) + 1;
            modifier.rare_mut().counted = Some(made);
            modifier.triggered |= made >= m.count.expect("a number");
        }
    });
    let forger = forger.turn_ended(|r, card, m| {
        if r.modifier(card, m.index).counted().is_some() {
            let modifier = r.modifier_mut(card, m.index);
            (modifier.triggered, modifier.rare_mut().counted) = (false, None);
        }
    });
    table.set(T::PlayerModifierManaModifierXPerTurn, forger);
    table.set(T::PlayerModifierReplaceRedirection, anywhere()); // read when replacing
    table.set(T::ModifierCustomSpawnBlockRow, Behaviour::new().active_in(Works::Everywhere)); // read by can_summon_at
    table.set(T::ModifierCustomSpawnBlockColumn, Behaviour::new().active_in(Works::Everywhere));
    let locke = anywhere().action(|r, card, m, a| {
        let action = r.action(a);
        if !r.is_mine(a, card) || !r.target_is(a, Kind::Unit) {
            return;
        }
        let (ty, unit) = (action.ty, r.hit(a));
        if ty == A::PlayCardFromHandAction {
            r.give(unit, &[crate::keywords::provoke()]);
        }
        let is_new = is_play(ty) && !matches!(ty, A::PlayCardAsTransformAction | A::CloneEntityAsTransformAction);
        if is_new && unit != card && Some(unit) != r.modifier(card, m.index).source_card {
            r.give_buff(unit, &[(Stat::Atk, 1), (Stat::MaxHp, 1)]);
        }
    });
    table.set(T::PlayerModifierBuffSummonedAndPlayedMinions, locke);
}

/// The Seven Sisters' helpers, and others that no deck can have.
fn sisters(table: &mut Table) {
    let oatling = summoning_if(from_hand, |r, card, m, a| {
        if r.at(r.hit(a)) != r.at(card) {
            r.give(r.hit(a), &m.summon_with);
        }
    });
    let oatling = oatling.activated(|r, card, m| {
        let general = r.my_general(card);
        for spec in &m.gives {
            apply_from(r, general, spec.clone(), m);
        }
    });
    table.set(T::ModifierIncreaseCostOfMinionsAndBuffThem, oatling);
    let alkyone = Behaviour::new().modify(|r, card, m, a| {
        let Some(source) = r.source_of(a).filter(|_| is_damage(r.action(a).ty)) else { return };
        let counts = if r.is_unit(source) { !r.is_general(source) } else { Some(r.card(source).id) == m.card };
        if counts && r.is_friend(source, card) {
            r.action_mut(a).bonus += m.amt();
        }
    });
    table.set(T::ModifierEnemyTakeDamageChangeValue, alkyone);
    let taygete = damaged(|r, card, m, a| {
        let amount = m.amount.unwrap_or_else(|| damage_of(r, a));
        for unit in enemies_around(r, card) {
            r.damage(card, unit, amount);
        }
    });
    table.set(T::ModifierTakeDamageWatchDamageNearbyEnemies, taygete);
    let on_their_side = |r: &R, card: Ix, _: &M, a: Act| r.action(a).to.is_some_and(|to| if r.owner(card) == Some(0) { to.x > 4 } else { to.x < 4 });
    table.set(T::ModifierSummonWatchApplyModifiersOnOneSide, summoning_if(on_their_side, |r, _, m, a| r.give(r.hit(a), &m.gives)));
    let lkian = opening_gambit(|r, card, _| {
        let mut found: Vec<Ix> = Vec::new();
        for held in r.state.player(r.player_of(card)).deck.clone() {
            let c = r.card(held);
            if r.ctx.faction_of(c) != NEUTRAL && !found.iter().any(|&other| r.card(other).id == c.id) {
                found.push(held);
            }
        }
        let found = if found.len() <= 2 { found } else { pick_some(r, found, 2) };
        for drawn in found {
            r.submit(act(A::DrawCardAction).by(r.owner(card)).on(drawn));
        }
    });
    table.set(T::ModifierOpeningGambitDrawCardFromDeck, lkian);
}

fn artifacts(table: &mut Table) {
    let horn = Behaviour::new().attached(|r, card, m| {
        for to in some_tiles(r, card, m) {
            r.submit(act(A::PlayCardAction).by(r.owner(card)).from(card).to(to).summon(m.summons()));
        }
    });
    table.set(T::ModifierOnApplySpawnEntities, horn);
    let horn_lost = Behaviour::new().removed(|r, card, m| {
        for to in some_tiles(r, card, m) {
            r.submit(silently(r, card).to(to).summon(m.summons()));
        }
    });
    // It picks tiles when the original throws its card away too, though nothing comes of it.
    let horn_lost = horn_lost.thrown_away(|r, card, m, gone| {
        let tiles = m.tiles.iter().map(|offset| at(r.at(card).x + offset.x, r.at(card).y + offset.y));
        let tiles: Vec<Position> = tiles.filter(|&tile| r.ctx.on_board(tile) && is_free_without(r, tile, gone)).collect();
        pick_some(r, tiles, m.count.unwrap_or(1) as usize);
    });
    table.set(T::ModifierOnRemoveSpawnEntities, horn_lost);
    table.set(T::ModifierStartTurnWatchSpawnEntity, start_of_turn(play_next));
    let snowpiercer = attacking(|r, card, m, a| {
        let enemy = r.enemy_general(card);
        if r.hit(a) != enemy {
            r.submit(act(A::DamageAction).from(card).on(enemy).amount(m.amt()));
        }
    });
    table.set(T::ModifierDamageGeneralOnAttackIce, snowpiercer);
    let winterblade = Behaviour::new().active_in(Works::Everywhere).removed(|r, card, m| r.give(r.my_general(card), &m.gives));
    table.set(T::ModifierOnRemoveApplyModifiersToGeneral, winterblade);
    // Mercurian Pendant: another keyword for each hit it can still take.
    fn change_keyword(r: &mut R, card: Ix, m: &M) {
        let (before, now) = {
            let rare = r.modifier(card, m.index).rare.as_ref();
            rare.map_or((0, 0), |rare| (rare.counted_before.unwrap_or(0), rare.counted.unwrap_or(0)))
        };
        if before == now || !r.modifier(card, m.index).active {
            return;
        }
        remove_given_to_self(r, m);
        let keyword = match now {
            1 => ModifierSpec { buffs: Some(Buffs::of(&[(Stat::Attacks, 1), (Stat::Moves, 1)])), ..ModifierSpec::new(T::ModifierTranscendance) },
            2 => ModifierSpec::new(T::ModifierFrenzy),
            3 => ModifierSpec::clone(&crate::keywords::provoke()),
            _ => return,
        };
        apply_from(r, card, keyword, m);
        if !r.running {
            r.modifier_mut(card, m.index).rare_mut().counted_before = Some(now); // there at once, and that makes it count again
        }
    }
    let pendant = Behaviour::new().active_in(Works::Everywhere).counting(|r, card, m| {
        let left = r.modifier(card, m.index).durability.unwrap_or(0);
        let rare = r.modifier_mut(card, m.index).rare_mut();
        rare.counted_before = Some(rare.counted.unwrap_or(0));
        rare.counted = Some(left);
    });
    let pendant = pendant.aura_shrinks(change_keyword).aura_grows(change_keyword).deactivated(|r, card, m| {
        let rare = r.modifier_mut(card, m.index).rare_mut();
        (rare.counted_before, rare.counted) = (Some(0), Some(0));
        remove_given_to_self(r, m);
    });
    table.set(T::ModifierDynamicMercurianPendant, pendant);
    let clock = end_of_turn(|r, card, _| r.submit(act(A::DamageAction).by(r.owner(card)).on(r.enemy_general(card)).amount(1)));
    table.set(T::ModifierEndTurnWatchDamageEnemyGeneral, clock);
    let timekeeper = end_of_turn(|r, card, _| {
        r.damage(card, r.my_general(card), 2);
        for _ in 0..2 {
            r.draw(r.owner(card));
        }
    });
    table.set(T::ModifierEndTurnWatchTimekeeper, timekeeper);
    // Hex Charm: leaves the enemy's creep under your own general.
    let hex = start_of_turn(|r, card, m| {
        let general = r.my_general(card);
        let theirs = opponent_of(r.owner(card));
        r.submit(act(A::PlayCardSilentlyAction).by(Some(theirs)).from(card).to(r.at(general)).summon(m.summons()));
        r.damage(card, general, m.amt());
    });
    table.set(T::ModifierHexCharm, hex);
    let standard = casting_spell(|r, card, m, a| {
        let cost = cost_of(r.ctx, r.card(r.hit(a)));
        let behind = in_front_of_tile(r, r.my_general(card), -1);
        if cost > 0 && r.ctx.on_board(behind) && !is_blocked(r, behind) {
            let stats = Buffs::of(&[(Stat::Atk, cost), (Stat::MaxHp, cost)]);
            let stats = ModifierSpec { absolute: vec![Stat::Atk, Stat::MaxHp], removable: Some(false), ..ModifierSpec::buff(stats) };
            r.submit(act(A::PlayCardAction).by(r.owner(card)).from(card).to(behind).summon(m.summons()).with(vec![Arc::new(stats)]));
        }
    });
    table.set(T::ModifierSpellWatchDynastyStandard, standard);
    let sensu = end_of_turn(|r, card, _| {
        // The spell can be the one that ends the turn.
        if r.spells_played() > 0 && r.state.units_this_turn > 0 {
            r.draw(r.owner(card));
        }
    });
    table.set(T::ModifierEndTurnWatchSensuOfEpochs, sensu);
    let dominion = while_there(|r, card, _| unit_still_at(r, in_front_of_tile(r, card, -1)).is_some());
    table.set(T::ModifierSituationalBuffSelfIfUnitBehind, dominion);
    // Whoever's unit it is. Whoever's turn it is moves the one behind, too.
    let has_moved = |r: &R, card: Ix, _: &M, a: Act| r.action(a).ty == A::MoveAction && r.action(a).source == Some(card);
    let follow = after(Phase::Action, has_moved, |r, card, _, a| {
        let action = r.action(a);
        let is_free = action.option == Some(Opt::Free);
        let Some(left) = action.from.filter(|&left| !is_free && !is_blocked(r, left)) else { return };
        let back = if r.owner(card) == Some(0) { -1 } else { 1 };
        let Some(unit) = unit_still_at(r, at(left.x + back, left.y)).filter(|&unit| unit != card && r.stats(unit).speed > 0) else { return };
        if is_stunned(r.card(unit)) || has(r.card(unit), T::ModifierProvoked) {
            return;
        }
        r.submit(act(A::MoveAction).from(unit).on(unit).to(left).option(Opt::Free));
    });
    table.set(T::ModifierMyMoveWatchUnitBehindFollows, follow.limit(1));
    table.set(T::ModifierOnApplyPutCardInHand, Behaviour::new().attached(|r, card, m| r.put_in_hand(card, m.summons())));
    table.set(T::ModifierStartTurnWatchPutCardInHand, start_of_turn(|r, card, m| r.put_in_hand(card, m.summons())));
    let obdurator = summoning(|r, card, m, a| {
        let unit = r.hit(a);
        let atk = base_atk_of(r.ctx, r.card(unit));
        if belongs_to(r.ctx, r.card(unit), m.race.expect("a tribe")) && (1..=2).contains(&atk) {
            let player = r.player_of(card);
            r.submit(act(A::RemoveAction).by(player).on(unit));
            let other = create_card(r, m.summons(), player, vec![as_tired_as(r.card(unit))]);
            r.submit(act(A::PlayCardAsTransformAction).by(player).to(r.at(unit)).on(other));
        }
    });
    table.set(T::ModifierSummonWatchTransformToDervish, obdurator);
    let staff = Behaviour::new().active_in(Works::Everywhere).removed(|r, card, m| {
        let id = r.card(r.modifier(card, m.index).source_card.expect("the artifact")).id;
        for _ in 0..m.count.unwrap_or(1) {
            let another = create_card(r, id, r.player_of(card), Vec::new());
            r.submit(act(A::PutCardInDeckAction).on(another));
        }
    });
    table.set(T::ModifierOnRemoveShuffleIntoDeck, staff);
    table.set(T::ModifierAttackWithRedLasers, Behaviour::new().limit(1).active_in(Works::In(&[Location::Spell, Location::Board])));
    let amulet = after(
        Phase::Action,
        |r, card, _, a| units_moved(r, a).any(|unit| unit == card),
        |r, card, m, a| {
            // After a swap the other unit is there.
            let moved = r.action(a).moved.iter().find(|(unit, _)| *unit == card).map(|&(_, from)| from);
            if let Some(left) = moved.or(r.action(a).from).filter(|&left| any_unit_still_at(r, left).is_none() && queued_unit_at(r, left).is_none()) {
                r.submit(act(A::PlayCardAction).by(r.owner(card)).from(card).to(left).summon(m.summons()));
            }
        },
    );
    table.set(T::ModifierMyMoveWatchAnyReasonSpawnEntity, amulet);
    let bulwark = end_of_turn(|r, card, m| {
        if r.cards_played() < m.amt() {
            return;
        }
        for offset in &m.tiles {
            let here = at(r.at(card).x + offset.x, r.at(card).y + offset.y);
            let Some(unit) = unit_still_at(r, here).filter(|&unit| r.is_friend(unit, card) && !r.is_general(unit)) else { continue };
            r.submit(act(A::RemoveAction).by(r.owner(card)).on(unit).at_once());
            let other = create_card(r, m.summons(), r.player_of(unit), vec![as_tired_as(r.card(unit))]);
            r.submit(act(A::PlayCardAsTransformAction).by(r.owner(unit)).to(here).on(other).at_once());
        }
    });
    table.set(T::ModifierEndTurnWatchTransformUnitsMatchingPattern, bulwark);
}

/// Each like no other.
fn odd_ones(table: &mut Table) {
    // Ribbon Dancer: what is in front of it and what is behind it swap places, for every second card.
    let played = |r: &R, card: Ix, _: &M, a: Act| crate::resolver::is_from_hand(r.action(a).ty) && r.is_mine(a, card);
    let dancer = after(Phase::AfterCleanup, played, |r, card, m, _| {
        let here = r.at(card);
        if r.cards_played() % m.count.unwrap_or(1) == 0 && [1, -1].iter().all(|step| r.ctx.on_board(at(here.x + step, here.y))) {
            r.submit(Request { around: Some(here), ..act(A::RotateSpacesAction).by(r.owner(card)).from(card).option(Opt::OneStep) });
        }
    });
    table.set(T::ModifierPlayWatchSwapPositions, dancer);
    table.set(T::ModifierSwapAttackHealthBuffs, end_of_turn(swap_buffs).limit(1));

    // Marrowgrinder can move onto a friend: see `reachable_tiles`.
    let grinder = Behaviour::new().active_in(Works::Everywhere).before(|r, card, _, a| {
        let action = r.action(a);
        if action.ty == A::MoveAction && action.source == Some(card) {
            let eaten = action.to.and_then(|to| any_unit_still_at(r, to));
            r.action_mut(a).aimed_at = eaten;
        }
    });
    let grinder = grinder.action(|r, card, _, a| {
        let action = r.action(a);
        if action.ty == A::MoveAction && action.source == Some(card) && action.aimed_at.is_some() {
            r.submit(act(A::KillAction).by(r.owner(card)).from(card).on(action.aimed_at));
            r.submit(act(A::DrawCardAction).by(r.owner(card)));
            r.submit(act(A::HealAction).by(r.owner(card)).on(r.my_general(card)).amount(2));
        }
    });
    table.set(T::ModifierConsumeDrawAndHealGeneral, grinder);
    // Spineback played onto a minion is a spell instead. See `can_summon_at`.
    let augment = Behaviour::new().active_in(Works::Everywhere).modify(|r, card, m, a| {
        let action = r.action(a);
        if action.ty == A::PlayCardFromHandAction && action.target == Some(card) && action.to.is_some_and(|to| unit_still_at(r, to).is_some()) {
            let spell = new_card(r, m.summons(), None, Kind::Spell, Vec::new()); // the original forgets whose it is
            let action = r.action_mut(a);
            (action.played_as, action.target) = (Some(card), Some(spell));
        }
    });
    table.set(T::ModifierAugment, augment);

    // Permafrost Paragon has an aura for each wall joined to it.
    table.marks(&[T::ModifierAuraJoined]);
    fn count_walls(r: &mut R, card: Ix, m: &M) {
        let modifier = r.modifier(card, m.index);
        if !modifier.active {
            return;
        }
        let before = modifier.counted().unwrap_or(0);
        let having = m.gives[0].aura.as_ref().and_then(|aura| aura.having).expect("what joins them");
        let now = joined_to(r, card, having).len() as i32;
        if now == before {
            return;
        }
        r.modifier_mut(card, m.index).rare_mut().counted = Some(now);
        for _ in before..now {
            for spec in &m.gives {
                apply_from(r, card, spec.clone(), m);
            }
        }
        for given in r.given_to_self(card, m.index).into_iter().rev().take((before - now).max(0) as usize) {
            remove_modifier(r, card, given);
        }
    }
    let paragon = Behaviour::new().counting(count_walls).aura_shrinks(count_walls).aura_grows(count_walls).deactivated(|r, card, m| {
        r.modifier_mut(card, m.index).rare_mut().counted = Some(0);
        remove_given_to_self(r, m);
    });
    table.set(T::ModifierDynamicCountJoined, paragon);

    // Silvertongue Corsair
    let corsair = dealing_damage(|r, card, _, a| {
        let general = r.enemy_general(card);
        if r.target_of(a) != Some(general) {
            return;
        }
        let deck = r.state.player(r.player_of(general)).deck.clone();
        let mut shuffled = Vec::new();
        for (i, stolen) in deck.into_iter().enumerate() {
            let place = r.random_int(i + 1);
            shuffled.push(stolen);
            shuffled.swap(i, place);
        }
        shuffled.truncate(r.action(a).damage.unwrap_or(0).max(0) as usize);
        for stolen in shuffled {
            r.submit(act(A::RemoveCardFromDeckAction)); // the original forgets which card
            r.submit(act(A::PutCardInDeckAction).from(card).on(stolen).option(Opt::IntoSourcesDeck));
        }
    });
    table.set(T::ModifierStealCardsOnDamage, corsair);
    // Deja-Vu Engineer
    let engineer = opening_gambit(|r, card, _| {
        let has_wish = |dead: &Card| r.ctx.unit(dead.id).abilities.iter().any(|spec| is_dying_wish(spec));
        let Some(dead) = r.latest_dead(has_wish) else { return };
        let mut with = identity_of(r, dead);
        let stats = ModifierSpec::buff(Buffs::of(&[(Stat::Atk, 1), (Stat::MaxHp, 1)]));
        with.push(Arc::new(ModifierSpec { absolute: vec![Stat::Atk, Stat::MaxHp], removable: Some(false), ..stats }));
        let to = in_front_of_tile(r, card, -1);
        if r.ctx.on_board(to) {
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).to(to).summon(r.card(dead).id).with(with));
        }
    });
    table.set(T::ModifierOpeningGambitResummonLastDyingWishMinion, engineer);
    // Eternity Sage
    let sage = dying_wish(|r, card, _, _| {
        let general = r.my_general(card);
        if !destructible_artifacts(r.ctx, &r.state, r.card(general)).is_empty() && !is_blocked(r, r.at(card)) {
            r.submit(act(A::RemoveRandomArtifactAction).on(general));
            let with = identity_of(r, card);
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(r.at(card)).summon(r.card(card).id).with(with));
        }
    });
    table.set(T::ModifierDyingWishDestoryArtifactToRespawnEntity, sage);

    // S.I.L.V.E.R.: `gives` has every keyword there is.
    fn share(r: &mut R, card: Ix, m: &M) {
        let mut mechs = all_units(r);
        mechs.retain(|&unit| r.is_friend(unit, card) && !r.is_general(unit) && belongs_to(r.ctx, r.card(unit), MECH));
        let mut found: Vec<Spec> = Vec::new();
        for on in mechs.iter().flat_map(|&mech| &r.card(mech).modifiers).filter(|on| on.active) {
            if let Some(keyword) = m.gives.iter().find(|keyword| keyword.ty == on.ty).filter(|keyword| found.iter().all(|f| f.ty != keyword.ty)) {
                found.push(keyword.clone());
            }
        }
        for mech in mechs {
            for keyword in &found {
                if !has_kind(r.card(mech), keyword.ty) {
                    apply(r, mech, keyword.clone());
                }
            }
        }
    }
    let is_mech = |r: &R, _: Ix, _: &M, a: Act| belongs_to(r.ctx, r.card(r.hit(a)), MECH);
    table.set(T::ModifierSummonWatchMechsShareKeywordsD2, summoning_if(is_mech, |r, card, m, _| share(r, card, m)).activated(share));
    // Null Reverence's friends, while they have no text of their own.
    fn is_plain(r: &R, card: Ix) -> bool {
        let c = r.card(card);
        // Not what else it was summoned with.
        let is_own = |m: &Modifier| m.inherent && matches!(m.ty, T::ModifierEgg | T::ModifierD2Egg | T::ModifierTransformed);
        let has_text = !r.ctx.unit(c.id).abilities.is_empty() || r.ctx.definition(c.id).follow_up.is_some() || c.modifiers.iter().any(is_own);
        carries(c, T::ModifierSilence) || !has_text
    }
    // Its buff works at once, where those of other abilities like it wait until abilities are next refreshed.
    let plain = Behaviour::new().met(|r, card, _| is_plain(r, card)).attaching(|r, card, m| {
        r.modifier_mut(card, m.index).met = is_plain(r, card);
        buff_self(r, card, m);
    });
    table.set(T::ModifierSituationalBuffSelfIfNoAbilities, plain);
}

/// Soul Arbiter: every buff to a minion's Attack becomes one to its health, and the other way round.
fn swap_buffs(r: &mut R, _: Ix, m: &M) {
    let swap = |stats: &mut Vec<Stat>| {
        for stat in stats {
            *stat = match *stat {
                Stat::Atk => Stat::MaxHp,
                Stat::MaxHp => Stat::Atk,
                other => other,
            };
        }
    };
    for unit in units_on_board(r).into_iter().filter(|&unit| !r.is_general(unit)).collect::<Vec<_>>() {
        let on = &r.card(unit).modifiers;
        let is_portals = |m: &Modifier| on.iter().any(|other| Some(other.index) == m.parent && other.ty == T::ModifierPortal);
        let is_bond = |m: &Modifier| m.ty == T::ModifierAttackEqualsHealth;
        let has_buff = |m: &Modifier| [Stat::Atk, Stat::MaxHp].iter().any(|&stat| m.buff_of(stat).is_some());
        let is_swapped = |m: &&Modifier| is_bond(m) || (has_buff(m) && !is_portals(m));
        let indices: Vec<u32> = on.iter().filter(is_swapped).map(|m| m.index).collect();
        for index in indices {
            let modifier = r.modifier_mut(unit, index);
            let last_health = modifier.counted();
            let before = modifier.spec.clone();
            modifier.rare_mut().unswapped.get_or_insert(before);
            let spec = Arc::make_mut(&mut modifier.spec);
            if spec.ty == T::ModifierAttackEqualsHealth {
                // It does nothing while it is for health, but still keeps count.
                let is_back = !spec.rebased.contains(&Stat::Atk);
                spec.buffs = last_health.filter(|_| is_back).map(|hp| Buffs::of(&[(Stat::Atk, hp)]));
            } else if let Some(buffs) = &mut spec.buffs {
                buffs.0.swap(Stat::Atk as usize, Stat::MaxHp as usize);
            }
            [&mut spec.absolute, &mut spec.fixed, &mut spec.rebased].into_iter().for_each(swap);
            let mark = r.card(unit).modifiers.iter().find(|other| other.swapped == Some(index)).map(|mark| mark.index);
            match mark {
                Some(mark) => remove_modifier(r, unit, mark),
                None => apply_from(r, unit, ModifierSpec { swapped: Some(index), ..ModifierSpec::new(T::Modifier) }, m),
            }
        }
        if r.stats(unit).hp <= 0 && !is_doomed(r, unit) {
            r.submit(act(A::DieAction).on(unit));
        }
    }
}
