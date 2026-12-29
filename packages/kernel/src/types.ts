// Everything here is plain JSON data: a GameState can be saved, hashed, diffed or cloned.

export type PlayerIndex = 0 | 1;
export interface Position { x: number; y: number }

/** Numbers that changed between versions of the game. */
export interface Ruleset {
  board: { columns: number; rows: number };
  handSize: number;
  openingHand: number;
  mulligans: number;
  /** Whether a mulligan can draw another copy of a card it returns. If not, and too few others are left, the hand stays as it was. */
  mulliganCopies: boolean;
  drawPerTurn: number;
  /** Whether a card drawn with a full hand is burned. If not, it stays in the deck, and an empty deck then does no harm. */
  overdrawBurns: boolean;
  replacesPerTurn: number;
  startingMana: number;
  maxMana: number;
  fatigueDamage: number;
  /** Whether nothing can change or prevent the damage for drawing from an empty deck. */
  trueFatigue: boolean;
  maxArtifacts: number;
  /** Whether a random artifact to destroy can be one that broke in the same step and is about to go. */
  brokenArtifactsCount: boolean;
  /** Dead minions are listed latest turn first. Whether the latest of a turn comes first, too. */
  latestDeathFirst: boolean;
  /** Times a general can be damaged before an artifact breaks. */
  artifactDurability: number;
  manaTiles: Position[];
  /** The original server accepts attacks on your own units; only its client refuses. */
  friendlyFire: boolean;
  /** As in the original's challenges: decks aren't shuffled, the last card is drawn first, and drawing from an empty deck does no harm. */
  decksInOrder: boolean;
}

// ---- Card definitions ----

export interface UnitDefinition {
  kind?: 'unit';
  id: number;
  name: string;
  cost: number;
  atk: number;
  hp: number;
  speed: number;
  reach: number;
  general?: boolean;
  /** For generals: the Bloodbound Spell. */
  spell?: number;
  /** Tribe, such as Golem or Arcanyst, by the original's number. */
  race?: number;
  /** In the order they are applied, after the counterattack every unit has. */
  abilities?: ModifierSpec[];
  /** Only ever created by other cards, so it can't be brought back to life. */
  token?: boolean;
  /** A second choice made after the unit arrives, such as a targeted Opening Gambit. */
  followUp?: FollowUp;
  /** Its second choice isn't an Opening Gambit, as far as other cards can tell. */
  notOpeningGambit?: true;
}

/** What a spell or follow-up does, and where. */
export interface Casting {
  /** Tiles it can be aimed at. */
  targets: Targets;
  /** Tiles it affects, if not just the one it was aimed at. */
  area?: Area;
  /** Carried out on each affected tile in turn. Effects that happen once come last. */
  effects: Effect[];
}

export interface SpellDefinition extends Casting {
  kind: 'spell';
  id: number;
  name: string;
  cost: number;
  /** For the rare spell that does something without being cast. */
  abilities?: ModifierSpec[];
  followUp?: FollowUp;
  /** Acts on just the tile it is aimed at, and needs something there. Some minions can't be its target. */
  direct?: true;
}

export interface TileDefinition {
  kind: 'tile';
  id: number;
  name: string;
  abilities: ModifierSpec[];
}

/** Equipped by your general. Can be played anywhere. */
export interface ArtifactDefinition {
  kind: 'artifact';
  id: number;
  name: string;
  cost: number;
  /** What the general gets while wearing it. */
  gives: ModifierSpec[];
}

/**
 * A card as the original's card cache describes it. Cards picked at random come from that cache,
 * so its order decides which card a random number picks, and it says nothing about what is ported.
 */
export interface PoolEntry {
  id: number;
  kind: Card['kind'];
  faction: number;
  rarity: number;
  /** Printed. */
  cost: number;
  race?: number;
  token?: true;
  general?: true;
  mythron?: true;
  /** Can't be put in a deck. */
  hidden?: true;
  /** Not among those that random choices pick from. For Duelyst II, and the Rust kernel only. */
  neverRandom?: true;
}

/** Picks cards from the pool: those with all of these details. */
export type PoolFilter = { [Detail in keyof Omit<PoolEntry, 'id'>]?: Required<PoolEntry>[Detail] | false };

export type CardDefinition = UnitDefinition | SpellDefinition | TileDefinition | ArtifactDefinition;

export interface FollowUp extends Casting {
  /** The hidden spell the original plays to carry out the choice. */
  spell: number;
  /**
   * Offered only if enough MECHAZ0R parts have been played since the last one was built, or
   * if one of your minions has died, or if your deck has a copy of a card.
   */
  needs?: 'mechaz0r' | 'fallenMinion' | { inDeck: number } | /** You played a spell this turn. Only for Duelyst II, and the Rust kernel only. */ 'spell';
  /** How many times to ask. Once by default. */
  times?: number;
  /** Yet another choice, starting from the tile this one was aimed at. */
  then?: FollowUp;
  /** Starts from the card that offered the choice before it instead. For Duelyst II, and the Rust kernel only. */
  sameSource?: true;
}

/** A group of units. Generals are left out unless asked for. */
export interface UnitFilter {
  side: 'ally' | 'enemy' | 'any';
  generals?: boolean;
  only?: number[];
  except?: number[];
  maxAtk?: number;
  /** What it would cost to play now. */
  maxCost?: number;
  race?: number;
  /** Must have one of these abilities, working or not. */
  carrying?: ModifierType[];
  /** Must have this ability, and it must be working. */
  having?: ModifierType;
  /** Like `having`, but abilities built on it count too, as Zeal's Ranged counts as Ranged. */
  havingKind?: ModifierType;
  /** Must have lost some health, or none. */
  damaged?: boolean;
  /** Not a Battle Pet, even a tamed one. */
  notBattlePet?: true;
  /** On the opponent's half of the board, the middle column left out. */
  onEnemyHalf?: true;
  /** Not of this tribe. Only for Duelyst II, as is the next. */
  notRace?: number;
  /** A token, or one with this ability, working or not. */
  tokenOr?: ModifierType;
}

export type Targets =
  | 'anywhere'
  /** A tile whose 2x2 square, up and to the right, fits on the board. */
  | 'square'
  /** A tile with all eight neighbours on the board. */
  | 'middle'
  /** Any tile but those of the top and bottom rows. */
  | 'notTopOrBottom'
  /** Dark Bargain's: a free tile above or below your general, an enemy minion, or your general. Each once, for another card in hand. Only for Duelyst II, and only in the Rust kernel. */
  | 'bargain'
  /** Any tile, but only while there are two of these units. */
  | { ifTwo: UnitFilter }
  /** A tile with a unit or a tile card on it. */
  | { occupied: true }
  /** As for `near: 'general'`, the free tile in front of your general decides this: without one, nothing. */
  | (UnitFilter & { intoFrontOfGeneral: true })
  /** A unit, optionally next to the card making the choice or next to your general. */
  | (UnitFilter & {
    near?: 'source' | 'general';
    /** Only if there are two such units. */ pair?: true;
    /** Only those with the least Attack. */ weakest?: true;
    notSpentEggs?: true;
    /** Not next to either general. */ awayFromGenerals?: true;
    /** Only those standing on your tile of this kind. */ on?: number;
    /** Only while nobody stands on one of your tiles of this kind. */ ifTileFree?: number;
    /** Only those that attacked last turn. */ attackedLastTurn?: true;
    /** Only the one straight behind your general. */ behindGeneral?: true;
    /** Only those that can't attack any more this turn. */ spent?: true;
    /** Also where the choices before this one were aimed. Only for Duelyst II, as are the next. */ again?: true;
    /** Only while its own side has two such units. */ pairOfSide?: true;
    notSpentD2Eggs?: true;
    /** On the same side as the unit on the source's tile. */ sideOfSource?: true;
  })
  /** Any tile at all next to the source. */
  /** `notChosen`: not where an earlier choice of this card went. For Duelyst II, and the Rust kernel only. */
  | { anyTile: true; near: 'source'; notChosen?: true }
  /** A tile with no unit on it. */
  | {
    empty: true;
    /** `allies` is anywhere a minion could be summoned from hand. */
    near?: 'source' | 'general' | 'enemyGeneral' | 'allies';
    /** Steps from the source, or from your general, not counting diagonals as one. */
    within?: number;
    from?: 'general';
    /** Only your tiles of this kind. */
    on?: number;
    /** Only the tiles directly behind enemies, generals included. */
    behindEnemies?: true;
    /** Only once one of your minions has died. */
    ifFallen?: true;
    /** Only while there is still a unit on the source tile. */
    movesSource?: boolean;
  };

/** Only for Duelyst II, and only in the Rust kernel. */
export type RustArea =
  /** The whole column of the tile aimed at. */
  | 'column'
  /** Where the minions summoned this turn or last turn are, as long as there have been two turns. */
  | 'summonedLately';

export type Area =
  | {
    units: UnitFilter;
    square?: boolean;
    /** Only on the tile aimed at and the eight around it. For the Rust kernel only. */
    block?: true;
    /** Only on one side of the board, without the middle column. */
    half?: 'mine' | 'theirs';
    awayFromGenerals?: true;
    /** In the order of the tiles, not the order the units arrived in. */
    byTile?: true;
    /** Only next to your general. */
    aroundGeneral?: true;
    /** Only in the column of the tile aimed at. Only for Duelyst II. */
    column?: true;
    /** Only those with no unit of their own side next to them. */
    alone?: true;
  }
  /** The tile aimed at, then a general's, once if they are the same. */
  | { plus: 'ownGeneral' | 'enemyGeneral' }
  /** The tile and its eight neighbours. */
  | 'middle'
  /** The enemy's, then yours. */
  | 'bothGenerals'
  /** Your general, then your minions next to it. */
  | 'generalAndNeighbours'
  /** The four tiles diagonally next to your general, your left first and top before bottom. */
  | 'generalsDiagonals'
  /** The whole row of the tile aimed at, or that tile and the ones above and below. */
  | 'row' | 'threeInColumn'
  | RustArea
  | { randomEnemies: number }
  | 'square'
  | 'ownGeneral'
  | 'enemyGeneral'
  | 'inFrontOfGeneral'
  /** The free tile before each enemy, generals included. */
  | 'inFrontOfEnemies'
  /** The free tile behind each enemy, generals included. */
  | 'behindEnemies'
  | 'enemiesInGeneralsColumn'
  /** Every tile at the edge of the board. */
  | 'edges'
  /** The tiles to the right and left of your general. */
  | 'besideGeneral'
  /** Every tile of the middle column, top to bottom. */
  | 'middleColumn'
  | { randomAnywhere: number }
  | { randomNearGeneral: number }
  | { randomNearEnemyGeneral: number }
  /** Free tiles on the opponent's side, without the middle column. */
  | { randomOnTheirSide: number }
  /** Your tiles of one kind. */
  | { ownTiles: number }
  /** The tiles next to any tile of one kind, whoever owns it. */
  | { nextToTiles: number }
  | 'nowhere';

/** Limits an effect to some of the units it reaches. */
export interface When {
  side?: 'ally' | 'enemy';
  /** Not a general. */
  minion?: true;
  general?: true;
  race?: number;
  notRace?: number;
  carrying?: ModifierType;
  /** Has a Zeal ability, working or not. */
  zeal?: true;
}

/** Only for Duelyst II, and only in the Rust kernel. */
export type RustEffect =
  /** To the unit chosen first and to this one. */
  | { type: 'damageWithSource'; amount: number }
  /** Every minion in the row of your general, on either side. */
  | { type: 'killInGeneralsRow' }
  | { type: 'dispelAroundGeneral' }
  /** All your units that can grow do. */
  | { type: 'growNow' }
  /** An egg behind each of your minions that hatches into another. */
  | { type: 'eggsBehindAllies' }
  /** In place of your own. */
  | { type: 'copyEnemyHand' }
  /** Turns a unit into an egg, or hatches one and gives you mana for this turn. */
  | { type: 'eggOrHatch'; mana: number }
  /** A fresh copy takes its place. */
  | { type: 'renew' }
  | { type: 'toBehindGeneral' }
  /** From each of your minions to every enemy minion next to it. */
  | { type: 'alliesDamageNearby'; amount: number }
  | { type: 'equipOpponent'; card: number }
  /** A copy of this spell into your deck. */
  | { type: 'toDeck' }
  /** As much as this unit has health, to every minion. */
  | { type: 'damageMinionsByHealth' }
  /** Moves what is around the tile by a quarter turn, and damages all of it. */
  | { type: 'rotateAround'; damage: number }
  /** All enemies, one tile towards their own side. */
  | { type: 'pushEnemies' }
  | { type: 'endTurn' }
  /** Casts the one of these that the tile stands for, and `cost`. */
  | { type: 'bargain'; spells: [number, number, number]; cost: number }
  /** On the tiles above and below your general that are free. */
  | { type: 'summonAboveAndBelow'; card: number }
  | { type: 'destroyFirstInHand' }
  /** Takes it off the board. It comes back when the source dies, for the same player. */
  | { type: 'swallow' }
  /** Destroys it, and summons a fresh one for you. */
  | { type: 'comeBackAsMine'; with: ModifierSpec[] }
  /** Its abilities act as they do at the start and the end of a turn. */
  | { type: 'takeTurn' };
export type EffectOf<T extends Effect['type']> = Extract<Effect, { type: T }>;
export type Effect = { when?: When } & (
  | RustEffect
  | { type: 'damage'; amount: number }
  /** More if anything was healed this turn. */
  | { type: 'damageMoreIfHealed'; amount: number; healed: number }
  /** More damage while you have an Egg. */
  | { type: 'damageMoreWithEgg'; amount: number; withEgg: number }
  /** Heals whatever is yours, and hurts the rest. */
  | { type: 'healOrDamage'; amount: number }
  | { type: 'damageOwnGeneral'; amount: number }
  | { type: 'heal'; amount: number }
  | { type: 'healOwnGeneral'; amount: number }
  | { type: 'apply'; modifiers: ModifierSpec[] }
  | { type: 'applyToOwnGeneral'; modifiers: ModifierSpec[]; once?: true }
  /** Only from this card. */
  | { type: 'removeAbility'; ability: ModifierType; from: number }
  | { type: 'kill' }
  | { type: 'dispel' }
  | { type: 'takeControl' }
  /** Moves the unit on the source tile here. */
  | { type: 'teleportSource' }
  /** The unit on the source tile and this one strike each other, as if attacking. */
  | { type: 'fight' }
  /** Summons a copy of the unit on the source tile. */
  | { type: 'cloneSource' }
  /** The unit on the source tile turns into a copy of this one. */
  | { type: 'sourceBecomesCopy' }
  /** This unit turns into a different card, for the same player. */
  | {
    type: 'transform';
    card: number;
    /** Can act this turn only if the old unit still could. */
    justAsTired?: true;
    /** Its owner gets a copy of what it was. Only for Duelyst II. */
    keepsCopy?: true;
    /** Duelyst II says so twice for one that ends. Only the first works. */
    tiredTwice?: true;
    /** Turns back after this many turn ends. */
    turns?: number;
    with?: ModifierSpec[];
  }
  /** Takes it off the board. It doesn't die. */
  | { type: 'remove' }
  /** Turns a unit into an egg that hatches into it, or hatches an egg at once. */
  | { type: 'egg' }
  /** Destroys it, to come back with a bonus as the turn ends. */
  | { type: 'consume'; buff: ModifierSpec }
  /** Destroys it and heals its general by its health. */
  | { type: 'martyr' }
  /** Destroys it and hurts the enemy general by its Attack. */
  | { type: 'sacrificeForAttack' }
  /** Damage for this tile and each of your tiles of this kind elsewhere. */
  | { type: 'damagePerTile'; tile: number }
  /** A bonus for each of your units in this tribe. */
  | { type: 'buffPerTribe'; race: number; atk: number; maxHP: number }
  /** This much Attack and health each time anything was damaged this turn. */
  | { type: 'buffPerDamage'; atk: number; maxHP: number }
  /** Damage to an enemy, or healing for an ally, for each spell you cast this turn, this one included. */
  | { type: 'strikePerSpell'; amount: number }
  /** Each player in turn summons a random minion from their hand near their general, until neither can. */
  | { type: 'summonHands' }
  /** The minions around it turn into copies of it. */
  | { type: 'spreadLikeness' }
  /** Each tile gets the next of these. */
  | { type: 'summonNext'; cards: number[] }
  /** Your minions on your tiles of this kind Grow at once. Then there is one under each of your minions. */
  | { type: 'growAll'; tile: number }
  /** Copies of it nearby, for you, that vanish when attacked. */
  | { type: 'mirages'; count: number }
  | { type: 'stealArtifact' }
  /** Heals it by this much for each of your minions. */
  | { type: 'healPerMinion'; amount: number }
  /** If you have one of these in play. */
  | { type: 'drawIfInPlay'; card: number; count?: number }
  | { type: 'ready' }
  /** You take the next turn as well. Two in one turn give no more than one. */
  | { type: 'extraTurn' }
  /** Makes a Battle Pet act now, or readies anything else. */
  | { type: 'callPet' }
  /** Adds its Attack and current Health again. */
  | { type: 'doubleStats' }
  | { type: 'hatch' }
  | { type: 'healFully' }
  /** `unlessNone`: with no cards in the opponent's hand, nothing at all. */
  | { type: 'damageByHand'; unlessNone?: true }
  | { type: 'addHealthToAttack' }
  | { type: 'swapStats' }
  | { type: 'buffPerArtifact'; atk: number }
  | { type: 'toFrontOfGeneral' }
  /** For each neighbour of one side, as seen by the caster. */
  | { type: 'around'; side: 'ally' | 'enemy'; generals?: true; effects: Effect[] }
  /** Silently summons random minions that died this turn or last turn, beside your general. */
  | { type: 'reviveRecent'; count: number; /** Not last turn. Only for Duelyst II. */ thisTurn?: true }
  | { type: 'swapWithSource' }
  /** Anywhere, or only to a tile next to it that isn't a diagonal step away. */
  | { type: 'teleportRandomly'; oneStep?: true }
  | { type: 'teleportOwnGeneral' }
  /** Summons one of your dead minions at random. Tokens don't count. */
  | { type: 'revive' }
  | { type: 'applyToSource'; modifiers: ModifierSpec[] }
  /** A neutral card belongs to nobody, as the mana springs the game starts with do. */
  | { type: 'summon'; card: number; silent?: boolean; with?: ModifierSpec[]; neutral?: true }
  /** Destroys the unit here and summons as many of these around it as it had Attack. */
  | { type: 'breakInto'; card: number }
  | { type: 'buffThisTurnsSummons'; modifiers: ModifierSpec[] }
  /** From the enemy general. `ifCrowded`: only if no minion could be summoned next to it. */
  | { type: 'removeRandomArtifact'; ifCrowded?: true }
  | { type: 'removeArtifacts' }
  /** `with` goes onto the card in hand, as Reassemble's lower cost does. */
  | { type: 'returnToHand'; with?: ModifierSpec[] }
  /** Silently summons a random minion out of the opponent's deck. */
  | { type: 'summonFromEnemyDeck' }
  // These happen once, however many tiles are affected.
  | { type: 'draw'; who: 'me' | 'both' | 'opponentThenMe' }
  /** The enemy general, then yours. */
  | { type: 'damageGenerals'; amount: number }
  | { type: 'drawUntilFull' }
  /** Your minions of one kind that don't have this already. */
  | { type: 'applyToAllOf'; card: number; modifier: ModifierSpec }
  | { type: 'drawPerMinion' }
  /** Random cards of one kind from your deck. */
  | { type: 'drawKind'; kind: Card['kind']; count: number; race?: number }
  | { type: 'giveOpponent'; card: number }
  | { type: 'randomCard'; from: number[]; with?: ModifierSpec[] }
  | { type: 'randomFromPool'; summonFrom: PoolFilter[]; count?: number; with?: ModifierSpec[] }
  /** Replaces your hand with this many random cards, fewer by those that can't leave it. */
  | { type: 'newHand'; summonFrom: PoolFilter[]; count: number; with: ModifierSpec[] }
  /** Silently equips random artifacts, no two the same. */
  | { type: 'equipRandom'; summonFrom: PoolFilter[]; count: number }
  /** A random one of these, just as tired. `sameCost`: that costs what it costs now, and isn't the same or a Mythron. */
  | { type: 'transformRandomly'; summonFrom: PoolFilter[]; except?: number; sameCost?: true }
  /** Destroys the source, and silently summons a random one of these that costs one more. */
  | { type: 'rebirth'; summonFrom: PoolFilter[] }
  /** An egg on each tile, the first with a random one of the first of these, and so on. */
  | { type: 'eggsHolding'; summonFrom: PoolFilter[] }
  /** One beside each of your units of these kinds. */
  | { type: 'summonBesideEach'; card: number; beside: number[] }
  /** Your minions with a Dying Wish that died this turn or in the opponent's last, on random tiles. */
  | { type: 'reviveDyingWishes' }
  /** Your Battle Pets act at once. Other units of that race are readied. */
  | { type: 'callAllPets' }
  /** Minions held with this ability, or with any ability of this kind. */
  | { type: 'applyToHand'; carrying: ModifierType | 'dyingWish'; alsoDeck?: true; modifiers: ModifierSpec[] }
  /** Destroys your shadow creep, and deals a damage for each one. */
  | { type: 'damageByOwnCreep'; creep: number }
  /** On every tile, the same card at random, picked at the first. */
  | { type: 'summonSameFromPool'; summonFrom: PoolFilter[] }
  /** Destroys it, to come back on a random tile as the turn ends. */
  | { type: 'echo' }
  /** A random card from each deck goes to the other player's hand, the opponent's first. */
  | { type: 'swapDeckCards' }
  /** Lets a wall move. */
  | { type: 'freeWall' }
  /** To a random free tile on the half its owner doesn't start on. */
  | { type: 'teleportToOtherHalf' }
  /** A copy beside it, on a random free tile. */
  | { type: 'cloneNearby' }
  /** Hurts it, and its friends next to it less. */
  | { type: 'damageAndSplash'; amount: number; splash: number }
  /** Destroys it, and hurts enemies next to it, generals too. */
  | { type: 'detonate'; amount: number }
  /** Each of the friends standing next to it attacks it. */
  | { type: 'betray' }
  /** It attacks itself. */
  | { type: 'attackItself' }
  /** One for each of your minions next to your general. */
  | { type: 'drawPerMinionNearGeneral' }
  /**
   * Kills the unit and equips a relic with its Attack: `relics` by the unit's faction, or `plain` for any other.
   * `ability` is what a relic does. Its strength is the unit's Attack: how much, how many, or how big a buff.
   */
  | { type: 'forge'; relics: Record<number, { card: number; ability: ModifierSpec; strength: 'amount' | 'count' | 'buff' }>; plain: number }
  /** Turns into this card, or if it is one already, dies and refills your hand. */
  | { type: 'bamboozle'; card: number }
  | { type: 'swapWithGeneral' }
  /** A fresh copy goes to your hand. */
  | { type: 'copyToHand'; /** For Duelyst II, and the Rust kernel only. */ with?: ModifierSpec[] }
  /** Its health becomes its Attack. */
  | { type: 'healthBecomesAttack' }
  /** Its general's player loses this many mana crystals. */
  | { type: 'removeManaCrystals'; count: number }
  /** Your general's Attack is added to its own. */
  | { type: 'addGeneralsAttack' }
  /** Whatever it has over its base stats, or under them, counts double. */
  | { type: 'doubleBuffs' }
  /** Destroys your minions for one with all their stats and keywords. */
  | { type: 'mergeMinions'; card: number }
  /** Your general gets your minions' keywords until the turn ends. */
  | { type: 'shareKeywordsWithGeneral' }
  /** Every minion in your hand, then in your deck, becomes this card. */
  | { type: 'replaceMinionsHeld'; card: number; with: ModifierSpec[] }
  /** Damage or healing, this much for each time you have cast this spell, this time included. */
  | { type: 'intensify'; as: 'damage' | 'heal'; amount: number }
  /** Your minions get this much more health for each time you have cast this spell. */
  | { type: 'intensifyHealth'; health: number }
  /** For each time you have cast this spell, this many beside your general. */
  | { type: 'intensifySummon'; card: number; count: number }
  /** For each time you have cast this spell, one of these under an enemy minion, or anywhere if there are no more. */
  | { type: 'intensifyCreep'; card: number }
  /** For each time you have cast this spell, a random enemy minion that isn't on your half goes there. */
  | { type: 'intensifyLure' }
  // ---- Coreshatter: the rest. What happens once is said so in spells.ts. ----
  /** Summons a copy of this card out of your deck. */
  | { type: 'summonFromDeck'; card: number }
  /** This many fresh copies of it into your deck. */
  | { type: 'copiesToDeck'; count: number }
  /** This many copies of your last spell into your deck, other than this one. */
  /** Not this card, or with `orThis` only not this very copy of it, as in Duelyst II. That is for the Rust kernel only. */
  | { type: 'copyLastSpell'; count: number; orThis?: true }
  /** The first card in your deck like it. */
  | { type: 'drawAnother' }
  /** Out of your deck, one of each of these cards there are, on random tiles. */
  | { type: 'summonEach'; cards: number[] }
  /** A copy with all its buffs goes to its owner's hand. */
  | { type: 'cloneToHand' }
  /** If you have this many of this tile. */
  | { type: 'drawIfTiles'; tile: number; atLeast: number; count: number }
  /** All its health but one. */
  | { type: 'damageAllButOne' }
  /** Cards from the opponent's deck, for every free place in your hand. */
  | { type: 'stealDeck' }
  /** Damage for each of your tiles of this kind, which heals your general as much. */
  | { type: 'drain'; tile: number }
  /** A copy of a random minion from the opponent's deck, which loses it. */
  | { type: 'stealMinion'; buff: ModifierSpec }
  /** A fresh copy of the last minion a player summoned from their hand. */
  | { type: 'repeatMinion'; whose: 'mine' | 'theirs'; with?: ModifierSpec[]; asEgg?: true }
  /** It goes to the opponent, and enemies next to it with less Attack come to you. */
  | { type: 'exchange' }
  /** Equips a copy of a random artifact you have lost. */
  | { type: 'remakeArtifact' }
  | { type: 'putInHand'; card: number }
  /** Your dead minions printed with this ability, beside your general. */
  | { type: 'reviveWith'; ability: ModifierType; count: number }
  /** Each stunned enemy minion passes the stun on to a friend next to it. */
  | { type: 'spreadStun' }
);

// ---- Modifiers: abilities, buffs and ongoing effects ----

/** Names match the original engine's, so states can be compared directly. */
export type ModifierType =
  | 'Modifier'
  // Shimzar minions.
  | 'ModifierEndTurnWatchSwapAllegiance' | 'ModifierKillWatchSpawnEntity' | 'ModifierKillWatchSpawnEnemyEntity' | 'ModifierEndTurnWatchRefreshArtifacts'
  | 'ModifierDealDamageWatchHatchEggs' | 'ModifierEndEveryTurnWatchDamageOwner'
  | 'ModifierOpeningGambitDrawCard' | 'ModifierEndTurnWatchApplyModifiersRandomly' | 'ModifierBandingChangeCardDraw'
  | 'ModifierMyTeamMoveWatchAnyReasonBuffTarget' | 'ModifierTakeDamageWatchDamageAllEnemies'
  | 'ModifierOpeningGambitApplyModifiersToGeneral' | 'ModifierDyingWishDispelNearestEnemy'
  | 'ModifierTakeDamageWatchSpawnEntity' | 'ModifierTakeDamageWatchDestroy' | 'ModifierPantheran'
  | 'ModifierOpeningGambitDamageEnemiesNearShadowCreep' | 'ModifierTakeDamageWatchSpawnShadowCreep'
  | 'ModifierDyingWishSpawnTileAnywhere' | 'ModifierGrowOnBothTurns' | 'ModifierSummonWatchDreadnaught'
  | 'ModifierAnySummonWatchFromActionBarApplyModifiersToSelf' | 'ModifierAnyDrawCardWatchBuffSelf'
  | 'ModifierSnowRippler' | 'ModifierSurviveDamageWatchBur' | 'ModifierMyAttackOrAttackedWatchSpawnMinionNearby'
  | 'ModifierFriendlyDeathWatchForBattlePetDrawCard' | 'ModifierDealDamageWatchKillNeutralTarget'
  | 'ModifierTamedBattlePet' | 'ModifierOpeningGambitBuffSelfByBattlePetsHandStats' | 'ModifierInquisitorKron'
  | 'PlayerModifierBattlePetManager'
  | 'PlayerModifierManaModifier'
  // Changing what cards cost, and other abilities that act on a player.
  | 'PlayerModifierManaModifierOncePerTurn' | 'PlayerModifierManaModifierSingleUse'
  | 'PlayerModifierFlashReincarnation' | 'PlayerModifierReplaceCardModifier'
  | 'ModifierManaCostChange' | 'ModifierCostEqualGeneralHealth'
  | 'ModifierBuffSelfOnReplace' | 'ModifierCostChangeIfMyGeneralDamagedLastTurn'
  | 'ModifierCardControlledPlayerModifiers' | 'ModifierReduceCostOfMinionsAndDamageThem'
  | 'ModifierOpeningGambitApplyModifiersToHand' | 'ModifierOpeningGambitApplyPlayerModifiers' | 'ModifierOpeningGambitDrawRandomBattlePet'
  | 'ModifierGrowPermanent'
  | 'ModifierStrikeback'
  // Duelyst II's
  | 'ModifierTakeDamageWatchDrawSpell' | 'ModifierDyingWishHealOrDealDamage' | 'ModifierDyingWishTeleportGeneral' | 'ModifierD2Rebirth'
  | 'ModifierD2Egg' | 'ModifierImmuneToAttackIfNotDamaged' | 'ModifierImmuneToSpells' | 'ModifierPreventAllHealing'
  | 'modifierRedirectDamageInfront' | 'ModifierOpeningGambitBuffBySpendingMana' | 'ModifierOpeningGambitReplenishManaTiles'
  | 'ModifierAdjustManaCostByMinionsOnBoard' | 'ModifierTakeDamageWatchCloneSelf' | 'PlayerModifierStartTurnGainBonusMana'
  | 'ModifierCollectableBonusMana'
  | 'ModifierDyingWishSpawnEntity'
  | 'ModifierTakeDamageWatchRandomTeleport'
  | 'ModifierDoubleDamageToMinions'
  | 'ModifierDispelOnAttack'
  | 'ModifierSilence'
  | 'ModifierSentinelSetup'
  | 'ModifierSentinelOpponentSummonDamageIt' | 'ModifierSentinelOpponentSummonCopyIt' | 'ModifierSentinelOpponentSummonSwapPlaces'
  | 'ModifierSentinelOpponentGeneralAttack' | 'ModifierSentinelOpponentSpellCast'
  // First Watch.
  | 'ModifierEnemySpellWatchBuffSelf' | 'ModifierEnemySpellWatchCopySpell' | 'ModifierEnemySpellWatchPutCardInHand'
  | 'ModifierMyAttackWatchSpawnMinionNearby'
  // Keywords. See keywords.ts for what players call them.
  | 'ModifierProvoke' | 'ModifierProvoked'
  | 'ModifierFlying'
  | 'ModifierRanged'
  | 'ModifierAirdrop'
  | 'ModifierFirstBlood'
  | 'ModifierTranscendance'
  | 'ModifierForcefield' | 'ModifierForcefieldAbsorb'
  | 'ModifierFrenzy'
  | 'ModifierBlastAttack'
  | 'ModifierBackstab'
  // Used by spells and what they summon.
  | 'ModifierStunned' | 'ModifierStunnedVanar'
  | 'ModifierCantMove'
  | 'ModifierImmuneToDamage'
  | 'ModifierWraithlingFury'
  | 'ModifierCannotBeReplaced'
  | 'ModifierEgg' | 'ModifierRebirth' | 'ModifierSpawnedFromEgg'
  | 'ModifierBandingProvoke' | 'ModifierBandedProvoke' | 'ModifierBandingRanged' | 'ModifierBandedRanged'
  | 'ModifierMyGeneralAttackWatchSpawnEntity' | 'ModifierStartTurnWatchDamageEnemiesInRow' | 'ModifierEndTurnWatchGainTempBuff'
  | 'ModifierSpellWatchDamageAllMinions' | 'ModifierOpeningGambitStealEnemyGeneralHealth' | 'ModifierDyingWishPutCardInHand'
  | 'ModifierStartTurnWatchDestroySelfAndEnemies' | 'ModifierMyAttackWatchBonusManaCrystal' | 'ModifierOpponentSummonWatchSummonEgg'
  | 'ModifierOpponentSummonWatchDamageBuffMinionInHand' | 'ModifierImmuneToAttacksByMinions'
  | 'ModifierSummonWatchIfLowAttackSummonedBuffSelf' | 'ModifierOpeningGambitAlabasterTitan' | 'ModifierEndTurnWatchTransformNearbyEnemies'
  | 'ModifierBackstabWatchStealSpellFromDeck' | 'ModifierDyingWishDrawWishCard' | 'ModifierOpponentDrawCardWatchGainKeyword'
  | 'ModifierDyingWishDrawMinionsWithDyingWish' | 'ModifierWildTahr' | 'ModifierCannotCastSpellsByCost'
  | 'ModifierOpeningGambitPutCardInHand' | 'ModifierOpeningGambitReplaceHand' | 'ModifierDealDamageWatchDamageJoinedEnemies'
  | 'ModifierOpeningGambitSpawnPartyAnimals' | 'ModifierSprigginDiesBuffSelf' | 'ModifierDealDamageWatchIfMinionHealMyGeneral'
  | 'ModifierSituationalBuffSelfIfSpriggin'
  | 'ModifierMirage' | 'PlayerModifierSummonWatchIfFlyingDrawFlyingMinion' | 'ModifierDoomed3' | 'ModifierDoomed2' | 'ModifierDoomed'
  | 'ModifierDealDamageWatchControlEnemyMinionUntilEOT' | 'ModifierDealDamageWatchTeleportEnemyToYourSide' | 'ModifierEternalHeart'
  | 'ModifierCustomSpawnOnOtherUnit' | 'ModifierOpeningGambitDagona' | 'ModifierDyingWishDagona'
  | 'ModifierHallowedGround' | 'ModifierHallowedGroundBuff' | 'ModifierPrimalTile' | 'ModifierPrimalProtection'
  | 'ModifierMyMoveWatchAnyReasonDamageNearbyEnemyMinions' | 'ModifierKillWatchBounceEnemyToActionBar' | 'ModifierOpeningGambitSpawnEnemyMinionNearOpponent'
  | 'ModifierShadowScar' | 'ModifierInkhornGaze'
  | 'ModifierStackingShadows' | 'ModifierStackingShadowsDebuff' | 'ModifierSandPortal'
  | 'ModifierCounterShadowCreep' | 'ModifierCounterShadowCreepDescriptionProgressDescription'
  | 'PlayerModifierCardDrawModifier'
  | 'PlayerModifierSummonWatchApplyModifiers'
  // Found on artifacts.
  | 'ModifierAbsorbDamage'
  | 'ModifierDealDamageWatchModifyTarget' | 'ModifierDealDamageWatchSpawnEntity'
  | 'ModifierDeathWatchBuffSelf' | 'ModifierMyMinionOrGeneralDamagedWatchBuffSelf'
  | 'ModifierSpellWatchDamageGeneral'
  | 'ModifierKillWatchHealSelf'
  | 'ModifierEndTurnWatchDamageNearbyEnemy'
  // Opening Gambits.
  | 'ModifierOpeningGambitApplyModifiers' | 'ModifierOpeningGambitApplyModifiersRandomly'
  | 'ModifierOpeningGambitBuffSelfByOpponentHandCount' | 'ModifierOpeningGambitDamageBothGenerals'
  | 'ModifierOpeningGambitDamageEverything' | 'ModifierOpeningGambitDamageInFront'
  | 'ModifierOpeningGambitDamageInFrontRow' | 'ModifierOpeningGambitDamageMyGeneral'
  | 'ModifierOpeningGambitDamageNearby' | 'ModifierOpeningGambitDamageNearbyForAttack'
  | 'ModifierOpeningGambitDamageNearbyMinions' | 'ModifierOpeningGambitDispel'
  | 'ModifierOpeningGambitDrawCardBothPlayers' | 'ModifierOpeningGambitHealBothGenerals'
  | 'ModifierOpeningGambitHealMyGeneral' | 'ModifierOpeningGambitSacrificeNearbyBuffSelf'
  | 'ModifierOpeningGambitSpawnEntity' | 'ModifierOpeningGambitSpawnEntityInEachCorner'
  | 'OpeningGambitTeleportAllNearby'
  // Dying Wishes.
  | 'ModifierDyingWishApplyModifiers' | 'ModifierDyingWishDamageEnemyGeneralHealGeneral'
  | 'ModifierDyingWishDispelAllEnemies' | 'ModifierDyingWishDrawCard' | 'ModifierDyingWishDrawRandomBattlePet'
  | 'ModifierDyingWishReSpawnEntityAnywhere' | 'ModifierDyingWishSpawnEntityAnywhere'
  | 'ModifierDyingWishSpawnEntityInCorner' | 'ModifierDyingWishSpawnEntityNearbyGeneral'
  // Attacking and moving.
  | 'ModifierMyAttackWatchBuffSelf' | 'ModifierMyMinionAttackWatchHealGeneral'
  | 'ModifierMyAttackOrAttackedWatchDrawCard' | 'ModifierMyMoveWatchApplyModifiers'
  | 'ModifierMyMoveWatchDrawCard' | 'ModifierMyMoveWatchSpawnEntity'
  // Dealing and taking damage.
  | 'ModifierDamageGeneralOnAttack' | 'ModifierDealDamageWatchDrawCard'
  | 'ModifierDealDamageWatchHealMyGeneral' | 'ModifierDealDamageWatchHealorDamageGeneral'
  | 'ModifierDealDamageWatchKillTarget' | 'ModifierDealDamageWatchTeleportToMe' | 'ModifierEnvyBaer'
  | 'ModifierDoubleDamageToGenerals' | 'ModifierHealSelfWhenDealingDamage'
  | 'ModifierEnemyTakeDamageWatchHealMyGeneral'
  | 'ModifierTakeDamageWatchDamageEnemy' | 'ModifierTakeDamageWatchDamageEnemyGeneralForSame'
  | 'ModifierTakeDamageWatchDamageNearbyEnemiesForSame' | 'ModifierTakeDamageWatchDispel'
  | 'ModifierTakeDamageWatchPutCardInHand' | 'ModifierTakeDamageWatchSpawnRandomToken' | 'ModifierTakeDamageWatchSpawnRandomBattlePet'
  | 'ModifierSurviveDamageWatchReturnToHand'
  | 'ModifierMyGeneralDamagedWatchBuffSelf' | 'ModifierMyGeneralDamagedWatchBuffSelfAndDrawACard'
  | 'ModifierMyGeneralDamagedWatchDamageNearby' | 'ModifierMyGeneralDamagedWatchHealSelf'
  | 'ModifierImmuneToAttacks' | 'ModifierImmuneToDamageByGeneral'
  | 'ModifierImmuneToDamageFromMinionsAndGenerals'
  // Reacting to what players do.
  | 'ModifierDeathWatchDamageEnemyGeneral' | 'ModifierDeathWatchSpawnEntity'
  | 'ModifierHealWatchBuffGeneral' | 'ModifierHealWatchBuffSelf'
  | 'ModifierHealWatchDamageNearbyEnemies' | 'ModifierHealWatchPutCardInHand'
  | 'ModifierOpponentDrawCardWatchBuffSelf' | 'ModifierOpponentDrawCardWatchDamageEnemyGeneral'
  | 'ModifierOpponentSummonWatchBuffSelf' | 'ModifierOpponentSummonWatchDamageEnemyGeneral'
  | 'ModifierReplaceWatchBuffSelf' | 'ModifierReplaceWatchDamageEnemy'
  | 'ModifierSpellWatchApplyModifiers' | 'ModifierSpellWatchBloodLeech'
  | 'ModifierSpellWatchBuffAlliesByRace' | 'ModifierSpellWatchSpawnEntity'
  | 'ModifierSummonWatchBuffSelf' | 'ModifierSummonWatchByEntityBuffSelf'
  | 'ModifierSummonWatchByRaceBuffSelf' | 'ModifierSummonWatchByRaceDamageEnemyMinion'
  | 'ModifierSummonWatchFromActionBarSpawnEntity' | 'ModifierSummonWatchNearbyApplyModifiers'
  // MECHAZ0R, and the obelysks and their Dervishes.
  | 'ModifierOpeningGambitApplyMechazorPlayerModifiers' | 'PlayerModifierMechazorBuildProgress'
  | 'PlayerModifierMechazorSummoned' | 'ModifierCounterMechazorBuildProgress'
  | 'ModifierCounterMechazorBuildProgressDescription' | 'ModifierMechazorWatchPutMechazorInHand'
  | 'ModifierWall' | 'ModifierStunWhenAttacked'
  | 'ModifierPortal' | 'ModifierStartTurnWatchSummonDervish' | 'ModifierEphemeral'
  // Bloodborn and Ancient Bonds.
  | 'ModifierToggleStructure' | 'ModifierDoubleHealthStat' | 'PlayerModifierEndTurnRespawnEntityAnywhere'
  | 'ModifierOnSpawnCopyMyGeneral' | 'ModifierDoubleAttackStat'
  // Blood Surge: after its owner casts their Bloodbound Spell.
  | 'ModifierSynergizeHealMyGeneral' | 'ModifierSynergizeTeleportRandomEnemy' | 'ModifierSynergizeDamageEnemyGeneral'
  | 'ModifierSynergizeApplyModifiersToGeneral' | 'ModifierSynergizeApplyModifiersToWraithlings' | 'ModifierSynergizeApplyModifiers'
  | 'ModifierSynergizeSpawnVanarToken' | 'ModifierSynergizeDamageEnemy'
  // Artifacts, decks and hands.
  | 'ModifierOpeningGambitDrawArtifactFromDeck' | 'ModifierOpeningGambitRefreshArtifacts'
  | 'ModifierOpeningGambitRemoveRandomArtifact' | 'ModifierOpeningGambitRetrieveMostRecentSpell'
  | 'ModifierOpeningGambitRetrieveRandomSpell' | 'ModifierOpeningGambitMindwarp'
  | 'ModifierOpeningGambitPutCardInOpponentHand' | 'ModifierOpeningGambitSpawnCopiesOfEntityAnywhere'
  | 'ModifierOpeningGambitSpawnCopiesOfEntityNearby' | 'ModifierSummonSelfOnReplace'
  | 'ModifierDyingWishEquipArtifactFromDeck' | 'ModifierDyingWishSpawnUnitFromOpponentsDeck'
  | 'PlayerModifierCannotReplace' | 'ModifierDyingWishPutCardInHandClean' | 'ModifierUnseven' | 'ModifierSpellDamageWatchPutCardInHand'
  | 'ModifierSpellWatchScientist' | 'ModifierSummonWatchFromActionBarByOpeningGambitBuffSelf'
  // Each turn.
  | 'ModifierEndTurnWatchApplyModifiers' | 'ModifierEndTurnWatchDamageAllMinions'
  | 'ModifierEndTurnWatchHealNearby' | 'ModifierEndTurnWatchSpawnEgg'
  | 'ModifierEndTurnWatchSpawnRandomEntity' | 'ModifierEndTurnWatchSpawnTile'
  | 'ModifierGrow' | 'ModifierStartTurnWatchBounceToActionBar'
  | 'ModifierStartTurnWatchDamageEnemyGeneralBuffSelf' | 'ModifierStartTurnWatchDamageMyGeneral'
  | 'ModifierStartTurnWatchDamageRandom'
  // Depending on where the unit stands: Zeal and Infiltrate.
  | 'ModifierBandingAttack' | 'ModifierBanded' | 'ModifierBandingHeal' | 'ModifierBandedHeal'
  | 'ModifierInfiltrate'
  | 'ModifierBandingHealSelfAndGeneral' | 'ModifierEndTurnWatchHealSelfAndGeneral'
  // Rules of their own: Grandmasters, random abilities and others.
  | 'PlayerModifierMyDeathwatchDrawCard' | 'PlayerModifierEndTurnRespawnEntityWithBuff' | 'PlayerModiferCanSummonAnywhere'
  | 'ModifierCannotStrikeback' | 'ModifierCannotAttackGeneral' | 'ModifierDyingWishDamageNearbyAllies'
  | 'ModifierBandingDealDamageWatchDrawCard' | 'ModifierTransformed' | 'ModifierRemoveAndReplaceEntity'
  | 'ModifierBackupGeneral' | 'ModifierTakesDoubleDamage' | 'ModifierBlastAttackStrong' | 'ModifierBattlePet'
  | 'PlayerModifierSpellDamageModifier' | 'PlayerModifierPreventSpellDamage' | 'ModifierImmuneToSpellDamage'
  | 'ModifierImmuneToSpellsByEnemy' | 'ModifierInvalidateRush' | 'ModifierStackingShadowsBonusDamage'
  | 'ModifierRangedProvoke' | 'ModifierRangedProvoked'
  | 'ModifierDynamicCountModifySelfByShadowTilesOnBoard' | 'ModifierMyHealWatchAnywhereBuffSelf'
  | 'ModifierRook' | 'ModifierSpiritScribe' | 'ModifierElkowl' | 'ModifierDeathWatchDrawToXCards'
  | 'ModifierDyingWishBonusManaCrystal' | 'ModifierDyingWishDamageNearbyEnemies'
  | 'ModifierOpeningGambitGrandmasterVariax' | 'ModifierOpeningGambitLifeGive'
  | 'ModifierBelongsToAllRaces' | 'ModifierBondApplyModifiers' | 'ModifierBondDrawCards' | 'ModifierBondHealMyGeneral'
  | 'ModifierBondNightshroud' | 'ModifierBondPutCardsInHand' | 'ModifierBondSpawnEntity'
  | 'ModifierOpeningGambitChangeSignatureCard' | 'ModifierOpeningGambitRefreshSignatureCard' | 'PlayerModifierChangeSignatureCard'
  | 'ModifierOpeningGambitSpawnVanarTokensAroundGeneral' | 'ModifierStartTurnWatchSwapStats'
  | 'ModifierBandingApplyModifiers' | 'ModifierMyGeneralDamagedWatchBuffSelfAttackForSame' | 'ModifierTakeDamageWatchJuggernaut'
  | 'ModifierKillWatchRefreshExhaustion' | 'ModifierSpellWatchPutCardInHand' | 'ModifierFeralu' | 'ModifierNocturne'
  | 'ModifierOpeningGambitEquipArtifact' | 'ModifierOpeningGambitSirocco' | 'ModifierOpeningGambitGoleminate'
  | 'ModifierOpeningGambitDeathKnell' | 'ModifierDyingWishTransformRandomMinion' | 'ModifierDrawCardWatchCopySpell'
  | 'ModifierHealWatchDamageRandomEnemy' | 'ModifierKillWatchSpawnCopyNearby' | 'ModifierOnRemoveSpawnRandomDeadEntity'
  | 'ModifierShatteringHeart'
  // Wartech: Build, and the counter that shows how long it has left.
  | 'ModifierBuild' | 'ModifierBuilding' | 'ModifierBuildCompleteApplyModifiersToNearbyAllies' | 'ModifierBuildCompleteGainTempMana'
  | 'ModifierBuildCompleteHealGeneral' | 'ModifierBuildCompleteReplicateAndSummonDervish' | 'ModifierBuildingSlowEnemies'
  | 'ModifierCounterBuildProgress' | 'ModifierCounterBuildProgressDescription'
  | 'ModifierMyBuildWatchDrawCards' | 'ModifierOpeningGambitProgressBuild' | 'ModifierBackstabWatchTransformToBuilding'
  // Wartech: Blood Surge, and Mechs.
  | 'ModifierSynergizeBuffSelf' | 'ModifierSynergizeDamageClosestEnemy' | 'ModifierSynergizeDrawBloodboundSpell' | 'ModifierSynergizePutCardInHand'
  | 'ModifierSynergizeRazorArchitect' | 'ModifierSynergizeSummonMinionNearGeneral' | 'ModifierSynergizeSummonMinionNearby'
  | 'ModifierSituationalBuffSelfIfHaveMech' | 'ModifierSummonWatchAnywhereByRaceBuffSelf' | 'ModifierSummonWatchByRaceSummonCopy'
  | 'ModifierSummonWatchFromActionBarByRaceBothPlayersDraw' | 'ModifierSummonWatchMechsShareKeywords' | 'ModifierKillWatchDeceptibot'
  | 'ModifierOpeningGambitDrawCopyFromDeck' | 'ModifierBackstabWatchAddCardToHand' | 'ModifierDyingWishAddCardToDeck'
  // Wartech: the rest.
  | 'ModifierAlwaysInfiltrated' | 'ModifierProvidesAlwaysInfiltrated' | 'ModifierAuraAboveAndBelow' | 'ModifierCannotDamageGenerals'
  | 'ModifierDeathWatchBuffMinionsInHand' | 'ModifierDeathWatchFriendlyMinionSwapAllegiance' | 'ModifierDoubleDamageToStunnedEnemies'
  | 'ModifierDyingWishDestroyRandomEnemyNearby' | 'ModifierDyingWishDrawEnemyLegendaryArtifact' | 'ModifierDyingWishRespawnEntity'
  | 'ModifierEnemyAttackWatchGainAttack' | 'ModifierKillWatchSpawnEgg' | 'ModifierMyAttackWatchApplyModifiersToAllies'
  | 'ModifierMyAttackOrCounterattackWatchApplyModifiersToFriendlyMinions' | 'ModifierMyAttackOrCounterattackWatchTransformIntoEgg'
  | 'ModifierOnDyingInfest' | 'ModifierOpeningGambitProgenitor' | 'ModifierOpeningGambitRemoveCardsFromDecksByCost'
  | 'ModifierOpeningGambitSniperZen' | 'ModifierSituationalBuffSelfIfFullHealth' | 'ModifierSpellWatchDrawCard'
  | 'ModifierStartTurnWatchApplyTempArtifactModifier' | 'ModifierSummonWatchNearbyApplyModifiersToBoth' | 'ModifierSummonWatchNearbyTransform'
  | 'ModifierWhenAttackedDestroyThis' | 'ModifierInvulnerable' | 'ModifierDeathWatchSpawnRandomDemon'
  | 'ModifierStackingShadowsBonusDamageEqualNumberTiles' // from Coreshatter: the Gate to the Undervault can summon it
  // Reliquarian's relics
  | 'ModifierForgedArtifactDescription' | 'ModifierTakeDamageWatchHealMyGeneral' | 'ModifierMyAttackOrCounterattackWatchDamageRandomEnemy'
  | 'ModifierMyAttackWatchSummonDeadMinions' | 'ModifierMyAttackMinionWatchStealGeneralHealth' | 'ModifierDealDamageWatchApplyModifiersToAllies'
  // Coreshatter: Intensify, and the counter that shows its level.
  | 'ModifierCounterIntensify' | 'ModifierCounterIntensifyDescription' | 'ModifierIntensifyBuffSelf' | 'ModifierIntensifyDamageEnemyGeneral'
  | 'ModifierIntensifyDamageNearby' | 'ModifierIntensifyTempBuffNearbyMinion' | 'ModifierIntensifySpawnEntitiesNearby' | 'ModifierIntensifyOneManArmy'
  // Coreshatter: the rest.
  | 'ModifierBandingFlying' | 'ModifierBandedFlying' | 'ModifierFriendsguard' | 'ModifierStartTurnWatchImmolateDamagedMinions'
  | 'ModifierMyGeneralAttackWatchSpawnRandomEntityFromDeck' | 'ModifierMyMoveWatchAnyReasonDrawCard' | 'ModifierBackstabWatchSummonBackstabMinion'
  | 'ModifierBackstabWatchApplyPlayerModifiers' | 'PlayerModifierTeamAlwaysBackstabbed' | 'ModifierAlwaysBackstabbed'
  | 'ModifierSummonWatchApplyModifiersToRanged'
  | 'ModifierMyAttackWatchApplyModifiers' | 'ModifierStartTurnWatchRemoveEntity' | 'ModifierEnemyCannotCastBBS' | 'ModifierDyingWishGoldenGuide'
  | 'ModifierMyAttackWatchScarabBlast' | 'ModifierEquipFriendlyArtifactWatchGainAttackEqualToCost' | 'ModifierStartTurnWatchRestoreChargeToArtifacts'
  | 'ModifierDyingWishApplyModifiersToGenerals' | 'ModifierDyingWishReduceManaCostOfDyingWish' | 'ModifierOpeningGambitMoveEnemyGeneralForward'
  | 'ModifierMyAttackMinionWatchKillTargetSummonThisOnSpace' | 'ModifierMyAttackWatchAreaAttack' | 'ModifierImmuneToDamageByWeakerEnemies'
  | 'ModifierMyOtherMinionsDamagedWatchDamagedMinionGrows' | 'ModifierTakeDamageWatchOpponentDrawCard' | 'ModifierPseudoRush'
  | 'ModifierOpeningGambitChangeSignatureCardForThisTurn' | 'PlayerModifierEndTurnWatchRevertBBS' | 'ModifierOpeningGambitDestroyManaCrystal'
  | 'ModifierDyingWishDestroyManaCrystal' | 'ModifierOpeningGambitBonusManaCrystal' | 'ModifierEntersBattlefieldWatchApplyModifiers'
  | 'ModifierEnemyStunWatchTransformThis' | 'ModifierEnemyStunWatchFullyHeal' | 'ModifierStartOpponentsTurnWatchRemoveEntity'
  | 'ModifierKillWatchRefreshExhaustionIfTargetStunned' | 'ModifierEnemySpellWatchHealMyGeneral' | 'ModifierEndTurnWatchGainLastSpellPlayedThisTurn'
  | 'ModifierDyingWishDamageGeneral' | 'ModifierReplaceWatchShuffleCardIntoDeck' | 'ModifierOpponentSummonWatchSummonMinionInFront'
  | 'ModifierSummonWatchBurnOpponentCards' | 'ModifierKillWatchAndSurviveScarzig' | 'ModifierEndTurnWatchAnyPlayerHsuku'
  // Coreshatter: the Mythrons, their trials and emblems.
  | 'ModifierStartsInHand' | 'ModifierCannotBeRemovedFromHand' | 'ModifierOnSummonFromHandApplyEmblems' | 'ModifierFateLyonarSmallMinionQuest'
  | 'ModifierFateSonghaiMinionQuest' | 'ModifierFateAbyssianDyingQuest' | 'ModifierFateMagmarBuffQuest' | 'ModifierFateVetruvianMovementQuest'
  | 'ModifierOpeningGambitDrawFactionCards' | 'ModifierOpeningGambitGrincher' | 'ModifierDyingWishXho' | 'ModifierDyingWishDrawMechazorCard'
  | 'ModifierMyAttackWatchGetSonghaiSpells' | 'ModifierSpellWatchDrawRandomArcanyst' | 'ModifierDyingWishSpawnRandomEntity'
  | 'ModifierOpeningGambitRemoveArtifactToDrawArtifactFromFaction' | 'ModifierOpeningGambitTransformHandIntoLegendaries'
  | 'ModifierOpeningGambitSpawnTribal' | 'ModifierDyingWishSpawnTribal' | 'PlayerModifierSpellWatchHollowVortex'
  | 'ModifierSpellWatchAnywhereApplyModifiers' | 'ModifierMyAttackWatchGamble' | 'ModifierEndTurnWatchAnyPlayerPullRandomUnits'
  | 'ModifierFateVanarTokenQuest' | 'ModifierFateSingleton' | 'ModifierQuestStatusLyonar' | 'ModifierQuestStatusSonghai' | 'ModifierQuestStatusVetruvian'
  | 'ModifierQuestStatusAbyssian' | 'ModifierQuestStatusMagmar' | 'ModifierQuestStatusVanar' | 'ModifierQuestStatusNeutral'
  | 'PlayerModifierEmblemEndTurnWatchLyonarSmallMinionQuest'
  | 'PlayerModifierEmblemSummonWatchSonghaiMeltdownQuest' | 'PlayerModifierEmblemSituationalVetQuestFrenzy' | 'PlayerModifierEmblemSituationalVetQuestFlying'
  | 'PlayerModifierEmblemSituationalVetQuestCelerity' | 'PlayerModifierEmblemSummonWatchAbyssUndyingQuest' | 'PlayerModifierEmblemSummonWatchVanarTokenQuest'
  | 'PlayerModifierEmblemSummonWatchSingletonQuest' | 'PlayerModifierEmblemSummonWatchFromHandMagmarBuffQuest' | 'ModifierQuestBuffVanar'
  | 'ModifierQuestBuffNeutral' | 'ModifierQuestBuffAbyssian';

export type Stat = 'atk' | 'maxHP' | 'speed' | 'reach' | 'attacks' | 'moves' | 'manaCost';

/** Gives modifiers to other cards for as long as it is active. */
export interface Aura {
  to: 'allies' | 'enemies' | 'everyone';
  /** In tiles, counting diagonals as one. */
  radius: number;
  generals: boolean;
  /** Where the cards it affects are. On the board by default. */
  reaches?: ('board' | 'hand' | 'spell')[];
  /** Only cards of this kind. */
  kind?: Card['kind'];
  /** Include the card it is on. */
  self?: boolean;
  race?: number;
  /** Only units with this ability working. */
  having?: ModifierType;
  /** Like `having`, but abilities built on it count too. */
  havingKind?: ModifierType;
  /** Only units in the column of its owner's general, at most a tile away from it. */
  besideGeneralsColumn?: true;
  /** Only units of some tribe. */
  tribal?: true;
  /** Only cards that cost this much as printed. For Duelyst II, and the Rust kernel only. */
  minCost?: number;
  /** Only these cards. */
  only?: number[];
  grants: ModifierSpec[];
}

/** What a modifier is, before it is attached to anything. */
export interface ModifierSpec {
  type: ModifierType;
  buffs?: Partial<Record<Stat, number>>;
  /** Buffs listed here replace the printed stat, before all other buffs are added. */
  rebased?: Stat[];
  /** Buffs listed here set the stat, undoing earlier buffs but not later ones. */
  absolute?: Stat[];
  /** Buffs listed here are the last word: nothing later changes the stat, auras included. */
  fixed?: Stat[];
  /** Heals its unit completely when it starts working, as replacing its health always does. */
  heals?: true;
  /** Works only while the card is in these places, whatever is usual for its type. */
  worksIn?: Card['location'][];
  /** Overrides whether a copy of the unit gets this too. */
  cloneable?: boolean;
  /** For a copy: turn ends and starts the copied one had been through, and its source card. */
  copyOf?: { ends: number; starts: number; sourceCard: number | null; list?: number; gained?: true };
  /** Overrides whether a dispel removes this. */
  removable?: boolean;
  /**
   * For a temporary transform: the card it undoes. The original tells abilities apart by their description,
   * and only this one names something, so it limits only others that name the same card.
   */
  originalCard?: number;
  /** Removed after this many turn ends. */
  durationEndTurn?: number;
  /** Removed after this many turn starts. */
  durationStartTurn?: number;
  extraDraws?: number;
  extraReplaces?: number;
  /** For a change of Bloodbound Spell: the new one, by general, with the default under 0. */
  spells?: Record<number, number>;
  /** For abilities that act on players: whose general gets what it gives. */
  affects?: ('me' | 'opponent')[];
  /** What this ability hands out. Who gets it depends on the ability. */
  gives?: ModifierSpec[];
  /** For Hsuku: one of these as well as one of those. */
  orGives?: ModifierSpec[];
  bonusMana?: number;
  /** How many more mana crystals its player can have. For Duelyst II, and the Rust kernel only. */
  bonusManaLimit?: number;
  /** Changes all damage, and not only the first each turn. For Duelyst II, and the Rust kernel only. */
  everyTime?: boolean;
  /** Whose turns don't wear out this artifact. For Duelyst II, and the Rust kernel only. */
  safeOn?: ('me' | 'opponent')[];
  /** Its duration counts only its owner's turns. For Duelyst II, and the Rust kernel only. */
  ownTurns?: boolean;
  /** Doesn't work next to another that changes the same by as much. For Duelyst II, and the Rust kernel only. */
  justOne?: boolean;
  aura?: Aura;
  backstabBonus?: number;
  /** Damage or healing done, or damage absorbed. */
  amount?: number;
  /** From an artifact: times its wearer can still be damaged before it breaks. */
  durability?: number;
  /** Card to summon, to hatch into, or to put in hand. */
  summon?: number;
  /** What sets that card apart from a freshly made one, such as what hatches from an egg. */
  summonWith?: ModifierSpec[];
  /** Where to summon it. */
  at?: Position;
  /** How tired a unit that has been transformed starts out. */
  exhaustion?: Exhaustion;
  /** As Duelyst II has it, where the original's ability of that name does something else. For the Rust kernel only. */
  duelyst2?: true;
  /** Where it summons, from where its card is, unless that is next to it. For the Rust kernel only. */
  tiles?: Position[];
  /** Cards to choose from at random. */
  summonOneOf?: number[];
  /** Or a random card of the original's whose details match one of these, the matches listed in this order. */
  summonFrom?: PoolFilter[];
  /** Includes the unit it is on, for abilities that act on units around it. */
  withSelf?: true;
  /** Cards it looks out for. */
  cards?: number[];
  /** How many cards to summon or units to affect. */
  count?: number;
  /** Summons on random tiles around its unit, not where it died. */
  nearby?: true;
  /** How far it reaches, for abilities that affect units around them. */
  radius?: number;
  /** The kind of card, tribe or card it looks out for. */
  kind?: Card['kind'];
  race?: number;
  card?: number;
  /** Who the summoned card belongs to, if not this card's owner. */
  summonFor?: PlayerIndex;
  /** For the label of a trial. */
  completed?: true;
  /** Counts the death of your own units too. */
  alsoAllies?: true;
  /** Counts the death of generals too, or can hit one at random. */
  alsoGenerals?: true;
  /** Units an ability reaches all at once, as an aura would but only when it acts. */
  reaching?: Omit<Aura, 'grants'>;
  /** For a hidden card: what it is played as, and what that does when it is revealed. */
  sentinel?: { token: number; ability: ModifierSpec };
  /** For a card with Build: what it is played as, and the ability that turns that into the card. */
  build?: { token: number; ability: ModifierSpec };
  /** For a building: what it becomes, in how many of its owner's turns, and with what it gained in hand. */
  builds?: { card: number; turns: number; with?: ModifierSpec[] };
  /** What a hidden card turns into, with what it gained in hand, and how much it hurts what woke it, if at all. */
  reveal?: { card: number; with?: ModifierSpec[]; damage?: number };
}

export interface Exhaustion { exhausted: boolean; movesMade: number; attacksMade: number }

export interface Modifier extends ModifierSpec {
  index: number;
  /** Refreshed only at set moments, as in the original, so it can lag behind the board. */
  active: boolean;
  wasActive: boolean;
  removed: boolean;
  depleted?: boolean;
  endTurnsElapsed: number;
  startTurnsElapsed: number;
  /** For a card that costs as much as your general has health. */
  cost?: number;
  /** For a building: turns still to go. */
  turnsLeft?: number;
  /** For Zeal: whether its condition is met. What it grants works only then. */
  met?: boolean;
  /** For counters: the count last time. */
  counted?: number;
  countedBefore?: number;
  /** The modifier this came from, if any. It goes when that one goes. */
  parent: number | null;
  fromAura: boolean;
  /** Made with its card, not gained since. A hidden card passes on what it gained to what it turns into. */
  inherent?: true;
  /** For a forcefield: the action whose damage it absorbed. */
  absorbed?: number;
  /** For Eternal Heart: the action that would have killed its unit last. */
  savedFrom?: number;
  /** Cards an ability has still to hand out, once it has started. A copy starts again from `cards`. */
  cardsLeft?: number[];
  /** Has done its job already: for this turn, or for good if it works only once. */
  used?: boolean;
  /** Has had its chance and stays off: for good, or until the turn ends if it works once a turn. */
  triggered?: boolean;
  /** Will be gone as soon as the card gains or loses any other. See PutCardInHandAction. */
  fleeting?: true;
  /** For a trial: whether it is over, and what counted towards that. The original forgets both when a choice is cancelled. */
  fulfilled?: boolean;
  tally?: number[];
  /** For Exhuming Sands: the card whose play put it on the board, or -1 if none did. For Flash Reincarnation: what will deal its damage. */
  broughtBy?: number;
  /** Action that applied this, or -1 if the card started the game with it. */
  appliedBy: number;
  /** The card that was arriving when this was attached, or the card it is on. Copies keep the original's. */
  sourceCard: number | null;
  /** A list this uses up or adds to, such as abilities it has yet to gain. See Resolver.listOf. */
  list?: SharedList;
  /** For a copy: the modifier whose list it shares. */
  listFrom?: number;
  /** What its own copies will share, if not what is printed. */
  savedList?: SharedList;
  /** Likewise for the cards it has yet to summon: these share other lists than its own do. */
  savedWith?: ModifierSpec[];
  /** For the one that runs uncontrollable units: whose turn it still is, and what they mean to do. */
  pets?: { toAct: number[]; plan: PetAction[] };
  /** Units told to act at once, which they do after the step that told them. */
  petsCalled?: number[];
  /** For auras: cards affected now, cards about to lose it, and whether to look again. */
  coverage?: { cards: number[]; leaving: number[]; stale: boolean };
}

export type SharedList = (ModifierSpec | number)[];

/** Something an uncontrollable unit has decided to do. */
export interface PetAction { type: 'MoveAction' | 'AttackAction'; source: number; target: number; to: Position }

// ---- Game state ----

export interface Card {
  index: number;
  id: number;
  kind: 'unit' | 'tile' | 'spell' | 'artifact';
  /** null for neutral cards such as mana tiles. */
  owner: PlayerIndex | null;
  /** 'spell' is where a Bloodbound Spell waits to be cast. */
  location: 'deck' | 'hand' | 'spell' | 'board' | 'void';
  /** On the board, but its abilities work as if it were still in the deck. */
  misfiled?: true;
  x: number;
  y: number;
  general: boolean;
  /** Was a general until another unit took over. */
  wasGeneral?: true;
  /** For a general: its Bloodbound Spell, if not the printed one. */
  spell?: number;
  /** Health that replaces the printed health, as Spirit of Valknu's does. */
  baseHp?: number;
  played: boolean;
  removed: boolean;
  /** Set when removed by an action. The card keeps reacting until that action's cleanup. */
  awaitingCleanup: number | null;
  /** Abilities it no longer has, though what gave them doesn't know, until the game is rebuilt. See `fleeting`. */
  dropped?: Modifier[];
  damage: number;
  exhausted: boolean;
  movesMade: number;
  attacksMade: number;
  modifiers: Modifier[];
  /** Abilities still to be attached. Happens when the card first reaches a new place. */
  unattached: ModifierSpec[];
  /** GameState.turn when it was played, or null if it started on the board. */
  arrived: number | null;
  /** The action that last played it. One artifact can be equipped twice, by two abilities at once. */
  playedBy?: number;
  /** What the player did that led to that: the first action of its step. */
  playedIn?: number;
  /** For an artifact made during the game: what it gives, in place of what is printed on it. */
  gives?: ModifierSpec[];
  /** For the spell that carries out a follow-up: the card that was played first. */
  followUpOf?: number;
}

/** Cards are referred to by index throughout, so actions can be saved with the game. */
export interface Action {
  /** Order in which actions ran. -1 while queued. */
  index: number;
  type: ActionType;
  player: PlayerIndex;
  /** The action that caused this one; null when a player or the turn structure did. */
  parent: { index: number; type: ActionType } | null;
  /** The first action of the step this belongs to. null if that is this one. */
  root: number | null;
  source: number | null;
  target: number | null;
  to: Position | null;
  /** The ability that caused this, if it was one. */
  trigger: ModifierType | null;
  /** Every ability behind this, through any chain of actions. None of them reacts to it. */
  causes: number[];
  /** Where the source was when this was created. */
  from: Position | null;
  /** Hand slots, for opening hands and replacing. */
  slots?: number[];
  cost?: number;
  /** The card leaving the hand, when a different one is played in its place. */
  playedAs?: number;
  /** The card that went back into the deck, when replacing. */
  replaced?: number;
  cast?: Casting;
  /** For a spell: the minion it was aimed at, if it can only be aimed at yours or at anyone's. */
  aimedAt?: number;
  /** For a spell that works something out once, at its first effect. */
  counted?: number;
  /** This dealt damage itself, rather than through an ability. */
  damaging?: true;
  /** Runs in the middle of whatever caused it, instead of queueing. */
  immediate: boolean;
  amount?: number;
  /** Added to the damage before multiplying. */
  bonus?: number;
  multiplier?: number;
  /** Damage that someone else takes instead. */
  redirected?: number;
  /** Taken off the damage after multiplying. */
  absorbed?: number;
  noStrikeback?: boolean;
  /** Final damage, once dealt. */
  damage?: number;
  /** Health actually gained. */
  healed?: number;
  /** For a card put in a hand: the index of the newest ability it had when this was queued. */
  newestThen?: number;
  /** For random teleports: to a tile next to this one. */
  around?: Position;
  /** For teleports: the unit to land in front of. */
  inFrontOf?: number;
  /** The unit to land behind. */
  behind?: number;
  /** A new Bloodbound Spell, as the player's general had it when this was decided on. */
  spell?: number;
  /**
   * Random teleports: corners only, or one side of the board. Random damage: generals too. Leaving a deck: about to go
   * to a hand. Replacing: a card did it, so it isn't one of the turn's.
   */
  option?: 'corners' | 'oneStep' | 'generals' | 'left' | 'right' | 'changingHands' | 'forced' | 'fromDeck';
  exhaustion?: Exhaustion;
  modifier?: Modifier;
}

export type Phase =
  | 'overwatch' | 'before' | 'action' | 'after'
  | 'cleanup' | 'afterCleanup' | 'active' | 'removeAura' | 'addAura'
  | 'endTurnAging' | 'startTurnAging';

export interface PhaseEvent { phase: Phase; action: Action }

/** A card waiting for its second choice. */
export interface PendingFollowUp {
  /** null once the choice is made, while the game catches up. */
  card: number | null;
  /** What is being asked. Outlives the card, which says only what is asked first. */
  choice: FollowUp;
  /** The game before the card was played, restored if the player cancels. */
  snapshot: GameState;
}

export interface PlayerState {
  mana: number;
  maxMana: number;
  hasStartingHand: boolean;
  winner: boolean;
  /** Whether the Bloodbound Spell is ready. */
  spellActive: boolean;
  /** The card waiting in the Bloodbound Spell's place. A fresh one arrives after each use. */
  spell: number | null;
  replacesMade: number;
  /** Whether all cards of the deck this player brought were different. */
  noTwoAlike: boolean;
  hand: (number | null)[];
  deck: number[];
  /** What the original takes the deck to be when it passes events on, if that is out of date. Cards made since don't count. */
  deckBefore?: { cards: number[]; since: number };
  /** Board cards in the order they receive events, which decides trigger order. */
  receivers: number[];
}

export interface GameState {
  status: 'new' | 'active' | 'over';
  /** Completed turns, by either player. */
  turn: number;
  turnEnded: boolean;
  /** Whose each completed turn was. They don't always alternate: see `extraTurn`. */
  turnsOf: PlayerIndex[];
  /**
   * Whether the next turn is the same player's again. Left out until something gives an extra turn, and false once one
   * has started. The original's snapshots leave it out too, so until then a cancelled choice doesn't take it back.
   */
  extraTurn?: boolean;
  current: PlayerIndex;
  players: [PlayerState, PlayerState];
  cards: Record<number, Card>;
  /** Indices of cards on the board, in the order they arrived. */
  board: number[];
  neutralReceivers: number[];
  /**
   * Actions that ran too late in a step to be resolved by it. They are resolved by the
   * next step instead, which can be a different player command.
   */
  unresolved: Action[];
  followUp: PendingFollowUp | null;
  /** While true, events are stored instead of delivered, and abilities wait. */
  buffering: boolean;
  buffer: PhaseEvent[];
  /** Minions that died, by the turn they died in, in the order the original lists them. */
  fallen: number[][];
  /** The same minions, each straight after whatever killed it. */
  fallenByCause: number[][];
  /** How often each player has healed something. */
  heals: [number, number];
  /** Whether anything has been healed this turn. Forgotten when a choice is cancelled, as in the original. */
  healedThisTurn: boolean;
  /** What dealt damage this turn, or tried to. See Resolver.timesDamaged. */
  damageThisTurn: DamageRecord[];
  /** Spells played by the player whose turn it is, without second choices or what cards cast. */
  spellsThisTurn: number;
  /** Units put on the board this turn but by turning into something, once for each time, even if they found no room. */
  summonedThisTurn: number[];
  /** Units that attacked or struck back, by turn. */
  attackers: number[][];
  /** Spells cast, oldest first. Second choices don't count. */
  spellsCast: number[];
  /** Minions played from a hand by either player, oldest first. */
  minionsPlayed: { card: number; player: PlayerIndex }[];
  /** Units put on the board in any way but by turning into something, oldest first. */
  unitsSummoned: { card: number; player: PlayerIndex }[];
  /** Everything anyone has tried to put on the board, in any way, oldest first. */
  putOnBoard: { card: number; player: PlayerIndex; type: ActionType }[];
  /** Cards put in a hand or deck, and whose. */
  handedTo: { card: number; player: PlayerIndex }[];
  /** Those of `handedTo` not looked up since a cancelled choice. See lookBack(). */
  forgotten: { card: number; player: PlayerIndex }[];
  /** Units that spells destroyed, or gave Attack to, oldest first. `spell` is the action that cast it. For the Mythrons' trials. */
  doneBySpells: { action: number; type: 'DieAction' | 'ApplyModifierAction'; player: PlayerIndex; card: number; spell: number }[];
  /** Lists that copies share, by the modifier that was copied. */
  lists: Record<number, SharedList>;
  nextIndex: number;
  rng: number;
}

/** What a player has in a position. */
export interface PlayerSetup {
  /** ID of the general. */
  general: number;
  at: Position;
  /** What is left. All of it if not given. */
  health?: number;
  /** In place of the general's own. */
  maxHealth?: number;
  /** To spend now, and the mana cores that will refill later. */
  mana: number;
  /** IDs, from the first slot. */
  hand?: number[];
  /** IDs. Cards are drawn at random, whatever their order. */
  deck?: number[];
  /**
   * Worn, oldest first. `durability` is how many hits each can still take: all of them if not given. `triggered` is how often
   * one like Soul Grimwar has given its buff already, which is lost with it.
   */
  artifacts?: { id: number; durability?: number; triggered?: number }[];
  /** Whether the Bloodbound Spell can be cast now. */
  spellReady?: boolean;
  /** How much more each of its spells costs until its first turn ends, as after Keshrai Fanblade. */
  spellCost?: number;
  /** How many of the five parts of its next MECHAZ0R it has already. */
  mechaz0rParts?: number;
}

/** A minion, a building or a tile. */
export interface PlacedCard {
  id: number;
  /** Left out for a mana tile, which is nobody's. */
  player?: 1 | 2;
  at: Position;
  /** What is left, once buffs and auras are counted. All of it if not given. */
  health?: number;
  /** Lasting ones, on top of what auras give. Can be dispelled. */
  buffs?: { atk?: number; health?: number };
  /** Set for a minion that was given Provoke, on top of any of its own. Can be dispelled. */
  provoke?: boolean;
  /** Set for a minion that can't move, as after Sand Trap. Can be dispelled. */
  rooted?: boolean;
  /** Set for a minion that was given Frenzy. Can be dispelled. */
  frenzy?: boolean;
  /** ID of what it summons in its place as it dies, for a minion that was given such a Dying Wish. Can be dispelled. */
  dyingWish?: number;
  /** Set for a mana tile that has been used. */
  spent?: boolean;
  /** Set for a minion that can't act this turn. */
  exhausted?: boolean;
}

/** A game to start in the middle, with player 1 to move. */
export interface PositionSetup {
  players: [PlayerSetup, PlayerSetup];
  /** Generals not included. Oldest first, which decides what is triggered first. */
  board?: PlacedCard[];
  /** For what is random from here on. */
  seed?: number;
}

export type Command =
  | { type: 'mulligan'; player: 1 | 2; indices: number[] }
  | { type: 'move'; from: Position; to: Position }
  | { type: 'attack'; from: Position; to: Position }
  | { type: 'play'; hand: number; at: Position }
  /** Casts the Bloodbound Spell. */
  | { type: 'spell'; at: Position }
  | { type: 'followup'; at: Position }
  | { type: 'cancelFollowup' }
  | { type: 'replace'; hand: number }
  | { type: 'endTurn' };

/** Names match the original engine's, so traces can be compared directly. */
export type ActionType =
  | 'DrawStartingHandAction' | 'PlayCardFromHandAction' | 'ReplaceCardFromHandAction'
  | 'MoveAction' | 'AttackAction' | 'ForcedAttackAction' | 'HurtingDamageAction' | 'DieAction'
  | 'EndTurnAction' | 'StartTurnAction' | 'DrawCardAction' | 'ActivateSignatureCardAction'
  | 'BonusManaAction' | 'ApplyModifierAction' | 'RemoveModifierAction'
  | 'PlayCardAction' | 'PlayCardSilentlyAction' | 'CloneEntityAction' | 'CloneEntityAsTransformAction' | 'PlayCardAsTransformAction'
  | 'DamageAction' | 'RandomTeleportAction' | 'RemoveAction' | 'RevealHiddenCardAction' | 'FightAction' | 'DamageAsAttackAction'
  | 'SwapUnitAllegianceAction' | 'EndFollowupAction' | 'StopBufferingEventsAction'
  | 'PlaySignatureCardAction' | 'GenerateSignatureCardAction' | 'PutCardInHandAction'
  | 'HealAction' | 'SetDamageAction' | 'KillAction' | 'TeleportAction' | 'SetExhaustionAction'
  | 'RandomDamageAction' | 'TeleportInFrontOfUnitAction' | 'TeleportBehindUnitAction'
  | 'SwapUnitsAction'
  | 'SwapGeneralAction' | 'BonusManaCoreAction' | 'RemoveManaCoreAction' | 'DrawToXCardsAction'
  | 'RefreshArtifactChargesAction' | 'RemoveRandomArtifactAction' | 'RemoveArtifactsAction'
  | 'RollbackToSnapshotAction' | 'RefreshExhaustionAction' | 'ApplyExhaustionAction'
  | 'RemoveCardFromHandAction' | 'RemoveCardFromDeckAction' | 'PutCardInDeckAction'
  | 'BurnCardAction' | 'RestoreChargeToAllArtifactsAction' | 'TakeAnotherTurnAction'
  | 'Action'; // does nothing but cost mana

/** `total` is unknown after a cancelled choice, and worked out again when next asked for. */
export interface DamageRecord { type: ActionType; source: number | null; amount: number; total: number | null }

export interface CardRef { id: number; x?: number; y?: number }

/** What happened, for animation, logs and comparison. Listed as actions finish. */
export interface GameEvent {
  type: ActionType;
  /** Order in which actions began, within this command. */
  started: number;
  /** Above 0 when the action interrupted another one instead of queueing. */
  depth: number;
  parent: ActionType | null;
  player: 1 | 2;
  source: CardRef | null;
  target: CardRef | null;
  to: Position | null;
  damage?: number;
  modifier?: ModifierType;
}

export interface RandomDraw { value: number; max: number; result: number }

/** Optional hooks for tools. They receive live state and must not change it. */
export interface Observer {
  onAction?(event: GameEvent, state: GameState): void;
  onDraw?(draw: RandomDraw): void;
  /** Decides what a draw gives, from 0 up to but not including `max`, for a tool that tries every outcome. */
  choose?(max: number): number;
}
