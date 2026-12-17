# Duelyst oracle spike

Runs the original OpenDuelyst rules engine headless, with every gameplay random value
recorded and replayable, and exports plain JSON state after every action. It is the
reference that a new engine can be compared against.

The original engine is not modified. It is pinned to commit `df69754` and fetched by the
setup script. Needs Node 18+, git and bash.

## Use

    npm run setup                                   # fetch the engine, install packages
    npm run game -- --seed 1                        # play a random game into out/
    npm run game -- --replay out/seed-1.replay.json # re-run it and compare
    npm run check                                   # 20 games, each replayed and compared
    npm test                                        # this project's tests
    npm run test:original                           # the original engine's own tests

## Output

- `seed-N.replay.json`: decks, commands and random values. Enough to reproduce the game
  in any engine.
- `seed-N.trace.jsonl`: one line per action, in the order actions finish. Each has its
  type, parent, source, target, damage and the full state. `started` gives the order they
  began in. A `CommandSettled` line closes each command, after cleanup and auras.

State contains no object IDs, because the original generates them with random gaps.
Board cards are listed per owner in the order the engine sends them events, which decides
which simultaneous trigger goes first.

## Files

| File | Purpose |
|---|---|
| `src/sdk.js` | Loads the original engine |
| `src/oracle.js` | Controlled wrapper: `legal()`, `apply(command)`, `state()`, trace |
| `src/commands.js` | Plain-data commands; legality comes from the engine's own validators |
| `src/snapshot.js` | State export that leaves the engine untouched |
| `src/rng.js` | Seeded and scripted random sources |
| `src/game.js` | Random decks, random bot, replay |

## Traps in the original

1. **Looking can change the game.** Getters and legality checks fill caches. Vale
   Ascension keeps its list of dead units from the first check, so listing moves early can
   make it unplayable. `observe()` undoes this.
2. **Cosmetics share the gameplay random source.** Cancelling a follow-up re-rolls the
   weather. Cosmetic draws go to a separate stream here.
3. **The card cache is built on first use,** which also consumes random values. It is
   built at load time here.

## Not covered yet

- Turn timers, and the non-authoritative client mode.
- Bots play badly and at random, so rare interactions need written scenarios.
- Resigning, challenges and boss battles.
