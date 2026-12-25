//! Abilities that only Duelyst II has. As `duelyst2.ts`, for those that are there.

use crate::behaviour::*;
use crate::board::*;
use crate::lifecycle::{apply, apply_from, remove_modifier};
use crate::names::{ActionType as A, ModifierType as T};
use crate::ongoing::as_many_as;
use crate::queries::*;
use crate::resolver::{M, R, Request, act};
use crate::rules::MANA_TILE_ID;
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
    let sarlac = dying_wish(|r, card, _, _| {
        let general = r.at(r.my_general(card));
        let behind = at(general.x + if r.owner(card) == Some(0) { -1 } else { 1 }, general.y);
        if r.ctx.on_board(behind) {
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
    table.set(T::ModifierGateway, start_of_turn(play_next));
    // Gone from your hand or deck as your turn ends. Can't be replaced either: see legality.rs.
    let fading = end_of_turn(|r, card, _| {
        let ty = if r.card(card).location == Location::Hand { A::RemoveCardFromHandAction } else { A::RemoveCardFromDeckAction };
        r.submit(act(ty).by(r.owner(card)).on(card));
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
            r.give_buff(card, &[(Stat::Atk, cost)]);
            remove_modifier(r, card, m.index);
        }
    });
    table.set(T::ModifierGiveStatsOnPlayArtifactSingleUse, scavenger);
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
