# Roadmap

Work on how the engine is built and checked, in the order to do it. Cards and rules are not
listed here: README.md says what is ported and what is not.

Remove an item in the pull request that finishes it. Git keeps the record. When an item also
appears under "Known debt" in CLAUDE.md, remove it there too.

## Next

1. **Scripts for what goes unnoticed.** `npm run mutate:random -- 50` lists small bugs that no recorded game notices, some 15 to
   25 in every 100. Go through them a file at a time, starting with the cards: script and record each one that matters, and list a rule that no card can
   show in `docs/unproven.md`. Add a bug to `scripts/mutations` by hand only where a made-up one can't say what is meant.

## Not now

- What a playable game needs beyond the rules: a view of the state that hides the opponent's cards, the decks
  and the random numbers to come; resigning; turn timers; and checking that a deck is legal. The goal for now is a faithful port.
