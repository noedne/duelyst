# Rules nothing can show

These follow the original's code, but breaking them changes nothing the comparison can see. Every card a deck
can hold is ported, so a rule stays here only if none of them shows it. Bugs planted in these rules
are marked `known` in `scripts/mutations`. When `npm run mutate` says that one no longer needs to be, or
you find a card that shows a rule, write a script for it and take it out.

## No card shows it

A new card could, such as one from the boss battles.

- Actions carried over to the next step (`GameState.unresolved`)
- Delivering an event a second time after something interrupts it
- Applying aura bonuses after all others, which needs a rebased minion
- Rush doing nothing if gained after the turn a unit arrived
- Godhammer's aura including the card it is on. That is always a general, which the aura leaves out
- Corpse Combustion and Nether Summoning skipping a minion that died and is back. No card here puts a dead one back on the board
- No Rebirth egg when something else is already on its way to that tile
- Rebirth and Dying Wish waiting until the unit has really left the board
- Absorbing damage after doubling it, and using up the absorption on a hit that a Forcefield
  already stopped. Both need a general with abilities no card here can give it
- One way of losing a dispute over tiles when several units summon beside themselves at once
  (the last line of `settle` in `spawning.ts`)
- Opening Gambits working on a minion created by another card's play. Nothing but a silent summon
  creates a minion that has one, and they stay quiet then
- A tile already queued for destruction being treated as gone, as units are
- Which action an ability answers, when it answers one of several at the end of a chain
- The order of deaths in one step, when an action that is carried out at once leads to some of them
- An ability that wears out skipping whatever it does when it starts or stops working
- Healing doing nothing to a unit that died in the meantime
- An ability that isn't working still running out of time, without taking effect
- Costs: an idle ability granting extra draws or replaces; whose turn's end renews a
  once-a-turn discount; a discounted Golem that is secretly another card; a second copy of
  Blood Taura's ability; its price being looked up again after a cancelled choice; events
  reaching the Bloodbound Spell's card; how far used or aged a stolen minion's gifts are;
  both players' hands being in the right order for one aura; Kujata sparing itself; Flash
  Reincarnation ignoring your opponent's cards; and the extra replace resisting a dispel
- A second copy of the ability that makes a Wind Dervish leave; and Dunecaster sparing other cards'
  abilities that happen to be the same as a Wind Dervish's
- Three checks that something hasn't taken the tile before a clone or a Star's Fury Dervish arrives
- Extra labels on hatched eggs after cancelling a choice, when some copies had already hatched
- A card played out of a deck or a hand that finds its tile taken; The Scientist's ability
  having no interest in spells that only aim at enemies, or that nobody chose to cast; and
  Araki Headhunter passing over a minion that was dispelled as it arrived
- An uncontrollable general whose planned attack becomes impossible before it lands; and what it has planned being dropped when a choice is cancelled
- Night Watcher sparing a general with Rush; Prophet of the White Palm ignoring spell damage that
  comes from something other than the spell; Darkspine Elemental leaving alone any tile of
  yours that isn't creep; which of Abyssal Juggernaut's bonuses goes first, and its count
  starting over if it stops working for a while; and Zurael passing over the dead who are
  already back
- A unit transformed for a while twice over turning back only once; and Dance of Dreams
  ignoring its own general's death
- Spirit of Valknu passing over the abilities that make its general what it is. No general has any
- Ghoulie counting as every tribe only while its ability works. It works everywhere a card can be
- Loreweaver's copy keeping what the spell gained in the deck. Nothing ported changes a spell there
- A spell that reaches the tile aimed at and a general acting once when they are the same. No card
  ported can aim one of these at a general
- Battle Pets called by Sol: waiting while something is held back, then being the only ones to act
  if their owner's turn starts first; and counting a Celerity that isn't working
- Arcane Devourer's cost of 1 holding against a cost aura that arrives after it the same turn
- Bur turning into another pet only once, if it survives a second hit before it has changed
- Crimson Coil passing over a general that has the Battle Pet ability. No card here makes one
- Battle Pets counting Zeal's Ranged as Ranged. No Battle Pet can have it
- Lavastorm Obelysk's damage having no source. Nothing ported asks where that damage came from
- A minion's base Attack, which Auroara asks for, counting auras that set it, or a new printed Attack. No aura
  here sets Attack, and only a general is given a new printed one
- The finished Gate to the Undervault refusing to be destroyed outright. Everything here that could destroy it misses it
  or tries to damage it, which it refuses first
- The copy Gibbet leaves in place of its victim keeping what made it a Gibbet. Nothing here turns a minion into one for a while
- Animus Plate, Golem Vanquisher, the Obelysks, Oakenheart, Zukong and Feralu leaving out your general. No general here has a tribe,
  not even Zir, or counts as every tribe
- Wind Sister Maia leaving out your general. No general here can have Infiltrate

How far a trial has come can only be seen when it ends. Its label says so in the original's words, which the
comparison runs without, so a label that says one count is taken for one that says another.

## It can't matter

Something else in the rules or in the card itself always gets there first.

- Nature's Confluence summoning twice on every tile after the first. The second always finds the tile taken
- Lightning Blitz buffing each minion before sending it off. The teleport waits in the queue either way
- Consuming Rebirth leaving the minion's return to its owner's general, not the caster's. It can be aimed only
  at your own minions, so they are the same
- Aphotic Drain healing only the general among the tiles it reaches. The minion it kills is gone
  before a heal could land
- Which of several cards changing the Bloodbound Spell wins, and one that isn't working being
  passed over. Only Sunbreaker changes it this way, and it is removed as soon as it stops
- Nightshroud healing and dealing damage when it counts no Arcanysts. It needs an Arcanyst to bond
  with, and counts that one
- Trinity Wing giving its Lessons only once. Nothing makes its ability start working a second time
- Rancour's Attack going with its ability if only the ability is removed. Dispel removes both
- Dreadnought sparing the egg it leaves itself. It has left the board by the time the egg comes
- Bound Tormentor's copy keeping what made the minion what it was. The minion hasn't arrived when
  the copy is made, so it has gained nothing yet, unless it gained it in a hand
- Exhuming Sands checking that their tile is free before the Iron Dervish is queued. A Dervish that finds
  it taken never arrives anyway. The check matters only if the unit there dies in between
- Chirpuka checking that the tile in front is free, for the same reason
- A search for a minion by cost leaving out the Mythrons only once it has settled on a cost, so that it can find nothing. Some other
  minion always costs as much, except at 0, where no search gets to
- Auras that reach only cards in hand, Bloodbound Spells or tiles leaving out generals, or having a radius of 0
- An artifact's aura leaving out your general. It is your general that wears it, and an aura leaves out what it is on
- Sunbond Pavise reaching 1 tile around your general. It asks for the same column, one row away at most
- Pandatentiary and Amaranthine Vow stopping at 8 minions. There are only 8 tiles around a general
- Marching Orders asking for minions beside your general. No other general can be yours
- Bone Swarm asking whether what it hits is a general. It is aimed at one
- Nethermeld checking that its minion is still there. Nothing happens between the two choices
- What Iris Barrier gives for a turn resisting a dispel. It goes only when what gave it does, and that can't be dispelled

## Not ported

- An heir giving up its own gifts to its general as it takes over. Zir has none.
- The original refusing an eleventh card in a turn when nothing has dealt damage.
