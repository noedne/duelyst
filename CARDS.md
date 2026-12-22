# Plan: the remaining cards

What is left to port, and in what order. ROADMAP.md covers tooling; this file covers cards.
Update it as each step finishes, and delete it when the last card is in.

Counts from `npm run missing -- <set>` when this plan was written. "New mechanism" means a modifier or spell
class name that appears nowhere in `packages/kernel/src` or `packages/cards/src` yet. That is a rough
measure: many new spells will turn out to be a list of effects that already exist.

| Set (as the original names it) | Missing | Need no new mechanism | New mechanism names | Pick from a card pool | Tokens still to port |
|---|---|---|---|---|---|
| Core | 3 | 0 | 3 | 3 | 0 |
| Shimzar | 88 | 23 | 67 | 15 | 9 |
| CombinedUnlockables (Bloodborn + Ancient Bonds) | 72 | 10 | 58 | 5 | 4 |
| FirstWatch | 87 | 8 | 83 | 2 | 4 |
| Wartech | 94 | 8 | 83 | 11 | 24 |
| Coreshatter | 97 | 8 | 112 | 4 | 3 |
| **Total** | **441** | **57** | | **~40** | **44** |

All 18 generals are ported. The original files Bloodborn and Unity cards under
`CombinedUnlockables`, which is why those two sets list 0 cards.

## Step 0: card pools (done)

Sworn Sister L'Kian, Grincher, Chrysalis Bloom and about 30 later cards (Battle Pet summoners,
Arcanyst and Tribal draws, faction draws, Zodiac Triad, Altered Beast, Godly Mulligan, legendary
transforms and so on) pick with `getRandomIntegerForExecution(list.length)` from a list that the
original builds from `getCardCaches()`. What is in place:

1. **The same list in the same order.** `extract.cjs` writes `packages/cards/src/pool.json`: every
   card in the cache, in its order, with kind, faction, rarity, race, token, general and hidden.
   Prismatic and skinned copies are left out. Prismatic cards keep the same order, so the one card
   that wants a prismatic legendary can map IDs. The kernel's `poolOf` filters it with no card IDs,
   and an ability names its filter in `summonFrom`.
2. **Every card a pool can return, ported.** A test in `cards.test.ts` fails if a ported card can
   pick one that isn't. `npm run missing -- pool '{"faction":100,"race":7,"token":true}'` lists a
   filter's cards and marks those not ported. Narrow pools (Battle Pets, Arcanysts in one faction)
   open early, and wide ones ("any faction card") open last.
3. **The game format.** The oracle never sets one, so the filters take their non-Standard branch.
   No card in the cache is legacy anyway, so `getIsLegacy(false)` would change nothing. With
   `ALL_CARDS_AVAILABLE` set, and with nothing dated in the future either way, every card is available.

Still to add when a card needs them: a filter by the playing card's own faction, a filter on set,
and rejecting Mythron cards after filtering, as Sworn Sister does. The first pool cards are Golden
Mantella, Fog and Rawr, which pick a neutral Battle Pet token. That pool happens to be in ID order,
so a wrong order can't show yet.

## Order of sets

Each set follows the eight steps in CLAUDE.md. Its pool cards wait for step 0 and a complete pool.

1. **Shimzar.** 86 of 91 done, in `packages/cards/src/shimzar.ts`: the Battle Pets and Sol, Zukong's
   taming, Golden Mantella, Rawr and Bur with the pet tokens they pick from, all minions but three, and
   all six artifacts, and all spells but two. Themes: battle pets, random battle pets, odds and ends from Shimzar, tamed and
   taught pets, Shimzar minions at work, creep, eggs and growth, Shimzar artifacts, Lyonar, Songhai,
   Vetruvian, Abyssian, Magmar and Vanar spells from Shimzar. Left: five cards whose pools reach later sets.
   Allomancer (a Wartech Build obelysk), Z0r (any Mech) and Xho (any Songhai spell). Vespyric Call
   (any Vanar Vespyr, five of them from later sets) and Altered Beast (any Battle Pet but Rawr, Xho and
   Z0r among them). They wait for step 6.
2. **CombinedUnlockables (Bloodborn and Ancient Bonds).** This set introduces mechanisms that
   Wartech and Coreshatter reuse, so it comes before them:
   - Blood Surge (`ModifierSynergize*`, 15 kinds across this set and Wartech), which triggers on your Bloodbound Spell
   - changing or refreshing the Bloodbound Spell (`PlayerModifierChangeSignatureCard`,
     `ModifierOpeningGambitRefreshSignatureCard`)
   - Bond (`ModifierBond*`, 6 kinds)
   - `ModifierBelongsToAllRaces`, which Wartech's race checks rely on

   Themes: Blood Surge with every general's Bloodbound Spell, Bond.

   Done: 20 spells (themes "spells from Bloodborn and Ancient Bonds" and "Bloodborn spells with a
   twist", `unlockables.test.ts`). Three wait: Cascading Rebirth (any Magmar minion costing one more)
   and Autarch's Gifts (two Vetruvian artifacts) pick from pools that reach later sets, so they go
   with step 6. Valknus Seal is in too (theme "copies of your general"), and the nine minions with Blood
   Surge (theme "Blood Surge"). So are Sunbreaker, Geomancer, Cryptographer, Sanguinar, Ghost
   Seraphim and Incinera (theme "a different Bloodbound Spell"), and the eight minions with Bond
   and Ghoulie (themes "Bond" and "Ghoulie in every tribe"), and Sol Pontiff, Kindling, Rancour,
   Sleet Dasher, Circulus, Feralu and Nocturne (theme "tribes, kills and spells"). Calligrapher (Songhai
   spells), Blue Conjurer (Arcanysts) and Grimes (any tribe) pick from pools that reach later sets, so
   they go with step 6. Juggernaut, Wind Striker, Sirocco, Lavaslasher, EMP, Celebrant, Horror
   Burster, Death Knell and Loreweaver are in too (theme "Golems and Opening Gambits"), and the six
   artifacts (theme "artifacts from Bloodborn and Ancient Bonds"). Next: FirstWatch.
3. **FirstWatch.** Sentinel is the main mechanism: a face-down card that turns into something
   when the opponent does something (attacks the general, casts a spell, summons). It builds on
   the hidden card from Hundred-Handed Rakushi and on transforms. There are 8 Sentinels, and their
   reveals are another set of hidden-card and cancelled-choice traps. The rest of the set is
   mostly one-off spells and watchers. Themes: Sentinels against every kind of trigger, banding
   (`ModifierBandingRanged`).

   Done: War Judicator, Trygon Obelysk, Sinister Silhouette, Empyreal Congregation, Halo Bulwark and
   Unbounded Energy Amulet, which need nothing new (theme "First Watch cards that need nothing new",
   `firstwatch.test.ts`). Oblivion Sickle looked like one of them, but the tile it leaves is Exhuming
   Sands (`ModifierSandPortal`), which goes with Arid Unmaking and Cataclysmic Fault. The other eight Sentinels
   are in too, with Pureblade Enforcer, which also watches for enemy spells (theme "Sentinels"). So are Exhuming
   Sands and the four cards that leave them: Arid Unmaking, Cataclysmic Fault, Oblivion Sickle and Sandswirl
   Reader (theme "Exhuming Sands"), and Solpiercer with Letigress and Bombard (theme "Zeal Ranged").
   Bloodsworn Gambler can't be compared: the original rolls its chance with Math.random. Then Reassemble,
   Lavastorm Obelysk, Crystal Arbiter and Catalyst Quillbeast (theme "obelysks and one-offs"), and Desolator,
   Flamewreath, Quahog and Komodo Hunter (theme "more one-offs"), and Wasteland Wraith, Shivers, Rizen,
   Phantasm and Matron Elveiti (theme "yet more one-offs"). Then the other one-off minions, with Hallowed Ground
   and Primal Flourish (themes "one-offs that watch", "one-offs with hands and decks" and "Hallowed Ground and Primal
   Flourish"), and the spells and artifacts that were left, with Dagona. Only Matter Shaper and Twilight Reiki
   remain. They pick from pools that reach later sets, so they go with step 6. Next: Wartech.
4. **Wartech.** Build is the main mechanism: 14 cards and 24 tokens, structures that count down
   and transform (`ModifierBuild`, `ModifierBuilding`, `ModifierBuildComplete*`). Mechs sharing
   keywords and more Blood Surge too.

   Done: 93 of 94, in `packages/cards/src/wartech.ts` and `spells.ts`, with scripts in `wartech.test.ts`. Themes: "Build",
   "more building", "Blood Surge from Wartech", "Mechs from Wartech", "Mechs with keywords", "the Undervault", "moving around
   the Undervault", "Reliquarian's relics", "one-offs from Wartech", "more one-offs from Wartech", "artifacts from Wartech",
   and one for the spells of each two factions. Abyssal Tormentor came along from Coreshatter, because the Gate to the
   Undervault can summon it. Only Monolithic Vision is left. It picks from every Vetruvian card, 32 of which are not ported, so
   it goes with step 6. Next: Coreshatter.
5. **Coreshatter.** Intensify (`ModifierCounterIntensify`, 13 cards, counted per player and per
   card name) and the Mythron trials: 7 cards that start in hand, can't leave it, and give emblems
   with quests (`ModifierStartsInHand`, `ModifierCannotBeRemovedFromHand`, `PlayerModifierEmblem*`,
   `ModifierFate*`). Starting in hand changes the opening hand and mulligan, so check `createGame`
   and the mulligan first. This set has the most new names (112). Themes: intensify, each trial.

   Done: the 13 cards with Intensify, in `packages/cards/src/coreshatter.ts`, `packages/kernel/src/intensify.ts` and `spells.ts`,
   with scripts in `coreshatter.test.ts` (themes "Intensify" and "Intensify spells"). So are the other minions, artifacts
   and spells, in `packages/kernel/src/coreshatter.ts` and `spells.ts`, with scripts in `coreshatter-minions.test.ts` and
   `coreshatter-spells.test.ts` (eight themes named "... from Coreshatter"). Kensho Vortex, Aspect of Ego and Orbo pick
   from pools that reach cards not ported, so they go with step 6. Lodestar uses `Math.random()`, so it can't be compared.
   Next: the seven Mythron trials.
6. **The pool cards**, as each pool fills, ending with Sworn Sister L'Kian, Grincher and Chrysalis
   Bloom, whose pools span every set.

## Within each set

- Group cards by mechanism, not by faction: one mechanism, its cards and tokens, one theme,
  a few hundred themed games, then the next mechanism. This matches the existing themes.
- Start with the cards that need nothing new. They test the extraction and the random decks cheaply.
- Before writing a shared mechanism, read every card in every set that uses it (Synergize,
  Banding, Sentinel, Build, Intensify all span sets) so the first version fits them all.
- Keep mutation lists per test file as now: Shimzar, Bloodborn and the rest each get one.
- Update the README after each set: counts, oddities, "not yet provable".

## Risks

- Hidden information: Sentinels, and cards that start in hand, put new things in hands and on the
  board that are hidden from the opponent. The comparison checks full state, so this is a
  question of faithfulness, not of hiding.
- Tokens: 44 hidden cards are needed but not listed by `npm run missing`, which skips hidden cards.
  Make it list the tokens that missing cards refer to.
- Speed: comparison time goes into the original, so a few hundred themed games for each of
  roughly 20 new themes adds several hours of CPU. Use the nightly run for the long tail.

`npm run missing -- <set>` prints each missing card as the original defines it.
