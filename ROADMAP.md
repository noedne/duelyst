# Roadmap

Work on how the engine is built and checked, in the order to do it. Cards and rules are not
listed here: README.md says what is ported and what is not.

Remove an item in the pull request that finishes it. Git keeps the record. When an item also
appears under "Known debt" in CLAUDE.md, remove it there too.

## Next, in order

Each is one pull request. D and E touch different files and can be done side by side.

### D. Type-check the oracle

- `tsc` checks `packages/oracle/src` too, with JSDoc types for what the wrapper exposes. A bug
  there would spoil both sides of every comparison. The wrapper is plain JavaScript, so this
  needs `allowJs` and `checkJs`, and a decision on how to type what it reads from the original,
  which has no types: probably a few hand-written declarations for the parts it touches.

### E. Resolver structure

Must change no behaviour: check it with `npm test`, a few hundred themed games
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
  `packages/cards/src`, not only the kernel.
- Bugs planted automatically: flipped comparisons and dropped conditions on the lines a change
  touches. Start once a few more lists are written by hand, which shows what kinds of bug to plant.

## Not now

- Making `ModifierSpec` a union by `type` instead of one shape with many optional fields. The
  compiler would then catch a field used on the wrong modifier. Do it for a new family of
  modifiers when one is added, not all at once.
