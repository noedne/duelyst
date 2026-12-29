// npm run record:rust     write crates/parity/recorded again
//
// What the Rust kernel must do and the games in packages/parity/recorded don't show, as this kernel does it: rules that
// the original doesn't have, extra turns, why commands are refused, and what can't be set up. Needed only when one of those changes.

import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { createEngine, type Command, type GameState, type Position, type PositionSetup, type Ruleset } from '../../kernel/src/index.ts';
import { nextRandom } from '../../kernel/src/rng.ts';
import { CARD } from '../../cards/src/index.ts';
import { DUELYST } from '../../cards/src/game.ts';
import { EXTRA_TURN_GAMES } from './extra-turns.ts';
import { record } from './recording.ts';
import { THEMES } from './themes.ts';

const FOLDER = join(import.meta.dirname, '../../../crates/parity/recorded');
const GAMES = 42;
/** After those, as many with extra turns. */
const EXTRA = 14;
const COMMANDS = 90;
const TYPES = ['mulligan', 'move', 'attack', 'play', 'spell', 'followup', 'cancelFollowup', 'replace', 'endTurn'] as const;

/** The rules of a later version of the game, each rule by itself, and ones that nobody plays with. */
const RULES: Partial<Ruleset>[] = [
  { openingHand: 3, mulligans: 3, mulliganCopies: false, drawPerTurn: 2, overdrawBurns: false, trueFatigue: false, latestDeathFirst: true, brokenArtifactsCount: false },
  { mulligans: 4, mulliganCopies: false, startingMana: 9 },
  { drawPerTurn: 3, overdrawBurns: false, startingMana: 9 },
  { trueFatigue: false, drawPerTurn: 4, fatigueDamage: 1, startingMana: 9 },
  { latestDeathFirst: true, startingMana: 9 },
  { friendlyFire: false, maxArtifacts: 2, artifactDurability: 2, replacesPerTurn: 3, maxMana: 7, handSize: 4, openingHand: 4, startingMana: 7 },
  { decksInOrder: true, drawPerTurn: 4, replacesPerTurn: 2, startingMana: 9 },
];

const line = (value: unknown) => `${JSON.stringify(value)}\n`;
function save(name: string, lines: string[]): void {
  mkdirSync(FOLDER, { recursive: true });
  writeFileSync(join(FOLDER, `${name}.jsonl`), lines.join(''));
  console.log(`${name}: ${lines.length}`);
}

function game(seed: number): string {
  let rng = seed;
  const random = () => {
    const { state, value } = nextRandom(rng);
    rng = state;
    return value;
  };
  const upTo = (n: number) => Math.floor(random() * n);
  const pick = <T>(list: readonly T[]): T => list[upTo(list.length)]!;

  const rules = { ...DUELYST.rules, ...RULES[seed % RULES.length] };
  const engine = createEngine({ ...DUELYST, rules });
  const generals = DUELYST.cards.filter((card) => 'general' in card && card.general).map((card) => card.id);
  const cards = pick(Object.values(THEMES));
  const deck = () => [pick(generals), ...Array.from({ length: 12 + upTo(20) }, () => pick(cards))]; // short, for fatigue
  const decks: [number[], number[]] = [deck(), deck()];

  const tile = (): Position => ({ x: upTo(rules.board.columns + 1), y: upTo(rules.board.rows + 1) });
  const anything = (): Command => {
    const type = pick(TYPES);
    if (type === 'mulligan') return { type, player: random() < 0.5 ? 1 : 2, indices: Array.from({ length: upTo(6) }, () => upTo(7)) };
    if (type === 'move' || type === 'attack') return { type, from: tile(), to: tile() };
    if (type === 'play') return { type, hand: upTo(7), at: tile() };
    if (type === 'replace') return { type, hand: upTo(7) };
    return type === 'spell' || type === 'followup' ? { type, at: tile() } : { type };
  };
  /** Most random tiles are empty, so half of the time it is a legal command with something changed. */
  const nearlyLegal = (legal: Command[]): Command => ({ ...pick(legal), ...(random() < 0.5 ? { at: tile() } : { to: tile() }) }) as Command;

  const commands: Command[] = [];
  const refused: [number, Command, string][] = [];
  const extraTurns: number[] = [];
  let state: GameState = engine.createGame({ decks, seed });
  const step = (command: Command, isTry = false) => {
    const result = engine.step(state, command);
    if (!result.ok) refused.push([commands.length, command, result.reason]);
    else if (!isTry) [state] = [result.state, commands.push(command)];
  };
  const opening = (player: 1 | 2): Command => ({ type: 'mulligan', player, indices: Array.from({ length: rules.mulligans }, (_, i) => i).filter(() => random() < 0.7) });
  while (commands.length < COMMANDS && state.status !== 'over') {
    if (seed > GAMES && state.status === 'active' && !state.extraTurn && random() < 0.15) {
      state = { ...state, extraTurn: true };
      extraTurns.push(commands.length);
    }
    const legal: Command[] = state.status === 'new' ? [opening(1), opening(2)] : engine.legalCommands(state);
    for (let i = 0; i < 2; i += 1) step(anything(), true);
    if (state.status === 'active') step(nearlyLegal(legal), true);
    const type = pick([...new Set(legal.map((command) => command.type))]);
    step(pick(legal.filter((command) => command.type === type)));
  }
  return line({ ...record({ decks, seed, rules, commands, ...(extraTurns.length ? { extraTurns } : {}) }), refused });
}

/** An extra turn given just before a choice is cancelled: the first of the game, and a later one. */
function cancelledExtraTurns(): string[] {
  const position = {
    players: [
      { general: CARD.ArgeonHighmayne, at: { x: 2, y: 2 }, mana: 9, hand: [CARD.EphemeralShroud], deck: [CARD.SilverguardSquire, CARD.SilverguardSquire] },
      { general: CARD.KaleosXaan, at: { x: 4, y: 2 }, mana: 9, deck: [CARD.PhoenixFire] },
    ],
  } satisfies Omit<PositionSetup, 'seed'>;
  const cancelled: Command[] = [{ type: 'play', hand: 0, at: { x: 3, y: 2 } }, { type: 'cancelFollowup' }, { type: 'endTurn' }];
  return [
    line(record({ decks: [[], []], seed: 1, position, commands: cancelled, extraTurns: [1] })),
    line(record({ decks: [[], []], seed: 1, position, commands: [{ type: 'endTurn' }, ...cancelled], extraTurns: [0, 2] })),
  ];
}

/** Cards that ask whose the turns before were. */
const lookingBack = (): string[] => EXTRA_TURN_GAMES.map(({ position, commands, extraTurns }) => (
  line(record({ decks: [[], []], seed: 1, position, commands, extraTurns }))));

function badSetups(): string[] {
  const engine = createEngine(DUELYST);
  const full = Array.from({ length: 39 }, () => CARD.PhoenixFire);
  const position = (change: (setup: PositionSetup) => void): PositionSetup => {
    const setup: PositionSetup = {
      players: [{ general: CARD.ArgeonHighmayne, at: { x: 2, y: 2 }, mana: 5 }, { general: CARD.KaleosXaan, at: { x: 6, y: 2 }, mana: 5 }],
    };
    change(setup);
    return setup;
  };
  const squire = { id: CARD.SilverguardSquire, player: 1 as const, at: { x: 4, y: 2 } };
  const setups: { decks?: [number[], number[]]; position?: PositionSetup }[] = [
    { decks: [[CARD.ArgeonHighmayne, ...full], [CARD.SilverguardSquire, ...full]] },
    { decks: [[CARD.ArgeonHighmayne, 424242, ...full], [CARD.KaleosXaan, ...full]] },
    { decks: [[CARD.ArgeonHighmayne, CARD.PhoenixFire], [CARD.KaleosXaan, ...full]] },
    { position: position((s) => { s.players[0].general = CARD.SilverguardSquire; }) },
    { position: position((s) => { s.players[0].at = { x: 9, y: 2 }; }) },
    { position: position((s) => { s.players[0].at = { x: 6, y: 2 }; }) },
    { position: position((s) => { s.players[0].health = 0; }) },
    { position: position((s) => { s.players[0].health = 40; }) },
    { position: position((s) => { s.players[0].mana = -1; }) },
    { position: position((s) => { s.players[0].mechaz0rParts = 5; }) },
    { position: position((s) => { s.players[0].mana = 99; }) },
    { position: position((s) => { s.players[0].hand = [424242]; }) },
    { position: position((s) => { s.players[0].hand = Array.from({ length: 7 }, () => CARD.PhoenixFire); }) },
    { position: position((s) => { s.players[0].artifacts = [{ id: CARD.PhoenixFire }]; }) },
    { position: position((s) => { s.players[0].artifacts = [{ id: CARD.SunstoneBracers, durability: 9 }]; }) },
    { position: position((s) => { s.players[0].artifacts = Array.from({ length: 4 }, () => ({ id: CARD.SunstoneBracers })); }) },
    { position: position((s) => { s.board = [squire, squire]; }) },
    { position: position((s) => { s.board = [{ ...squire, id: CARD.PhoenixFire }]; }) },
    { position: position((s) => { s.board = [{ ...squire, id: CARD.KaleosXaan }]; }) },
    { position: position((s) => { s.board = [{ id: squire.id, at: squire.at }]; }) },
    { position: position((s) => { s.board = [{ ...squire, id: 40001 }]; }) },
    { position: position((s) => { s.board = [{ ...squire, health: 9 }]; }) },
    { position: position((s) => { s.board = [{ ...squire, health: 0 }]; }) },
    { position: position((s) => { s.board = [{ ...squire, at: { x: 4, y: 5 } }]; }) },
  ];
  return setups.flatMap(({ decks, position: wanted }) => {
    try {
      if (wanted) engine.createPosition({ ...wanted, seed: 1 });
      else engine.createGame({ decks: decks!, seed: 1 });
      return [];
    } catch (error) {
      return [line({ decks, position: wanted, why: (error as Error).message })];
    }
  });
}

save('rules', [...Array.from({ length: GAMES + EXTRA }, (_, i) => game(i + 1)), ...cancelledExtraTurns(), ...lookingBack()]);
save('setups', badSetups());
