// Plays themed decks at random on the new engine alone: for timing it, and for games nobody has compared.

import { DUELYST } from '../../cards/src/game.ts';
import { PLAIN_UNITS } from '../../cards/src/index.ts';
import { createEngine, type Command, type Engine, type StepResult } from '../../kernel/src/index.ts';
import { nextRandom } from '../../kernel/src/rng.ts';
import type { Script } from './compare.ts';
import { THEMES } from './themes.ts';

const MAX_COMMANDS = 300;
const STARTING_MANA = 9;
const WEIGHTS: Record<Command['type'], number> = {
  attack: 6, play: 8, move: 5, replace: 1, endTurn: 2, followup: 9, cancelFollowup: 1, spell: 6, mulligan: 0,
};
const GENERALS = PLAIN_UNITS.filter((u) => u.general).map((u) => u.id);
const DECKS = Object.values(THEMES);

export const botEngine = (): Engine => createEngine({ ...DUELYST, rules: { ...DUELYST.rules, startingMana: STARTING_MANA } });

/** What a bot asks of an engine. */
export type Played = Pick<Engine, 'createGame' | 'legalCommands' | 'step'>;

export function botGame(engine: Played, seed: number): Script {
  let rng = seed;
  const random = () => {
    const { state, value } = nextRandom(rng);
    rng = state;
    return value;
  };
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]!;
  const cards = DECKS[seed % DECKS.length]!;
  const deck = () => [pick(GENERALS), ...Array.from({ length: DUELYST.deckSize - 1 }, () => pick(cards))];
  /** A kind of command first, or moves would crowd out the rest. */
  const choose = (commands: Command[]): Command => {
    const types = [...new Set(commands.map((c) => c.type))];
    let roll = random() * types.reduce((sum, type) => sum + WEIGHTS[type], 0);
    const type = types.find((t) => { roll -= WEIGHTS[t]; return roll < 0; }) ?? types.at(-1);
    return pick(commands.filter((c) => c.type === type));
  };

  const script: Script = { seed, decks: [deck(), deck()], commands: [], startingMana: STARTING_MANA };
  let state = engine.createGame({ decks: script.decks, seed });
  const play = (command: Command) => {
    const result: StepResult = engine.step(state, command);
    if (!result.ok) throw new Error(`Seed ${seed}: ${JSON.stringify(command)} was listed but refused: ${result.reason}`);
    script.commands.push(command);
    state = result.state;
  };
  for (const player of [1, 2] as const) play({ type: 'mulligan', player, indices: [] });
  for (let i = 0; i < MAX_COMMANDS && state.status === 'active'; i += 1) play(choose(engine.legalCommands(state)));
  return script;
}
