# Faithful oddities

What the original does that a player, or someone reading its code, would not expect. The engine copies
all of it but one, which is [left out on purpose](#left-out-on-purpose). Each entry is under one heading, though some would fit two, so search for a card by name.

Rules that no card can show are in [unproven.md](unproven.md).

- [Rules of play](#rules-of-play)
- [Keywords](#keywords)
- [Sentinels, Build and Intensify](#sentinels-build-and-intensify)
- [Buffs, auras and dispels](#buffs-auras-and-dispels)
- [Copies, eggs and shared lists](#copies-eggs-and-shared-lists)
- [Costs](#costs)
- [Aiming](#aiming)
- [Artifacts](#artifacts)
- [Hands and decks](#hands-and-decks)
- [Minions that died](#minions-that-died)
- [Generals and who takes over](#generals-and-who-takes-over)
- [MECHAZ0R](#mechaz0r)
- [Mythrons and their trials](#mythrons-and-their-trials)
- [Units that nothing can hurt](#units-that-nothing-can-hurt)
- [Cancelled choices](#cancelled-choices)
- [Random numbers](#random-numbers)
- [When the game ends](#when-the-game-ends)
- [Single cards: Core](#single-cards-core)
- [Single cards: Shimzar to Coreshatter](#single-cards-shimzar-to-coreshatter)
- [Left out on purpose](#left-out-on-purpose)

## Rules of play

- Counterattacks are queued just before the attack runs. That is why a unit that dies
  still hits back.
- The replace count resets when your turn ends, not when it starts.
- Spent mana tiles stay on the board.
- The mana from a tile counts as a crystal until the turn ends. A player with 8 crystals who has just picked one up
  can't gain a ninth, and one with none of their own can lose it, which leaves them at minus one.
- The server accepts attacks on your own units. Set `friendlyFire: false` to refuse them.
- A unit already queued to die is treated as gone: it blocks no tile, can't be targeted, and
  isn't struck back at.
- Replacing a unit's health also heals it completely.
- A stun lasts until the end of the victim's next turn. Stunning your own unit on your turn
  costs it the rest of this turn and all of the next.
- An ability never reacts to anything it set off itself, however long the chain. Two Jade
  Monks hit each other once and stop. Bloodsworn Gambler's is the one exception: it reacts to the
  attacks it makes, so it can go on for as long as it is lucky.
- When several units are about to summon beside themselves, the original plans all their tiles
  together, uses the first unit's plan, and rolls again for the next. `spawning.ts` copies this.
- A Spell Watch summon can take the tile a summoning spell was aimed at. The spell then fails.
- A minion that finds its tile taken as it arrives is still buffed by what watches for summons,
  such as Lady Locke. The buff is an action like any other, though nothing is attached.
- Kinetic Surge goes by what was played this turn, not by what is on the board. It also buffs a minion that found its
  tile taken, which changes nothing, and buffs a minion twice if two Radiant Standards summoned it.
- Healing counts by health gained. A minion already below zero can be "healed" for nothing.
- A spell or choice limited to units of low Attack, or to units that aren't Battle Pets, checks that
  only when it is played. Inner Focus still readies a unit that Kindling buffs as the spell is cast.
- A unit that has just died is still covered by its own aura until it is cleaned up.
- Dispelling a wall removes it. It doesn't die.
- Turning into something else isn't dying. Mirage Master and the victim of Onyx Bear Seal can't
  be brought back.
- An ability gained or switched on after a turn has ended still acts at once, if it is one that acts at
  the end of a turn. Rook's Zeal does. Suntide Maiden's doesn't.
- A swap looks up where the units are as it happens only if one of them was not on the board when
  it was made. So two Freeblades that wake for the same copy of a minion both end up on one tile.
  Each unit there can then attack the tile, which in the original means attacking itself.
  A spell acts on such a tile once, on the unit that got there first.

## Keywords

- A Forcefield still absorbs the attack that dispels it. Damage is settled before anything
  reacts to the attack.
- Forcefields renew at the start of both players' turns.
- Of two copies of a keyword that is simply on or off, such as Forcefield, Ranged or Celerity, only one works.
  Grow and Backstab add up, and every copy of an ability that acts, such as a Dying Wish, does so.
- Moving twice in a row uses up one of a Celerity unit's attacks.
- A provoked unit may still attack its own side, if `friendlyFire` is on.
- A ranged unit held by both Provoke and Wind Stopper can attack either.
- Solpiercer's Zeal Ranged counts as Ranged for Wind Stopper, Crossbones, Bombard and Battle Pets, which ask
  for Ranged or anything built on it, but not for Arrow Whistler, whose aura asks for Ranged itself.
- Snow Chaser returns to hand when it dies, but doesn't count as a minion with Dying Wish.
- Sol and Blood Baronette don't count as Opening Gambit minions for other cards, such as Araki Headhunter.
  Every other minion with a second choice does.
- Bond acts every time the ability starts working, not only when the unit is played: summoned,
  or copied, it bonds again. It looks for another of your cards in play of the unit's own
  tribe, tiles included. Ghoulie belongs to every tribe wherever it is, even while its ability isn't
  working, and almost every tribe check in the game counts it.

## Sentinels, Build and Intensify

- A Sentinel passes on what it gained in hand to what it turns into, except changes to its cost.
  Even a gift of an aura, such as Aerial Rift's Airdrop, stays for good.
- A Sentinel waiting for spells also wakes for the second choice of a spell, but not of a minion,
  and Mizuchi, Skullprophet and Drake Dowager wake for any attack the enemy general makes.
- A building's abilities are its own: the card it becomes gets what the card gained in the hand, but nothing that the
  building gained on the board. It can't be dispelled out of being built.
- Architect-T2K5 draws for a building that Timekeeper finishes too.
- Intensify counts a minion each time one is put on the board in any way, even when something turns into it or its tile
  turns out to be taken. It counts a spell only when it is cast. What was played from a hand is not special.
- An Intensify minion acts every time its ability starts working, not only when it is played.
- The number an Intensify card shows starts again from 0 when a cancelled choice rebuilds the game. What the card does is
  counted afresh, and stays right.

## Buffs, auras and dispels

- What an aura grants can't be dispelled. Nor can what a minion in play gives your general:
  dispel the minion instead.
- Grove Lion, Sand Sister and the like help whoever controls them now. Steal one and its
  gift switches sides.
- Grandmaster Kraigon's growth stays on your general after he is gone.
- What a minion gives through an aura counts as given by the aura, however many steps away. So the
  extra draw Solarius gives your general can't be dispelled, and goes when Solarius leaves its side.
- Auroara looks at a minion's base Attack: what is printed, or what last replaced it. The original leaves out
  buffs that only add.
- A dispelled obelysk summons nothing more but still can't move or attack, whatever buffs it has.
- Doom stays through a dispel, and works its way down at the end of the doomed general's own turns. A second Doom does
  nothing while the first is at the same step.
- What Kensho Vortex gives a general can't be dispelled.
- A minion under Metamorphosis comes back without its buffs and damage, and is as tired as any new one.
- What a transformed minion turns back into is part of the card. It survives a dispel, a trip to hand
  and being put in an egg.
- Thumping Wave's Kin replacement doesn't stop a temporary transform's, or the other way round. The original
  limits them by their description, and only the transform's names a card. Thumping Wave's is applied like a
  buff, so an Egg made from the minion forgets it. A temporary transform's is part of the card.
- What Demonic Conversion gives a minion counts as gained, so a structure passes it on to what it becomes.
- Iceshatter Gauntlet looks for a stun after the attack has landed, so it kills a minion that
  Winterblade stuns in the same attack. That minion still strikes back: it wasn't stunned yet when
  the strikeback was decided.

## Copies, eggs and shared lists

- A copy is as hurt as the original, has its buffs, and lacks whatever it has lost. Bonuses from
  auras aren't copied, and a used Forcefield comes back.
- Life Coil's extra health is worked out again on every copy of the minion, from the copy's own health.
- Thunderclap's copy keeps what made the dead minion what it was, such as what hatches from an egg.
- Dagona gives back a fresh copy of the minion it landed on, to whoever owned it then. An egg still knows what hatches
  from it. A copy of Dagona gives one back too.
- Flawless Reflection's copies keep the owner and the tiredness of the minion they replace, but the damage of the one they copy.
- A dispelled egg never hatches. A stolen one hatches for the thief.
- An egg that returns to hand is timed afresh, by whose turn it is.
- Copies of one egg share a list, so what hatches from them carries extra, idle labels.
- Rizen's eggs share one list of labels with the ability that laid them, as copies of one egg do, so each
  hatchling is labelled as spawned from an egg once for every egg of that Rizen hatched so far. The ability
  keeps the list when a cancelled choice rebuilds the game, though the eggs already on the board don't.
- Rage Reactor's eggs share one list of labels for what hatches, as Rizen's do, also after Droplift takes it.
- Copies of one building share the data of the card they become, as copies of one egg do. Each adds a label to it, so later
  ones have more. Copies of Penumbraxx share what they turn back into, and copies of Simulacra Obelysk's building what it
  replicates, so later buildings carry the same ability several times. Only the first works.
- A copy that Unleash the Evil makes of a structure is still being built, into the same thing.
- Trinity Wing gives its Lessons once: the original takes them out of the ability's list. A copy of
  it starts with the whole list again, as the original copies an ability as it was first given.
- Copies of Rook, Grailmaster or Elkowl share one list of abilities still to come, separate from
  the unit they were copied from. Cancelling a choice gives each its own list again.
- Eternity Painter keeps adding to one list of how tired its models were. So every Panddo it ever
  makes is as tired as the first was, and all of them carry the whole list.
- Ironcliffe Monument remembers how tired each minion it turned was, and gives every later Guardian the whole list, so all
  of them are as tired as the first.

## Costs

- A cost reduction stays on a card that goes back to the deck.
- Manaforger's discount returns as soon as your turn ends, not when the next one starts.
- A second Flash Reincarnation wastes the first.
- Blood Taura ignores every other change to its cost.
- Kensho Vortex gains a discount from the very spell that steals it. That discount is gone when the card next gains or loses
  an ability, but the card still takes it back, with an action, when it leaves the hand.

## Aiming

- Star's Fury has to be aimed at a free tile, though it makes no difference which.
- Variax's Fiends have to be aimed at a free tile, though it makes no difference which.
- Sand Howler can still be chosen by minions' Opening Gambits, and by spells that hit an area.
- EMP dispels units only: no tile can be targeted. Lavaslasher can't fight a general, so with only
  a general beside it there is nothing to choose.
- Ephemeral Shroud can be aimed at an empty tile.
- Hollow Grovekeeper can destroy a Crestfallen even when its Zeal: Provoke isn't working.
- Chromatic Cold can be aimed at a tile card, such as a spent mana tile, as well as at a unit.
- Primal Ballast can be aimed at any general or tile card. It dispels them, and buffs only minions.
- Inner Focus refuses any Battle Pet, even one that Zukong has tamed.
- Kinetic Equilibrium has to be aimed at least one tile from the edge.
- Shadow Nova can be cast over units, and replaces creep that is already there, whoever owns it.
- Sunstrike always covers the whole row, wherever in it you aim. Wintertide can't be aimed at the top or bottom row.
- Twin Strike can be cast only while there are two enemy minions.

## Artifacts

- Artifacts lose one durability per hit, however hard, and none from a hit that is fully
  absorbed. An artifact that is idle because you wear two of the same kind wears out too.
- Arclyte Regalia absorbs again at the start of both players' turns. Fatigue ignores it.
- Horn of the Forsaken and Arclyte Regalia also work against your own minions.
- Eternal Heart also saves its wearer from the very blow that breaks it.
- Mindlathe takes any minion its wearer hurts, even one of the wearer's own, which then goes to the opponent for the turn.
- The Dredger settles which side an enemy lands on as it is hit, so Mindlathe taking it in the same blow doesn't matter.
- A mirage from Superior Mirage vanishes before an attack that a player chose. Other attacks, such as a Blast's, hit it.
- Droplift takes one of Reliquarian's relics with the strength it was forged with.
- A Vanar relic forged from a minion with no Attack still summons one Night Howler. The original takes a
  count of 0 for a missing one.
- The Vetruvian relic uses up a dead minion even when there is no tile left for it.

## Hands and decks

- The Riddle stops its holder from replacing cards just by being in hand.
- A Riddle thrown out of a hand leaves its curse for good.
- Joseki hands over the very cards it takes, not copies, with whatever was done to them in the deck.
  Taking each out of its deck is done in the caster's name, and its abilities keep working throughout.
- Scroll Bandit takes the very card from the enemy deck, not a copy.
- Two Nekomatas that die together can draw the same minion. It is drawn twice, and may change its place in the hand.
- Theobule leaves alone cards bound to the hand, such as Petal Flurry's swords, and doesn't use up your replace.
- The original doesn't notice that a deck has changed when Unfathomable Rite takes cards from it. Until something else changes that deck,
  its owner's events still reach the stolen cards, so they can act twice: a stolen minion strikes back twice. A new card for that
  owner counts as a change as soon as it is on its way.
- Two Radiant Standards that pick the same minion summon it once, but from then on it is taken to be in the deck, and its
  abilities don't work. A Battle Pet picked that way does as it is told, and never tires.
- Orbo and Monolithic Vision leave a Mythron in hand. Monolithic Vision then gives a card less.
- Evolutionary Apex takes minions from both hands in turn until each general's surroundings are full. A player
  with no room left still picks one more minion, which stays in hand, and each summon picks from its one tile twice.

## Minions that died

- A player's dead minions include those that died earlier in the same step. While a turn is
  ending, until the next one starts, the minions that died in it are listed twice.
- Zurael brings back what died in the opponent's last turn, deaths on your own turn excluded. The
  original shuffles the list and then uses the unshuffled one.
- Keeper of the Vale revives for whoever owned the minion last, and can pick one that is
  already back.
- Nether Summoning calls on both players' dead: this turn's and those since your own last turn. In an extra turn
  that is this turn's only, while Zurael still looks at the opponent's last turn, before both of yours.
- Corpse Combustion looks only at the Dying Wishes a minion was printed with, so one given by a spell
  doesn't count. It rolls for every tile first, then for which minion goes on each.
- Death Knell shuffles the dead Arcanysts it found and forgets the result, which uses up random
  numbers. It brings them back latest turn first, but those of one turn in the order they died.
- Two Unsevens that die together can pick the same minion. It arrives once.
- Unseven counts a minion in hand once for each kind of Dying Wish it has, so it is twice as likely to summon Malicious Wisp.
- Sirocco counts the Golems its owner played from a hand, by who played them, and asks whether each
  is a Golem as it is now.
- A Dying Wish that reaches units nearby leaves out the tile the unit died on, even once another
  unit stands there, such as the Wraithling Necrotic Sphere leaves in Azure Horn Shaman's place.

## Generals and who takes over

- Zir takes over before anyone can react to the general's death. The new general keeps its own
  stats and damage, the Bloodbound Spell and everything that acts on the player. Artifacts are lost.
- A card in play that changes the Bloodbound Spell outranks one played before or after that changes
  the general's own. Each time one starts or stops, the spell is made again from whoever is the
  general by then, so while Grandmaster Zir takes over, the old general's changes are asked of Zir.
- Spirit of Valknu's health is its general's printed health less its damage, with the general's health
  buffs then copied on top. Copies of the general's artifacts can't break and can be dispelled.
- Anyone made uncontrollable by Zendo acts once, at the start of its owner's turn. It counts each
  enemy next to a tile when choosing where to go, so a tile beside two enemies is twice as likely.
- Flash Reincarnation's damage comes from the spell. If another unit has taken over as general, it can come from that unit.

## MECHAZ0R

- Choosing a tile for MECHAZ0R can be cancelled, which takes the part back. It can't be declined.
- Progress towards MECHAZ0R belongs to the player: killing or dispelling the parts, or dispelling
  the general, changes nothing.
- Alter Rexx also answers a MECHAZ0R played from hand, so it never runs out.
- Z0r can find MECHAZ0R itself.

## Mythrons and their trials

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

## Units that nothing can hurt

- An invulnerable unit, the finished Gate to the Undervault, is left out of most searches for units: spells, choices, areas,
  attacks and buffs for your minions, as from Razorback, all miss it. It still takes up its tile, and auras still reach it. Fealty, Betrayal, Neurolink, SILVER,
  Animus Plate and a few others ask for units in a way that finds it. It lives on with 0 health, and a dispel removes itself.
- Teleports can be aimed at the tile an invulnerable unit stands on, and then nothing moves.
- Spells that look for a general on its tile miss it while Indominus protects it. Murasame doesn't look there, and reaches it.
  Most still send their damage or healing, at nobody. Circle of Life sends its damage a second time in place of the healing.
  Chromatic Cold and Primal Ballast can be aimed at anything invulnerable, for nothing.
- A Battle Pet that could walk past an invulnerable unit takes its tile for a free one. If it picks that tile, it stays where it is.

## Cancelled choices

- Cancelling a follow-up while a player has Shadow Creep gives their general a second,
  idle copy of the creep counter label.
- Rasha's Curse removes the artifact only once you have placed the Dervish, so cancelling
  tells you nothing. If there is no room for one, the artifact goes at once.
- Lucent Beam forgets what was healed earlier in the turn once a choice has been cancelled. The original keeps how
  much a heal did only in memory, and rebuilds itself without it.
- Excelsious counts healing from before it was created, such as before it was brought back, but only
  since a choice was last cancelled: the original forgets how much earlier heals did when it rebuilds itself.
- An extra turn given before a choice is cancelled is kept, though the card goes back to the hand. That is only so until
  the first extra turn of the game starts: before that, the original's saved game doesn't mention extra turns, so it
  has nothing to restore. No final card gives one.

## Random numbers

- Whisper of the Sands also plans all its Wind Dervishes together, but then uses every Obelysk's plan.
- Pandora and Khymera roll for what to summon once while planning and again when summoning.
- Kindred Hunter's Night Howler doesn't plan with other summons, not even another Kindred Hunter's.
- The Releaser picks a tile before it looks for a dead minion. It also picks when the original
  throws the game away: on a cancelled choice, on ending the turn during a choice, and when the
  game ends. Nothing is summoned then, but the random numbers are used up, and tiles of cards
  already thrown away count as free.
- Spriggin puts every free tile around a general in random order, then picks the three it uses from those at random.
- Windcliffe Alarmist picks its Windcliffe Protector twice, when the choice comes up and when it is made. Only the second counts.
- Permafrost can stun a general. A stunned minion with nobody to pass it on to still uses up a random number.
- Allomancer rolls twice, and only the second counts.
- Lodestar flips one coin more than it needs once it has everything.

## When the game ends

- Once the game is over, Battle Pets still plan their moves. The first with no enemy left to go to rolls a
  random number for a move to nowhere, and no pet acts after it.
- If the game ends as such a turn starts, the original still rolls for what the general would do.

## Single cards: Core

- Polarity swaps attack without auras for health with them. The original asks for
  both without auras, but its `getHP` ignores the request. The result can't be dispelled. Nor can
  the 5/5 from Mark of Solitude, but the ban on attacking generals can.
- Seeking Eye hurts an opponent who has no cards left to draw.
- Shadow Sister heals for random damage that finds nobody to hit. The original asks only that the
  target's owner isn't hers.
- Hank Hart's healing is worked out before he strikes, so it ignores the counterattack.
- Dancing Blades also hits your own minion if it stands in front.
- A Wind Dervish that leaves at the end of the turn doesn't die, so nothing that watches for
  deaths notices. Dispelling it doesn't keep it. Dunecaster does.
- Alcuin Loremaster copies the last spell anyone cast, Bloodbound Spells and the opponent's
  included. A copied spell costs what is printed on it.
- Storm Kage ignores damage that an artifact or another minion adds to a spell.
- The Scientist also draws for a spell's second choice, if that is one of your minions.
- Rook draws once for everything one action kills. So do two copies of it together.
- Moebius swaps the stats it has without auras, and heals completely first.
- Night Watcher stops your own Rush minions too, but not a stolen one being readied.
- Storm Sister Alkyone adds to each piece of damage a spell does, but not to what abilities add.
- Breath of the Unborn and Fountain of Youth don't count as healing where nothing was hurt.
- Avalanche hurts and stuns everyone on your half, you included. The middle column is nobody's half.

## Single cards: Shimzar to Coreshatter

- Echoing Shriek's Wraithlings stay. The original gives the spell a duration of two turns and never reads it.
- Obliterate still deals 0 damage to every enemy when you have no shadow creep.
- Thraex's and Furiosa's Blood Surge also reach a unit only queued to arrive, such as the wall Myriad's
  Blood Surge has just summoned. The buff starts working once the unit is on the board, after its
  Strikeback is given and before its own abilities. Twilight Fox can pick the enemy general.
- Celebrant's Mana Spring belongs to nobody, like the ones the game starts with.
- Consuming Rebirth loses the minion if something else is standing on its tile as the turn ends.
- Blood Baronette's doubling leaves out a stat that is 0, so the buff it gives has no Attack at all.
  Calculator does the same when the Battle Pets in your hand add up to 0 of something.
- Exhuming Sands ignore the minion whose play put them down. Only Sandswirl Reader can do that: its summon
  is held back while you choose, and reaches the sands its choice makes.
- A tile summoned where a unit died, as Oblivion Sickle's sands are, never replaces a tile of its own side,
  such as shadow creep. The original applies its rule for tiles summoned at random to this single tile too.
- Komodo Hunter's original picks up to eight free tiles around the enemy general at random, then two of
  those, so it draws more random numbers than it uses.
- Desolator's and Lavastorm Obelysk's damage has no source.
- Fortified Assault was meant to buff health too. The original never gives that buff.
- Blood Rage counts every blow this turn that did damage, strikebacks included, and blows still queued. The original
  forgets what a blow came to when a cancelled choice rebuilds it, and works it out again: one that a Forcefield took
  then counts, and an attack counts by its attacker's Attack now.
- Firestorm Mantra counts itself, and Bloodbound Spells. It doesn't count a spell's second choice, or a spell cast by a card.
- Spiral Counter can never answer the game's first turn.
- Reassemble makes the obelysk cost nothing while it is still on the board, then returns it to your hand
  with that cost.
- Progenitor's eggs go behind each minion, and nowhere if that is off the board.
- Homeostatic Rebuke and Betrayal don't use up an attack. A minion with Frenzy that hits itself hits its enemies around it as well.
- Abyssal Tormentors add to each other: with two of them, a tile of Shadow Creep does the bonus twice.
- Upper Hand does nothing at all when the opponent's hand is empty.
- Painful Pluck puts what is left over anywhere, but never on your own Shadow Creep.
- Meditate and Alcuin Fugitive count Bloodbound Spells as spells you cast.
- Chittering Tiller moves a general at the edge of the board to where it already is.

## Left out on purpose

- The server accepts a unit's attack on itself. The engine refuses it, and the comparison leaves it out of the original's
  legal moves (`packages/oracle/src/commands.js`). It is allowed only where two units share a tile.
