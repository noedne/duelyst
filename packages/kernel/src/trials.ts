// The Mythrons: cards that start in hand and stay locked there until their owner has passed a trial, and
// the emblems they give their general when they are played.

import type { Action, ActionType, Card, GameState, Modifier, ModifierType, PlayerIndex } from './types.ts';
import type { Resolver } from './resolver.ts';
import { targetOf, type ModifierBehaviour } from './behaviour.ts';
import { allTiles, baseAtkOf, cardAt, costOf, factionOf, has, unitDefinition, wornArtifacts } from './queries.ts';
import { PLAYS } from './actions.ts';
import { applyModifier, identityOf, removeModifier } from './lifecycle.ts';
import { everywhereElse, minionsCosting, pickSome } from './spawning.ts';
import { isBlocked, unitsOnBoard, unitStillAt } from './board.ts';
import { after, asTiredAs, dying, endOfTurn, give, myGeneral, whenPlayed, whileThere } from './watchers.ts';

type TurnRun = (r: Resolver, card: Card, m: Modifier) => void;

// ---- Trials ----

/** Works while the card waits in a hand or deck. Nothing takes it off. */
const waiting = { activeIn: ['hand', 'deck'], removable: false } satisfies ModifierBehaviour;

const showing = (r: Resolver, card: Card, status: ModifierType) => has(myGeneral(r, card), status);
/** The label on the general that says how the trial is going. Two cards with the same trial share it. */
function show(r: Resolver, card: Card, status: ModifierType, completed: boolean, amount?: number): void {
  applyModifier(r, myGeneral(r, card), { type: status, ...(amount === undefined ? {} : { amount }), ...(completed ? { completed } : {}) });
}
function hide(r: Resolver, card: Card, status: ModifierType): void {
  const general = myGeneral(r, card);
  if (has(general, status)) for (const label of general.modifiers.filter((m) => m.type === status)) removeModifier(r, general, label);
}

/**
 * Three trials look at everything a player has done. After a cancelled choice the original has forgotten which card
 * each action was about, and as it looks that up again, it gives a card back to the player whose hand or deck it was
 * put in. So a stolen minion can change sides without an action, while its old owner's events still reach it.
 */
function lookBack(r: Resolver, player: PlayerIndex): void {
  const { forgotten } = r.state;
  for (const { card } of forgotten.filter((one) => one.player === player)) cardAt(r.state, card).owner = player;
  r.state.forgotten = forgotten.filter((one) => one.player !== player);
}

interface Tally {
  status: ModifierType;
  /** What everything so far adds to the count, the action running now included. */
  past(r: Resolver, card: Card): number[];
  /** What an action adds to the count, if anything. The same thing twice counts once. */
  counts(r: Resolver, card: Card, action: Action): number | undefined;
  /** It looks at the target of everything its owner has done, whatever kind of action it was. */
  asksAll?: true;
  /** The label is made again even for something that was counted already. */
  eager?: true;
}

/**
 * A trial that counts things until there are enough. It looks up the past the first time it needs the count, and again
 * after a cancelled choice, when the original has forgotten the count and that the trial was over.
 */
function tallying({ status, past: found, counts, asksAll, eager }: Tally): ModifierBehaviour {
  const past = (r: Resolver, card: Card) => {
    if (asksAll) lookBack(r, card.owner!);
    return found(r, card);
  };
  const counted = (r: Resolver, card: Card, m: Modifier): number[] => {
    if (!m.tally) {
      m.tally = [];
      check(r, card, m, past(r, card));
    }
    return m.tally;
  };
  // The original doesn't stop once there are enough, so the label can be made over and over.
  const check = (r: Resolver, card: Card, m: Modifier, found: (number | undefined)[]): void => {
    if (m.fulfilled) return;
    for (const one of found) {
      if (one !== undefined) {
        const isNew = !counted(r, card, m).includes(one);
        if (isNew) m.tally!.push(one);
        if ((isNew || eager) && m.tally!.length < m.amount!) {
          hide(r, card, status);
          show(r, card, status, false, m.tally!.length);
        }
      }
      if (counted(r, card, m).length < m.amount!) continue;
      m.fulfilled = true;
      hide(r, card, status);
      show(r, card, status, true, m.tally!.length);
    }
  };
  return {
    ...waiting,
    activated(r, card, m) {
      check(r, card, m, past(r, card));
      if (!showing(r, card, status)) show(r, card, status, false, counted(r, card, m).length);
    },
    action(r, card, m, a) { check(r, card, m, [counts(r, card, a)]); },
  };
}

interface Watch {
  status: ModifierType;
  /** The emblem its card gives. With that, any other copy is unlocked from the start. */
  emblem: ModifierType;
  met(r: Resolver, card: Card, m: Modifier): boolean;
  /** Actions after which it looks again. */
  looksAfter(card: Card, action: Action): boolean;
  /** Progress to show on the label. */
  progress?(r: Resolver, card: Card, m: Modifier): number;
}

/** A trial that is over as soon as something is so. After a cancelled choice it has to be so again. */
function watching({ status, emblem, met, looksAfter, progress }: Watch): ModifierBehaviour {
  const label = (r: Resolver, card: Card, m: Modifier) => show(r, card, status, m.fulfilled === true, progress?.(r, card, m));
  return {
    ...waiting,
    activated(r, card, m) {
      if (has(myGeneral(r, card), emblem) || met(r, card, m)) m.fulfilled = true;
      if (!showing(r, card, status)) label(r, card, m);
    },
    action(r, card, m, a) {
      if (m.fulfilled || !looksAfter(card, a)) return;
      if (met(r, card, m)) m.fulfilled = true;
      else if (!progress) return;
      hide(r, card, status);
      label(r, card, m);
    },
  };
}

/** Which of the things spells have done this action is, if any. */
const doneBySpell = (r: Resolver, a: Action) => r.state.doneBySpells.find((done) => done.action === a.index);

const isSummon = (type: ActionType) => PLAYS.has(type) && !type.endsWith('AsTransformAction');
const isSmall = (r: Resolver, unit: Card) => unit.kind === 'unit' && baseAtkOf(r.ctx, unit) <= 1;
const printedCost = (r: Resolver, unit: Card) => unitDefinition(r.ctx, unit.id).cost;

type Done = GameState['doneBySpells'][number];
/** Counts spells, by something they did. */
const countingSpells = (test: (r: Resolver, card: Card, done: Done) => boolean): Pick<Tally, 'past' | 'counts'> => {
  const relevant = (r: Resolver, card: Card, done: Done) => done.player === card.owner && test(r, card, done);
  return {
    past: (r, card) => r.state.doneBySpells.filter((done) => relevant(r, card, done)).map(({ spell }) => spell),
    counts(r, card, a) {
      const done = doneBySpell(r, a);
      return done && relevant(r, card, done) ? done.spell : undefined;
    },
  };
};

// (Sets can't include PLAYS: as this file loads, actions.ts may not have yet.)
const MOVES: ReadonlySet<ActionType> = new Set([
  'MoveAction', 'TeleportAction', 'RandomTeleportAction', 'TeleportInFrontOfUnitAction', 'TeleportBehindUnitAction', 'SwapGeneralAction', 'SwapUnitsAction',
]);
const COMES_OR_GOES: ReadonlySet<ActionType> = new Set(['SwapUnitAllegianceAction', 'RemoveAction', 'DieAction']);
/** The ways to put a card in a hand or deck that know which card it is. */
const HANDS_OVER: ReadonlySet<ActionType> = new Set(['DrawCardAction', 'ReplaceCardFromHandAction', 'PutCardInHandAction', 'PutCardInDeckAction']);
const CHANGES_CARDS: ReadonlySet<ActionType> = new Set([
  'DrawCardAction', 'BurnCardAction', 'ReplaceCardFromHandAction', 'PutCardInHandAction', 'PutCardInDeckAction', 'RemoveCardFromDeckAction',
]);

const isToken = (r: Resolver, unit: Card) => unit.kind === 'unit' && unitDefinition(r.ctx, unit.id).token === true;
const myMinions = (r: Resolver, card: Card) => unitsOnBoard(r).filter((unit) => unit.owner === card.owner && !unit.general);
/** Different tokens in play. All buildings together count as one. */
const kindsOfToken = (r: Resolver, card: Card, { cards: buildings = [] }: Modifier): number => new Set(
  myMinions(r, card).filter((unit) => isToken(r, unit)).map(({ id }) => (buildings.includes(id) ? 'building' : id))).size;

// ---- Emblems ----

/** What a general gets from a Mythron. It outlasts everything, and a second one adds nothing. */
const emblem = { activeIn: 'everywhere', removable: false, cloneable: false, limit: 1 } satisfies ModifierBehaviour;
const summoningUnit = after('action', (r, card, _m, a) => isSummon(a.type) && a.player === card.owner && targetOf(r, a)?.kind === 'unit');

/** Minions have something for as long as they are its owner's: those in play, and any gained since. */
function favouring(gift: ModifierType, test: (r: Resolver, unit: Card) => boolean, sparesItsCard: boolean): ModifierBehaviour {
  return {
    ...emblem,
    activated(r, card, m) {
      for (const unit of myMinions(r, card)) if (test(r, unit) && !(sparesItsCard && unit.index === m.sourceCard)) give(r, unit, m.gives);
    },
    action(r, card, m, a) {
      const unit = targetOf(r, a);
      if (unit?.kind !== 'unit') return;
      const swapped = a.type === 'SwapUnitAllegianceAction';
      if ((PLAYS.has(a.type) && a.player === card.owner) || (swapped && unit.owner === card.owner)) {
        if (test(r, unit)) give(r, unit, m.gives);
      } else if (swapped) for (const given of unit.modifiers.filter(({ type }) => type === gift)) removeModifier(r, unit, given);
    },
  };
}

const wearing: ModifierBehaviour = { ...emblem, activeIn: ['board'], ...whileThere((r, card, m) => wornArtifacts(r.state, card).length >= m.count!) };

/** Each of your minions turns into one that costs a mana more, if there is one. The original rolls even if not. */
const promote: TurnRun = (r, card, m) => {
  const units = allTiles(r.ctx).flatMap((at) => unitStillAt(r, at) ?? []);
  for (const unit of units.filter((u) => u.owner === card.owner && !u.general && u.id !== m.card)) {
    const options = minionsCosting(r, [{ faction: factionOf(r.ctx, card), kind: 'unit', hidden: false, token: false, general: false }], costOf(r.ctx, unit) + 1, m.card!);
    if (options.length === 0) continue;
    const summon = options[r.randomInt(options.length)]!;
    if (unitDefinition(r.ctx, summon).cost <= costOf(r.ctx, unit)) continue;
    r.submit({ type: 'RemoveAction', player: card.owner!, target: unit });
    r.submit({ type: 'PlayCardAsTransformAction', player: card.owner!, to: { x: unit.x, y: unit.y }, summon, summonWith: [asTiredAs(unit)] });
  }
};

/**
 * What a label says is part of what it is to the original, so one that says the trial is done works beside one that
 * doesn't. With its translations loaded, that goes for two different counts too, but no rule asks more than whether
 * one works.
 */
const label = {
  activeIn: 'everywhere', removable: false, limit: 1, sameAs: (one, other) => one.completed === other.completed,
} satisfies ModifierBehaviour;

export const TRIALS = {
  // ---- What every Mythron has ----
  ModifierStartsInHand: { activeIn: 'everywhere' }, // see createGame(). Only the first in a deck does
  ModifierCannotBeRemovedFromHand: { activeIn: ['hand', 'board'] }, // see isStuckInHand()
  ModifierOnSummonFromHandApplyEmblems: whenPlayed((r, card, m) => give(r, myGeneral(r, card), m.gives)),

  // ---- Trials ----
  // Summon minions with at most 1 Attack.
  ModifierFateLyonarSmallMinionQuest: tallying({
    status: 'ModifierQuestStatusLyonar',
    asksAll: true,
    eager: true,
    past: (r, card) => r.state.putOnBoard.filter((put) => put.player === card.owner && isSummon(put.type) && isSmall(r, cardAt(r.state, put.card))).map((put) => put.card),
    counts: (r, card, a) => (a.player === card.owner && isSummon(a.type) && isSmall(r, targetOf(r, a)!) ? a.target! : undefined),
  }),
  // Play minions of different costs from your hand.
  ModifierFateSonghaiMinionQuest: tallying({
    status: 'ModifierQuestStatusSonghai',
    asksAll: true,
    past: (r, card) => r.state.minionsPlayed.filter(({ player }) => player === card.owner).map((played) => printedCost(r, cardAt(r.state, played.card))),
    counts(r, card, a) {
      const unit = targetOf(r, a);
      return a.type === 'PlayCardFromHandAction' && a.player === card.owner && unit?.kind === 'unit' ? printedCost(r, unit) : undefined;
    },
  }),
  // Cast spells that destroy your own minions, or your general.
  ModifierFateAbyssianDyingQuest: tallying({
    status: 'ModifierQuestStatusAbyssian', asksAll: true, eager: true, ...countingSpells((r, card, done) => done.type === 'DieAction' && cardAt(r.state, done.card).owner === card.owner),
  }),
  // Cast spells that give a minion Attack, other than one the spell itself summoned.
  ModifierFateMagmarBuffQuest: tallying({
    status: 'ModifierQuestStatusMagmar',
    ...countingSpells((r, _card, done) => {
      const unit = cardAt(r.state, done.card);
      return done.type === 'ApplyModifierAction' && !unit.general && unit.playedIn !== done.spell;
    }),
  }),
  // Your general reaches the far column wearing an artifact.
  ModifierFateVetruvianMovementQuest: watching({
    status: 'ModifierQuestStatusVetruvian',
    emblem: 'PlayerModifierEmblemSituationalVetQuestFrenzy',
    met(r, card) {
      const general = myGeneral(r, card);
      return general.x === (card.owner === 0 ? r.ctx.rules.board.columns - 1 : 0) && wornArtifacts(r.state, general).length > 0;
    },
    looksAfter: (_card, { type }) => PLAYS.has(type) || MOVES.has(type),
  }),
  // Have different tokens in play at once.
  ModifierFateVanarTokenQuest: watching({
    status: 'ModifierQuestStatusVanar',
    emblem: 'PlayerModifierEmblemSummonWatchVanarTokenQuest',
    met: (r, card, m) => kindsOfToken(r, card, m) >= m.amount!,
    looksAfter: (_card, { type }) => PLAYS.has(type) || COMES_OR_GOES.has(type),
    progress: kindsOfToken,
  }),
  // Bring a deck without two cards alike. See isLocked(): a cancelled choice can't undo this one.
  ModifierFateSingleton: watching({
    status: 'ModifierQuestStatusNeutral',
    emblem: 'PlayerModifierEmblemSummonWatchSingletonQuest',
    met: (r, card) => r.state.players[card.owner!].noTwoAlike,
    looksAfter: (card, { type, player }) => player === card.owner && CHANGES_CARDS.has(type),
  }),

  ModifierQuestStatusLyonar: label,
  ModifierQuestStatusSonghai: label,
  ModifierQuestStatusVetruvian: label,
  ModifierQuestStatusAbyssian: label,
  ModifierQuestStatusMagmar: label,
  ModifierQuestStatusVanar: label,
  ModifierQuestStatusNeutral: label,

  // ---- Emblems ----
  PlayerModifierEmblemEndTurnWatchLyonarSmallMinionQuest: { ...emblem, activeIn: ['board'], ...endOfTurn(promote) },
  PlayerModifierEmblemSummonWatchSonghaiMeltdownQuest: {
    ...emblem,
    ...summoningUnit((r, card, _m, a) => {
      const unit = targetOf(r, a)!;
      const amount = costOf(r.ctx, unit);
      if (amount > 0) r.submit({ type: 'RandomDamageAction', player: card.owner!, source: unit, amount, option: 'generals' });
    }),
  },
  PlayerModifierEmblemSituationalVetQuestFrenzy: wearing,
  PlayerModifierEmblemSituationalVetQuestFlying: wearing,
  PlayerModifierEmblemSituationalVetQuestCelerity: wearing,
  PlayerModifierEmblemSummonWatchAbyssUndyingQuest: favouring('ModifierQuestBuffAbyssian', () => true, true),
  PlayerModifierEmblemSummonWatchVanarTokenQuest: favouring('ModifierQuestBuffVanar', isToken, false),
  PlayerModifierEmblemSummonWatchSingletonQuest: favouring('ModifierQuestBuffNeutral', () => true, true),
  // Those it gives go with it, unlike what the other emblems give.
  PlayerModifierEmblemSummonWatchFromHandMagmarBuffQuest: {
    ...emblem,
    ...after('action', (r, card, _m, a) => a.type === 'PlayCardFromHandAction' && a.player === card.owner && targetOf(r, a)?.kind === 'unit')((r, _card, m, a) => {
      for (const gift of m.gives ?? []) applyModifier(r, targetOf(r, a)!, gift, m);
    }),
  },

  // ---- What minions get from them ----
  ModifierQuestBuffVanar: { activeIn: 'everywhere', limit: 1 },
  ModifierQuestBuffNeutral: { activeIn: 'everywhere', limit: 1 },
  // Comes back, on a random tile other than where it died.
  ModifierQuestBuffAbyssian: {
    limit: 1,
    ...dying((r, card) => {
      for (const to of pickSome(r, everywhereElse(r, card).filter((at) => !isBlocked(r, at)), 1)) {
        r.submit({ type: 'PlayCardSilentlyAction', player: card.owner!, source: card, to, summon: card.id, summonWith: identityOf(r, card) });
      }
    }),
  },
} satisfies Partial<Record<ModifierType, ModifierBehaviour>>;

/**
 * Whether a card can't be taken out of a hand. A Mythron can't, but the original compares only the slot, not whose
 * hand it is in. So a Mythron also keeps the card in the same slot of the other hand where it is.
 */
export function isStuckInHand(r: Resolver, card: Card): boolean {
  const slot = r.state.players[card.owner!].hand.indexOf(card.index);
  return slot !== -1 && r.state.players.some(({ hand }) => hand[slot] != null && has(cardAt(r.state, hand[slot]), 'ModifierCannotBeRemovedFromHand'));
}

/** Keeps what a trial could ask about later, such as what a spell did. `step` is what the player did. */
export function recordForTrials(r: Resolver, step: Action, action: Action): void {
  const { type, target, modifier } = action;
  if (target !== null && HANDS_OVER.has(type)) r.state.handedTo.push({ card: target, player: action.player });
  if (target === null || (type !== 'DieAction' && type !== 'ApplyModifierAction')) return;
  if (step.type !== 'PlayCardFromHandAction' && step.type !== 'PlaySignatureCardAction') return;
  if (step.target === null || cardAt(r.state, step.target).kind !== 'spell') return;
  const strengthens = (modifier?.buffs?.atk ?? 0) > 0 && !modifier!.rebased?.includes('atk') && !modifier!.absolute?.includes('atk');
  if (type === 'DieAction' ? cardAt(r.state, target).kind !== 'unit' : !strengthens) return;
  r.state.doneBySpells.push({ action: action.index, type, player: action.player, card: target, spell: step.index });
}
