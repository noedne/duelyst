//! Abilities about attacking, moving, damage and kills. As `combat.ts`.

use crate::behaviour::*;
use crate::board::*;
use crate::lifecycle::{apply, apply_from, create_from_list, identity_of, listed};
use crate::modifiers::hatch;
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, Request, act};
use crate::rules::{EGG, MECH, SHADOW_CREEP};
use crate::spawning::*;
use crate::types::*;
use crate::what::*;
use crate::when::*;
use std::sync::Arc;

fn silently(r: &R, card: Ix) -> Request {
    act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card)
}
/// Silently summons on the tile where the dead unit stood, if it is free. A tile goes there unless one of ours is there.
fn summon_where_it_died(r: &mut R, card: Ix, m: &M, a: Act, for_whom: Ix) {
    let place = r.at(r.hit(a));
    let is_tile = r.ctx.definition(m.summons()).kind == Kind::Tile;
    let is_free = if is_tile { !is_our_tile(r, place, card) } else { !is_blocked(r, place) };
    for to in pick_some(r, if is_free { vec![place] } else { Vec::new() }, 1) {
        r.submit(silently(r, card).by(r.owner(for_whom)).to(to).summon(m.summons()));
    }
}
/// Stunned in any way, whether or not the stun is working.
fn shatters(r: &R, card: Ix, action: Act) -> bool {
    let a = r.action(action);
    let is_stunned = |t: &Card| !t.general && (carries(t, T::ModifierStunned) || carries(t, T::ModifierStunnedVanar));
    is_attack(a.ty) && a.source == Some(card) && a.target.is_some_and(|target| is_stunned(r.card(target)))
}
pub const NEUTRAL: u32 = 100;

/// The unit responsible for something: itself, or the one whose Opening Gambit a spell carries out.
fn unit_behind(r: &R, source: Option<Ix>) -> Option<Ix> {
    let source = source?;
    if r.is_unit(source) { Some(source) } else { unit_behind(r, r.card(source).follow_up_of) }
}
fn target_is_general(r: &R, action: Act) -> bool {
    r.target_of(action).is_some_and(|target| r.is_general(target))
}
fn kill(r: &mut R, card: Ix, target: Option<Ix>) {
    r.submit(act(A::KillAction).by(r.owner(card)).from(card).on(target));
}
/// Damage of any kind to this card.
fn hits(r: &R, card: Ix, action: Act) -> bool {
    is_damage(r.action(action).ty) && r.target_of(action) == Some(card)
}
/// Damage of any kind by this card.
fn is_blow_by(r: &R, card: Ix, action: Act) -> bool {
    is_damage(r.action(action).ty) && r.source_of(action) == Some(card)
}
fn use_up(r: &mut R, card: Ix, m: &M) -> bool {
    !r.modifier(card, m.index).used && {
        r.modifier_mut(card, m.index).used = true;
        true
    }
}
fn minions_only(r: &R, mut units: Vec<Ix>) -> Vec<Ix> {
    units.retain(|&unit| !r.is_general(unit));
    units
}

pub fn fill(table: &mut Table) {
    attacks(table);
    moves(table);
    dealing(table);
    kills(table);
    taking(table);
}

fn attacks(table: &mut Table) {
    table.set(T::ModifierMyAttackWatchBuffSelf, attacking(t(buff_self)));
    table.set(T::ModifierWildTahr, enemy_attacking(|r, card, m, _| r.give(card, &m.gives)));
    // Scroll Bandit: any attack from behind, whether or not its Backstab is working. The spell changes hands: it isn't a copy.
    let steal = backstabbing(|r, card, _, _| {
        for spell in pick_from_deck(r, opponent_of(r.owner(card)), Kind::Spell, 1, None) {
            r.submit(act(A::RemoveCardFromDeckAction).on(spell).option(Opt::ChangingHands));
            r.submit(act(A::PutCardInHandAction).by(r.owner(card)).on(spell));
        }
    });
    table.set(T::ModifierBackstabWatchStealSpellFromDeck, steal);
    table.set(T::ModifierMyMinionAttackWatchHealGeneral, my_minion_attacking(t(heal_my_general)));
    table.set(T::ModifierMyAttackOrAttackedWatchDrawCard, attacking_or_attacked(t(draw_for_me)));
    table.set(T::ModifierMyAttackOrAttackedWatchSpawnMinionNearby, attacking_or_attacked(t(summon_next)));
    table.set(T::ModifierMyAttackWatchSpawnMinionNearby, attacking(t(summon_next)));
    // Shivers
    let crystal = attacking(|r, card, _, _| r.submit(act(A::BonusManaCoreAction).by(r.owner(card)).from(card)));
    table.set(T::ModifierMyAttackWatchBonusManaCrystal, crystal);
    // Letigress: unlike most, it doesn't plan together with others of its kind.
    let letigress = my_general_attacking(|r, card, m, _| {
        for to in pick_some(r, free_tiles_around(r, r.at(card)), 1) {
            r.submit(silently(r, card).to(to).summon(m.summons()));
        }
    });
    table.set(T::ModifierMyGeneralAttackWatchSpawnEntity, letigress);
    // Iceshatter Gauntlet's: attacking a stunned minion kills it, and it can't strike back.
    let shatter = Behaviour::new().limit(1).modify(|r, card, _, a| {
        if shatters(r, card, a) {
            r.action_mut(a).no_strikeback = true;
        }
    });
    let shatter = shatter.action(|r, card, _, a| {
        if shatters(r, card, a) {
            kill(r, card, r.target_of(a));
        }
    });
    table.set(T::ModifierShatteringHeart, shatter);
    table.set(T::ModifierImmuneToAttacks, Behaviour::new().limit(1)); // enforced by legality.rs
    table.set(T::ModifierImmuneToAttacksByMinions, Behaviour::new().limit(1)); // likewise
    // Superior Mirage: gone before the blow lands. Other attacks, such as a Blast's, only go unanswered.
    let mirage = Behaviour::new().lasting(true).before(|r, card, _, a| {
        if is_attack(r.action(a).ty) && r.target_of(a) == Some(card) {
            r.action_mut(a).no_strikeback = true;
            if r.action(a).parent.is_none() && is_active(r.card(card)) {
                r.submit(act(A::RemoveAction).by(r.owner(card)).on(card).at_once());
            }
        }
    });
    table.set(T::ModifierMirage, mirage);
    // In Duelyst II also when it attacks.
    let meek = Behaviour::new().modify(|r, card, m, a| {
        let is_involved = r.target_of(a) == Some(card) || m.duelyst2 && r.source_of(a) == Some(card);
        if is_attack(r.action(a).ty) && is_involved {
            r.action_mut(a).no_strikeback = true;
        }
    });
    table.set(T::ModifierCannotStrikeback, meek);
    table.marks(&[T::ModifierCannotAttackGeneral]); // enforced by legality.rs
    table.set(T::ModifierBackstabWatchAddCardToHand, backstabbing(|r, card, m, _| r.put_in_hand(card, m.summons())));
    // Penumbraxx: back to being built, this time for a turn.
    let rebuild = backstabbing(|r, card, m, _| {
        let player = r.player_of(card);
        let to = r.at(card);
        let build = m.build.as_ref().expect("something to build");
        let ability = listed(r, m, &build.ability);
        let target = create_from_list(r, m, ability, |r, abilities| create_card(r, build.token, player, abilities));
        if let Some(standing) = unit_still_at(r, to) {
            r.submit(act(A::RemoveAction).by(player).on(standing));
        }
        r.submit(act(A::PlayCardAsTransformAction).by(player).to(to).on(target));
    });
    table.set(T::ModifierBackstabWatchTransformToBuilding, rebuild.shares_list(true));
    // Erratic Raptyr
    let to_egg = attacking_or_striking_back(|r, card, _, _| {
        let player = r.player_of(card);
        let with = vec![egg_of(r.card(card).id, identity_of(r, card)), as_tired_as(r.card(card))];
        let target = create_card(r, EGG, player, with);
        r.submit(act(A::RemoveAction).by(player).on(card));
        r.submit(act(A::PlayCardAsTransformAction).by(player).to(r.at(card)).on(target));
    });
    table.set(T::ModifierMyAttackOrCounterattackWatchTransformIntoEgg, to_egg);
    // Animus Plate: every minion of the tribe, however far. The wearer's own general isn't one.
    let animus = attacking_or_striking_back(|r, card, m, _| {
        let general = r.my_general(card);
        for unit in all_units(r) {
            if unit != general && r.is_friend(unit, card) && belongs_to(r.ctx, r.card(unit), m.race.expect("a tribe")) {
                r.give(unit, &m.gives);
            }
        }
    });
    table.set(T::ModifierMyAttackOrCounterattackWatchApplyModifiersToFriendlyMinions, animus);
    let lash_out = attacking_or_striking_back(|r, card, m, _| {
        r.damage_random_enemy(card, m.amt(), true);
    });
    table.set(T::ModifierMyAttackOrCounterattackWatchDamageRandomEnemy, lash_out);
    // Each is picked before its tile, and used up even if there is no tile left for it.
    let raise = attacking(|r, card, m, _| {
        let mut dead = r.fallen_minions(r.player_of(card));
        for _ in 0..dead.len().min(m.count.expect("a number of minions") as usize) {
            let minion = dead.remove(r.random_int(dead.len()));
            let free: Vec<_> = r.ctx.all_tiles().filter(|&tile| !is_blocked(r, tile)).collect();
            if !free.is_empty() {
                let to = r.pick(&free);
                let with = identity_of(r, minion);
                r.submit(silently(r, card).to(to).summon(r.card(minion).id).with(with));
            }
        }
    });
    table.set(T::ModifierMyAttackWatchSummonDeadMinions, raise);
    let is_on_minion = |r: &R, card: Ix, _: &M, a: Act| is_chosen_attack(r.action(a), card) && !target_is_general(r, a);
    let siphon = after(Phase::Action, is_on_minion, |r, card, m, _| {
        heal_my_general(r, card, m);
        r.submit(act(A::DamageAction).by(r.owner(card)).on(r.enemy_general(card)).amount(m.amt()));
    });
    table.set(T::ModifierMyAttackMinionWatchStealGeneralHealth, siphon);
    // Gigaloth
    let rally = attacking(|r, card, m, _| {
        for unit in minions_only(r, friends_of(r, card)) {
            r.give(unit, &m.gives);
        }
    });
    table.set(T::ModifierMyAttackWatchApplyModifiersToAllies, rally);
    // Impervious Giago
    let toughen = enemy_attacking(|r, card, m, a| {
        if r.target_of(a) == Some(card) {
            r.give(card, &m.gives);
        }
    });
    table.set(T::ModifierEnemyAttackWatchGainAttack, toughen);
    // Deathmark
    let deathmark = Behaviour::new().after(|r, card, _, a| {
        let action = r.action(a);
        if action.ty == A::AttackAction && action.parent.is_none() && action.target == Some(card) && is_active(r.card(card)) {
            kill(r, card, Some(card));
        }
    });
    table.set(T::ModifierWhenAttackedDestroyThis, deathmark);
}

fn moves(table: &mut Table) {
    table.set(T::ModifierMyMoveWatchApplyModifiers, moving(t(buff_my_minions_near)));
    table.set(T::ModifierMyMoveWatchDrawCard, moving(t(draw_for_me)));
    table.set(T::ModifierMyMoveWatchSpawnEntity, moving(t(play_next)));
    // Flamewreath: enemy units next to it, the general too despite the name, column by column.
    let flamewreath = Behaviour::new().action(|r, card, m, a| {
        if my_minions_moved(r, card, a).contains(&card) {
            let here = r.at(card);
            let near = r.ctx.all_tiles().filter(|&tile| tile == here || is_adjacent(tile, here));
            let units: Vec<Ix> = near.filter_map(|tile| unit_still_at(r, tile)).filter(|&unit| !r.is_friend(unit, card)).collect();
            for unit in units {
                r.damage(card, unit, m.amt());
            }
        }
    });
    table.set(T::ModifierMyMoveWatchAnyReasonDamageNearbyEnemyMinions, flamewreath);
    let buff_moved = Behaviour::new().action(|r, card, m, a| {
        for unit in my_minions_moved(r, card, a) {
            r.give(unit, &m.gives);
        }
    });
    table.set(T::ModifierMyTeamMoveWatchAnyReasonBuffTarget, buff_moved);
}

fn dealing(table: &mut Table) {
    let through = dealing_damage(|r, card, m, a| {
        if !r.is_friend(r.hit(a), card) && !target_is_general(r, a) {
            r.submit(act(A::DamageAction).from(card).on(r.enemy_general(card)).amount(m.amt()));
        }
    });
    table.set(T::ModifierDamageGeneralOnAttack, through);
    table.set(T::ModifierDealDamageWatchDrawCard, dealing_damage(t(draw_for_me)));
    // Binky
    let binky = dealing_damage(|r, card, m, a| {
        if !target_is_general(r, a) {
            heal_my_general(r, card, m);
        }
    });
    table.set(T::ModifierDealDamageWatchIfMinionHealMyGeneral, binky);
    // Thunderhorn: as much to every enemy joined to the one it hit by others standing next to each other.
    let thunderhorn = dealing_damage(|r, card, _, a| {
        fn spread(r: &mut R, card: Ix, from: Ix, amount: i32, struck: &mut Vec<Position>) {
            for unit in friends_around(r, from) {
                if !struck.contains(&r.at(unit)) {
                    r.damage(card, unit, amount);
                    struck.push(r.at(unit));
                    spread(r, card, unit, amount, struck);
                }
            }
        }
        let target = r.hit(a);
        if !r.is_friend(target, card) {
            let amount = r.action(a).damage.unwrap_or(0);
            let mut struck = vec![r.at(target)];
            spread(r, card, target, amount, &mut struck);
        }
    });
    table.set(T::ModifierDealDamageWatchDamageJoinedEnemies, thunderhorn);
    table.set(T::ModifierDealDamageWatchHealMyGeneral, dealing_damage(t(heal_my_general)));
    let either = dealing_damage(|r, card, m, _| if r.random_int(2) == 0 { heal_my_general(r, card, m) } else { damage_enemy_general(r, card, m) });
    table.set(T::ModifierDealDamageWatchHealorDamageGeneral, either);
    let deadly = dealing_damage(|r, card, _, a| {
        if !target_is_general(r, a) {
            kill(r, card, r.target_of(a));
        }
    });
    table.set(T::ModifierDealDamageWatchKillTarget, deadly.limit(1));
    let hunt = dealing_damage(|r, card, _, a| {
        if let Some(target) = r.target_of(a).filter(|&target| !r.is_general(target) && r.ctx.faction_of(r.card(target)) == NEUTRAL) {
            kill(r, card, Some(target));
        }
    });
    table.set(T::ModifierDealDamageWatchKillNeutralTarget, hunt.limit(1));
    let rippler = dealing_damage(|r, card, m, a| {
        if target_is_general(r, a) {
            let id = pick_from_pool(r, &m.summon_from, None);
            r.put_in_hand(card, id);
        }
    });
    table.set(T::ModifierSnowRippler, rippler);
    let pull = dealing_damage(|r, card, _, a| {
        if !target_is_general(r, a) {
            r.submit(Request { in_front_of: Some(card), ..act(A::TeleportInFrontOfUnitAction).from(r.target_of(a)) });
        }
    });
    table.set(T::ModifierDealDamageWatchTeleportToMe, pull.limit(1));
    let envy = dealing_damage(|r, card, _, a| {
        if !r.is_friend(r.hit(a), card) {
            r.submit(act(A::RandomTeleportAction).by(r.owner(card)).from(r.target_of(a)).option(Opt::Corners));
        }
    });
    table.set(T::ModifierEnvyBaer, envy.limit(1));
    let double = Behaviour::new().modify(|r, card, _, a| {
        if is_blow_by(r, card, a) && target_is_general(r, a) {
            r.action_mut(a).multiplier *= 2;
        }
    });
    table.set(T::ModifierDoubleDamageToGenerals, double);
    // Decided before the blow: no more than it is hurt already. A counterattack can land first,
    // depending on which of the two units came into play first.
    let leech = Behaviour::new().before(|r, card, _, a| {
        let hurt = r.card(card).damage;
        if is_blow_by(r, card, a) && hurt != 0 {
            r.heal_self(card, hurt.min(damage_of(r, a)));
        }
    });
    table.set(T::ModifierHealSelfWhenDealingDamage, leech);
    let hatch_all = dealing_damage(|r, card, _, _| {
        for unit in units_on_board(r) {
            if r.is_friend(unit, card)
                && let Some(egg) = r.find(unit, T::ModifierEgg)
            {
                r.trigger(&egg, |r| hatch(r, unit, &egg));
            }
        }
    });
    table.set(T::ModifierDealDamageWatchHatchEggs, hatch_all);
    // Mindlathe: any minion, even one of yours, which then goes to the opponent until the turn ends. Duelyst II's only takes enemies.
    let mindlathe = dealing_damage(|r, card, m, a| {
        let wanted = |&target: &Ix| !r.is_general(target) && !(m.duelyst2 && r.is_friend(target, card));
        let Some(target) = r.target_of(a).filter(wanted) else { return };
        r.submit(act(A::SwapUnitAllegianceAction).on(target));
        r.submit(act(A::RefreshExhaustionAction).on(target));
        let duration_end_turn = Some(if Some(r.state.current) == r.owner(card) { 1 } else { 2 });
        let give_back = ModifierSpec::new(T::ModifierEndTurnWatchSwapAllegiance);
        apply(r, target, ModifierSpec { duration_end_turn, removable: Some(false), ..give_back });
    });
    table.set(T::ModifierDealDamageWatchControlEnemyMinionUntilEOT, mindlathe);
    let banish = dealing_damage(|r, card, _, a| {
        if let Some(target) = r.target_of(a).filter(|&target| !r.is_friend(target, card)) {
            r.submit(act(A::RandomTeleportAction).by(r.owner(card)).from(target).option(other_half(r, target)));
        }
    });
    table.set(T::ModifierDealDamageWatchTeleportEnemyToYourSide, banish);
    let spell_damage = Behaviour::new().active_in(Works::Everywhere).lasting(true).modify(|r, card, m, a| {
        if is_spell_damage(r, a) && r.is_mine(a, card) {
            r.action_mut(a).bonus += m.amt();
        }
    });
    table.set(T::PlayerModifierSpellDamageModifier, spell_damage);
    let dealt = |r: &R, card: Ix, _: &M, a: Act| dealt_by(r.action(a), card);
    let inspire = after(Phase::AfterCleanup, dealt, |r, card, m, _| {
        for unit in [card].into_iter().chain(friends_of(r, card)) {
            if !r.is_general(unit) {
                r.give(unit, &m.gives);
            }
        }
    });
    table.set(T::ModifierDealDamageWatchApplyModifiersToAllies, inspire);
    // Cryoblade
    let cryoblade = Behaviour::new().modify(|r, card, _, a| {
        let is_stunned_enemy = |target: Ix| !r.is_friend(target, card) && has_kind(r.card(target), T::ModifierStunned);
        if is_blow_by(r, card, a) && r.target_of(a).is_some_and(is_stunned_enemy) {
            r.action_mut(a).multiplier *= 2;
        }
    });
    table.set(T::ModifierDoubleDamageToStunnedEnemies, cryoblade);
    let harmless = Behaviour::new().modify(|r, card, _, a| {
        if is_blow_by(r, card, a) && target_is_general(r, a) {
            r.action_mut(a).multiplier = 0;
        }
    });
    table.set(T::ModifierCannotDamageGenerals, harmless);
}

fn kills(table: &mut Table) {
    table.set(T::ModifierKillWatchSpawnEntity, killing(|r, card, m, a| summon_where_it_died(r, card, m, a, card)));
    table.set(T::ModifierKillWatchSpawnEnemyEntity, killing(|r, card, m, a| summon_where_it_died(r, card, m, a, r.hit(a))));
    // Quahog: a fresh copy of what it killed, to its owner's hand.
    let bounce = killing(|r, _, _, a| {
        let dead = r.hit(a);
        let with = identity_of(r, dead);
        r.submit(act(A::PutCardInHandAction).by(r.owner(dead)).summon(r.card(dead).id).with(with));
    });
    table.set(T::ModifierKillWatchBounceEnemyToActionBar, bounce);
    // Thunderclap's: a fresh copy of what it killed, beside it.
    let copy = killing(|r, card, _, a| {
        let dead = r.hit(a);
        for to in pick_some(r, free_tiles_around(r, r.at(card)), 1) {
            let with = identity_of(r, dead);
            r.submit(silently(r, card).to(to).summon(r.card(dead).id).with(with));
        }
    });
    table.set(T::ModifierKillWatchSpawnCopyNearby, copy);
    let again = killing(|r, card, _, _| r.submit(act(A::RefreshExhaustionAction).from(card).on(card)));
    table.set(T::ModifierKillWatchRefreshExhaustion, again);
    // Deceptib0t: a Mech from its owner's deck, but never another of itself. Picks the Mech, then the tile.
    let deceptibot = killing(|r, card, _, _| {
        let mut mechs = r.state.player(r.player_of(card)).deck.clone();
        let is_mech = |c: &Card| c.kind == Kind::Unit && r.ctx.definition(c.id).race == Some(MECH) && c.id != r.card(card).id;
        mechs.retain(|&held| is_mech(r.card(held)));
        for target in pick_some(r, mechs, 1) {
            for to in pick_some(r, free_tiles_around(r, r.at(card)), 1) {
                r.submit(silently(r, card).to(to).on(target));
            }
        }
    });
    table.set(T::ModifierKillWatchDeceptibot, deceptibot);
    // Rage Reactor
    let reactor = killing(|r, card, m, a| {
        let place = r.at(r.hit(a));
        for to in pick_some(r, if is_blocked(r, place) { Vec::new() } else { vec![place] }, 1) {
            let egg = egg_from(r, m);
            r.submit(silently(r, card).to(to).summon(EGG).with(vec![egg]));
        }
    });
    table.set(T::ModifierKillWatchSpawnEgg, reactor);
}

fn taking(table: &mut Table) {
    table.set(T::ModifierEnemyTakeDamageWatchHealMyGeneral, enemy_damaged(t(heal_my_general)));
    table.set(T::ModifierTakeDamageWatchDamageEnemy, damaged(|r, card, m, _| r.damage_random_enemy(card, m.amt(), m.also_generals)));
    let same = |r: &R, a: Act| r.action(a).damage.unwrap_or(0);
    let mirror = damaged(move |r, card, _, a| r.damage(card, r.enemy_general(card), same(r, a)));
    table.set(T::ModifierTakeDamageWatchDamageEnemyGeneralForSame, mirror);
    let burst = damaged(move |r, card, _, a| {
        for unit in enemies_around(r, card) {
            r.damage(card, unit, same(r, a));
        }
    });
    table.set(T::ModifierTakeDamageWatchDamageNearbyEnemiesForSame, burst);
    let culprit = |r: &R, a: Act| unit_behind(r, r.source_of(a)).filter(|&unit| !r.is_general(unit));
    let dispel = damaged(move |r, _, m, a| {
        let unit = if m.also_generals { unit_behind(r, r.source_of(a)) } else { culprit(r, a) };
        if let Some(unit) = unit {
            r.give(unit, &[Arc::new(ModifierSpec::new(T::ModifierSilence))]);
        }
    });
    table.set(T::ModifierTakeDamageWatchDispel, dispel);
    table.set(T::ModifierTakeDamageWatchPutCardInHand, damaged(|r, card, m, _| r.put_in_hand(card, m.summons())));
    table.set(T::ModifierTakeDamageWatchSpawnRandomToken, damaged(t(summon_next)));
    table.set(T::ModifierTakeDamageWatchSpawnRandomBattlePet, damaged(t(summon_next)));
    // Juggernaut's: picks all the tiles, then what hatches from each Egg.
    let juggernaut = damaged(move |r, card, m, a| {
        for to in pick_some(r, free_tiles_around(r, r.at(card)), same(r, a) as usize) {
            let egg = egg_of(pick_from_pool(r, &m.summon_from, None), Vec::new());
            r.submit(silently(r, card).to(to).summon(m.summons()).with(vec![egg]));
        }
    });
    table.set(T::ModifierTakeDamageWatchJuggernaut, juggernaut);
    table.set(T::ModifierTakeDamageWatchSpawnEntity, damaged(t(summon_next)));
    let everyone = damaged(|r, card, m, _| {
        for unit in enemy_units(r, card) {
            r.damage(card, unit, m.amt());
        }
    });
    table.set(T::ModifierTakeDamageWatchDamageAllEnemies, everyone);
    let avenge = damaged(move |r, card, _, a| {
        if let Some(unit) = culprit(r, a) {
            kill(r, card, Some(unit));
        }
    });
    table.set(T::ModifierTakeDamageWatchDestroy, avenge);
    let creep = damaged(|r, card, _, _| {
        for unit in pick_some(r, enemy_units(r, card), 1) {
            r.submit(silently(r, card).to(r.at(unit)).summon(SHADOW_CREEP));
        }
    });
    table.set(T::ModifierTakeDamageWatchSpawnShadowCreep, creep);
    // Turns into another Battle Pet, once.
    let bur = surviving_damage(|r, card, m, _| {
        if use_up(r, card, m) {
            r.submit(act(A::RemoveAction).by(r.owner(card)).on(card));
            let id = pick_from_pool(r, &m.summon_from, Some(r.card(card).id));
            let pet = create_card(r, id, r.player_of(card), Vec::new());
            r.submit(act(A::PlayCardAsTransformAction).by(r.owner(card)).to(r.at(card)).on(pet));
        }
    });
    table.set(T::ModifierSurviveDamageWatchBur, bur);
    let retreat = surviving_damage(|r, card, m, _| {
        if use_up(r, card, m) {
            r.return_to_hand(card);
        }
    });
    table.set(T::ModifierSurviveDamageWatchReturnToHand, retreat);
    table.set(T::ModifierMyGeneralDamagedWatchBuffSelf, my_general_damaged(t(buff_self)));
    let buff_and_draw = my_general_damaged(|r, card, m, _| {
        buff_self(r, card, m);
        r.draw(r.owner(card));
    });
    table.set(T::ModifierMyGeneralDamagedWatchBuffSelfAndDrawACard, buff_and_draw);
    let strike = my_general_damaged(|r, card, m, _| {
        for unit in pick_some(r, minions_only(r, enemies_around(r, card)), 1) {
            r.damage(card, unit, m.amt());
        }
    });
    table.set(T::ModifierMyGeneralDamagedWatchDamageNearby, strike);
    let recover = my_general_damaged(|r, card, _, _| {
        let hurt = r.card(card).damage;
        if hurt > 0 {
            r.heal_self(card, hurt);
        }
    });
    table.set(T::ModifierMyGeneralDamagedWatchHealSelf, recover);
    let enrage = my_general_damaged(move |r, card, m, a| {
        apply_from(r, card, ModifierSpec::buff(Buffs::of(&[(Stat::Atk, same(r, a))])), m);
    });
    table.set(T::ModifierMyGeneralDamagedWatchBuffSelfAttackForSame, enrage);
    let unafraid = Behaviour::new().limit(1).modify(|r, card, _, a| {
        let by_general = r.source_of(a).is_some_and(|source| r.is_general(source));
        if is_attack(r.action(a).ty) && r.target_of(a) == Some(card) && by_general {
            r.action_mut(a).multiplier = 0;
        }
    });
    table.set(T::ModifierImmuneToDamageByGeneral, unafraid);
    // Including what their Opening Gambits target.
    let immune = Behaviour::new().limit(1).modify(|r, card, _, a| {
        if hits(r, card, a) && unit_behind(r, r.source_of(a)).is_some() {
            r.action_mut(a).multiplier = 0;
        }
    });
    table.set(T::ModifierImmuneToDamageFromMinionsAndGenerals, immune);
    // Eternal Heart: nothing kills it, but it is left with 1 health once the blow is over.
    let heart = Behaviour::new().limit(1).refuses(|r, card, m, request| {
        if request.ty != A::DieAction || request.target != Some(card) {
            return false;
        }
        let from = r.executing.map(|a| r.action(a).index);
        r.modifier_mut(card, m.index).rare_mut().saved_from = from;
        true
    });
    let heart = heart.after_cleanup(|r, card, m, a| {
        let saved_from = r.modifier(card, m.index).rare.as_ref().and_then(|rare| rare.saved_from);
        if saved_from == Some(r.action(a).index) {
            r.submit(act(A::SetDamageAction).by(r.owner(card)).on(card).amount(r.stats(card).max_hp - 1));
        }
    });
    table.set(T::ModifierEternalHeart, heart);
    let fragile = Behaviour::new().modify(|r, card, _, a| {
        if hits(r, card, a) {
            r.action_mut(a).multiplier *= 2;
        }
    });
    table.set(T::ModifierTakesDoubleDamage, fragile);
    let aura = Behaviour::new().active_in(Works::Everywhere).lasting(true).limit(1);
    table.set(T::PlayerModifierPreventSpellDamage, aura);
    let warded = Behaviour::new().limit(1).modify(|r, card, _, a| {
        let by_spell = r.source_of(a).is_some_and(|source| r.card(source).kind == Kind::Spell);
        if is_spell_damage(r, a) && r.target_of(a) == Some(card) && by_spell {
            r.action_mut(a).multiplier = 0;
        }
    });
    table.set(T::ModifierImmuneToSpellDamage, warded);
    let mend = damaged(|r, card, m, _| r.submit(act(A::HealAction).by(r.owner(card)).from(card).on(r.my_general(card)).amount(m.amt())));
    table.set(T::ModifierTakeDamageWatchHealMyGeneral, mend);
    let invulnerable = Behaviour::new().active_in(Works::Everywhere).lasting(true).limit(1).refuses(|_, card, _, request| {
        let ty = request.ty;
        let harms = matches!(ty, A::DieAction | A::HealAction) || (is_damage(ty) && ty != A::HurtingDamageAction);
        (request.target == Some(card) && harms) || (request.source == Some(card) && (ty == A::MoveAction || is_attack(ty)))
    });
    table.set(T::ModifierInvulnerable, invulnerable);
}
