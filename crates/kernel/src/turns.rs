//! Abilities that act as turns start and end. As `turns.ts`.

use crate::behaviour::*;
use crate::board::{create_card, is_blocked, unit_still_at, units_on_board};
use crate::lifecycle::{apply, apply_from, copies_list, remove_modifier, specs_in};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, act};
use crate::spawning::pick_some;
use crate::types::*;
use crate::what::*;
use crate::when::*;

/// Crystal Arbiter: at the end of your turn, a buff for the opponent's. Arriving on the opponent's turn,
/// a buff for the rest of it. The buffs are its own, not its ability's.
fn crystal_arbiter() -> Behaviour {
    fn lasting(r: &mut R, card: Ix, m: &M, turns: i32) {
        for spec in &m.gives {
            apply(r, card, ModifierSpec { duration_end_turn: Some(turns), ..ModifierSpec::clone(spec) });
        }
    }
    end_of_turn(|r, card, m| lasting(r, card, m, 2)).activated(|r, card, m| {
        if r.is_ending_turn(card) {
            lasting(r, card, m, 2);
        }
        if Some(r.state.current) != r.owner(card) {
            lasting(r, card, m, 1);
        }
    })
}
fn doom(run: impl Fn(&mut R, Ix, &M) + S) -> Behaviour {
    end_of_turn(run).lasting(true).limit(1)
}
fn becomes(r: &mut R, card: Ix, m: &M, ty: T) {
    apply(r, card, ModifierSpec::new(ty));
    remove_modifier(r, card, m.index);
}
fn buff_my_general(r: &mut R, card: Ix, m: &M) {
    for spec in &m.gives {
        apply_from(r, r.my_general(card), spec.clone(), m);
    }
}
/// How many turns have ended since it came.
fn ends(r: &R, card: Ix, m: &M) -> i32 {
    r.modifier(card, m.index).ends
}
fn enemy_minions(r: &R, card: Ix) -> Vec<Ix> {
    enemy_units(r, card).into_iter().filter(|&unit| !r.is_general(unit)).collect()
}

pub fn fill(table: &mut Table) {
    // ---- As a turn ends ----
    let mut ending = |ty: T, run: fn(&mut R, Ix, &M)| table.set(ty, end_of_turn(run));
    // Psychic Conduit's: gives the unit back as the turn ends.
    ending(T::ModifierEndTurnWatchSwapAllegiance, |r, card, _| r.submit(act(A::SwapUnitAllegianceAction).on(card)));
    ending(T::ModifierEndTurnWatchRefreshArtifacts, |r, card, _| {
        r.submit(act(A::RefreshArtifactChargesAction).by(r.owner(card)).from(card).on(r.my_general(card)));
    });
    ending(T::ModifierEndTurnWatchDamageAllMinions, |r, card, m| {
        for tile in r.ctx.all_tiles() {
            if let Some(unit) = unit_still_at(r, tile).filter(|&unit| unit != card && !r.is_general(unit)) {
                r.damage(card, unit, m.amt());
            }
        }
    });
    ending(T::ModifierEndTurnWatchDamageNearbyEnemy, |r, card, m| {
        for unit in enemies_around(r, card) {
            if !r.is_general(unit) {
                r.damage(card, unit, m.amt());
            }
        }
    });
    // Eternity Painter. The original adds how tired each enemy was to the one card its ability names, so all
    // it ever paints get the whole list, and are as tired as the first was.
    ending(T::ModifierEndTurnWatchTransformNearbyEnemies, |r, card, m| {
        let mut painted: Vec<Ix> = Vec::new();
        for unit in enemies_around(r, card) {
            if r.is_general(unit) {
                continue;
            }
            let label = as_tired_as(r.card(unit));
            r.submit(act(A::RemoveAction).by(r.owner(card)).on(unit));
            let labels = copies_list(r, m);
            labels.push(Listed::Spec(label.clone()));
            let labels = specs_in(labels);
            for &earlier in &painted {
                r.card_mut(earlier).unattached.push(label.clone());
            }
            let target = create_card(r, m.summons(), r.player_of(unit), labels);
            painted.push(target);
            r.submit(act(A::PlayCardAsTransformAction).by(r.owner(unit)).to(r.at(unit)).on(target));
        }
    });
    ending(T::ModifierEndTurnWatchHealNearby, |r, card, m| {
        for unit in friends_around(r, card) {
            if m.also_generals || !r.is_general(unit) {
                r.heal(card, unit, m.amt());
            }
        }
    });
    ending(T::ModifierEndTurnWatchSpawnEgg, summon_next);
    ending(T::ModifierEndTurnWatchSpawnRandomEntity, summon_next);
    ending(T::ModifierEndTurnWatchSpawnTile, play_next);
    ending(T::ModifierEndTurnWatchApplyModifiersRandomly, |r, card, m| {
        for unit in pick_some(r, my_minions_near(r, card, m), m.count.unwrap_or(1) as usize) {
            r.give(unit, &m.gives);
        }
    });
    // Hallowed Ground: heals your unit on it as your turn ends. The heal is whoever's turn it is.
    ending(T::ModifierHallowedGround, |r, card, m| {
        if let Some(unit) = unit_still_at(r, r.at(card)).filter(|&unit| r.is_friend(unit, card)) {
            r.submit(act(A::HealAction).from(card).on(unit).amount(m.amt()));
        }
    });
    // Some of Duelyst II's do so on the opponent's turns too.
    let ending_with_buffs = |r: &mut R, card: Ix, m: &M| {
        if Some(r.state.current) == r.owner(card) || m.affects.contains(&Who::Opponent) {
            buff_my_minions_near(r, card, m);
        }
    };
    table.set(T::ModifierEndTurnWatchApplyModifiers, end_of_turn(buff_my_minions_near).end_turn(ending_with_buffs));
    let hurt_owner = |r: &mut R, card: Ix, m: &M| damage_my_general(r, card, m);
    table.set(T::ModifierEndEveryTurnWatchDamageOwner, end_of_every_turn(hurt_owner));
    table.set(T::ModifierEndTurnWatchGainTempBuff, crystal_arbiter());
    let respawn = Behaviour::new().active_in(Works::Everywhere).lasting(true).end_turn(|r, card, m| {
        let place = m.at.expect("a tile");
        r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(place).summon(m.summons()).with(m.summon_with.clone()));
    });
    table.set(T::PlayerModifierEndTurnRespawnEntityWithBuff, respawn);
    let respawn = Behaviour::new().active_in(Works::Everywhere).lasting(true).end_turn(|r, card, m| {
        let free: Vec<_> = r.ctx.all_tiles().filter(|&tile| !is_blocked(r, tile)).collect();
        if !free.is_empty() {
            let to = r.pick(&free);
            r.submit(act(A::PlayCardSilentlyAction).by(r.owner(card)).from(card).to(to).summon(m.summons()).with(m.summon_with.clone()));
        }
    });
    table.set(T::PlayerModifierEndTurnRespawnEntityAnywhere, respawn);

    // ---- Doom ----
    // Doom: at the end of each of its owner's turns, a step closer.
    table.set(T::ModifierDoomed3, doom(|r, card, m| becomes(r, card, m, T::ModifierDoomed2)));
    let second = |r: &mut R, card: Ix, m: &M| {
        if ends(r, card, m) > 1 {
            becomes(r, card, m, T::ModifierDoomed);
        }
    };
    table.set(T::ModifierDoomed2, doom(second));
    let last = |r: &mut R, card: Ix, m: &M| {
        // Otherwise it came at the end of this same turn.
        if ends(r, card, m) > 1 {
            r.submit(act(A::KillAction).by(r.owner(card)).from(r.enemy_general(card)).on(card));
            remove_modifier(r, card, m.index);
        }
    };
    table.set(T::ModifierDoomed, doom(last));

    // ---- As a turn starts ----
    let mut starting = |ty: T, run: fn(&mut R, Ix, &M)| table.set(ty, start_of_turn(run));
    starting(T::ModifierStartTurnWatchSummonDervish, play_next);
    // Wasteland Wraith: every enemy minion, then itself.
    starting(T::ModifierStartTurnWatchDestroySelfAndEnemies, |r, card, _| {
        for unit in enemy_minions(r, card).into_iter().chain([card]) {
            r.submit(act(A::KillAction).by(r.owner(card)).from(card).on(unit));
        }
    });
    // Lavastorm Obelysk: rightwards, then leftwards, with no source. The original spells the flag for
    // generals two ways, so they are always spared.
    starting(T::ModifierStartTurnWatchDamageEnemiesInRow, |r, card, m| {
        let here = r.at(card);
        for x in (here.x + 1..r.ctx.rules.board.columns).chain((0..here.x).rev()) {
            if let Some(unit) = unit_still_at(r, at(x, here.y)).filter(|&unit| !r.is_friend(unit, card) && !r.is_general(unit)) {
                r.submit(act(A::DamageAction).by(r.owner(card)).on(unit).amount(m.amt()));
            }
        }
    });
    starting(T::ModifierStartTurnWatchDamageEnemyGeneralBuffSelf, |r, card, m| {
        damage_enemy_general(r, card, m);
        buff_self(r, card, m);
    });
    starting(T::ModifierStartTurnWatchDamageMyGeneral, |r, card, m| {
        damage_my_general(r, card, m);
        for spec in &m.gives {
            apply_from(r, r.my_general(card), spec.clone(), m); // Duelyst II's Rage Reactor
        }
    });
    // Anyone, itself included.
    starting(T::ModifierStartTurnWatchDamageRandom, |r, card, m| {
        for unit in pick_some(r, units_on_board(r), 1) {
            r.damage(card, unit, m.amt());
        }
    });
    starting(T::ModifierStartTurnWatchSwapStats, |r, card, _| {
        r.card_mut(card).damage = 0;
        let stats = stats_without_auras(r.ctx, r.card(card));
        let swapped = Buffs::of(&[(Stat::Atk, stats.hp), (Stat::MaxHp, stats.atk)]);
        apply(r, card, ModifierSpec { absolute: vec![Stat::Atk, Stat::MaxHp], ..ModifierSpec::buff(swapped) });
    });
    let bounce = start_of_turn(|r, card, _| {
        if is_active(r.card(card)) {
            r.return_to_hand(card);
        }
    });
    table.set(T::ModifierStartTurnWatchBounceToActionBar, bounce.limit(1));
    // Iris Barrier
    let barrier = start_of_turn(buff_my_general).activated(|r, card, m| {
        if Some(r.state.current) == r.owner(card) {
            buff_my_general(r, card, m);
        }
    });
    table.set(T::ModifierStartTurnWatchApplyTempArtifactModifier, barrier);

    // ---- Grow ----
    table.set(T::ModifierGrow, growing(buff_self));
    table.set(T::ModifierGrowPermanent, growing(|r, card, m| r.give(card, &m.gives))); // outlives what caused it
    table.marks(&[T::ModifierGrowOnBothTurns]); // read by Grow
}
