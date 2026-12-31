# Duelyst engine

A modern TypeScript rules engine for the final version of Duelyst, checked action by
action against the original. The original is CC0 and pinned to OpenDuelyst `df69754`.

**Working now:** generals, movement, attacks, counterattacks, death, mana and mana tiles,
summoning, drawing, burning, fatigue, replacing, opening hands, win and draw. And every card a deck can hold,
from the final version's six sets, with all 18 generals and the tokens their cards bring:

| Set | What it brought | Where, in `packages/cards/src` |
|---|---|---|
| Core | Bloodbound Spells, with the three that Grandmaster Variax turns them into | `minions.ts`, `spells.ts`, `artifacts.ts` |
| Shimzar | Battle Pets and Zukong, who tames them; the first cards that pick a card at random | `shimzar.ts` |
| Bloodborn and Ancient Bonds | tribes and Bond | `unlockables.ts` |
| First Watch | Sentinels, Exhuming Sands, Hallowed Ground, Primal Flourish | `firstwatch.ts` |
| Wartech | Build, Mechs, Gate to the Undervault, Reliquarian and its relics | `wartech.ts` |
| Coreshatter | Intensify, and the seven Mythrons with their trials | `coreshatter.ts` |

Spells of every set are in `spells.ts`. Minions of every set that pick from wide pools of cards, such as any
minion of a faction, are in `pools.ts`.

Ten keywords: Provoke, Flying, Ranged, Airdrop, Rush, Celerity, Forcefield, Frenzy, Blast
and Backstab. Every unit in the game (boss battles aside) that has no abilities, or only
those keywords, is included. So are these:

| Mechanic | Cards |
|---|---|
| Dying Wish | Fenrir Warmaster, Draugar Lord, Fenrir Berserker |
| Aura | First Sword of Akrane |
| Targeted Opening Gambit | Bloodtear Alchemist, Primus Fist, Primordial Gazer, Arclyte Sentinel |
| Damage modifier | Bluetip Scorpion |
| Dispel | Sunstone Templar |
| Random effect | Chaos Elemental |
| Hidden card | Hundred-Handed Rakushi |
| Left by Bloodbound Spells | eggs, Ripper, Crestfallen, Wraithling, Husk, Iron Dervish, Shadow Creep, Petal Flurry's swords |

The other Core minions are in `packages/cards/src/minions.ts`, grouped by what sets them off:
Opening Gambits, Dying Wishes, attacking, moving, damage, healing, drawing, replacing, spells,
summoning, turn starts and ends, costs, helping players, MECHAZ0R, Dervishes, artifacts, decks and hands, Zeal, Infiltrate, auras, Grandmasters and random
abilities.

The spells cover buffs, damage, healing, stuns, dispels, destroying, mind control, teleports,
card draw, costs, summoning, copying, transforming and eggs. `packages/cards/src/spells.ts` lists them all.

**Not yet:** boss battles and the units only they use, resigning, turn timers, and hiding the opponent's cards.

## Use

Needs Node 22.18+, git and bash. TypeScript runs directly; there is no build step.

    npm run setup            # fetch the original engine, install packages
    npm run test:quick       # type check, lint, and recorded games on the new engine alone
    npm test                 # everything, ending with a game for each theme
    npm run parity -- 100    # compare 100 random games against the original
    npm run parity -- themes 100   # the same, with decks built around one mechanic
    npm run replay -- out/7.json   # show where a game that differed goes wrong
    npm run recorded         # replay games both engines agreed on, on the new engine alone
    npm run record -- costs  # record a test file's games again, on both engines
    npm run mutate -- corespells   # plant known bugs and check that each is noticed
    npm run mutate:random    # make up bugs on the lines changed since main, and list those nothing notices
    npm run bench            # time the kernel by itself, without the original
    npm run missing -- Shimzar     # list the cards of a set that are not ported yet
    npm run missing -- pool '{"race":7}'   # list the cards a random pick could give
    npm run solve -- Magmar 20     # solve puzzles with this in their name, for at most 20 seconds each. Needs Rust
    npm run export-cards     # write the cards, the random-pick pool and the rules to out/cards.json

Tests and comparisons use every core. `CLAUDE.md` describes how to work on the engine.

GitHub Actions runs `npm test` and `npm run test:rust` on every push. Each night it plays 1,500 themed games with seeds
taken from the date, and opens an issue for a difference, one per theme, or for a crash. Every six
hours it compares the logic solver's rules with the engine on random positions, in the same way. Each week it
plants every bug in `scripts/mutations`, shared out among eight machines, and keeps one issue listing those
that nothing noticed. It also makes up 300 more, different each week, and lists the ones nothing noticed in the run's summary.

```ts
import { createEngine } from './packages/kernel/src/index.ts';
import { DUELYST } from './packages/cards/src/game.ts';

const engine = createEngine(DUELYST);
let game = engine.createGame({ decks: [deck1, deck2], seed: 1 }); // general's ID first
const result = engine.step(game, { type: 'mulligan', player: 1, indices: [] });
if (result.ok) game = result.state; else console.log(result.reason);
```

`step` never changes the state it is given. State is plain JSON. `events` lists what
happened, in order, for animation and logs.

A game can also start in the middle, as a puzzle does:

```ts
import { CARD } from './packages/cards/src/index.ts';

const puzzle = engine.createPosition({
  players: [
    { general: CARD.ArgeonHighmayne, at: { x: 2, y: 2 }, mana: 5, hand: [CARD.PhoenixFire] },
    { general: CARD.KaleosXaan, at: { x: 6, y: 2 }, mana: 5, health: 6, artifacts: [{ id: CARD.SunstoneBracers, durability: 1 }] },
  ],
  board: [{ id: CARD.SilverguardSquire, player: 1, at: { x: 5, y: 2 }, buffs: { atk: 2 } }],
});
```

Player 1 is to move, on the first turn. Health is what is left after buffs and auras. Cards already on the
board don't count as played or summoned, so their Opening Gambits, Bonds and the like don't go off.
A position can't yet describe emblems, buffs other than attack and health, granted keywords other than Provoke and Frenzy, granted Dying Wishes other than to summon something, lasting effects on a player other than dearer spells, or anything the game remembers, such as
cards played earlier or minions that have died. Most that no game could contain are refused, with the reason.

## In Rust

`crates/kernel` is the same kernel in Rust, for programs that try many moves, such as a puzzle solver. It takes the cards
from `npm run export-cards`:

```rust
let engine = Engine::from_json(&std::fs::read_to_string("out/cards.json")?)?;
let mut game = engine.create_game(&[deck1, deck2], 1, None)?;
game = engine.step(&game, &Command::EndTurn, None)?.0;
```

On the 60 games of `npm run bench`, carrying out a command takes it 44 microseconds on average, where the TypeScript kernel takes 760.
Listing the legal commands takes 24, against 490. A state shares the cards that haven't changed with the one before it, so keeping
many is cheap. Events are described only to an `Observer` that wants them. An `Observer` can also decide what a random draw gives.

`crates/parity` checks it. It replays the recorded games, with the same hash of everything after every command, and a few more in
`crates/parity/recorded` for what those don't show: rules that the original doesn't have, and why commands and setups are refused.

    npm run test:rust        # export the cards, and run all of that in seconds. Needs Rust 1.88+
    npm run record:rust      # write what these compare with again, from TypeScript
    cargo run --release -p duelyst-parity -- minions costs          # replay only these recordings
    cargo run --release -p duelyst-parity -- --show minions 12 3    # all that is compared, for command 3 of the 12th game
    cargo run --release -p duelyst-parity -- --bench themes         # time the kernel

`crates/solver` is a puzzle solver on top of it. See [Solving puzzles](#solving-puzzles).
`crates/logic` is another, which can also check puzzles you design. See [Solving with logic](#solving-with-logic).

## Packages

| Folder | Purpose |
|---|---|
| `kernel` | The rules. Depends on nothing else here. Start with `resolver.ts`; abilities are in `modifiers.ts` and the files `watchers.ts` joins, made of parts in `when.ts` and `what.ts`. |
| `cards` | Stats and names extracted from the original (`npm run extract-cards`); abilities written by hand. `CARD.PhoenixFire` is a card's ID |
| `oracle` | The original engine, unmodified, behind a small wrapper |
| `parity` | Plays both engines side by side and shrinks any difference |

`scripts` holds the test runner, the benchmark, the text of the nightly issues, and the bugs that `npm run mutate` plants. The quick tests check that
each bug can still be planted: its text occurs once in its file, ignoring indentation.

## What the comparison checks

After every action: its type, order, cause, source, target and damage, plus the full game
state. After every command: the random values used and the settled state. Before every
command: the complete list of legal moves.

Half the random games are pressure tests: full mana from the first turn, and decks built
from a few ability cards, so unusual combinations come up often.

Themed games go further: most of each deck comes from one of the lists in
`packages/parity/src/themes.ts`, or from six random minions. They found bugs that hundreds of
ordinary games had missed.

Finished games are compared without modifiers, stats or event order, because the original
dismantles all three when a game ends.

A few games end early because the original crashes. A Dagona that Evolutionary Apex or the like summons has
landed on nobody, so it has no minion to give back. If another Dagona, or a unit with a similar Dying Wish, dies
before it, the original looks up the minion that isn't there and fails. The new engine summons nothing for that Dagona
and plays on. Aphotic Drain and Aurora's Tears expect to find the caster's general, and the original fails if Indominus
is protecting it. The comparison stops there and counts the game as cut short.

`packages/parity/corpus` keeps the shrunk games behind bugs that random games found, and
`npm test` replays them.

`packages/parity/test/positions.test.ts` compares games that start in the middle: `packages/oracle/src/position.js`
sets the position up in the original.

`packages/parity/recorded` keeps games on which both engines agreed: every scripted one, the corpus, and one for each theme. Each has
a short hash of everything the comparison checks, for every command. Replaying them takes the new engine
half a minute, where the comparison takes minutes. A recording can only be made by a comparison, so it says what the original does.

## Solving puzzles

`crates/solver` finds a way to win this turn, or proves that there is none. A win must work whatever is drawn at random.
`npm run solve` tries it on the original's own 46 puzzles. All of them can be won, some only with older cards:

- 29 are in `packages/parity/puzzles.json` with the solutions the original's tests play, which win in both engines.
- 17 have no such solution, and are in `unsolved-puzzles.json`. The original changed cards after making them, so that some can't be
  won any more, or have a shortcut. 14 of them have a changed version in `changed-puzzles.json`, used instead, with older cards or
  another number on the board, and a line that wins whatever is drawn. What the older cards did is from memory, and the original
  can't confirm it. To try one as it was, give its whole name.

`--duelyst2` tries it on the 30 puzzles that Duelyst II offers, in `packages/duelyst2`. Most share a name with one of the original's
but have another board or hand:

- All 30 are in `puzzles.json` with a solution that wins in Duelyst II itself. 14 of those are from its tests. The other 16 are in
  `found-solutions.json`: the solver found 10, and 6 were found by hand, which the solver hadn't found in two minutes each or had won
  in another way.
- That other way is in BeginnerMagmarChallenge4: a win that doesn't need MECHAZ0R, which the puzzle is about. Its version in
  `changed-puzzles.json`, used instead, has no Greater Fortitude in the hand, and is won by the same solution. The solver's results
  with it can't be compared with older ones.

In three of the original's ending the turn is part of the solution: in two for what happens then, and in one because Time Maelstrom
used to give an extra turn. In the others that starts the puzzle over, so the solver doesn't try it.
A puzzle of your own can be given as a JSON file holding a position. For the solver to try ending the turn too, write
`{"name": "mine", "endsTurn": true, "position": ...}`. Without that, "no win" only means none before the turn ends.
As in the original's challenges, decks aren't shuffled: the last card is drawn first, and drawing from an empty deck does no harm. That
is the rule `decksInOrder`, which is off in an ordinary game.

    npm run solve -- Magmar 20              # puzzles with this in their name, for at most 20 seconds each
    npm run solve -- Magmar 2 --moves       # which first commands lead to a win
    npm run solve -- my-puzzle.json
    npm run solve -- Magmar 20 --duelyst2   # Duelyst II's puzzles

It goes about it in three ways at once, and stops at the first answer. One (`solve.rs`) tries what looks best first and gives other ideas
more of a chance each time round. Only this one can prove that there is no win. The second (`practise.rs`) plays the turn over and over
and learns from its best try. The third (`novel.rs`) goes on from whatever position has something in it that it hasn't seen before. With 20 seconds each on a laptop with 22 threads they solve 40 of the 46,
most in under a second, and with two minutes all but AdvancedAbyssianChallenge1Changed, AdvancedMagmarChallenge1Changed and
AdvancedVanarChallenge1Changed, whose lines were found by hand. A slower computer needs longer for some.
In code, a `Solver` answers several questions about a puzzle and remembers what it finds out in between.

Its tests check the answers: plans are played, small positions with cards of every kind are also searched by trying everything in every order,
and positions that count as the same must have the same future. What it taught:

- Most of the time goes on the kernel carrying out commands, about 90,000 a second for each core.
- The ways are good at different puzzles, and practice from another seed solves others again. More cores help.
- Attacks at the end are found at once. What takes long is where to put a minion several steps before it matters.
- The same position is reached in many orders, so it is looked up by a key that leaves out all numbering of cards, abilities and actions.
  The order that cards arrived in must stay, because it decides what is triggered first.
  So must the last spell cast, as Alcuin Loremaster returns it. Leaving out too much gives false proofs that there is no win.
- Some cards draw so many random numbers that their results can't all be tried. The answer is then "no answer", never "no win".

### Solving with logic

`crates/logic` doesn't try commands. It writes the rules as constraints, for as many steps as the cards and units allow, and has
CP-SAT, the solver in Google's OR-Tools, find a line that keeps to them all or prove that there is none. The engine plays every win.

It knows only some of the cards: 71 of the puzzles in `packages` so far, ten of them from the lists of those that nobody has won. A
position with anything else is refused, with the name of the card and the ability. Of the end of the turn it knows Shadow Creep and
curses. It wins AdvancedAbyssianChallenge1Changed, which the ways above don't, in about ten seconds. Replacing a card is left out, so
its proofs say so where that is possible.

    pip download --no-deps -d target ortools==10.0.0rc1 && unzip -q target/ortools-*.whl -d target/ortools   # once
    cargo build --release -p duelyst-logic
    target/release/logic solve my-puzzle.json out/duelyst2.json     # or out/cards.json. "no win" is a proof
    target/release/logic check my-puzzle.json out/duelyst2.json --line="play 0 2,2; move 2,1 4,1; attack 4,1 5,2"
    target/release/logic compare my-puzzle.json out/duelyst2.json   # whether its rules are the engine's, on random lines
    target/release/logic random out/duelyst2.json --with=20407      # the same on random positions, with this card in each
    target/release/logic lines out/duelyst2.json                    # whether long lines and known wins fit in its model
    target/release/logic card out/duelyst2.json "Tusk Boar"         # whether a card is taken, is the same, and has been tested enough

`check` is for puzzles you make. It takes your solution apart into what it does (a card, on whom, who attacks whom, who moves), and for each
part finds a win without it or proves that it is needed. So it shows shortcuts, but also mere free choices.

The rules are written a second time in `rules.rs`, so they can be wrong. `compare` plays random lines, and at each position compares every legal
command and all that can come of it. Run it on a new position before trusting a proof. `random` does the same on positions made of
every card that is accepted. Run it after each change to the rules, with and without the card in question: cards that seldom meet are only
found with it. Neither shows whether the model has room for all that can be done in a turn. `lines` plays lines for as long as they go on, and
has the usual solver find wins, and sees that the model allows each of them. The crate's tests do a little of all three, but do nothing if OR-Tools is missing.

## Adding a card

Most spells are one line in `packages/cards/src/spells.ts`: where it can be aimed, what it
affects if that differs, and a list of effects. For example, Circle of Life:

```ts
spell(20104, { targets: ENEMY, effects: [damage(5), { type: 'healOwnGeneral', amount: 5 }] })
```

Artifacts are just as short, in `artifacts.ts`: a list of what the general gets.

Units with only the ten keywords are extracted automatically. For anything else:

A minion that does something when something happens usually needs one line in `minions.ts`,
and, if the combination is new, one line pairing a *when* with a *what*, in the file for that kind of *when*. `watchers.ts` lists those:

```ts
minion(318, { type: 'ModifierDeathWatchDamageEnemyGeneral', amount: 1 })   // minions.ts
ModifierHealWatchBuffSelf: healing(buffSelf),                              // reactions.ts
```

1. Add its ID to `packages/cards/scripts/extract.cjs` and run `npm run extract-cards`.
2. Describe it in `packages/cards/src/minions.ts`, `spells.ts` or `artifacts.ts`. Random games then use it at once.
3. If it needs new behaviour, add that to one of the files `watchers.ts` joins or to `modifiers.ts`, any new spell effect to `spells.ts`, and any new action to `actions.ts`.
4. Run `npm run parity`, then `npm run parity -- themes`. A difference is saved to `out/`, and
   reported as a short list of commands. If new cards share a mechanic, add a theme for them.
5. Script rare situations in `packages/parity/test`, using `scenario.ts`. Random games miss
   them: 675 of them missed a bug in stealing a hidden card that one script found.

## How a card waits for a target

Playing a card with a follow-up saves the game first, then holds back every event that
abilities react to. They are delivered in order once the choice is made. Cancelling, or
ending the turn, restores the saved game. All of this lives in `GameState` (`followUp`,
`buffering`, `buffer`), so a game can be saved while someone is choosing. Revealing a
hidden card uses the same buffering.

A choice can lead to another (`then`), or be asked more than once (`times`). Cancelling any of
them undoes the whole card.

## Cards picked at random

Some cards pick at random from every card in the original that matches a few details, such as
"a neutral Battle Pet token". The original keeps all its cards in a cache, in an order of its own,
and a random number picks a place in that list. `npm run extract-cards` writes the list to
`packages/cards/src/pool.json`, with the details cards filter it by, and the kernel's `poolOf`
filters it. A card that picks from it can be ported only once every card it could pick is.
`npm run missing` says which those are.

Bloodsworn Gambler and Lodestar flip coins with `Math.random()`, outside the original's seeded random numbers.
The comparison gives the original's `Math.random()` numbers from the same stream, so these cards can be compared too.

## Oddities, and what can't be proved

The original has many quirks, and the engine copies them. [docs/oddities.md](docs/oddities.md) lists them by
topic. The ones a player meets most often:

- A unit that dies in an attack still hits back.
- Forcefields renew at the start of both players' turns.
- Stunning your own unit on your turn costs it the rest of this turn and all of the next.
- Replacing a unit's health also heals it completely.
- What an aura grants can't be dispelled.

[docs/unproven.md](docs/unproven.md) lists rules that follow the original's code but that no card can show, so
the comparison can't check them. It also has the two rules that are not ported.
