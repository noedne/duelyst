//! Telling abilities what is happening, phase by phase. As `events.ts`. While a player is choosing a target, or a
//! hidden card is being revealed, events are stored instead, and delivered in order once that ends.

use crate::behaviour::{self, Hooks};
use crate::board::clean_up;
use crate::lifecycle::{age, grow_aura, refresh_active, shrink_aura};
use crate::resolver::R;
use crate::types::*;
use std::sync::Arc;

/// Tells every ability about a phase, or stores the event if the game is buffering.
pub fn emit(r: &mut R, phase: Phase, action: Act) {
    if r.state.buffering { r.state.buffer.push(PhaseEvent { phase, action }) } else { emit_now(r, PhaseEvent { phase, action }) }
}

fn emit_now(r: &mut R, event: PhaseEvent) {
    let PhaseEvent { phase, action } = event;
    let ran = r.action(action).index;
    let hurt = r.action(action).target.filter(|_| phase == Phase::Action && r.action(action).damage.is_some_and(|damage| damage > 0));
    let hook = match phase {
        Phase::Overwatch => Hooks::OVERWATCH,
        Phase::Before => Hooks::BEFORE,
        Phase::Action => Hooks::ACTION,
        Phase::After => Hooks::AFTER,
        Phase::AfterCleanup => Hooks::AFTER_CLEANUP,
        Phase::RemoveAura | Phase::AddAura => Hooks::AURAS,
        Phase::Cleanup | Phase::Active | Phase::EndTurnAging | Phase::StartTurnAging => 0,
    };
    r.while_resolving(action, |r| {
        r.deliver(
            |card, m| match phase {
                Phase::Cleanup => false,
                Phase::Active | Phase::EndTurnAging | Phase::StartTurnAging => true,
                Phase::RemoveAura | Phase::AddAura => m.coverage.is_some() || behaviour::of(m.ty).has(hook),
                _ => behaviour::of(m.ty).has(hook) || (Some(card) == hurt && m.durability.is_some()),
            },
            |r, card| {
                if phase == Phase::Cleanup {
                    clean_up(r, card, ran);
                }
            },
            |r, card, index| react(r, phase, action, hurt, card, index),
        );
    });
    // Something started buffering in response, so everyone hears this again afterwards.
    if r.state.buffering {
        r.state.buffer.push(event);
    }
}

fn react(r: &mut R, phase: Phase, action: Act, hurt: Option<Ix>, card: Ix, index: u32) {
    let whose = if Some(r.state.current) == r.owner(card) { Who::Me } else { Who::Opponent };
    let wears = |m: &Modifier| m.durability.is_some_and(|left| left != 0) && !m.safe_on.contains(&whose);
    if hurt == Some(card) && wears(r.modifier(card, index)) {
        let spec = Arc::make_mut(&mut r.modifier_mut(card, index).spec);
        spec.durability = spec.durability.map(|left| left - 1); // however much damage it was
    }
    match phase {
        Phase::Active => return refresh_active(r, card, index),
        Phase::RemoveAura => return shrink_aura(r, card, index),
        Phase::AddAura => return grow_aura(r, card, index),
        Phase::EndTurnAging => return age(r, card, index, true),
        Phase::StartTurnAging => return age(r, card, index, false),
        _ => {}
    }
    let modifier = r.modifier(card, index);
    let behaviour = behaviour::of(modifier.ty);
    let hook = match phase {
        Phase::Overwatch => &behaviour.overwatch,
        Phase::Before => &behaviour.before,
        Phase::Action => &behaviour.action,
        Phase::AfterCleanup => &behaviour.after_cleanup,
        _ => &behaviour.after,
    };
    let Some(hook) = hook else { return };
    if phase == Phase::After {
        let m = r.m(card, index);
        return hook(r, card, &m, action);
    }
    let is_own_doing = || phase != Phase::Overwatch && r.action(action).causes.contains(&index);
    if modifier.active && (!is_own_doing() || behaviour.reacts_to_itself == Some(r.action(action).ty)) {
        let m = r.m(card, index);
        r.trigger(&m, |r| hook(r, card, &m, action));
    }
}

/// Unlike other events, these are never held back.
pub fn announce(r: &mut R, ending: bool) {
    let hooks = if ending { Hooks::END_TURN | Hooks::TURN_ENDED } else { Hooks::START_TURN };
    r.deliver(
        |_, m| behaviour::of(m.ty).has(hooks),
        |_, _| {},
        |r, card, index| {
            let m = r.m(card, index);
            let behaviour = behaviour::of(m.ty);
            if r.modifier(card, index).active
                && let Some(hook) = if ending { &behaviour.end_turn } else { &behaviour.start_turn }
            {
                r.trigger(&m, |r| hook(r, card, &m));
            }
            if ending && let Some(hook) = &behaviour.turn_ended {
                hook(r, card, &m);
            }
        },
    );
}

/// Delivers everything that was stored. A reaction can start buffering again partway.
pub fn stop_buffering(r: &mut R) {
    let stored = std::mem::take(&mut r.state.buffer);
    r.state.follow_up = None;
    r.state.buffering = false;
    if r.state.status == Status::Over {
        return;
    }
    r.check_game_over();
    for (i, &event) in stored.iter().enumerate() {
        emit_now(r, event);
        if r.state.buffering && i + 1 < stored.len() {
            r.state.buffer.extend(&stored[i + 1..]);
            break;
        }
    }
}

pub fn start_buffering(r: &mut R) {
    r.state.buffering = true;
}
