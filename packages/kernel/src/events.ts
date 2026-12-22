// Telling abilities what is happening, phase by phase. While a player is choosing a target, or a
// hidden card is being revealed, events are stored instead, and delivered in order once that ends.
// Part of the resolver.

import type { Action, Card, Modifier, Phase, PhaseEvent } from './types.ts';
import type { Resolver } from './resolver.ts';
import { BEHAVIOURS } from './modifiers.ts';
import { cleanUp } from './board.ts';
import { age, growAura, refreshActive, shrinkAura } from './lifecycle.ts';

/** Tells every ability about a phase, or stores the event if the game is buffering. */
export function emit(r: Resolver, phase: Phase, action: Action): void {
  if (r.state.buffering) r.state.buffer.push({ phase, action });
  else emitNow(r, { phase, action });
}

function emitNow(r: Resolver, event: PhaseEvent): void {
  r.whileResolving(event.action, () => r.deliver((card, modifier) => react(r, event, card, modifier), (card) => {
    if (event.phase === 'cleanup') cleanUp(r, card, event.action.index);
  }));
  // Something started buffering in response, so everyone hears this again afterwards.
  if (r.state.buffering) r.state.buffer.push(event);
}

function react(r: Resolver, { phase, action }: PhaseEvent, card: Card, modifier: Modifier): void {
  const behaviour = BEHAVIOURS[modifier.type];
  if (phase === 'action' && action.target === card.index && action.damage && modifier.durability) {
    modifier.durability -= 1; // however much damage it was
  }
  switch (phase) {
    case 'overwatch':
      if (modifier.active && behaviour.overwatch) r.trigger(card, modifier, () => behaviour.overwatch?.(r, card, modifier, action));
      break;
    case 'before':
    case 'action':
    case 'afterCleanup':
      if (modifier.active && behaviour[phase] && (!action.causes.includes(modifier.index) || behaviour.reactsToItself?.(action))) {
        r.trigger(card, modifier, () => behaviour[phase]?.(r, card, modifier, action));
      }
      break;
    case 'active': refreshActive(r, card, modifier); break;
    case 'removeAura': shrinkAura(r, card, modifier); break;
    case 'addAura': growAura(r, card, modifier); break;
    case 'endTurnAging': age(r, card, modifier, 'end'); break;
    case 'startTurnAging': age(r, card, modifier, 'start'); break;
    case 'after': behaviour.after?.(r, card, modifier, action); break;
    default: break;
  }
}

/** Unlike other events, these are never held back. */
export function announce(r: Resolver, moment: 'startTurn' | 'endTurn'): void {
  r.deliver((card, modifier) => {
    if (modifier.active) r.trigger(card, modifier, () => BEHAVIOURS[modifier.type][moment]?.(r, card, modifier));
    if (moment === 'endTurn') BEHAVIOURS[modifier.type].turnEnded?.(r, card, modifier);
  });
}

/** Delivers everything that was stored. A reaction can start buffering again partway. */
export function stopBuffering(r: Resolver): void {
  const { state } = r;
  const stored = state.buffer;
  Object.assign(state, { followUp: null, buffering: false, buffer: [] });
  if (state.status === 'over') return;
  r.checkGameOver();
  for (let i = 0; i < stored.length; i += 1) {
    emitNow(r, stored[i]!);
    if (state.buffering && i + 1 < stored.length) {
      state.buffer.push(...stored.slice(i + 1));
      break;
    }
  }
}

export function startBuffering(r: Resolver): void { r.state.buffering = true; }
