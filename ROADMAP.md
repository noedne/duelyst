# Roadmap

Work on how the engine is built and checked, in the order to do it. Cards and rules are not
listed here: README.md says what is ported and what is not.

Remove an item in the pull request that finishes it. Git keeps the record. When an item also
appears under "Known debt" in CLAUDE.md, remove it there too.

## Next, in order

Each is one pull request. A and D touch different files and can be done side by side. The rest
wait for the one before.

### A. Tooling fixes

No rules change. `npm test` is enough to check it.

- `npm run test:quick` checks that every mutation's `from` text occurs exactly once. Today
  `mutate.ts` only checks that it occurs, and plants the bug at the first match.
- Mutations match their `from` text ignoring indentation, so that moving code doesn't make them
  out of date.
- `shrink` in `compare.ts` keeps the difference it was given. Today it accepts any difference,
  so it can end up showing a different bug.
- No `any` in `packages/parity/src/view.ts`.
- `scripts/test.ts` finds the quick test files itself, so that new ones are not left out.
- A `LICENSE` file with the CC0 text. `package.json` names the licence, but GitHub only reads
  the file.

### B. Saved games and CI

Waits for A, and for deciding whether the repository becomes public, which makes CI free.

- Shrunk games that once differed are saved in `packages/parity/corpus` and replayed by
  `npm test`. Add one with each fix found by random games.
- GitHub Actions runs `npm test` on every push, with the original engine cached.
- Every night, a few hundred themed games with seeds no one has used. A difference opens an
  issue with the seed, the theme and the shrunk game, unless one is already open for that theme.
- Every week, a full `npm run mutate`.

### C. Card names

Waits for A. Touches every test file, so do it alone. No rules change.

- `npm run extract-cards` also writes a table of card IDs by name, from `printed-stats.json`.
- Tests, `themes.ts` and the mutation lists use names instead of bare IDs. Themes list some
  cards twice: decide whether that is meant to make them more common, and say so.
- Helpers that several test files define for themselves (`units`, `held`, `holds`, `isLegal`)
  move into `scenario.ts`.

### D. Type-check the oracle

- `tsc` checks `packages/oracle/src` too, with JSDoc types for what the wrapper exposes. A bug
  there would spoil both sides of every comparison.

### E. Resolver structure

Waits for A. Must change no behaviour: check it with `npm test`, a few hundred themed games
with new seeds and a full `npm run mutate`. A bug that stops being noticed means something changed.

- The modules the resolver is split into take a narrow interface instead of the whole resolver,
  so that only they can change `queue`, `executing` and the like.
- Callers use `board.ts`, `lifecycle.ts` and `events.ts` directly, and the 27 methods that only
  pass a call on go.

## Ongoing

- Mutation lists for the test files that have none: `costs` and `spells` first, then
  `minions`, `keywords`, `artifacts` and `abilities`. Also bugs planted in card data in
  `packages/cards/src`, not only the kernel. Easier after C.
- Bugs planted automatically: flipped comparisons and dropped conditions on the lines a change
  touches. Start once a few more lists are written by hand, which shows what kinds of bug to plant.

## Not now

- Making `ModifierSpec` a union by `type` instead of one shape with many optional fields. The
  compiler would then catch a field used on the wrong modifier. Do it for a new family of
  modifiers when one is added, not all at once.
