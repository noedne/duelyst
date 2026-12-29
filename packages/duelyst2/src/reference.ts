// Plays Duelyst II itself, without either kernel, and writes down what recording.ts would of a game that both agreed on.
// So the Rust kernel can be compared with it directly, also for cards that the TypeScript kernel doesn't have.

import { WEIGHTS, type Script } from '../../parity/src/compare.ts';
import type { Command, PositionSetup, Ruleset } from '../../kernel/src/index.ts';
import { Oracle, SeededRng, type ActionEntry } from '../../parity/src/oracle.ts';
import { canonical, hashOf, type Recording } from '../../parity/src/recording.ts';
import { comparable } from '../../parity/src/view.ts';
import { randomDecks } from './decks.ts';
import { DUELYST2 } from './game.ts';
import { markedPosition, randomPosition } from './positions.ts';
import type { Scene } from './scenes.ts';

if (!process.env.DUELYST_REFERENCE || process.env.DUELYST_GAME_TYPE !== 'Ranked') throw new Error('Set DUELYST_REFERENCE to a checkout of Duelyst II, and DUELYST_GAME_TYPE to Ranked');
const { rules } = DUELYST2;
const MAX_TURNS = 40;
const PUZZLE_TURNS = 3;

/** Everything a comparison looks at, a list for each hash. */
type Seen = unknown[];

class Watched {
  readonly oracle: InstanceType<typeof Oracle>;
  private past = { trace: 0, draws: 0, started: 0 };

  constructor({ decks, seed, startingMana = rules.startingMana, position }: Script) {
    // A position is a puzzle here, and those don't shuffle decks.
    this.oracle = new Oracle({ decks, startingMana, decksInOrder: position !== undefined, rng: new SeededRng(seed), ...(position ? { position } : {}) });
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
export interface Played { recording: Recording & { onlyValues: true; rules?: Ruleset }; crash?: string }

/** A game that is being written down. */
class Writing {
  readonly game: Watched;
  readonly script: Script;
  private readonly hashes: string[];
  crash: string | undefined;

  constructor(start: Omit<Script, 'commands'>) {
    this.script = { ...start, commands: [] };
    this.game = new Watched(this.script);
    this.hashes = [hashOf(...this.game.start())];
  }
  play(command: Command): void {
    const moves = this.game.moves();
    try {
      this.hashes.push(hashOf(...this.game.apply(command)));
      this.script.commands.push(command);
    } catch (error) {
      this.crash = (error as Error).stack?.split('\n').slice(0, 3).join(' ') ?? String(error);
      this.hashes.push(hashOf(moves));
    }
  }
  /** Picks at random, playing cards more often than there are commands for it. */
  playAny(bot: InstanceType<typeof SeededRng>, sensible: boolean): void {
    const { board } = this.game.oracle.state();
    const owner = (at: { x: number; y: number }) => board.find((u) => u.kind === 'unit' && u.x === at.x && u.y === at.y)?.owner;
    const commands = this.game.oracle.legal().filter((c) => !sensible || c.type !== 'attack' || owner(c.from) !== owner(c.to));
    const types = [...new Set(commands.map((c) => c.type))];
    const weigh = (type: string) => (type === 'play' ? 14 : WEIGHTS[type]!);
    let roll = bot.next() * types.reduce((sum, type) => sum + weigh(type), 0);
    const type = types.find((t) => { roll -= weigh(t); return roll < 0; }) ?? types.at(-1);
    this.play(bot.pick(commands.filter((c) => c.type === type)));
  }
  goesOn(maxTurns: number): boolean { return !this.crash && !this.game.oracle.over && this.game.oracle.state().turn < maxTurns; }
  finish(more: { rules?: Ruleset } = {}): Played {
    if (!this.crash) this.hashes.push(hashOf(this.game.moves()));
    return { recording: { ...this.script, ...more, onlyValues: true, hashes: this.hashes.join('') }, ...(this.crash ? { crash: this.crash } : {}) };
  }
}

export interface Puzzle { name: string; position: PositionSetup; solution?: Command[] }

const IN_ORDER = { rules: { ...rules, decksInOrder: true } };

export function playScene({ name, position, commands }: Scene): Played {
  const writing = new Writing({ seed: 1, decks: [[], []], position });
  for (const command of commands) writing.play(command);
  if (writing.crash) throw new Error(`${name}: ${writing.crash}`);
  return writing.finish(IN_ORDER);
}

/** A puzzle's solution, or for a seed other than 0 a few turns of anything. */
export function playPuzzle({ name, position, solution }: Puzzle, seed: number): Played {
  const bot = new SeededRng(seed ^ 0x2d2d2d);
  const writing = new Writing({ seed, decks: [[], []], position });
  if (seed === 0) solution?.forEach((command) => writing.play(command));
  else while (writing.goesOn(PUZZLE_TURNS)) writing.playAny(bot, seed % 2 === 0);
  const { status, players } = writing.game.oracle.state();
  if (seed === 0 && solution && !(!writing.crash && status === 'over' && players[0]!.winner)) throw new Error(`The solution of ${name} doesn't win`);
  return writing.finish(IN_ORDER);
}

/** A few turns of anything, from a random position, with many of the cards in `only`. */
export function playPosition(seed: number, only: number[], isMarked = false): Played {
  const bot = new SeededRng(seed ^ 0x50051710);
  return playPuzzle({ name: `position ${seed}`, position: (isMarked ? markedPosition : randomPosition)(bot, only) }, seed);
}

/** A random game, mostly of the cards in `only`. */
export function playRandomly(seed: number, only: number[], maxCommands: number): Played {
  const bot = new SeededRng(seed ^ 0x2d2d2d);
  const writing = new Writing({ ...randomDecks(seed, bot, only) });
  for (const player of [1, 2] as const) {
    writing.play({ type: 'mulligan', player, indices: Array.from({ length: rules.openingHand }, (_, i) => rules.openingHand - 1 - i).filter(() => bot.next() < 0.4) });
  }
  while (writing.goesOn(MAX_TURNS) && writing.script.commands.length < maxCommands) writing.playAny(bot, seed % 2 === 0);
  return writing.finish();
}

/** What a comparison looks at for one hash of a script, as text. */
export function seenAt(script: Script, at: number): string {
  const game = new Watched(script);
  let seen: Seen = game.start();
  for (const command of script.commands.slice(0, at)) seen = game.apply(command);
  return canonical(at > script.commands.length ? [game.moves()] : seen);
}
