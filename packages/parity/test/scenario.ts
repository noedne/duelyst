// Scripts for setting up exact situations. Both engines play each one, and every step,
// including the list of legal moves, is compared.

import assert from 'node:assert/strict';
import { appendFileSync } from 'node:fs';
import { statsOf, type Card, type Command, type Position } from '../../kernel/src/index.ts';
import { Pair, type Script } from '../src/compare.ts';
import { record } from '../src/recording.ts';
import { DUELYST } from '../../cards/src/game.ts';
import { CARD } from '../../cards/src/index.ts';

export const at = (x: number, y: number): Position => ({ x, y });
const place = ({ x, y }: Position) => at(x, y); // so that a unit will do for where it is

class NotInHand extends Error {}

/** For `npm run record`, which names a file in RECORD_TO: adds a game to it that both engines agreed on. */
export function writeDown(script: Script): void {
  const { RECORD_TO } = process.env;
  if (RECORD_TO) appendFileSync(RECORD_TO, `${JSON.stringify(record(script))}\n`);
}

/** Checks the end of a script, and writes it down. */
export function finish(pair: Pair): void {
  if (!pair.oracle.over) pair.legal();
  assert.equal(pair.mismatch, null, `seed ${pair.script.seed}`);
  writeDown(pair.script);
}

/** Runs a script with the first seed that deals the cards it needs. If few do, say from where to look, to save time. */
export function scenario(
  mine: number[], theirs: number[], script: (s: Scenario) => void, generals: [number, number] = [CARD.ArgeonHighmayne, CARD.KaleosXaan], from = 1,
): void {
  for (let seed = from; seed < from + 200; seed += 1) {
    try {
      const s = new Scenario(mine, theirs, seed, generals);
      script(s);
      finish(s.pair);
      return;
    } catch (error) {
      if (!(error instanceof NotInHand)) throw error;
    }
  }
  assert.fail('No seed dealt the cards this script needs');
}

/** Runs a script with every one of these seeds that deals the cards it needs, for outcomes that depend on the rolls. */
export function everySeed(
  seeds: number, mine: number[], theirs: number[], script: (s: Scenario) => void, generals: [number, number] = [CARD.ArgeonHighmayne, CARD.KaleosXaan],
): void {
  let ran = 0;
  for (let seed = 1; seed <= seeds; seed += 1) {
    try {
      const s = new Scenario(mine, theirs, seed, generals);
      script(s);
      finish(s.pair);
      ran += 1;
    } catch (error) {
      if (!(error instanceof NotInHand)) throw error;
    }
  }
  assert.ok(ran > 0, 'No seed dealt the cards this script needs');
}

export class Scenario {
  readonly pair: Pair;

  /** Cards are repeated to fill a deck. */
  constructor(mine: number[], theirs: number[], seed: number, generals: [number, number]) {
    const deck = (general: number, cards: number[]) => [general, ...Array.from({ length: DUELYST.deckSize - 1 }, (_, i) => cards[i % cards.length]!)];
    this.pair = new Pair({ decks: [deck(generals[0], mine), deck(generals[1], theirs)], seed, startingMana: 9 });
    this.do({ type: 'mulligan', player: 1, indices: [] }, { type: 'mulligan', player: 2, indices: [] });
  }

  get state() { return this.pair.state; }

  do(...commands: Command[]): this {
    for (const command of commands) {
      this.pair.legal();
      assert.equal(this.pair.mismatch, null);
      this.pair.apply(command);
      assert.equal(this.pair.mismatch, null);
    }
    return this;
  }

  /** Plays a card by ID. */
  play(id: number, to: Position): this {
    const { state } = this;
    const hand = state.players[state.current].hand.findIndex((i) => i !== null && state.cards[i]!.id === id);
    if (hand === -1) throw new NotInHand();
    return this.do({ type: 'play', hand, at: place(to) });
  }

  /** Casts the Bloodbound Spell. Each player's is ready from their third turn. */
  spell(to: Position): this { return this.do({ type: 'spell', at: place(to) }); }
  choose(to: Position): this { return this.do({ type: 'followup', at: place(to) }); }

  end(times = 1): this {
    for (let i = 0; i < times; i += 1) this.do({ type: 'endTurn' });
    return this;
  }

  move(from: Position, to: Position): this { return this.do({ type: 'move', from: place(from), to: place(to) }); }
  attack(from: Position, to: Position): this { return this.do({ type: 'attack', from: place(from), to: place(to) }); }

  /** Takes the first player's general to 6,2, two tiles from the other, who then puts these cards down beside theirs. */
  march(...foes: [number, Position][]): this {
    for (const x of [0, 2, 4]) {
      this.move(at(x, 2), at(x + 2, 2)).end();
      if (x === 4) for (const [id, where] of foes) this.play(id, where);
      this.end();
    }
    return this;
  }

  unit(p: Position): Card | undefined {
    return this.state.board.map((i) => this.state.cards[i]!).find((c) => c.kind === 'unit' && c.x === p.x && c.y === p.y);
  }

  tile(p: Position): Card | undefined {
    return this.state.board.map((i) => this.state.cards[i]!).find((c) => c.kind === 'tile' && c.x === p.x && c.y === p.y);
  }

  /** Units of this card on the board, of one player or of both. */
  units(id: number, player?: 0 | 1): Card[] {
    return this.state.board.map((i) => this.state.cards[i]!).filter((c) => c.id === id && (player === undefined || c.owner === player));
  }

  damageTo(p: Position): number { return this.unit(p)!.damage; }

  /** How many cards a player holds. */
  handSize(player: 0 | 1): number { return this.state.players[player].hand.filter((i) => i !== null).length; }

  /** How many copies of this card a player holds. */
  copiesInHand(player: 0 | 1, id: number): number {
    return this.state.players[player].hand.filter((i) => i !== null && this.state.cards[i]!.id === id).length;
  }

  /** Whether the current player may play this card on that tile. */
  isLegal(id: number, p: Position): boolean {
    const { hand } = this.state.players[this.state.current];
    return this.pair.legal().some((c) => c.type === 'play' && c.at.x === p.x && c.at.y === p.y && this.state.cards[hand[c.hand]!]!.id === id);
  }

  /** Gives up on this seed unless the current player holds all these cards. */
  skipUnlessHolding(...ids: number[]): void {
    const hand = this.state.players[this.state.current].hand.filter((i) => i !== null).map((i) => this.state.cards[i]!.id);
    if (!ids.every((id) => hand.includes(id))) this.skip();
  }

  stats(p: Position): string {
    const { atk, hp } = statsOf(this.pair.engine.context, this.unit(p)!);
    return `${atk}/${hp}`;
  }

  /** Tiles where this kind of command is legal. */
  choices(type: 'spell' | 'followup'): string[] {
    return this.pair.legal().flatMap((c) => (c.type === type ? [`${c.at.x},${c.at.y}`] : [])).sort();
  }

  /** Tiles the unit at `from` may attack. */
  targets(from: Position): string[] {
    return this.pair.legal().filter((c) => c.type === 'attack' && c.from.x === from.x && c.from.y === from.y)
      .map((c) => (c.type === 'attack' ? `${c.to.x},${c.to.y}` : '')).sort();
  }

  canMove(from: Position): boolean {
    return this.pair.legal().some((c) => c.type === 'move' && c.from.x === from.x && c.from.y === from.y);
  }

  /** Gives up on this seed, for scripts that also need a particular random result. */
  skip(): never { throw new NotInHand(); }

  lastEvents() { return this.pair.lastEvents(); }
}
