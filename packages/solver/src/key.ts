// Tells whether two positions are the same for the rest of the game, however they came about.
//
// Playing the same things in another order gives other numbers to cards, abilities and actions. So the whole state is
// walked from the board on, and each is numbered anew when it is first met. Everything else is kept, unless it is named
// here as left out, with the reason. A key that says too much only makes the solver slower. One that says too little makes
// it claim that there is no win where there is one. Hence the tables: a new field doesn't compile until it is in one.

import type { Action, Card, GameState, Modifier, ModifierSpec, PlayerState } from '../../kernel/src/index.ts';

/** How each field of something is shown, or why it isn't. */
type Fields<T> = { [K in keyof Required<T>]: ((value: Exclude<T[K], undefined>, walk: Walk, whole: T) => unknown) | LeftOut };
interface LeftOut { leftOut: string }

const same = (value: unknown) => value;
const leftOut = (reason: string): LeftOut => ({ leftOut: reason });
const card = (index: number | null, walk: Walk) => walk.card(index);
const cards = (list: (number | null)[], walk: Walk) => list.map((index) => walk.card(index));
const byPlayer = (list: { card: number; player: number }[], walk: Walk) => list.map((one) => [walk.card(one.card), one.player]);

const GAME: Fields<GameState> = {
  board: cards,
  players: (players, walk) => players.map((player) => walk.show(player, PLAYER)),
  neutralReceivers: cards,
  status: same, turn: same, turnEnded: same, current: same, buffering: same,
  followUp: (pending, walk) => pending && [walk.card(pending.card), pending.choice], // not the snapshot: the solver never cancels
  unresolved: (actions, walk) => actions.map((action) => walk.show(action, ACTION)),
  buffer: (events, walk) => events.map(({ phase, action }) => [phase, walk.show(action, ACTION)]),
  // What some cards look back on. When there is no room for all of the dead, the first ones come back.
  fallen: (turns, walk) => turns.map((dead) => cards(dead, walk)),
  fallenByCause: (turns, walk) => turns.map((dead) => cards(dead, walk)),
  summonedThisTurn: (list, walk) => list.map((index) => placed(index, walk)),
  handedTo: byPlayer,
  forgotten: byPlayer,
  heals: same, healedThisTurn: same, spellsThisTurn: same,
  // Lists without an order come after those with one, so that cards that look alike have their numbers by then.
  damageThisTurn: (list, walk) => walk.unordered(list, ({ source }) => source, ({ type, amount, total }) => [type, amount, total]), // only counted
  attackers: (turns, walk) => turns.map((units) => walk.unordered(units, (unit) => unit, () => [])),
  // These are counted, or picked from at random, and otherwise only the last are asked for. See Walk.latest().
  spellsCast: (list, walk) => walk.unordered(list, (spell) => spell, () => []),
  minionsPlayed: (list, walk) => walk.unordered(list, (one) => one.card, (one) => [one.player]),
  unitsSummoned: (list, walk) => walk.unordered(list, (one) => one.card, (one) => [one.player]),
  putOnBoard: (list, walk) => walk.unordered(list, (put) => put.card, (put) => [put.player, put.type]),
  // `action` is only compared with the one being carried out
  doneBySpells: (list, walk) => walk.unordered(list, (done) => done.card, (done) => [done.type, done.player]).concat(list.map((done) => walk.action(done.spell)).sort((a, b) => a - b)),
  lists: leftOut('shown with the abilities that share them'),
  cards: leftOut('shown where they are met. No rule can find one that nothing refers to'),
  nextIndex: leftOut('only numbers things'),
  rng: leftOut('the solver looks at every result of a draw'),
};

const PLAYER: Fields<PlayerState> = {
  mana: same, maxMana: same, hasStartingHand: same, winner: same, spellActive: same, replacesMade: same, noTwoAlike: same,
  spell: card, hand: cards, deck: cards, receivers: cards,
  deckBefore: (before, walk) => cards(before.cards, walk), // cards made from now on are always newer than `since`
};

/** Where a card was before it was gone matters only to what is listed with its place. Else a spell that works wherever it is aimed would lead to 45 positions. */
const whereabouts = (at: number, _walk: Walk, { location }: Card) => (location === 'void' ? null : at);
const placed = (index: number | null, walk: Walk) => [walk.card(index), walk.placeOf(index)];

const CARD: Fields<Card> = {
  id: same, kind: same, owner: same, location: same, misfiled: same, x: whereabouts, y: whereabouts, general: same, wasGeneral: same, spell: same, baseHp: same,
  played: same, removed: same, damage: same, exhausted: same, movesMade: same, attacksMade: same, arrived: same,
  awaitingCleanup: (action) => action !== null, // every action from now on is later
  modifiers: (list, walk) => list.map((modifier) => walk.modifier(modifier)),
  dropped: (list, walk) => list.map((modifier) => walk.modifier(modifier)),
  unattached: (specs, walk) => walk.spec(specs),
  gives: (specs, walk) => walk.spec(specs),
  playedIn: (action, walk) => walk.action(action),
  followUpOf: card,
  playedBy: leftOut('only says who came first. See Walk.first()'),
  index: leftOut('numbering'),
};

const refs = (list: number[], walk: Walk) => cards(list, walk);
/** What an ability has beyond what it is made from. All of that is shown. */
const MODIFIER: Fields<Omit<Modifier, keyof ModifierSpec>> = {
  active: same, wasActive: same, removed: same, depleted: same, endTurnsElapsed: same, startTurnsElapsed: same, cost: same, turnsLeft: same,
  met: same, counted: same, countedBefore: same, fromAura: same, inherent: same, cardsLeft: same, used: same, triggered: same, fleeting: same, fulfilled: same,
  parent: (index, walk) => walk.ability(index),
  sourceCard: card,
  absorbed: () => true, // compared only with the action being carried out
  savedFrom: () => true,
  // Cards or spells that counted, none of which can again. But one trial counts costs.
  tally: (counted, _walk, whole) => ((whole as Modifier).type === 'ModifierFateSonghaiMinionQuest' ? counted : counted.length),
  broughtBy: (index, walk) => (index < 0 ? index : walk.card(index)),
  list: (list, walk) => walk.spec(list),
  savedList: (list, walk) => walk.spec(list),
  savedWith: (specs, walk) => walk.spec(specs),
  listFrom: (index, walk) => walk.ability(index),
  pets: ({ toAct, plan }, walk) => [refs(toAct, walk), plan.map(({ source, target, ...rest }) => [walk.card(source), walk.card(target), rest])],
  petsCalled: refs,
  coverage: (coverage, walk) => [refs(coverage.cards, walk), refs(coverage.leaving, walk), coverage.stale],
  appliedBy: leftOut('only says who came first. See Walk.first()'),
  index: leftOut('numbering'),
};

const ACTION: Fields<Action> = {
  type: same, player: same, to: same, trigger: same, from: same, slots: same, cost: same, cast: same, counted: same, damaging: same, immediate: same,
  amount: same, bonus: same, multiplier: same, absorbed: same, noStrikeback: same, damage: same, healed: same, around: same, spell: same, option: same, exhaustion: same,
  index: (index, walk) => walk.action(index),
  parent: (parent, walk) => parent && [walk.action(parent.index), parent.type],
  root: (index, walk) => index !== null && walk.action(index),
  source: placed, target: placed, playedAs: placed, replaced: placed, aimedAt: placed, inFrontOf: placed, behind: placed,
  causes: (list, walk) => list.map((index) => walk.ability(index)),
  modifier: (modifier, walk) => walk.modifier(modifier),
  newestThen: (newest, walk, { target }) => walk.countUpTo(target, newest),
};

const listed = <T>(fields: Fields<T>) => Object.entries(fields).filter(([, how]) => typeof how === 'function') as [string, (value: unknown, walk: Walk, whole: T) => unknown][];
const SHOWN = new Map<unknown, ReturnType<typeof listed>>([GAME, PLAYER, CARD, MODIFIER, ACTION].map((fields) => [fields, listed(fields as Fields<unknown>)]));
const OWN = new Set(Object.keys(MODIFIER));

class Walk {
  readonly #state: GameState;
  readonly #cards = new Map<number, number>();
  readonly #abilities = new Map<number, number>();
  readonly #actions = new Map<number, number>();
  constructor(state: GameState) { this.#state = state; }

  show<T extends object>(whole: T, fields: Fields<T>): unknown[] {
    return SHOWN.get(fields)!.map(([name, how]) => {
      const value = (whole as Record<string, unknown>)[name];
      return value === undefined ? undefined : how(value, this, whole);
    });
  }

  /** All about a card when it is first met. After that only its number. */
  card(index: number | null): unknown {
    if (index === null) return null;
    const known = this.#cards.get(index);
    if (known !== undefined) return known;
    this.#cards.set(index, this.#cards.size);
    const found = this.#state.cards[index];
    return found ? this.show(found, CARD) : 'gone';
  }

  placeOf(index: number | null): unknown {
    const found = index === null ? undefined : this.#state.cards[index];
    return found && [found.x, found.y];
  }

  modifier(modifier: Modifier): unknown {
    const made = Object.entries(modifier).filter(([name]) => !OWN.has(name));
    return [this.ability(modifier.index), this.show(modifier as Omit<Modifier, keyof ModifierSpec>, MODIFIER), this.spec(Object.fromEntries(made))];
  }

  /** The description of an ability, or part of one, whatever order it was written in. Copies refer to where they come from. */
  spec(value: unknown): unknown {
    if (Array.isArray(value)) return value.map((one) => this.spec(one));
    if (typeof value !== 'object' || value === null) return value;
    const entries = Object.entries(value).filter(([, one]) => one !== undefined).sort(([a], [b]) => (a < b ? -1 : 1));
    return entries.map(([name, one]) => [name, name === 'copyOf' ? this.#copyOf(one as NonNullable<ModifierSpec['copyOf']>) : this.spec(one)]);
  }
  #copyOf({ sourceCard, list, ...rest }: NonNullable<ModifierSpec['copyOf']>): unknown {
    return [this.card(sourceCard), list === undefined ? null : this.ability(list), this.spec(rest)];
  }

  /** The number of an ability or an action, which may be gone. */
  ability(index: number | null): number | null { return index === null ? null : renumber(this.#abilities, index); }
  action(index: number): number { return index < 0 ? index : renumber(this.#actions, index); }

  /** How many of a card's abilities are no newer than this. */
  countUpTo(index: number | null, newest: number): number {
    return index === null ? 0 : this.#state.cards[index]!.modifiers.filter((m) => m.index <= newest).length;
  }

  /** Lists that abilities met so far share with their copies. A list can name others, so it goes on until there are no more. */
  lists(): unknown[] {
    const found: unknown[] = [];
    for (const [index, number] of this.#abilities) { // reaches those added on the way
      if (this.#state.lists[index]) found.push([number, this.spec(this.#state.lists[index])]);
    }
    return found;
  }

  /** A list whose order nothing asks for. Sorting may tell apart what is the same, but never the other way round. */
  unordered<T>(list: T[], cardOf: (one: T) => number | null, more: (one: T) => unknown[]): unknown[] {
    const label = (one: T) => {
      const index = cardOf(one);
      const found = index === null ? undefined : this.#state.cards[index];
      return JSON.stringify([found?.id, index === null ? null : this.#cards.get(index), found?.owner, more(one)]);
    };
    return list.map((one) => ({ one, by: label(one) })).sort((a, b) => (a.by < b.by ? -1 : a.by > b.by ? 1 : 0))
      .map(({ one }) => [this.card(cardOf(one)), ...more(one)]);
  }

  /** The last things done, for the cards that bring one back. */
  latest(): unknown[] {
    const { cards: all, spellsCast, minionsPlayed, putOnBoard } = this.#state;
    const idOf = (index: number | undefined) => index !== undefined && all[index]!.id;
    return [idOf(spellsCast.at(-1)), ...[0, 1].map((player) => {
      const mine = spellsCast.filter((spell) => all[spell]!.owner === player);
      const last = idOf(mine.at(-1));
      const cast = putOnBoard.findLast((put) => put.player === player && all[put.card]!.kind === 'spell' && (put.type === 'PlayCardFromHandAction' || put.type === 'PlaySignatureCardAction'));
      const minion = minionsPlayed.findLast((one) => one.player === player);
      return [
        last, idOf(mine.findLast((spell) => all[spell]!.id !== last)), // Meditate leaves out its own kind
        cast && [idOf(cast.card), all[cast.card]!.arrived],
        minion && this.card(minion.card),
      ];
    })];
  }

  /**
   * Who came first, where something goes by that: abilities on the board that summon, units, and what the generals wear.
   * See comesFirst() in the kernel's spawning.ts, and wornArtifacts().
   */
  first(): unknown[] {
    const { board, cards: all } = this.#state;
    const abilities = board.flatMap((index) => all[index]!.modifiers);
    const summoners = abilities.filter((m) => m.summon !== undefined || m.summonOneOf || m.summonFrom);
    const worn = abilities.flatMap((m) => (m.durability === undefined || m.sourceCard === null ? [] : [m.sourceCard]));
    return [
      summoners.sort((a, b) => a.appliedBy - b.appliedBy || a.index - b.index).map((m) => this.ability(m.index)),
      [...new Set([...board, ...worn])].sort((a, b) => (all[a]!.playedBy ?? -1) - (all[b]!.playedBy ?? -1) || a - b).map((index) => this.card(index)),
    ];
  }
}

function renumber(numbers: Map<number, number>, index: number): number {
  const known = numbers.get(index);
  if (known !== undefined) return known;
  numbers.set(index, numbers.size);
  return numbers.size - 1;
}

export function positionKey(state: GameState): string {
  const walk = new Walk(state);
  return JSON.stringify([walk.show(state, GAME), walk.latest(), walk.first(), walk.lists()]);
}
