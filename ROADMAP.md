# Roadmap

Work on how the engine is built and checked, in the order to do it. Cards and rules are not
listed here: README.md says what is ported and what is not.

Remove an item in the pull request that finishes it. Git keeps the record. When an item also
appears under "Known debt" in CLAUDE.md, remove it there too.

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
