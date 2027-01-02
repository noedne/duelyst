# Duelyst engine

A TypeScript port of the rules of Duelyst's final version. It must behave exactly like the original,
oddities included. README.md explains the engine, `docs/oddities.md` lists the oddities; this file is about working on it.

## The rule that matters

**The original is the specification.** It is CC0 CoffeeScript, pinned to one commit, in
`packages/oracle/vendor/duelyst/app/sdk` after `npm run setup`. Never edit it.

- Read the original's code for a card before writing anything. Card text leaves things out.
- If the engines differ, the new one is wrong, even where the original looks like it has a bug. Copy it
  and add a line to `docs/oddities.md`, under the heading it fits.
- Don't fix a difference by guessing. Find the line in the original that explains it.
- Order is part of the rules: of triggers, of random draws, of actions. The kernel draws a random number
  exactly where the original does.

## Commands

| | |
|---|---|
| `npm run setup` | fetch the original, install packages. Needs network access |
| `npm run test:quick` | under a minute: recorded games in place of comparisons. Run after every change, with any script you are writing: `node --test packages/parity/test/costs.test.ts` |
| `npm run recorded` | replay the recorded games on the new engine alone. `-- costs` for one file |
| `npm run record -- costs` | record a file's games again, on both engines: after adding scripts to it, or when a fix changes them. Also `-- corpus` and `-- themes`, or all of them with no name, in about five minutes |
| `npm test` | everything, several minutes. Run before every commit that touches rules or cards. CI runs it on every push |
| `npm run test:rust` | the recorded games on the Rust kernel, and the tests of both solvers, in a few minutes. Needs `cargo`. Without OR-Tools most of the logic solver's tests are skipped but still pass: see below |
| `npm run record:rust` | record what only the Rust tests use: other rules, extra turns, and why things are refused |
| `npm run lint` | Biome, also run by both of the above. `biome.jsonc` says why some rules are off |
| `npm run parity -- themes 200` | compare themed games. Finds what scripts don't. Also `-- 200` for ordinary ones, `-- "odd curses" 50` for one theme |
| `npm run replay -- out/123.json` | show where a saved game differs, both engines side by side |
| `npm run mutate -- corespells` | plant the bugs in `scripts/mutations/corespells.json` and see that each is noticed |
| `npm run mutate:logic -- copies` | the same for the logic solver, with the bugs in `scripts/mutations/logic/copies.json`. Needs OR-Tools |
| `npm run mutate:random` | make up small bugs on the lines changed since main, plant them, and list those that nothing notices. `-- 50` for 50 from anywhere, `-- spells.ts:120` for one line |
| `npm run bench` | time the kernel by itself. Its fingerprint must not change when only speed should |
| `npm run missing -- Shimzar` | cards of a set not ported yet, with how the original defines them |
| `npm run solve -- Magmar 20` | solve the original's puzzles with this in their name, for at most 20 seconds each, or Duelyst II's with `--duelyst2`. Needs `cargo` |
| `npm run export-cards` | write the cards, the random-pick pool and the rules to `out/cards.json`, for tools that aren't TypeScript |
| `npm run extract-cards` | refresh printed stats and the card names in `names.ts` after adding IDs to `packages/cards/scripts/extract.cjs` |

Comparison runs use every core. The time goes on the original engine, not on ours, so more cores
help and a faster kernel doesn't.

## Adding a group of cards

1. `npm run missing`, then read each card's classes in the original, and their parents.
2. Add the IDs to `extract.cjs` and run `npm run extract-cards`. Define the cards in `packages/cards/src`.
3. Reuse what is there: abilities pair a *when* from `when.ts` with a *what* from `what.ts`, and most cards are one line. Add an
   effect or ability type only if nothing fits.
4. Add a theme to `packages/parity/src/themes.ts` with the new cards and whatever interferes with them.
5. Play a few hundred themed games. Fix differences until there are none. Keep the shrunk game behind each
   fix in `packages/parity/corpus`, with a `found` field saying what it found.
6. Script the rare cases in `packages/parity/test` with `scenario.ts`. Each step checks both engines, so
   a script needs few assertions of its own: just enough to prove it reached the situation it is for.
   Name cards with `CARD`, as in `CARD.SilverguardSquire`, not by bare ID. Then record them: `npm run record -- ` and the file's name.
7. Plant bugs: add a list to `scripts/mutations`, named after the test file. A bug's `file` is a path from
   the root, so it can be in card data too. One that goes unnoticed needs a script. If no card can show
   it, mark it `known` and list it in `docs/unproven.md`.
8. Run `npm run mutate:random` on what you changed, and look at each bug it lists. Some change nothing that matters. For the rest,
   script the case and record it.
9. Update the README, `docs/oddities.md` and `docs/unproven.md`.

Themed games find bugs at a rate of about one in several hundred, so run a few hundred more at the end, with
seeds that haven't been used, on the exact code being committed.

## Adding a rule to the logic solver

`crates/logic` has the rules a second time, as constraints. The Rust engine is the specification there: a wrong rule makes a false proof
that there is no win. README.md, under "Solving with logic", says how to get OR-Tools and build `logic`.

With `ANSWERS=$PWD/target/answers` the tests and comparisons remember what CP-SAT said of each model, so a second run only solves the models that
a change has made different: the full tests then take half a minute in place of two. What the engine says is always worked out again. Leave it out to see
how long puzzles take, and for random positions with a new seed, which it doesn't help. GitHub runs without it.

1. `cargo run --release -p duelyst-logic --example card <1|2> <id> --look` shows the card and what the engine lets it be played on.
   Read what the engine does with it in `crates/kernel`. Read the card's data in `cards.rs`, and refuse by name what isn't known.
2. Write the rule in `rules/`. `position.rs` must bring every unit and card that it can lead to, and `most_steps()` must allow enough steps.
   `set_limits()` must allow every size that a unit can reach, also on the other side if it can be taken.
3. Think of every ability that it can meet. Refuse a pair in `position/mixtures.rs` unless it has been compared, and go through each of its
   topics: deaths, curses, damage, healing and so on. A new effect also has to say in `Does::nature()` what it has in common with others, such
   as that units die of it tile by tile, and the refusals that ask for that then count it by themselves. Rules rely on what is refused, and say so, so look for those comments before allowing a pair. If the card gives something that others already have, add it
   to `can_be_harmless()` and the others like it, or to each refusal that names it: it must be refused from the start, wherever it comes from.
   "REFUSED only after" in a comparison means that one was missed.
4. The same without `--look` until it says PASS, or until each LOOK is meant. It takes about a minute for each card and runs the checks of
   steps 7 to 9 that are about the card, `logic card` (taken, the same as the engine, and tested often enough) and `phases cards` (the order
   of deaths) side by side. Do this again on the exact code being committed, with another `--seed`. Entropic Decay kills tile by tile, which
   only `phases` had noticed, and that was the one that had been forgotten.
5. Add a test to `tests/rules.rs` with a small position for each case. Random positions seldom show rare ones.
6. Plant mistakes in the new rule: list them in `scripts/mutations/logic/<name>.json` and run `npm run mutate:logic -- <name>`, which plants each in a
   copy and says whether a test fails. Write a test for each that goes unnoticed, or say in `known` why none can. Keep the list: the quick tests check
   that each bug can still be planted, so update it when the code it changes does.
7. `logic random <cards>` for both `out/cards.json` and `out/duelyst2.json`, with `--with=<card>` and without, and with several values of `--seed`.
   One seed isn't enough: another has found older mistakes several times. A difference is printed as a puzzle for `logic compare`, with a `--line` for it if random lines would hardly find it again.
8. `logic lines <cards>` for both, in the same way, above all if the card lets a player do more in a turn. Those comparisons don't show whether
   `most_steps()` and the number of copies of each card are high enough. This does.
9. `cargo run --release -p duelyst-logic --example pairs <1|2> <seconds> <seed> <threads> <card>` for both games: it puts the card next to
   each other one that is taken, on lines where both do something. It says how many pairs it couldn't show, and seldom finds what needs a
   certain third card. An ability that is given acts after the unit's own ones, so its order can differ from one that is printed.
   Cards that are taken only to do nothing are hardly ever shown that way: put `idle:` before them. Then the engine checks that each order
   does the same without their abilities, which is quick, and the model is asked only where it doesn't.
10. `cargo run --release -p duelyst-logic --example taken cards <1|2>` before and after, with `diff`: a wider refusal may shut out a card
   that was taken. `taken puzzles <1|2>` lists all that each refused puzzle still lacks, and `taken wins <1|2>`
   where the model can't follow a known win, also of a puzzle that is taken. Look at both to choose the next cards.
   `taken sizes <1|2>` before and after shows each puzzle whose model has changed, which those without the card shouldn't. If one has
   grown, `taken times <1|2> <puzzle>` on both versions shows what that costs. After tidying up, nothing in `sizes` may differ.

## Where things are

- `packages/kernel/src` is the rules, with no dependencies. `resolver.ts` runs actions in order, with
  help from `lifecycle.ts` (modifiers coming and going), `board.ts` (cards and where they are), `events.ts`
  (phases and buffering), `setup.ts` (a new game, or one from the middle), `rollback.ts` (cancelling a choice) and `copy.ts` (copying a state). `actions.ts` says what each action does,
  `spells.ts` what a spell's effects do. Abilities that pair a *when* from `when.ts` with a *what* from `what.ts` are in a file for each kind of *when*:
  `gambits.ts`, `wishes.ts`, `combat.ts`, `turns.ts`, `reactions.ts` and `ongoing.ts`, joined in `watchers.ts`. Those with rules of their own are in
  `modifiers.ts`, with Build in
  `building.ts` and shared keywords in `sharing.ts`, `legality.ts`
  decides what a player may do, `queries.ts` answers questions about a state.
- `packages/cards/src` is data. No logic, and no card IDs in the kernel if it can be helped. `game.ts` bundles the cards, the
  random-pick pool, the rules and the deck size as `DUELYST`: take that rather than its parts, and read hand and deck sizes from it. Rules the original doesn't use are in `Ruleset` too, and tested in `packages/kernel/test/rules.test.ts`. Extra turns, which only an older card gives, are compared with the original in `extra-turns.test.ts`. `shared.ts` has what several files are
  written with, such as `minion()` and `buff()`, and `ids.ts` the tribes, factions and cards that several name.
- `packages/oracle/src` wraps the original. Reading its state must never change it: see `observe()`. It is
  JavaScript that `tsc` checks through JSDoc. `views.d.ts` is what it gives the parity package, and
  `original.d.ts` types the parts of the original it touches: add a member there after reading it in the original.
  `DUELYST_REFERENCE=<checkout> DUELYST_GAME_TYPE=Ranked` loads another version of the game in place of the original, for
  a `Game` with other cards or rules. Recorded games are the original's, so never record with it set.
  `compile.js` keeps the compiled CoffeeScript in `vendor/compiled`, by a hash of its source.
  `position.js` starts it in the middle of a game. Change it together with `createPosition()` in `setup.ts`.
- `packages/parity` compares the two. Its `corpus` holds shrunk games from fixed bugs, which
  the `corpus-*.test.ts` files share out so that they run on several cores. `recorded` holds games both engines
  agreed on, one a line: every script, the corpus and a game for each theme. Never edit them. If one differs, compare it with
  `npm run replay` before recording it again: usually the change is wrong, not the recording.
- `crates/solver` finds a win this turn, by search (`solve.rs`, which can also prove there is none), by practice (`practise.rs`) and by looking for what is new (`novel.rs`). `key.rs` says when two positions are the same.
  If it calls two the same that aren't, the solver claims there is no win where there is one. So it shows every field of the state unless it says why not, and
  a new field doesn't compile until it is there. **A rule that asks for the order of something in the past, such as the last spell cast, needs `latest()` or `first()`**,
  because `unordered()` lists forget it. `tests/key.rs` tries the cards that look back; add yours to `LOOKS_BACK`.
- `crates/logic` finds a win this turn, or proves that there is none, with constraints for OR-Tools' CP-SAT. `cards.rs` reads card data as rules,
  `position.rs` a position with all that can still come, and `position/mixtures.rs` decides which mixtures are refused. `rules.rs` and `rules/` are the rules, `model.rs` what they
  are written with, and `cpsat.rs` calls the library. `play.rs` turns a solution into commands and back. `compare.rs` and `random.rs` compare the rules
  with the engine, `lines.rs` looks whether whole lines fit in the model, `coverage.rs` counts which abilities took effect, and `check.rs` asks which parts of a line are needed.
- `.github/workflows` runs `npm test` and `npm run test:rust` on each push, and five minutes of the logic solver's random positions if the branch
  changes the solver or the engine. Every six hours it tries many more of those positions, each night it runs themed
  games, and each week mutations.

- `crates/kernel` is the kernel again, in Rust. Its files and functions have the names they have in `packages/kernel/src`, and the reasons for the
  rules are written only there. **A change to the rules goes into both**, TypeScript first, because only that is compared with the original.
  `crates/parity` replays the recorded games on it. State that a trial or cancelled choice needs is there in the same form.

## Traps

- In Rust an ability gets `M`, its data as it was when it was called. What changes while it is in play is read afresh, through `r.modifier()`.
  A modifier removed during a step stays in `limbo`, where it can still be asked, until the step ends.
- In Rust, write to a card only if something changes. `card_mut` copies a card that is shared with an earlier state.

- The files of abilities import each other in circles, through `lifecycle.ts` and `modifiers.ts`. That works because
  they are loaded by way of `index.ts`: a test that needs one of them imports `index.ts` first. What a file needs as it loads, rather
  than when it is called, belongs in one that imports nothing but types, like `plays.ts`.
- A cancelled choice restores a saved game, and the original rebuilds itself from JSON when it does. Shared
  lists stop being shared and some counters start over. `restoreSnapshot()` copies this. Test new state that
  lives on a modifier with a cancelled choice.
- Abilities act in different phases, and which one is visible. Check whether the original uses `onAction`,
  `onAfterCleanupAction`, `onBeforeAction` and so on.
- `GameState` is plain JSON and must stay so: no class instances, functions, Maps or references to cards.
- Type names match the original's, misspellings included, because states are compared by name.
- Extra draws from the random stream count as differences, even if the result is thrown away.
- Node runs the TypeScript directly, so no enums, parameter properties or other syntax that needs compiling.

## Style

- Comments say why, or what the original does that is surprising. Plain words, short sentences.
- Small functions and tables of one-line entries over long branches.
- Names as a player would say them, except for the type names above.
- No suppressed type errors and no `any`.

## Roadmap

`ROADMAP.md` lists the work planned on tooling, tests and structure, in order. Remove an item in the
pull request that finishes it, here too if it is listed below.

## Known debt

- A mutation names the text it changes, ignoring indentation. Moving code to another file or rewording it
  makes the mutation out of date, and `npm run test:quick` fails until its `file`, `from` and `to` are
  updated by hand to plant the same bug.
