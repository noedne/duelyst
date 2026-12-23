# Roadmap

Work on how the engine is built and checked, in the order to do it. Cards and rules are not
listed here: README.md says what is ported and what is not.

Remove an item in the pull request that finishes it. Git keeps the record. When an item also
appears under "Known debt" in CLAUDE.md, remove it there too.

## Next

Nothing. The last item was scripting what `npm run mutate:random` found unnoticed. Every bug it can make in the cards and the
kernel has been tried. Those still unnoticed seem to change nothing that matters, or nothing here can show them: see `docs/unproven.md`.

## Not now

- What a playable game needs beyond the rules: a view of the state that hides the opponent's cards, the decks
  and the random numbers to come; resigning; turn timers; and checking that a deck is legal. The goal for now is a faithful port.
