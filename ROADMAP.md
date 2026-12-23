# Roadmap

Work on how the engine is built and checked, in the order to do it. Cards and rules are not
listed here: README.md says what is ported and what is not.

Remove an item in the pull request that finishes it. Git keeps the record. When an item also
appears under "Known debt" in CLAUDE.md, remove it there too.

## Next

1. **Bugs planted automatically.** Flipped comparisons, dropped conditions, and changed numbers in
   `packages/cards/src`, which the lists written by hand hardly touch outside spells. Try each on the recorded games first (`npm run recorded`), and
   only those that go unnoticed on the tests and themed games that use the original. Start with the lines a
   change touches, then a random share of the rest each week.
2. **Scripts for what still goes unnoticed.** Add a bug to `scripts/mutations` by hand only where this shows
   a rule that nothing checks, rather than writing a list for each test file that has none. If no card can show the rule, list
   it in `docs/unproven.md`.

## Not now

- What a playable game needs beyond the rules: a view of the state that hides the opponent's cards, the decks
  and the random numbers to come; resigning; turn timers; and checking that a deck is legal. The goal for now is a faithful port.
