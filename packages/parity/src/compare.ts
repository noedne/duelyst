// Plays the same game on both engines and reports the first difference.

import {
  createEngine, fallenMinions, type Command, type Engine, type GameEvent, type GameState, type Position,
  type PositionSetup, type RandomDraw,
} from '../../kernel/src/index.ts';
import {
  ABILITY_CARDS, CORE_ARTIFACTS, CORE_MINIONS, CORE_SPELLS, KEYWORD_UNITS, PLAIN_UNITS, SHIMZAR_ARTIFACTS, SHIMZAR_MINIONS,
} from '../../cards/src/index.ts';
import { DUELYST, type Game } from '../../cards/src/game.ts';
import { Oracle, SeededRng, type ActionEntry, type OracleGame, type View } from './oracle.ts';
import { NO_TWO_ALIKE, THEMES } from './themes.ts';
import { comparable, viewOf } from './view.ts';

export interface Script {
  seed: number; decks: [number[], number[]]; commands: Command[];
  /** Set to skip the slow start, so expensive cards meet each other sooner. */
  startingMana?: number;
  /** To start in the middle. The decks are then empty: the position has its own. */
  position?: PositionSetup;
}
type Setup = Omit<Script, 'commands'>;
export interface Mismatch { command: number; what: string; differences: string[] }
export interface Coverage {
  commands: number; actions: number; draws: number; legalMoves: number; turns: number;
  finished: boolean; types: Record<string, number>;
  /** Rare cases worth knowing were reached. */
  drawnGame: boolean; burned: number;
  /** The original crashed in a way we know of, so nothing after that can be compared. */
  crashed: boolean;
}
export interface Result { script: Script; mismatch: Mismatch | null; coverage: Coverage }

/** Every path at which two plain values differ, as "path: original / kernel". */
export function differences(original: unknown, kernel: unknown, path = ''): string[] {
  if (Object.is(original, kernel)) return [];
  if (original && kernel && typeof original === 'object' && typeof kernel === 'object') {
    const a = original as Record<string, unknown>;
    const b = kernel as Record<string, unknown>;
    return [...new Set([...Object.keys(a), ...Object.keys(b)])]
      .flatMap((key) => differences(a[key], b[key], path ? `${path}.${key}` : key));
  }
  return [`${path}: original ${JSON.stringify(original)} / kernel ${JSON.stringify(kernel)}`];
}

const keyOf = (command: { type: string }): string => {
  const c = command as Record<string, unknown>;
  return JSON.stringify(Object.keys(c).sort().map((k) => [k, c[k]]));
};

/**
 * What the original fails to read, and where.
 * A Dagona that came down without a minion to land on, as from Evolutionary Apex, has none to give back. The original
 * crashes if another Dagona, or a unit with a similar Dying Wish, dies and plans its summon around that one.
 * Aphotic Drain and Aurora's Tears expect to find the caster's general, and can't while Indominus protects it.
 */
const KNOWN_CRASHES = [
  ["'getType'", 'ModifierDyingWishSpawnEntity.onDyingWish'],
  ["'isGeneral'", 'SpellLifeDrain.onApplyEffectToBoardTile'],
  ["'getArtifactModifiersGroupedByArtifactCard'", 'SpellAurorasTears.onApplyEffectToBoardTile'],
] as const;
const isKnownCrash = (error: unknown) => error instanceof TypeError
  && KNOWN_CRASHES.some(([read, where]) => error.message.includes(`reading ${read}`) && error.stack?.includes(where));

/** Both engines, side by side, checked after every command. */
export class Pair {
  /** What has been played so far. */
  readonly script: Script;
  readonly oracle: OracleGame;
  readonly engine: Engine;
  state: GameState;
  mismatch: Mismatch | null = null;
  readonly coverage: Coverage = {
    commands: 0, actions: 0, draws: 0, legalMoves: 0, turns: 0, finished: false, types: {},
    drawnGame: false, burned: 0, crashed: false,
  };
  private steps: { event: GameEvent; view: View }[] = [];
  private draws: RandomDraw[] = [];
  private seen = { trace: 0, draws: 0, started: 0 };

  constructor(setup: Setup, game: Game = DUELYST) {
    this.script = { ...setup, commands: [] };
    const { decks, seed, startingMana = game.rules.startingMana, position } = setup;
    const engine = createEngine({ ...game, rules: { ...game.rules, startingMana } });
    this.engine = engine;
    this.oracle = new Oracle({ decks, startingMana, decksInOrder: game.rules.decksInOrder, rng: new SeededRng(seed), ...(position ? { position } : {}) });
    const observer = { onDraw: (d: RandomDraw) => { this.draws.push(d); } };
    this.state = position ? engine.createPosition({ ...position, seed }, observer) : engine.createGame({ decks, seed }, observer);
    this.checkDraws();
    this.check('starting state', this.oracle.state(), viewOf(engine.context, this.state));
  }

  private check(what: string, original: unknown, kernel: unknown): void {
    if (this.mismatch) return;
    const found = differences(original, kernel);
    if (found.length) this.mismatch = { command: this.coverage.commands, what, differences: found };
  }

  private checkDraws(): void {
    const original = this.oracle.draws.slice(this.seen.draws);
    this.seen.draws = this.oracle.draws.length;
    this.check('random draws', original.map((d) => d.value), this.draws.map((d) => d.value));
    original.forEach((d, i) => {
      if (!d.raw) this.check(`random draw ${i}`, { max: d.max, result: d.result }, { max: this.draws[i]?.max, result: this.draws[i]?.result });
    });
    this.coverage.draws += original.length;
    this.draws = [];
  }

  /** What the last command caused. */
  lastEvents(): GameEvent[] { return this.steps.map((s) => s.event); }

  /** Commands both engines allow. */
  legal(): Command[] {
    const original = this.oracle.legal();
    const kernel = this.engine.legalCommands(this.state);
    this.check('legal commands', original.map(keyOf).sort(), kernel.map(keyOf).sort());
    this.coverage.legalMoves += original.length;
    return original;
  }

  apply(command: Command): void {
    this.coverage.commands += 1;
    this.script.commands.push(command);
    try {
      this.oracle.apply(command);
    } catch (error) {
      if (!isKnownCrash(error)) throw error;
      this.coverage.crashed = true;
      return;
    }
    this.steps = [];
    const result = this.engine.step(this.state, command, {
      onAction: (event, state) => this.steps.push({ event, view: viewOf(this.engine.context, state) }),
      onDraw: (draw) => this.draws.push(draw),
    });
    if (!result.ok) {
      this.check('command accepted', 'yes', result.reason);
      return;
    }
    this.state = result.state;

    const trace = this.oracle.trace.slice(this.seen.trace);
    this.seen.trace = this.oracle.trace.length;
    const actions = trace.filter((e): e is ActionEntry => e.type !== 'CommandSettled');
    this.check('action order', actions.map((e) => e.type), this.steps.map((s) => s.event.type));
    actions.forEach(({ command: _, state, ...event }, i) => {
      const step = this.steps[i];
      const label = `action ${i + 1} (${event.type})`;
      this.check(label, { ...event, started: event.started - this.seen.started }, step?.event);
      if (!state) throw new Error('The oracle was told not to record state');
      this.check(`state after ${label}`, comparable(state), step && comparable(step.view));
      this.coverage.types[event.type] = (this.coverage.types[event.type] ?? 0) + 1;
    });
    this.seen.started = this.oracle.started;
    this.coverage.actions += actions.length;
    this.checkDraws();
    this.check('state after command', comparable(this.oracle.state()), comparable(viewOf(this.engine.context, this.state)));
    if (this.state.status === 'active') {
      this.check('dead minions', this.oracle.fallen(), ([0, 1] as const).map((p) => fallenMinions(this.engine.context, this.state, p).map((c) => c.id)));
    }
    this.coverage.turns = this.state.turn;
    this.coverage.finished = this.state.status === 'over';
    this.coverage.drawnGame = this.coverage.finished && !this.state.players.some((p) => p.winner);
    this.coverage.burned = Object.values(this.state.cards).filter((c) => c.removed && !c.played).length;
  }
}

const GENERALS = PLAIN_UNITS.filter((u) => u.general).map((u) => u.id);
const MINIONS = PLAIN_UNITS.filter((u) => !u.general).map((u) => u.id);
/** Everything a player could put in a deck. The rest only appear through other cards. */
const PLAYABLE = [...ABILITY_CARDS, ...CORE_MINIONS, ...SHIMZAR_MINIONS, ...KEYWORD_UNITS, ...CORE_SPELLS, ...CORE_ARTIFACTS, ...SHIMZAR_ARTIFACTS].filter((c) => c.kind !== 'tile')
  .map((c) => c.id).filter((id) => ![141, 113].includes(id));
const ARTIFACTS = [...CORE_ARTIFACTS, ...SHIMZAR_ARTIFACTS].map((c) => c.id);
/** Dispel, mind control and attack bonuses: what takes other abilities apart. */
const DISRUPTIVE = [10, 20028, 10984, 20064, 20073];
export const WEIGHTS: Record<string, number> = {
  attack: 6, play: 8, move: 5, replace: 1, endTurn: 2, followup: 9, cancelFollowup: 1, spell: 6,
};

/** A random game. Half the bots avoid attacking their own units, which makes games longer. */
export function randomGame(seed: number, game = DUELYST): Result {
  const bot = new SeededRng(seed ^ 0x5bd1e995);
  const size = bot.next() < 0.25 ? 8 + bot.int(8) : game.deckSize - 1; // small decks run out, testing fatigue
  // Every other game is a pressure test: full mana, and decks of only a few ability cards.
  const pressure = seed % 2 === 1;
  const focus = [...Array.from({ length: 3 }, () => bot.pick(PLAYABLE)), bot.pick(ARTIFACTS)];
  if (bot.next() < 0.5) focus.push(bot.pick(DISRUPTIVE));
  const pick = () => pressure && bot.next() < 0.85 ? bot.pick(focus) : bot.pick(bot.next() < 0.75 ? PLAYABLE : MINIONS);
  const deck = () => [bot.pick(GENERALS), ...Array.from({ length: size }, pick)];
  const sensible = bot.next() < 0.5;
  const setup: Setup = { seed, decks: [deck(), deck()], ...(pressure ? { startingMana: 9 } : {}) };
  return playOut(setup, bot, { weights: WEIGHTS, sensible, maxTurns: 150, game });
}

/** A game with full mana and both decks drawn mostly from one theme, or from six random minions. */
export function themedGame(seed: number, theme?: string, game = DUELYST): Result & { theme: string } {
  const bot = new SeededRng(seed ^ 0x1234567);
  const names = Object.keys(THEMES);
  const name = theme ?? (seed % 4 === 0 ? 'six random minions' : names[seed % names.length]!);
  const minions = CORE_MINIONS.map((c) => c.id).filter((id) => id !== 113);
  const pool = THEMES[name] ?? Array.from({ length: 6 }, () => bot.pick(minions));
  const deck = () => {
    const cards = [bot.pick(GENERALS)];
    while (cards.length < DUELYST.deckSize) {
      const card = bot.pick(bot.next() < 0.85 ? pool : PLAYABLE);
      if (!NO_TWO_ALIKE.has(name) || !cards.includes(card)) cards.push(card);
    }
    return cards;
  };
  const setup: Setup = { seed, decks: [deck(), deck()], startingMana: 9 };
  return { theme: name, ...playOut(setup, bot, { weights: { ...WEIGHTS, play: 14, replace: 2 }, sensible: false, maxTurns: 40, game }) };
}

/** Plays random legal commands until the game ends or the engines disagree. */
export function playOut(setup: Setup, bot: InstanceType<typeof SeededRng>, { weights, sensible, maxTurns, game = DUELYST, meddle }: {
  weights: Record<string, number>; sensible: boolean; maxTurns: number; game?: Game;
  /** Does something to both engines before a command. */
  meddle?: (pair: Pair) => void;
}): Result {
  const pair = new Pair(setup, game);

  for (const player of setup.position ? [] : [1, 2] as const) {
    const held = pair.state.players[player === 1 ? 0 : 1].hand.flatMap((card, i) => (card === null ? [] : [i])).reverse(); // a sixth card if one starts in hand
    if (!pair.mismatch) pair.apply({ type: 'mulligan', player, indices: held.filter(() => bot.next() < 0.4).slice(0, game.rules.mulligans) });
  }
  while (!pair.mismatch && !pair.coverage.crashed && !pair.oracle.over && pair.state.turn < maxTurns) {
    meddle?.(pair);
    let commands = pair.legal();
    if (sensible) {
      const { board } = viewOf(pair.engine.context, pair.state);
      const owner = (at: Position) => board.find((u) => u.kind === 'unit' && u.x === at.x && u.y === at.y)?.owner;
      commands = commands.filter((c) => c.type !== 'attack' || owner(c.from) !== owner(c.to));
    }
    const types = [...new Set(commands.map((c) => c.type))];
    let roll = bot.next() * types.reduce((sum, t) => sum + weights[t]!, 0);
    const type = types.find((t) => { roll -= weights[t]!; return roll < 0; }) ?? types.at(-1);
    if (!pair.mismatch) pair.apply(bot.pick(commands.filter((c) => c.type === type)));
  }
  if (!pair.mismatch && !pair.coverage.crashed && !pair.oracle.over) pair.legal();
  return { script: pair.script, mismatch: pair.mismatch, coverage: pair.coverage };
}

/** Replays a script, skipping commands the original no longer allows. */
export function runScript({ commands, ...setup }: Script, game = DUELYST): Result {
  const pair = new Pair(setup, game);
  for (const command of commands) {
    if (pair.mismatch || pair.coverage.crashed) break;
    const allowed = command.type === 'mulligan'
      ? !pair.script.commands.some((c) => c.type === 'mulligan' && c.player === command.player)
      : pair.legal().some((c) => keyOf(c) === keyOf(command));
    if (allowed && !pair.mismatch) pair.apply(command);
  }
  // Listing moves is the only check that can fail without a command following it.
  if (!pair.mismatch && !pair.coverage.crashed && !pair.oracle.over) pair.legal();
  return { script: pair.script, mismatch: pair.mismatch, coverage: pair.coverage };
}

/**
 * The step and the field a difference is in. Positions in lists are left out: they move as commands
 * are removed, and the field is still the same one.
 */
const kindOf = ({ what, differences: [first = ''] }: Mismatch) =>
  `${what} / ${first.slice(0, first.indexOf(':')).replace(/(^|\.)\d+(?=\.|$)/g, '$1#')}`;

/**
 * Removes commands, in ever smaller blocks, for as long as the engines still disagree in the same way
 * as `mismatch`, so that the example still shows the same bug. Null if replaying it doesn't.
 */
export function shrink(script: Script, mismatch: Mismatch, game = DUELYST): Result | null {
  const same = (result: Result) => result.mismatch !== null && kindOf(result.mismatch) === kindOf(mismatch);
  let best = runScript(script, game);
  if (!same(best)) return null;
  for (let size = Math.ceil(best.script.commands.length / 2); size >= 1; size = size === 1 ? 0 : Math.ceil(size / 2)) {
    for (let at = best.script.commands.length - 1; at >= 0; at -= size) {
      const commands = best.script.commands.toSpliced(Math.max(0, at - size + 1), size);
      const attempt = runScript({ ...script, commands }, game);
      if (same(attempt) && attempt.script.commands.length < best.script.commands.length) best = attempt;
    }
  }
  return best;
}
