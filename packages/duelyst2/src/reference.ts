// Plays Duelyst II itself, without either kernel, and writes down what recording.ts would of a game that both agreed on.
// So the Rust kernel can be compared with it directly, also for cards that the TypeScript kernel doesn't have.

import { WEIGHTS, type Script } from '../../parity/src/compare.ts';
import type { Command } from '../../kernel/src/index.ts';
import { Oracle, SeededRng, type ActionEntry } from '../../parity/src/oracle.ts';
import { canonical, hashOf, type Recording } from '../../parity/src/recording.ts';
import { comparable } from '../../parity/src/view.ts';
import { randomDecks } from './decks.ts';
import { DUELYST2 } from './game.ts';

if (!process.env.DUELYST_REFERENCE || process.env.DUELYST_GAME_TYPE !== 'Ranked') throw new Error('Set DUELYST_REFERENCE to a checkout of Duelyst II, and DUELYST_GAME_TYPE to Ranked');
const { rules } = DUELYST2;
const MAX_TURNS = 40;

/** Everything a comparison looks at, a list for each hash. */
type Seen = unknown[];

class Watched {
  readonly oracle: InstanceType<typeof Oracle>;
  private past = { trace: 0, draws: 0, started: 0 };

  constructor({ decks, seed, startingMana = rules.startingMana }: Script) {
    this.oracle = new Oracle({ decks, startingMana, decksInOrder: false, rng: new SeededRng(seed) });
  }
  start(): Seen { return [this.draws(), this.oracle.state()]; }
  /** Each once. The game offers a tile twice for a choice if two units are on it. */
  moves(): string[] { return this.status() === 'active' ? [...new Set(this.oracle.legal().map(canonical))].sort() : []; }
  status() { return this.oracle.state().status; }

  private draws() {
    const draws = this.oracle.draws.slice(this.past.draws);
    this.past.draws = this.oracle.draws.length;
    return draws.map(({ value }) => ({ value })); // it doesn't know the range of those that Math.random gave
  }
  apply(command: Command): Seen {
    const before = this.moves();
    this.oracle.apply(command);
    const actions = this.oracle.trace.slice(this.past.trace).filter((entry): entry is ActionEntry => entry.type !== 'CommandSettled');
    this.past.trace = this.oracle.trace.length;
    // Duelyst II names the card that leaves a hand or deck. The original doesn't, and nor do the kernels.
    for (const action of actions) if (action.type === 'RemoveCardFromDeckAction' || action.type === 'RemoveCardFromHandAction') Object.assign(action, { target: null, to: null });
    const steps = actions.map(({ command: _, state, ...event }) => (
      { event: { ...event, started: event.started - this.past.started }, view: comparable(state!) }));
    this.past.started = this.oracle.started;
    const state = this.oracle.state();
    return [before, steps, this.draws(), comparable(state), state.status === 'active' ? this.oracle.fallen() : []];
  }
}

/** Why the reference stopped, if it crashed. The game then ends before that. */
export interface Played { recording: Recording & { onlyValues: true }; crash?: string }

/** A random game, mostly of the cards in `only`. */
export function playRandomly(seed: number, only: number[], maxCommands: number): Played {
  const bot = new SeededRng(seed ^ 0x2d2d2d);
  const script: Script = { ...randomDecks(seed, bot, only), commands: [] };
  const game = new Watched(script);
  const hashes = [hashOf(...game.start())];
  let crash: string | undefined;
  const play = (command: Command) => {
    const moves = game.moves();
    try {
      hashes.push(hashOf(...game.apply(command)));
      script.commands.push(command);
    } catch (error) {
      crash = (error as Error).stack?.split('\n').slice(0, 3).join(' ') ?? String(error);
      hashes.push(hashOf(moves));
    }
  };
  for (const player of [1, 2] as const) {
    play({ type: 'mulligan', player, indices: Array.from({ length: rules.openingHand }, (_, i) => rules.openingHand - 1 - i).filter(() => bot.next() < 0.4) });
  }
  const sensible = seed % 2 === 0;
  while (!crash && !game.oracle.over && script.commands.length < maxCommands) {
    const { board, turn } = game.oracle.state();
    if (turn >= MAX_TURNS) break;
    const owner = (at: { x: number; y: number }) => board.find((u) => u.kind === 'unit' && u.x === at.x && u.y === at.y)?.owner;
    const commands = game.oracle.legal().filter((c) => !sensible || c.type !== 'attack' || owner(c.from) !== owner(c.to));
    const types = [...new Set(commands.map((c) => c.type))];
    const weigh = (type: string) => (type === 'play' ? 14 : WEIGHTS[type]!);
    let roll = bot.next() * types.reduce((sum, type) => sum + weigh(type), 0);
    const type = types.find((t) => { roll -= weigh(t); return roll < 0; }) ?? types.at(-1);
    play(bot.pick(commands.filter((c) => c.type === type)));
  }
  if (!crash) hashes.push(hashOf(game.moves()));
  return { recording: { ...script, onlyValues: true, hashes: hashes.join('') }, ...(crash ? { crash } : {}) };
}

/** What a comparison looks at for one hash of a script, as text. */
export function seenAt(script: Script, at: number): string {
  const game = new Watched(script);
  let seen: Seen = game.start();
  for (const command of script.commands.slice(0, at)) seen = game.apply(command);
  return canonical(at > script.commands.length ? [game.moves()] : seen);
}
