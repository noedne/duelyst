// What an ability can hook into, and questions abilities ask about the action in front of them.

import type { ActionRequest } from './resolver.ts';
import type { Action, Aura, Card, Modifier, ModifierSpec, Position } from './types.ts';
import type { Resolver } from './resolver.ts';
import { allTiles, cardAt, generalOf, has, hasKind, belongsTo, hasTribe, statsOf } from './queries.ts';
import { anyUnitStillAt, tileAt } from './board.ts';

type Hook = (resolver: Resolver, card: Card, modifier: Modifier, action: Action) => void;

export interface ModifierBehaviour {
  /** Where the card must be for this to work. Default: on the board. */
  activeIn?: Card['location'][] | 'everywhere';
  /** Can a dispel remove it? Default: yes. */
  removable?: boolean;
  /** Reacts to such actions even if it caused them itself, which nothing else does. */
  reactsToItself?(action: Action): boolean;
  /** For those with a limit: does this one count towards it for another of its type? Default: yes. */
  sameAs?(one: Modifier, other: Modifier): boolean;
  /** Which keyword this counts as, for cards that look for minions with it. */
  keyword?: 'openingGambit' | 'dyingWish';
  /** Does a copy of the unit get it too? Default: yes. */
  cloneable?: boolean;
  /** Hidden from the opponent, so it is re-created when the card changes sides. */
  hidden?: boolean;
  /** Changes an action about to execute. Must not queue anything. */
  modify?: Hook;
  /** Interrupts an action before anything else reacts to it. */
  overwatch?: Hook;
  /** Before an action executes. Anything queued here lands ahead of its results. */
  before?: Hook;
  /** Whether it stops its card from dying. */
  refuses?(resolver: Resolver, card: Card, modifier: Modifier, request: ActionRequest): boolean;
  /** For a building: a turn closer to being finished. */
  progress?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** For Grow: grows now, whatever the time. */
  grow?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** Just after an action executed. */
  action?: Hook;
  /** Once the queue has emptied and the dead are gone, for each action that ran. */
  afterCleanup?: Hook;
  /** When either player's turn ends, before anything else happens. */
  endTurn?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** When either player's turn starts. */
  startTurn?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** Like `endTurn`, but even if it isn't working at the moment. */
  turnEnded?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** After an action and everything that answered it at once. Also even if it isn't working. */
  after?: Hook;
  /** While being attached to a card, before it becomes active. */
  attaching?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** How many of these one card can have working at once. Default: no limit. */
  limit?: number;
  /** For conditional abilities: what they grant works only while this holds. */
  met?(resolver: Resolver, card: Card, modifier: Modifier): boolean;
  /** Just before it is removed for running out of time. */
  expired?(resolver: Resolver, card: Card, modifier: Modifier): void;
  ownerChanged?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** A general is gone, and the game is about to end. */
  generalLost?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** Part of what its card is, so turning into something and back keeps it, as does going back to hand. */
  identity?: boolean | ((modifier: ModifierSpec) => boolean);
  /** Copies of it share one list. See Resolver.listOf. */
  sharesList?: boolean;
  /** While working, as auras let go of cards and then as they take hold. */
  auraShrinks?(resolver: Resolver, card: Card, modifier: Modifier): void;
  auraGrows?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** Whenever active states are refreshed, before anything reacts to that. */
  counting?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** Whenever auras are refreshed. */
  recount?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** Just before it is taken off a card, whatever the reason. */
  removing?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /**
   * When a cancelled choice throws the game away to rebuild it. Nothing it does can last, but random
   * draws do. `gone` holds the cards already thrown away, which no longer stand in the way.
   */
  thrownAway?(resolver: Resolver, card: Card, modifier: Modifier, gone: number[]): void;
  activated?(resolver: Resolver, card: Card, modifier: Modifier): void;
  deactivated?(resolver: Resolver, card: Card, modifier: Modifier): void;
  /** Whenever active states are refreshed, usually once the queue has emptied. */
  refreshed?(resolver: Resolver, card: Card, modifier: Modifier): void;
}

export const sourceOf = (resolver: Resolver, action: Pick<Action, 'source'>) => (
  action.source === null ? null : cardAt(resolver.state, action.source));
export const targetOf = (resolver: Resolver, action: Action) => (
  action.target === null ? null : cardAt(resolver.state, action.target));
/** An attack of any kind: chosen, caused by an ability, or forced by a spell. */
export const isAttack = ({ type }: Pick<Action, 'type'>) => type === 'AttackAction' || type === 'ForcedAttackAction';
export const isDamage = (action: Pick<Action, 'type'>) => isAttack(action) || action.type === 'DamageAction'
  || action.type === 'RandomDamageAction' || action.type === 'HurtingDamageAction' || action.type === 'DamageAsAttackAction';

/** An attack a player chose, rather than one caused by an ability. */
export const isChosenAttack = (action: Action, by: Card) => action.type === 'AttackAction'
  && !action.parent && action.source === by.index;
/** One a spell makes it do. Most abilities count that as if it had been chosen. */
export const isForcedAttack = (action: Action, by: Card) => action.type === 'ForcedAttackAction' && action.source === by.index;

/** What an action's damage comes to, with everything that has changed it so far. */
export function damageOf(r: Resolver, action: Pick<Action, 'type' | 'source' | 'amount' | 'bonus' | 'multiplier' | 'absorbed'>): number {
  const { type, amount = 0, bonus = 0, multiplier = 1, absorbed = 0 } = action;
  if (type === 'HurtingDamageAction') return r.ctx.rules.fatigueDamage; // nothing can change or prevent fatigue
  const base = isAttack(action) || type === 'DamageAsAttackAction' ? statsOf(r.ctx, sourceOf(r, action)!).atk : amount;
  return Math.floor(Math.max(0, Math.max(0, base + bonus) * multiplier - absorbed));
}

/** Done by a spell itself, rather than by something that reacted to it. */
export const isSpellDamage = (r: Resolver, action: Action) => isDamage(action) && action.causes.length === 0 && r.rootCard()?.kind === 'spell';

/** Damage this card has just dealt. */
export const dealtBy = (action: Action, card: Card) => isDamage(action) && action.source === card.index && (action.damage ?? 0) > 0;

export const isPlay = (action: Action) => action.type === 'PlayCardFromHandAction'
  || action.type === 'PlayCardAction' || action.type === 'PlayCardSilentlyAction'
  || action.type === 'CloneEntityAction';

/** Cards an aura reaches, in the order it reaches them. */
export function coveredBy(resolver: Resolver, card: Card, aura: Omit<Aura, 'grants'>): number[] {
  const { state, ctx } = resolver;
  const { reaches = ['board'] } = aura;
  const inRange = ({ x, y }: Position) => Math.abs(x - card.x) <= aura.radius && Math.abs(y - card.y) <= aura.radius;
  const column = aura.besideGeneralsColumn ? generalOf(state, card.owner!) : null;
  const found: (Card | undefined)[] = [];
  if (reaches.includes('board')) {
    found.push(...allTiles(ctx).filter(inRange).map((at) => (aura.kind === 'tile' ? tileAt(resolver, at) : anyUnitStillAt(resolver, at))));
  }
  const held = (indices: (number | null)[]) => indices.filter((i) => i !== null).map((i) => cardAt(state, i));
  if (reaches.includes('hand')) found.push(...state.players.flatMap((p) => held(p.hand)));
  if (reaches.includes('spell')) found.push(...held(state.players.map((p) => p.spell)));
  if (aura.self && !found.includes(card)) found.push(card); // even once it has left the board
  return found.filter((c) => c !== undefined)
    .filter((c) => (c === card ? aura.self === true : aura.to === 'everyone' || (c.owner === card.owner) === (aura.to === 'allies')))
    .filter((c) => (aura.generals || !c.general) && (!aura.kind || c.kind === aura.kind)
      && (!aura.only || aura.only.includes(c.id)) && (aura.race === undefined || belongsTo(ctx, c, aura.race)) && (!aura.having || has(c, aura.having))
      && (!aura.havingKind || hasKind(c, aura.havingKind))
      && (!aura.tribal || hasTribe(ctx, c)) && (!column || (c.x === column.x && Math.abs(c.y - column.y) <= 1)))
    .map((c) => c.index);
}
