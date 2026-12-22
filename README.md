# Duelyst engine

A modern TypeScript rules engine for the final version of Duelyst, checked action by
action against the original. The original is CC0 and pinned to OpenDuelyst `df69754`.

**Working now:** generals, movement, attacks, counterattacks, death, mana and mana tiles,
summoning, drawing, burning, fatigue, replacing, opening hands, win and draw. And every card a deck can hold,
from the final version's six sets, with all 18 generals and the tokens their cards bring:

| Set | What it brought | Where, in `packages/cards/src` |
|---|---|---|
| Core | Bloodbound Spells, with the three that Grandmaster Variax turns them into | `minions.ts`, `spells.ts`, `artifacts.ts` |
| Shimzar | Battle Pets and Zukong, who tames them; the first cards that pick a card at random | `shimzar.ts` |
| Bloodborn and Ancient Bonds | tribes and Bond | `unlockables.ts` |
| First Watch | Sentinels, Exhuming Sands, Hallowed Ground, Primal Flourish | `firstwatch.ts` |
| Wartech | Build, Mechs, Gate to the Undervault, Reliquarian and its relics | `wartech.ts` |
| Coreshatter | Intensify, and the seven Mythrons with their trials | `coreshatter.ts` |

Spells of every set are in `spells.ts`. Minions of every set that pick from wide pools of cards, such as any
minion of a faction, are in `pools.ts`.

Ten keywords: Provoke, Flying, Ranged, Airdrop, Rush, Celerity, Forcefield, Frenzy, Blast
and Backstab. Every unit in the game (boss battles aside) that has no abilities, or only
those keywords, is included. So are these:

| Mechanic | Cards |
|---|---|
| Dying Wish | Fenrir Warmaster, Prismatic Giant, Super Fenrir |
| Aura | First Sword of Akrane |
| Targeted Opening Gambit | Bloodtear Alchemist, Primus Fist, Primordial Gazer, Arclyte Sentinel |
| Damage modifier | Bluetip Scorpion |
| Dispel | Sunstone Templar |
| Random effect | Chaos Elemental |
| Hidden card | Hundred-Handed Rakushi |
| Left by Bloodbound Spells | eggs, Ripper, King's Guard, Wraithling, Husk, Iron Dervish, Shadow Creep, the Five Arts swords |

The other Core minions are in `packages/cards/src/minions.ts`, grouped by what sets them off:
Opening Gambits, Dying Wishes, attacking, moving, damage, healing, drawing, replacing, spells,
summoning, turn starts and ends, costs, helping players, MECHAZ0R, Dervishes, artifacts, decks and hands, Zeal, Infiltrate, auras, Grandmasters and random
abilities.

The spells cover buffs, damage, healing, stuns, dispels, destroying, mind control, teleports,
card draw, costs, summoning, copying, transforming and eggs. `packages/cards/src/spells.ts` lists them all.

**Not yet:** boss battles and the units only they use, resigning, turn timers, and hiding the opponent's cards.

## Use

Needs Node 22.18+, git and bash. TypeScript runs directly; there is no build step.

    npm run setup            # fetch the original engine, install packages
    npm run test:quick       # type check, lint, and every test file but the slowest
    npm test                 # everything, ending with a game for each theme
    npm run parity -- 100    # compare 100 random games against the original
    npm run parity -- themes 100   # the same, with decks built around one mechanic
    npm run replay -- out/7.json   # show where a game that differed goes wrong
    npm run mutate -- corespells   # plant known bugs and check that each is noticed
    npm run bench            # time the kernel by itself, without the original
    npm run missing -- Shimzar     # list the cards of a set that are not ported yet
    npm run missing -- pool '{"race":7}'   # list the cards a random pick could give

Tests and comparisons use every core. `CLAUDE.md` describes how to work on the engine.

GitHub Actions runs `npm test` on every push. Each night it plays 1,500 themed games with seeds
taken from the date, and opens an issue for a difference, one per theme, or for a crash. Each week it
plants every bug in `scripts/mutations`, shared out among eight machines, and keeps one issue listing those
that nothing noticed.

```ts
import { createEngine } from './packages/kernel/src/index.ts';
import { ALL_CARDS } from './packages/cards/src/index.ts';

const engine = createEngine({ cards: ALL_CARDS });
let game = engine.createGame({ decks: [deck1, deck2], seed: 1 }); // general's ID first
const result = engine.step(game, { type: 'mulligan', player: 1, indices: [] });
if (result.ok) game = result.state; else console.log(result.reason);
```

`step` never changes the state it is given. State is plain JSON. `events` lists what
happened, in order, for animation and logs.

## Packages

| Folder | Purpose |
|---|---|
| `kernel` | The rules. Depends on nothing else here. Start with `resolver.ts`; abilities are in `modifiers.ts` and the files `watchers.ts` joins, made of parts in `when.ts` and `what.ts`. |
| `cards` | Stats and names extracted from the original (`npm run extract-cards`); abilities written by hand. `CARD.PhoenixFire` is a card's ID |
| `oracle` | The original engine, unmodified, behind a small wrapper |
| `parity` | Plays both engines side by side and shrinks any difference |

`scripts` holds the test runner, the benchmark, the text of the nightly issues, and the bugs that `npm run mutate` plants. The quick tests check that
each bug can still be planted: its text occurs once in its file, ignoring indentation.

## What the comparison checks

After every action: its type, order, cause, source, target and damage, plus the full game
state. After every command: the random values used and the settled state. Before every
command: the complete list of legal moves.

Half the random games are pressure tests: full mana from the first turn, and decks built
from a few ability cards, so unusual combinations come up often.

Themed games go further: most of each deck comes from one of the lists in
`packages/parity/src/themes.ts`, or from six random minions. They found bugs that hundreds of
ordinary games had missed.

Finished games are compared without modifiers, stats or event order, because the original
dismantles all three when a game ends.

A few games end early because the original crashes. A Dagona that Evolutionary Apex or the like summons has
landed on nobody, so it has no minion to give back. If another Dagona, or a unit with a similar Dying Wish, dies
before it, the original looks up the minion that isn't there and fails. The new engine summons nothing for that Dagona
and plays on. Aphotic Drain and Aurora's Tears expect to find the caster's general, and the original fails if Indominus
is protecting it. The comparison stops there and counts the game as cut short.

`packages/parity/corpus` keeps the shrunk games behind bugs that random games found, and
`npm test` replays them.

## Adding a card

Most spells are one line in `packages/cards/src/spells.ts`: where it can be aimed, what it
affects if that differs, and a list of effects. For example, Circle of Life:

```ts
spell(20104, { targets: ENEMY, effects: [damage(5), { type: 'healOwnGeneral', amount: 5 }] })
```

Artifacts are just as short, in `artifacts.ts`: a list of what the general gets.

Units with only the ten keywords are extracted automatically. For anything else:

A minion that does something when something happens usually needs one line in `minions.ts`,
and, if the combination is new, one line pairing a *when* with a *what*, in the file for that kind of *when*. `watchers.ts` lists those:

```ts
minion(318, { type: 'ModifierDeathWatchDamageEnemyGeneral', amount: 1 })   // minions.ts
ModifierHealWatchBuffSelf: healing(buffSelf),                              // reactions.ts
```

1. Add its ID to `packages/cards/scripts/extract.cjs` and run `npm run extract-cards`.
2. Describe it in `packages/cards/src/minions.ts`, `spells.ts` or `artifacts.ts`. Random games then use it at once.
3. If it needs new behaviour, add that to one of the files `watchers.ts` joins or to `modifiers.ts`, any new spell effect to `spells.ts`, and any new action to `actions.ts`.
4. Run `npm run parity`, then `npm run parity -- themes`. A difference is saved to `out/`, and
   reported as a short list of commands. If new cards share a mechanic, add a theme for them.
5. Script rare situations in `packages/parity/test`, using `scenario.ts`. Random games miss
   them: 675 of them missed a bug in stealing a hidden card that one script found.

## How a card waits for a target

Playing a card with a follow-up saves the game first, then holds back every event that
abilities react to. They are delivered in order once the choice is made. Cancelling, or
ending the turn, restores the saved game. All of this lives in `GameState` (`followUp`,
`buffering`, `buffer`), so a game can be saved while someone is choosing. Revealing a
hidden card uses the same buffering.

A choice can lead to another (`then`), or be asked more than once (`times`). Cancelling any of
them undoes the whole card.

## Cards picked at random

Some cards pick at random from every card in the original that matches a few details, such as
"a neutral Battle Pet token". The original keeps all its cards in a cache, in an order of its own,
and a random number picks a place in that list. `npm run extract-cards` writes the list to
`packages/cards/src/pool.json`, with the details cards filter it by, and the kernel's `poolOf`
filters it. A card that picks from it can be ported only once every card it could pick is.
`npm run missing` says which those are.

Bloodsworn Gambler and Lodestar flip coins with `Math.random()`, outside the original's seeded random numbers.
The comparison gives the original's `Math.random()` numbers from the same stream, so these cards can be compared too.

## Ported but not yet provable

These follow the original's code, but no card here makes them visible. Breaking them
changes nothing the comparison can see, so check them again as cards are added:

- actions carried over to the next step (`GameState.unresolved`)
- delivering an event a second time after something interrupts it
- applying aura bonuses after all others, which needs a rebased minion
- Rush doing nothing if gained after the turn a unit arrived
- Godhammer's aura including the card it is on. That is always a general, which the aura leaves out
- Corpse Combustion counting a minion once for each Dying Wish it was printed with. None ported has two
- Corpse Combustion skipping a minion that died and is back. No card here puts a dead one back on the board
- Nature's Confluence summoning twice on every tile after the first. The second always finds the tile taken
- Lightning Blitz buffing each minion before sending it off. The teleport waits in the queue either way
- no Rebirth egg when something else is already on its way to that tile
- Rebirth and Dying Wish waiting until the unit has really left the board
- absorbing damage after doubling it, and using up the absorption on a hit that a Forcefield
  already stopped. Both need a general with abilities no card here can give it
- one way of losing a dispute over tiles when several units summon beside themselves at once
  (the last line of `settle` in `spawning.ts`)
- Opening Gambits staying quiet on a minion summoned silently, and working on one created by
  another card's play. Nothing here creates a minion that has one
- a tile already queued for destruction being treated as gone, as units are
- which action an ability answers, when it answers one of several at the end of a chain
- an ability that wears out skipping whatever it does when it starts or stops working
- healing doing nothing to a unit that died in the meantime
- an ability that isn't working still running out of time, without taking effect
- costs: an idle ability granting extra draws or replaces; whose turn's end renews a
  once-a-turn discount; a discounted Golem that is secretly another card; a second copy of
  Blood Taura's ability; its price being looked up again after a cancelled choice; events
  reaching the Bloodbound Spell's card; how far used or aged a stolen minion's gifts are;
  both players' hands being in the right order for one aura; Kujata sparing itself; Flash
  Reincarnation ignoring your opponent's cards; and the extra replace resisting a dispel
- a second copy of the ability that makes a Wind Dervish leave; and Dunecaster sparing other cards'
  abilities that happen to be the same as a Wind Dervish's
- three checks that something hasn't taken the tile before a clone or a Star's Fury Dervish arrives
- extra labels on hatched eggs after cancelling a choice, when some copies had already hatched
- a card played out of a deck or a hand that finds its tile taken; The Scientist's ability
  having no interest in spells that only aim at enemies, or that nobody chose to cast; and
  Araki Headhunter passing over a minion that was dispelled as it arrived
- an uncontrollable general whose planned attack becomes impossible before it lands; and what it has planned being dropped when a choice is cancelled
- Night Watcher sparing a general with Rush; Prophet of the White Palm ignoring spell damage that
  comes from something other than the spell; Darkspine Elemental leaving alone any tile of
  yours that isn't creep; which of Abyssal Juggernaut's bonuses goes first, and its count
  starting over if it stops working for a while; and Zurael passing over the dead who are
  already back
- a unit transformed for a while twice over turning back only once; and Dance of Dreams
  ignoring its own general's death
- an heir giving up its own gifts to its general as it takes over. Zir has none, so this is
  not ported
- Aphotic Drain healing only the general among the tiles it reaches. The minion it kills is gone
  before a heal could land
- Spirit of Valknu passing over the abilities that make its general what it is. No general has any
- which of several cards changing the Bloodbound Spell wins, and one that isn't working being
  passed over. Only Sunbreaker changes it this way, and it is removed as soon as it stops
- Ghoulie counting as every tribe only while its ability works. It works everywhere a card can be
- Nightshroud healing and dealing damage when it counts no Arcanysts. It needs an Arcanyst to bond
  with, and counts that one
- Trinity Wing giving its Lessons only once. Nothing makes its ability start working a second time
- Rancour's Attack going with its ability if only the ability is removed. Dispel removes both
- Sleet Dasher readying itself after it kills a general. The game is over by then
- Loreweaver's copy keeping what the spell gained in the deck. Nothing ported changes a spell there
- a spell that reaches the tile aimed at and a general acting once when they are the same. No card
  ported can aim one of these at a general
- Battle Pets called by Sol: waiting while something is held back, then being the only ones to act
  if their owner's turn starts first; and counting a Celerity that isn't working
- Arcane Devourer's cost of 1 holding against a cost aura that arrives after it the same turn
- Bur turning into another pet only once, if it survives a second hit before it has changed
- Dreadnought sparing the egg it leaves itself. It has left the board by the time the egg comes
- Crimson Coil passing over a general that has the Battle Pet ability. No card here makes one
- Bound Tormentor's copy keeping what made the minion what it was. The minion hasn't arrived when
  the copy is made, so it has gained nothing yet, unless it gained it in a hand
- Exhuming Sands checking that their tile is free before the Iron Dervish is queued. A Dervish that finds
  it taken never arrives anyway. The check matters only if the unit there dies in between
- Chirpuka checking that the tile in front is free, for the same reason
- Oblivion Sickle leaving sands where a general dies. The game is over by then
- Battle Pets counting Zeal's Ranged as Ranged. No Battle Pet can have it
- Lavastorm Obelysk's damage having no source. Nothing ported asks where that damage came from
- a minion's base Attack, which Auroara asks for, counting auras that set it, or a new printed Attack. No aura
  here sets Attack, and only a general is given a new printed one
- the finished Gate to the Undervault refusing to be destroyed outright. Everything here that could destroy it misses it
  or tries to damage it, which it refuses first
- the copy Gibbet leaves in place of its victim keeping what made it a Gibbet. Nothing here turns a minion into one for a while
- Animus Plate leaving out your general. No general here is a Vespyr or counts as every tribe
- a search for a minion by cost leaving out the Mythrons only once it has settled on a cost, so that it can find nothing. Some other
  minion always costs as much, except at 0, where no search gets to

The original also refuses an eleventh card in a turn when nothing
has dealt damage, which is not ported either.

How far a trial has come can only be seen when it ends. Its label says so in the original's words, which the
comparison runs without, so a label that says one count is taken for one that says another.

## Faithful oddities

- Counterattacks are queued just before the attack runs. That is why a unit that dies
  still hits back.
- The replace count resets when your turn ends, not when it starts.
- Spent mana tiles stay on the board.
- The server accepts attacks on your own units. Set `friendlyFire: false` to refuse them.
- A unit already queued to die is treated as gone: it blocks no tile, can't be targeted, and
  isn't struck back at.
- Replacing a unit's health also heals it completely.
- Ritual of the Wind swaps attack without auras for health with them. The original asks for
  both without auras, but its `getHP` ignores the request.
- What an aura grants can't be dispelled. Nor can what a minion in play gives your general:
  dispel the minion instead.
- A Forcefield still absorbs the attack that dispels it. Damage is settled before anything
  reacts to the attack.
- Forcefields renew at the start of both players' turns.
- A stun lasts until the end of the victim's next turn. Stunning your own unit on your turn
  costs it the rest of this turn and all of the next.
- Of two copies of the same keyword only one works.
- Cancelling a follow-up while a player has Shadow Creep gives their general a second,
  idle copy of the creep counter label.
- Seeking Eye hurts an opponent who has no cards left to draw.
- A dispelled egg never hatches. A stolen one hatches for the thief.
- Artifacts lose one durability per hit, however hard, and none from a hit that is fully
  absorbed. An artifact that is idle because you wear two of the same kind wears out too.
- Arclyte Regalia absorbs again at the start of both players' turns. Fatigue ignores it.
- Horn of the Forsaken and Arclyte Regalia also work against your own minions.
- An ability never reacts to anything it set off itself, however long the chain. Two Jade
  Monks hit each other once and stop.
- When several units are about to summon beside themselves, the original plans all their tiles
  together, uses the first unit's plan, and rolls again for the next. `spawning.ts` copies this.
- Whisper of the Sands also plans all its Wind Dervishes together, but then uses every Obelysk's plan.
- Corpse Combustion looks only at the Dying Wishes a minion was printed with, so one given by a spell
  doesn't count. It rolls for every tile first, then for which minion goes on each.
- Echoing Shriek's Wraithlings stay. The original gives the spell a duration of two turns and never reads it.
- Thumping Wave's Kin replacement doesn't stop a temporary transform's, or the other way round. The original
  limits them by their description, and only the transform's names a card. Thumping Wave's is applied like a
  buff, so an Egg made from the minion forgets it. A temporary transform's is part of the card.
- Obliterate still deals 0 damage to every enemy when you have no shadow creep.
- Pandora and Khymera roll for what to summon once while planning and again when summoning.
- A Spell Watch summon can take the tile a summoning spell was aimed at. The spell then fails.
- Shadow Sister heals for random damage that finds nobody to hit. The original asks only that the
  target's owner isn't hers.
- Hank Hart's healing is worked out before he strikes, so it ignores the counterattack.
- Healing counts by health gained. A minion already below zero can be "healed" for nothing.
- Dancing Blades also hits your own minion if it stands in front.
- A cost reduction stays on a card that goes back to the deck.
- Manaforger's discount returns as soon as your turn ends, not when the next one starts.
- Flash Reincarnation is used up by the next card you play, even a spell or an artifact.
  A second Flash Reincarnation wastes the first.
- Keshrai Fanblade also makes Bloodbound Spells dearer. Archon Spellbinder and Manaforger
  leave them alone.
- Grove Lion, Sand Sister and the like help whoever controls them now. Steal one and its
  gift switches sides.
- Grandmaster Kraigon's growth stays on your general after he is gone.
- Blood Taura ignores every other change to its cost.
- Choosing a tile for MECHAZ0R can be cancelled, which takes the part back. It can't be declined.
- Progress towards MECHAZ0R belongs to the player: killing or dispelling the parts, or dispelling
  the general, changes nothing.
- Alter Rexx also answers a MECHAZ0R played from hand, so it never runs out.
- A dispelled obelysk summons nothing more but still can't move or attack, whatever buffs it has.
- A Wind Dervish that leaves at the end of the turn doesn't die, so nothing that watches for
  deaths notices. Dispelling it doesn't keep it. Dunecaster does.
- Star's Fury has to be aimed at a free tile, though it makes no difference which.
- A Dying Wish that reaches units nearby leaves out the tile the unit died on, even once another
  unit stands there, such as the Wraithling Necrotic Sphere leaves in Azure Horn Shaman's place.
- Joseki hands over the very cards it takes, not copies, with whatever was done to them in the deck.
  Taking each out of its deck is done in the caster's name, and its abilities keep working throughout.
- Spirit of Valknu's health is its general's printed health less its damage, with the general's health
  buffs then copied on top. Copies of the general's artifacts can't break and can be dispelled.
- Thraex's and Furiosa's Blood Surge also reach a unit only queued to arrive, such as the wall Myriad's
  Blood Surge has just summoned. The buff starts working once the unit is on the board, after its
  Strikeback is given and before its own abilities. Twilight Fox can pick the enemy general.
- A card in play that changes the Bloodbound Spell outranks one played before or after that changes
  the general's own. Each time one starts or stops, the spell is made again from whoever is the
  general by then, so while Grandmaster Zir takes over, the old general's changes are asked of Zir.
- Bond acts every time the ability starts working, not only when the unit is played: summoned,
  or copied, it bonds again. It looks for another of your cards in play of the unit's own
  tribe, tiles included. Ghoulie belongs to every tribe wherever it is, even while its ability isn't
  working, and almost every tribe check in the game counts it.
- Trinity Wing gives its Lessons once: the original takes them out of the ability's list. A copy of
  it starts with the whole list again, as the original copies an ability as it was first given.
- Nightshroud heals and deals damage even when it counts no Arcanysts.
- Kindred Hunter's Night Howler doesn't plan with other summons, not even another Kindred Hunter's.
- Celebrant's Mana Spring belongs to nobody, like the ones the game starts with.
- A spell or choice limited to units of low Attack, or to units that aren't Battle Pets, checks that
  only when it is played. Inner Focus still readies a unit that Kindling buffs as the spell is cast.
- EMP dispels units only: no tile can be targeted. Lavaslasher can't fight a general, so with only
  a general beside it there is nothing to choose.
- Death Knell shuffles the dead Arcanysts it found and forgets the result, which uses up random
  numbers. It brings them back latest first.
- A player's dead minions include those that died earlier in the same step. While a turn is
  ending, until the next one starts, the minions that died in it are listed twice.
- The Releaser picks a tile before it looks for a dead minion. It also picks when the original
  throws the game away: on a cancelled choice, on ending the turn during a choice, and when the
  game ends. Nothing is summoned then, but the random numbers are used up, and tiles of cards
  already thrown away count as free.
- A minion that finds its tile taken as it arrives is still buffed by what watches for summons,
  such as Lady Locke. The buff is an action like any other, though nothing is attached.
- Thunderclap's copy keeps what made the dead minion what it was, such as what hatches from an egg.
- Iceshatter Gauntlet looks for a stun after the attack has landed, so it kills a minion that
  Winterblade stuns in the same attack. That minion still strikes back: it wasn't stunned yet when
  the strikeback was decided.
- Sirocco counts the Golems its owner played from a hand, by who played them, and asks whether each
  is a Golem as it is now.
- Life Coil's extra health is worked out again on every copy of the minion, from the copy's own health.
- A copy is as hurt as the original, has its buffs, and lacks whatever it has lost. Bonuses from
  auras aren't copied, and a used Forcefield comes back.
- Copies of one egg share a list, so what hatches from them carries extra, idle labels.
- Turning into something else isn't dying. Mirror Master and the victim of Onyx Bear Seal can't
  be brought back.
- Keeper of the Vale revives for whoever owned the minion last, and can pick one that is
  already back.
- Hollow Grovekeeper can destroy a Silverguard Knight even when its Provoke isn't working.
- Ephemeral Shroud can be aimed at an empty tile.
- Dispelling a wall removes it. It doesn't die.
- A unit that has just died is still covered by its own aura until it is cleaned up.
- Alcuin Loremaster copies the last spell anyone cast, Bloodbound Spells and the opponent's
  included. A copied spell costs what is printed on it.
- The Riddle stops its holder from replacing cards just by being in hand.
- Storm Kage ignores damage that an artifact or another minion adds to a spell.
- The Scientist also draws for a spell's second choice, if that is one of your minions.
- Two Unsevens that die together can pick the same minion. It arrives once.
- Snow Chaser returns to hand when it dies, but doesn't count as a minion with Dying Wish.
- Rasha's Curse removes the artifact only once you have placed the Dervish, so cancelling
  tells you nothing. If there is no room for one, the artifact goes at once.
- Moving twice in a row uses up one of a Celerity unit's attacks.
- A provoked unit may still attack its own side, if `friendlyFire` is on.
- Zir takes over before anyone can react to the general's death. The new general keeps its own
  stats and damage, the Bloodbound Spell and everything that acts on the player. Artifacts are lost.
- Anyone made uncontrollable by Zendo acts once, at the start of its owner's turn. It counts each
  enemy next to a tile when choosing where to go, so a tile beside two enemies is twice as likely.
- If the game ends as such a turn starts, the original still rolls for what the general would do.
- Variax's Fiends have to be aimed at a free tile, though it makes no difference which.
- Zurael brings back what died in the opponent's last turn, deaths on your own turn excluded. The
  original shuffles the list and then uses the unshuffled one.
- Copies of Rook, Grailmaster or Elkowl share one list of abilities still to come, separate from
  the unit they were copied from. Cancelling a choice gives each its own list again.
- Rook draws once for everything one action kills. So do two copies of it together.
- An ability gained or switched on after a turn has ended still acts at once, if it is one that acts at
  the end of a turn. Rook's Zeal does. Suntide Maiden's doesn't.
- Excelsious counts healing from before it was created, such as before it was brought back, but only
  since a choice was last cancelled: the original forgets how much earlier heals did when it rebuilds itself.
- Moebius swaps the stats it has without auras, and heals completely first.
- Night Watcher stops your own Rush minions too, but not a stolen one being readied.
- Sand Howler can still be chosen by minions' Opening Gambits, and by spells that hit an area.
- A ranged unit held by both Provoke and Wind Stopper can attack either.
- Lightning Sister adds to each piece of damage a spell does, but not to what abilities add.
- Twin Strike can be cast only while there are two enemy minions. Its extra card comes as the turn ends.
- Nether Summoning calls on both players' dead: this turn's and the opponent's last turn's.
- Breath of the Unborn and Fountain of Youth don't count as healing where nothing was hurt.
- Chromatic Cold can be aimed at a tile card, such as a spent mana tile, as well as at a unit.
- Kinetic Equilibrium has to be aimed at least one tile from the edge.
- Shadow Nova can be cast over units, and replaces creep that is already there, whoever owns it.
- Avalanche hurts and stuns everyone on your half, you included. The middle column is nobody's half.
- A minion under Metamorphosis comes back without its buffs and damage, and is as tired as any new one.
- What a transformed minion turns back into is part of the card. It survives a dispel, a trip to hand
  and being put in an egg.
- An egg that returns to hand is timed afresh, by whose turn it is.
- Consuming Rebirth loses the minion if something else is standing on its tile as the turn ends.
- Once the game is over, Battle Pets still plan their moves. The first with no enemy left to go to rolls a
  random number for a move to nowhere, and no pet acts after it.
- Sol and Blood Baronette don't count as Opening Gambit minions for other cards, such as Araki Headhunter.
  Every other minion with a second choice does.
- Blood Baronette's doubling leaves out a stat that is 0, so the buff it gives has no Attack at all.
  Calculator does the same when the Battle Pets in your hand add up to 0 of something.
- Inner Focus refuses any Battle Pet, even one that Zukong has tamed.
- Lucent Beam forgets what was healed earlier in the turn once a choice has been cancelled. The original keeps how
  much a heal did only in memory, and rebuilds itself without it.
- What a minion gives through an aura counts as given by the aura, however many steps away. So the
  extra draw Solarius gives your general can't be dispelled, and goes when Solarius leaves its side.
- Mandrake and Pantheran count what happened before they were drawn: every minion played from a hand by
  either player, and every Scion's Wish you have cast. Minions summoned any other way don't count.
- A Sentinel passes on what it gained in hand to what it turns into, except changes to its cost.
  Even a gift of an aura, such as Aerial Rift's Airdrop, stays for good.
- A Sentinel waiting for spells also wakes for the second choice of a spell, but not of a minion,
  and Mizuchi, Skullprophet and Drake Dowager wake for any attack the enemy general makes.
- A swap looks up where the units are as it happens only if one of them was not on the board when
  it was made. So two Freeblades that wake for the same copy of a minion both end up on one tile.
  Each unit there can then attack the tile, which in the original means attacking itself.
  A spell acts on such a tile once, on the unit that got there first.
- Exhuming Sands ignore the minion whose play put them down. Only Sandswirl Reader can do that: its summon
  is held back while you choose, and reaches the sands its choice makes.
- A tile summoned where a unit died, as Oblivion Sickle's sands are, never replaces a tile of its own side,
  such as shadow creep. The original applies its rule for tiles summoned at random to this single tile too.
- Solpiercer's Zeal Ranged counts as Ranged for Wind Stopper, Crossbones, Bombard and Battle Pets, which ask
  for Ranged or anything built on it, but not for Arrow Whistler, whose aura asks for Ranged itself.
- Flamewreath burns an enemy general next to it too, though its ability speaks of minions. Desolator's
  damage has no source, like Lavastorm Obelysk's. Komodo Hunter's original picks up to eight free tiles
  around the enemy general at random, then two of those, so it draws more random numbers than it uses.
- Rizen's eggs share one list of labels with the ability that laid them, as copies of one egg do, so each
  hatchling is labelled as spawned from an egg once for every egg of that Rizen hatched so far. The ability
  keeps the list when a cancelled choice rebuilds the game, though the eggs already on the board don't.
- Auroara looks at a minion's base Attack: what is printed, or what last replaced it. The original leaves out
  buffs that only add.
- Eternity Painter keeps adding to one list of how tired its models were. So every Panddo it ever
  makes is as tired as the first was, and all of them carry the whole list.
- Scroll Bandit takes the very card from the enemy deck, not a copy.
- Two Nekomatas that die together can draw the same minion. It is drawn twice, and may change its place in the hand.
- Spriggin picks each animal's tile, then picks again from that one tile, which uses up a random number.
- Theobule leaves alone cards bound to the hand, such as the Five Arts swords, and doesn't use up your replace.
- Fortified Assault was meant to buff health too. The original never gives that buff.
- Primal Ballast can be aimed at any general or tile card. It dispels them, and buffs only minions.
- Blood Rage counts every blow this turn that did damage, strikebacks included, and blows still queued. The original
  forgets what a blow came to when a cancelled choice rebuilds it, and works it out again: one that a Forcefield took
  then counts, and an attack counts by its attacker's Attack now.
- Firestorm Mantra counts itself, and Bloodbound Spells. It doesn't count a spell's second choice, or a spell cast by a card.
- Spiral Counter can never answer the game's first turn.
- Evolutionary Apex takes minions from both hands in turn until each general's surroundings are full. A player
  with no room left still picks one more minion, which stays in hand, and each summon picks from its one tile twice.
- Flawless Reflection's copies keep the owner and the tiredness of the minion they replace, but the damage of the one they copy.
- Doom stays through a dispel, and works its way down at the end of the doomed general's own turns. A second Doom does
  nothing while the first is at the same step.
- A mirage from Superior Mirage vanishes before an attack that a player chose. Other attacks, such as a Blast's, hit it.
- Mindlathe takes any minion its wearer hurts, even one of the wearer's own, which then goes to the opponent for the turn.
- The Dredger settles which side an enemy lands on as it is hit, so Mindlathe taking it in the same blow doesn't matter.
- Eternal Heart also saves its wearer from the very blow that breaks it.
- Dagona gives back a fresh copy of the minion it landed on, to whoever owned it then. An egg still knows what hatches
  from it. A copy of Dagona gives one back too.
- Lavastorm Obelysk's damage has no source. Reassemble makes the obelysk cost nothing while it is still on
  the board, then returns it to your hand with that cost.
- Ritual of the Wind swaps stats without auras, and its result can't be dispelled. Nor can the 5/5 from
  Mark of Solitude, but the ban on attacking generals can.
- An invulnerable unit, the finished Gate to the Undervault, is left out of most searches for units: spells, choices, areas,
  attacks and buffs for your minions, as from Razorback, all miss it. It still takes up its tile, and auras still reach it. Fealty, Betrayal, Neurolink, SILVER,
  Animus Plate and a few others ask for units in a way that finds it. It lives on with 0 health, and a dispel removes itself.
- Teleports can be aimed at the tile an invulnerable unit stands on, and then nothing moves.
- A building's abilities are its own: the card it becomes gets what the card gained in the hand, but nothing that the
  building gained on the board. It can't be dispelled out of being built.
- Copies of one building share the data of the card they become, as copies of one egg do. Each adds a label to it, so later
  ones have more. Copies of Penumbraxx share what they turn back into, and copies of Simulacra Obelysk's building what it
  replicates, so later buildings carry the same ability several times. Only the first works.
- Architect-T2K5 draws for a building that Timekeeper finishes too.
- Ironcliffe Monument remembers how tired each minion it turned was, and gives every later Guardian the whole list, so all
  of them are as tired as the first.
- Rage Reactor's eggs share one list of labels for what hatches, as Rizen's do, also after Droplift takes it.
- Droplift takes one of Reliquarian's relics with the strength it was forged with.
- A Vanar relic forged from a minion with no Attack still summons one Night Howler. The original takes a
  count of 0 for a missing one.
- The Vetruvian relic uses up a dead minion even when there is no tile left for it.
- Progenitor's eggs go behind each minion, and nowhere if that is off the board.
- Homeostatic Rebuke and Betrayal don't use up an attack. A minion with Frenzy that hits itself hits its enemies around it as well.
- Abyssal Tormentors add to each other: with two of them, a tile of Shadow Creep does the bonus twice.
- Upper Hand does nothing at all with an empty hand.
- Sunstrike always covers the whole row, wherever in it you aim. Wintertide can't be aimed at the top or bottom row.
- Intensify counts a minion each time one is put on the board in any way, even when something turns into it or its tile
  turns out to be taken. It counts a spell only when it is cast. What was played from a hand is not special.
- An Intensify minion acts every time its ability starts working, not only when it is played.
- The number an Intensify card shows starts again from 0 when a cancelled choice rebuilds the game. What the card does is
  counted afresh, and stays right.
- Painful Pluck puts what is left over anywhere, but never on your own Shadow Creep.
- The original doesn't notice that a deck has changed when Unfathomable Rite takes cards from it. Until something else changes that deck,
  its owner's events still reach the stolen cards, so they can act twice: a stolen minion strikes back twice. A new card for that
  owner counts as a change as soon as it is on its way.
- Two Radiant Standards that pick the same minion summon it once, but from then on it is taken to be in the deck, and its
  abilities don't work. A Battle Pet picked that way does as it is told, and never tires.
- Windcliffe Alarmist picks its Windcliffe Protector twice, when the choice comes up and when it is made. Only the second counts.
- A copy that Unleash the Evil makes of a structure is still being built, into the same thing.
- What Demonic Conversion gives a minion counts as gained, so a structure passes it on to what it becomes.
- Spells that look for a general on its tile miss it while Indominus protects it. Murasame doesn't look there, and reaches it.
  Most still send their damage or healing, at nobody. Circle of Life sends its damage a second time in place of the healing.
  Chromatic Cold and Primal Ballast can be aimed at anything invulnerable, for nothing.
- A Battle Pet that could walk past an invulnerable unit takes its tile for a free one. If it picks that tile, it stays where it is.
- Permafrost can stun a general. A stunned minion with nobody to pass it on to still uses up a random number.
- Meditate and Alcuin Fugitive count Bloodbound Spells as spells you cast.
- Chittering Tiller moves a general at the edge of the board to where it already is.
- Only the first Mythron in a deck starts in hand, as a sixth card. It can't be replaced, but it can be sent back while
  choosing an opening hand.
- A Mythron can't be thrown out of a hand. The original compares only the slot, not whose hand it is, so a Mythron also
  protects the card in the same slot of the other player's hand.
- After a cancelled choice the original forgets that a trial was over. Trials that count look back over the game and find
  out again with the next action. Starless Eternity and Oak in the Nemeton stay locked until what they ask for is so again.
  Mythron Wanderer isn't affected.
- As the trials of Strategos, Hideatsu and Xor'Xuul look back after a cancelled choice, a stolen card goes back to whichever
  of the two last had it put in their hand or deck. That changes sides without an action. If the other player holds the
  card, playing it makes it theirs again, and replacing it puts it in their own deck.
- Hideatsu counts printed costs, but its emblem deals what the minion costs now.
- All buildings together count as one kind of token for Oak in the Nemeton.
- A second emblem of the same kind does nothing.
- Mythron Wanderer and Xor'Xuul get their own gift, by hearing that they were played. When another unit takes over as
  general the emblem gives it to all your minions again, but not to the Mythron. A second one does nothing.
- Strategos uses up a random number for a minion even when nothing dearer was found, and leaves the minion alone.
- Z0r can find MECHAZ0R itself.
- Allomancer rolls twice, and only the second counts.
- Orbo and Monolithic Vision leave a Mythron in hand. Monolithic Vision then gives a card less.
- A Riddle thrown out of a hand leaves its curse for good.
- Kensho Vortex gains a discount from the very spell that steals it. That discount is gone when the card next gains or loses
  an ability, but the card still takes it back, with an action, when it leaves the hand.
- What Kensho Vortex gives a general can't be dispelled.
- Bloodsworn Gambler reacts to the attacks it makes itself, so it can go on for as long as it is lucky.
- Lodestar flips one coin more than it needs once it has everything.
- Flash Reincarnation's damage comes from the spell. If another unit has taken over as general, it can come from that unit.
