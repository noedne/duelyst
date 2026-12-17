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

- Mutations match their `from` text ignoring indentation, so that reindenting code doesn't make
  them out of date. The `to` text is reindented to fit where it lands.
- `npm run test:quick` checks that every mutation's `from` text occurs exactly once, matched the
  same way as when it is planted. Today `mutate.ts` only checks that it occurs, and plants the bug
  at the first match. Do this with the bullet above, so that the two ways of matching agree.
- A mutation's `file` is a path from the root of the repository, not from `packages/kernel/src`,
  so that bugs can be planted in card data too.
- `shrink` in `compare.ts` keeps the difference it was given: the same step and the same field.
  Today it accepts any difference, so it can end up showing a different bug.
- No `any` in `packages/parity/src/view.ts`.
- `scripts/test.ts` finds the test files itself, and the quick run leaves out only a named list
  of slow ones, so that new files are in it by default.

### B. Saved games and CI

Waits for A. The repository is public, so CI is free.

- Shrunk games that once differed are saved in `packages/parity/corpus` and replayed by
  `npm test`. Add one with each fix found by random games.
- GitHub Actions runs `npm test` on every push, with the original engine cached.
- Every night, a few hundred themed games with seeds taken from the date, so that no two nights
  share one. A difference opens an issue with the seed, the theme and the shrunk game, unless one
  is already open for that theme. The workflow needs permission to write issues.
- Every week, a full `npm run mutate`.
- A linter, run with the tests. Remove "There is no linter" from CLAUDE.md with it.

### C. Card names

Waits for A. Touches every test file, so do it alone. No rules change.

- `npm run extract-cards` also writes a table of card IDs by name, from `printed-stats.json`.
- Tests, `themes.ts` and the mutation lists use names instead of bare IDs. Themes list some
  cards twice: decide whether that is meant to make them more common, and say so.
- Helpers that several test files define for themselves (`units`, `held`, `holds`, `isLegal`)
  move into `scenario.ts`. `held` means two things: a list of cards by ID in `cards.test.ts`, a
  count in `corespells` and `costs`. One of them needs another name.

### D. Type-check the oracle

- `tsc` checks `packages/oracle/src` too, with JSDoc types for what the wrapper exposes. A bug
  there would spoil both sides of every comparison. The wrapper is plain JavaScript, so this
  needs `allowJs` and `checkJs`, and a decision on how to type what it reads from the original,
  which has no types: probably a few hand-written declarations for the parts it touches.

### E. Resolver structure

Waits for A. Must change no behaviour: check it with `npm test`, a few hundred themed games
with new seeds and a full `npm run mutate`. A bug that stops being noticed means something changed.

- The modules the resolver is split into take a narrow interface instead of the whole resolver,
  so that only they can change `queue`, `executing` and the like.
- Callers use `board.ts`, `lifecycle.ts` and `events.ts` directly, and the 27 methods that only
  pass a call on go.
- Mutations whose text this changes, such as calls to `r.unitAt()`, are rewritten to plant the
  same bug. Ignoring indentation does not cover this. The full `npm run mutate` must end with
  none out of date.

## Ongoing

- Mutation lists for the test files that have none: `costs` and `spells` first, then
  `minions`, `keywords`, `artifacts` and `abilities`. Also bugs planted in card data in
  `packages/cards/src`, not only the kernel, once A lets a mutation name any file. Easier after C.
- Bugs planted automatically: flipped comparisons and dropped conditions on the lines a change
  touches. Start once a few more lists are written by hand, which shows what kinds of bug to plant.

## Not now

- Making `ModifierSpec` a union by `type` instead of one shape with many optional fields. The
  compiler would then catch a field used on the wrong modifier. Do it for a new family of
  modifiers when one is added, not all at once.
