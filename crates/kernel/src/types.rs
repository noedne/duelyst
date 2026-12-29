//! The data of a game: cards, abilities, actions and the state. As `types.ts`, which says what the fields mean.
//! Fields whose name is a word of Rust's are renamed: `type` is `ty`.

use crate::names::{ActionType, ModifierType};
use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 0 or 1.
pub type Player = u8;

/// A card in a game, by its place in `GameState::cards`. Not to be confused with the ID of what is printed on it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Ix(pub u32);

/// An action, by its place in `GameState::actions`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Act(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}
pub const fn at(x: i32, y: i32) -> Position {
    Position { x, y }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Board {
    pub columns: i32,
    pub rows: i32,
}

/// Numbers that changed between versions of the game.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ruleset {
    pub board: Board,
    pub hand_size: usize,
    pub opening_hand: usize,
    pub mulligans: usize,
    pub mulligan_copies: bool,
    pub draw_per_turn: i32,
    pub overdraw_burns: bool,
    pub replaces_per_turn: i32,
    pub starting_mana: i32,
    pub max_mana: i32,
    pub fatigue_damage: i32,
    pub true_fatigue: bool,
    pub max_artifacts: usize,
    pub broken_artifacts_count: bool,
    pub latest_death_first: bool,
    pub artifact_durability: i32,
    pub mana_tiles: Vec<Position>,
    pub friendly_fire: bool,
    /// As in the original's challenges: decks aren't shuffled, the last card is drawn first, and drawing from an empty deck does no harm.
    pub decks_in_order: bool,
}

// ---- Card definitions ----

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Unit,
    Tile,
    Spell,
    Artifact,
}
impl Kind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Kind::Unit => "unit",
            Kind::Tile => "tile",
            Kind::Spell => "spell",
            Kind::Artifact => "artifact",
        }
    }
}

/// Where a card is. `Spell` is where a Bloodbound Spell waits to be cast.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Location {
    Deck,
    Hand,
    Spell,
    Board,
    Void,
}

/// A card of any kind. One type for all of them, with what a kind doesn't have left empty.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Definition {
    #[serde(default)]
    pub kind: Kind,
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub cost: i32,
    #[serde(default)]
    pub atk: i32,
    #[serde(default)]
    pub hp: i32,
    #[serde(default)]
    pub speed: i32,
    #[serde(default)]
    pub reach: i32,
    #[serde(default)]
    pub general: bool,
    /// For generals: the Bloodbound Spell.
    pub spell: Option<u32>,
    pub race: Option<u32>,
    #[serde(default)]
    pub abilities: Vec<Spec>,
    #[serde(default)]
    pub token: bool,
    pub follow_up: Option<Arc<FollowUp>>,
    #[serde(default)]
    pub not_opening_gambit: bool,
    // For spells.
    pub targets: Option<Targets>,
    pub area: Option<Area>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub direct: bool,
    /// For artifacts: what the general gets while wearing it.
    #[serde(default)]
    pub gives: Vec<Spec>,
}

/// What a spell or follow-up does, and where.
#[derive(Clone, Copy)]
pub struct Casting<'a> {
    pub targets: &'a Targets,
    pub area: Option<&'a Area>,
    pub effects: &'a [Effect],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FollowUp {
    pub targets: Targets,
    pub area: Option<Area>,
    pub effects: Vec<Effect>,
    /// The hidden spell the original plays to carry out the choice.
    pub spell: u32,
    pub needs: Option<Needs>,
    #[serde(default = "one")]
    pub times: i32,
    pub then: Option<Arc<FollowUp>>,
    /// Starts from the card that offered the choice before it. Only for Duelyst II.
    #[serde(default)]
    pub same_source: bool,
}
impl FollowUp {
    pub fn casting(&self) -> Casting<'_> {
        Casting { targets: &self.targets, area: self.area.as_ref(), effects: &self.effects }
    }
}
const fn one() -> i32 {
    1
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Needs {
    Mechaz0r,
    FallenMinion,
    InDeck(u32),
    Spell,
}

/// A card as the original's card cache describes it. Its order decides which card a random number picks.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PoolEntry {
    pub id: u32,
    pub kind: Kind,
    pub faction: u32,
    pub rarity: u32,
    pub cost: i32,
    pub race: Option<u32>,
    #[serde(default)]
    pub token: bool,
    #[serde(default)]
    pub general: bool,
    #[serde(default)]
    pub mythron: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub never_random: bool,
}

/// Picks cards from the pool: those with all of these details.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PoolFilter {
    pub kind: Option<Kind>,
    pub faction: Option<u32>,
    pub rarity: Option<u32>,
    pub cost: Option<i32>,
    pub race: Option<u32>,
    pub token: Option<bool>,
    pub general: Option<bool>,
    pub mythron: Option<bool>,
    pub hidden: Option<bool>,
}
impl PoolFilter {
    pub fn matches(&self, entry: &PoolEntry) -> bool {
        fn is<T: PartialEq>(wanted: &Option<T>, value: &T) -> bool {
            wanted.as_ref().is_none_or(|w| w == value)
        }
        is(&self.kind, &entry.kind)
            && is(&self.faction, &entry.faction)
            && is(&self.rarity, &entry.rarity)
            && is(&self.cost, &entry.cost)
            && (self.race.is_none() || self.race == entry.race)
            && is(&self.token, &entry.token)
            && is(&self.general, &entry.general)
            && is(&self.mythron, &entry.mythron)
            && is(&self.hidden, &entry.hidden)
    }
}

/// `Any` is both sides, for a filter, and everyone, for an aura.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    #[serde(alias = "allies")]
    Ally,
    #[serde(alias = "enemies")]
    Enemy,
    #[default]
    #[serde(alias = "everyone")]
    Any,
}

/// A group of units. Generals are left out unless asked for.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnitFilter {
    pub side: Side,
    #[serde(default)]
    pub generals: bool,
    pub only: Option<Vec<u32>>,
    pub except: Option<Vec<u32>>,
    pub max_atk: Option<i32>,
    pub max_cost: Option<i32>,
    pub race: Option<u32>,
    pub carrying: Option<Vec<ModifierType>>,
    pub having: Option<ModifierType>,
    pub having_kind: Option<ModifierType>,
    pub damaged: Option<bool>,
    #[serde(default)]
    pub not_battle_pet: bool,
    #[serde(default)]
    pub on_enemy_half: bool,
    pub not_race: Option<u32>,
    /// A token, or one with this ability.
    pub token_or: Option<ModifierType>,
}
const FILTER_FIELDS: [&str; 15] = [
    "notRace",
    "tokenOr",
    "side",
    "generals",
    "only",
    "except",
    "maxAtk",
    "maxCost",
    "race",
    "carrying",
    "having",
    "havingKind",
    "damaged",
    "notBattlePet",
    "onEnemyHalf",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Near {
    Source,
    General,
    EnemyGeneral,
    Allies,
}

/// Where a choice can be aimed.
#[derive(Clone, Debug, Default)]
pub enum Targets {
    #[default]
    Anywhere,
    Square,
    Middle,
    NotTopOrBottom,
    IfTwo(UnitFilter),
    Occupied,
    /// Dark Bargain's: see `bargain_at`. Only for Duelyst II.
    Bargain,
    /// Free tiles, or any at all.
    Tile(TileTarget),
    Unit(UnitFilter, UnitTarget),
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TileTarget {
    /// Any tile at all, rather than one with no unit on it.
    #[serde(default)]
    pub any_tile: bool,
    /// Not where an earlier choice of this card went. Only for Duelyst II.
    #[serde(default)]
    pub not_chosen: bool,
    #[serde(default)]
    pub empty: bool,
    pub near: Option<Near>,
    pub within: Option<i32>,
    /// `within` counts from your general rather than from the source.
    pub from: Option<Near>,
    pub on: Option<u32>,
    #[serde(default)]
    pub behind_enemies: bool,
    #[serde(default)]
    pub if_fallen: bool,
    #[serde(default)]
    pub moves_source: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnitTarget {
    #[serde(default)]
    pub into_front_of_general: bool,
    pub near: Option<Near>,
    #[serde(default)]
    pub pair: bool,
    #[serde(default)]
    pub weakest: bool,
    #[serde(default)]
    pub not_spent_eggs: bool,
    #[serde(default)]
    pub away_from_generals: bool,
    pub on: Option<u32>,
    pub if_tile_free: Option<u32>,
    #[serde(default)]
    pub attacked_last_turn: bool,
    #[serde(default)]
    pub behind_general: bool,
    #[serde(default)]
    pub spent: bool,
    /// Also where the choices before this one were aimed. Only for Duelyst II.
    #[serde(default)]
    pub again: bool,
    /// Only while its own side has two such units. Only for Duelyst II.
    #[serde(default)]
    pub pair_of_side: bool,
    /// As `not_spent_eggs`, for Duelyst II's.
    #[serde(default)]
    pub not_spent_d2_eggs: bool,
    /// On the same side as the unit on the source's tile. Only for Duelyst II.
    #[serde(default)]
    pub side_of_source: bool,
}

fn from_map<T: DeserializeOwned, E: Error>(map: Map<String, Value>) -> Result<T, E> {
    serde_json::from_value(Value::Object(map)).map_err(E::custom)
}

impl<'de> Deserialize<'de> for Targets {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let mut map = match value {
            Value::Object(map) => map,
            other => {
                return match other.as_str() {
                    Some("anywhere") => Ok(Targets::Anywhere),
                    Some("square") => Ok(Targets::Square),
                    Some("middle") => Ok(Targets::Middle),
                    Some("notTopOrBottom") => Ok(Targets::NotTopOrBottom),
                    Some("bargain") => Ok(Targets::Bargain),
                    _ => Err(D::Error::custom(format!("not a target: {other}"))),
                };
            }
        };
        if let Some(Value::Object(filter)) = map.remove("ifTwo") {
            return Ok(Targets::IfTwo(from_map(filter)?));
        }
        if map.contains_key("occupied") {
            return Ok(Targets::Occupied);
        }
        if !map.contains_key("side") {
            return Ok(Targets::Tile(from_map(map)?));
        }
        let (filter, rest) = map.into_iter().partition(|(key, _)| FILTER_FIELDS.contains(&key.as_str()));
        Ok(Targets::Unit(from_map(filter)?, from_map(rest)?))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Half {
    Mine,
    Theirs,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnitsArea {
    pub units: UnitFilter,
    #[serde(default)]
    pub square: bool,
    /// Only in the column of the tile aimed at. Only for Duelyst II.
    #[serde(default)]
    pub column: bool,
    /// Only on the tile aimed at and the eight around it.
    #[serde(default)]
    pub block: bool,
    pub half: Option<Half>,
    #[serde(default)]
    pub away_from_generals: bool,
    #[serde(default)]
    pub by_tile: bool,
    #[serde(default)]
    pub around_general: bool,
    #[serde(default)]
    pub alone: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WhichGeneral {
    OwnGeneral,
    EnemyGeneral,
}

/// The areas written as one word, or as one word with a number.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NamedArea {
    Plus(WhichGeneral),
    Middle,
    BothGenerals,
    GeneralAndNeighbours,
    GeneralsDiagonals,
    Row,
    ThreeInColumn,
    RandomEnemies(usize),
    Square,
    OwnGeneral,
    EnemyGeneral,
    InFrontOfGeneral,
    InFrontOfEnemies,
    BehindEnemies,
    EnemiesInGeneralsColumn,
    Edges,
    BesideGeneral,
    MiddleColumn,
    Column,
    SummonedLately,
    RandomAnywhere(usize),
    RandomNearGeneral(usize),
    RandomNearEnemyGeneral(usize),
    RandomOnTheirSide(usize),
    OwnTiles(u32),
    NextToTiles(u32),
    Nowhere,
}

#[derive(Clone, Debug)]
pub enum Area {
    Units(UnitsArea),
    Named(NamedArea),
}
impl<'de> Deserialize<'de> for Area {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        if value.get("units").is_some() {
            return serde_json::from_value(value).map(Area::Units).map_err(D::Error::custom);
        }
        serde_json::from_value(value).map(Area::Named).map_err(D::Error::custom)
    }
}

/// Limits an effect to some of the units it reaches.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct When {
    pub side: Option<Side>,
    #[serde(default)]
    pub minion: bool,
    #[serde(default)]
    pub general: bool,
    pub race: Option<u32>,
    pub not_race: Option<u32>,
    pub carrying: Option<ModifierType>,
    #[serde(default)]
    pub zeal: bool,
}

#[derive(Clone, Debug)]
pub struct Effect {
    pub when: Option<When>,
    pub does: Does,
}
impl<'de> Deserialize<'de> for Effect {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut map = Map::deserialize(deserializer)?;
        let when = map.remove("when").map(serde_json::from_value).transpose().map_err(D::Error::custom)?;
        Ok(Effect { when, does: from_map(map)? })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Who {
    Me,
    #[serde(alias = "theirs")]
    Opponent,
    Both,
    OpponentThenMe,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Whose {
    Mine,
    Theirs,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Strength {
    Amount,
    Count,
    Buff,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HurtOrHeal {
    Damage,
    Heal,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Relic {
    pub card: u32,
    pub ability: Spec,
    pub strength: Strength,
}

/// Which minions held an effect reaches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Carrying {
    DyingWish,
    Ability(ModifierType),
}
impl<'de> Deserialize<'de> for Carrying {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        if value == "dyingWish" {
            return Ok(Carrying::DyingWish);
        }
        serde_json::from_value(value).map(Carrying::Ability).map_err(D::Error::custom)
    }
}

/// JSON has only text as keys.
fn by_number<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<BTreeMap<u32, T>, D::Error> {
    BTreeMap::<String, T>::deserialize(deserializer)?.into_iter().map(|(key, value)| Ok((key.parse().map_err(D::Error::custom)?, value))).collect()
}

/// What one effect of a spell does. See spells.rs.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Does {
    Damage {
        amount: i32,
    },
    DamageMoreIfHealed {
        amount: i32,
        healed: i32,
    },
    DamageMoreWithEgg {
        amount: i32,
        with_egg: i32,
    },
    HealOrDamage {
        amount: i32,
    },
    DamageOwnGeneral {
        amount: i32,
    },
    Heal {
        amount: i32,
    },
    HealOwnGeneral {
        amount: i32,
    },
    Apply {
        modifiers: Vec<Spec>,
    },
    ApplyToOwnGeneral {
        modifiers: Vec<Spec>,
        #[serde(default)]
        once: bool,
    },
    RemoveAbility {
        ability: ModifierType,
        from: u32,
    },
    Kill {},
    Dispel {},
    TakeControl {},
    TeleportSource {},
    Fight {},
    CloneSource {},
    SourceBecomesCopy {},
    Transform {
        card: u32,
        #[serde(default)]
        just_as_tired: bool,
        #[serde(default)]
        tired_twice: bool,
        turns: Option<i32>,
        #[serde(default)]
        with: Vec<Spec>,
        /// Its owner gets a copy of what it was. Only for Duelyst II.
        #[serde(default)]
        keeps_copy: bool,
    },
    Remove {},
    Egg {},
    Consume {
        buff: Spec,
    },
    Martyr {},
    SacrificeForAttack {},
    DamagePerTile {
        tile: u32,
    },
    BuffPerTribe {
        race: u32,
        atk: i32,
        #[serde(rename = "maxHP")]
        max_hp: i32,
    },
    BuffPerDamage {
        atk: i32,
        #[serde(rename = "maxHP")]
        max_hp: i32,
    },
    StrikePerSpell {
        amount: i32,
    },
    SummonHands {},
    SpreadLikeness {},
    SummonNext {
        cards: Vec<u32>,
    },
    GrowAll {
        tile: u32,
    },
    Mirages {
        count: usize,
    },
    StealArtifact {},
    HealPerMinion {
        amount: i32,
    },
    DrawIfInPlay {
        card: u32,
        #[serde(default = "one")]
        count: i32,
    },
    Ready {},
    ExtraTurn {},
    CallPet {},
    DoubleStats {},
    Hatch {},
    HealFully {},
    DamageByHand {
        #[serde(default)]
        unless_none: bool,
    },
    AddHealthToAttack {},
    SwapStats {},
    BuffPerArtifact {
        atk: i32,
    },
    ToFrontOfGeneral {},
    Around {
        side: Side,
        #[serde(default)]
        generals: bool,
        effects: Vec<Effect>,
    },
    ReviveRecent {
        count: usize,
        /// Only what died this turn.
        #[serde(default)]
        this_turn: bool,
    },
    SwapWithSource {},
    TeleportRandomly {
        #[serde(default)]
        one_step: bool,
    },
    TeleportOwnGeneral {},
    Revive {},
    ApplyToSource {
        modifiers: Vec<Spec>,
    },
    Summon {
        card: u32,
        #[serde(default)]
        silent: bool,
        #[serde(default)]
        with: Vec<Spec>,
        #[serde(default)]
        neutral: bool,
    },
    BreakInto {
        card: u32,
    },
    BuffThisTurnsSummons {
        modifiers: Vec<Spec>,
    },
    RemoveRandomArtifact {
        #[serde(default)]
        if_crowded: bool,
    },
    RemoveArtifacts {},
    ReturnToHand {
        #[serde(default)]
        with: Vec<Spec>,
    },
    SummonFromEnemyDeck {},
    Draw {
        who: Who,
    },
    DamageGenerals {
        amount: i32,
    },
    DrawUntilFull {},
    ApplyToAllOf {
        card: u32,
        modifier: Spec,
    },
    DrawPerMinion {},
    DrawKind {
        kind: Kind,
        count: usize,
        race: Option<u32>,
    },
    GiveOpponent {
        card: u32,
    },
    RandomCard {
        from: Vec<u32>,
        #[serde(default)]
        with: Vec<Spec>,
    },
    RandomFromPool {
        summon_from: Vec<PoolFilter>,
        #[serde(default = "one")]
        count: i32,
        #[serde(default)]
        with: Vec<Spec>,
    },
    NewHand {
        summon_from: Vec<PoolFilter>,
        count: i32,
        with: Vec<Spec>,
    },
    EquipRandom {
        summon_from: Vec<PoolFilter>,
        count: usize,
    },
    TransformRandomly {
        summon_from: Vec<PoolFilter>,
        except: Option<u32>,
        #[serde(default)]
        same_cost: bool,
    },
    Rebirth {
        summon_from: Vec<PoolFilter>,
    },
    EggsHolding {
        summon_from: Vec<PoolFilter>,
    },
    SummonBesideEach {
        card: u32,
        beside: Vec<u32>,
    },
    ReviveDyingWishes {},
    CallAllPets {},
    ApplyToHand {
        carrying: Carrying,
        #[serde(default)]
        also_deck: bool,
        modifiers: Vec<Spec>,
    },
    DamageByOwnCreep {
        creep: u32,
    },
    SummonSameFromPool {
        summon_from: Vec<PoolFilter>,
    },
    Echo {},
    SwapDeckCards {},
    FreeWall {},
    TeleportToOtherHalf {},
    CloneNearby {},
    DamageAndSplash {
        amount: i32,
        splash: i32,
    },
    Detonate {
        amount: i32,
    },
    Betray {},
    AttackItself {},
    DrawPerMinionNearGeneral {},
    Forge {
        #[serde(deserialize_with = "by_number")]
        relics: BTreeMap<u32, Relic>,
        plain: u32,
    },
    Bamboozle {
        card: u32,
    },
    SwapWithGeneral {},
    CopyToHand {
        #[serde(default)]
        with: Vec<Spec>,
    },
    HealthBecomesAttack {},
    RemoveManaCrystals {
        count: i32,
    },
    AddGeneralsAttack {},
    DoubleBuffs {},
    MergeMinions {
        card: u32,
    },
    ShareKeywordsWithGeneral {},
    ReplaceMinionsHeld {
        card: u32,
        #[serde(default)]
        with: Vec<Spec>,
    },
    Intensify {
        #[serde(rename = "as")]
        what: HurtOrHeal,
        amount: i32,
    },
    IntensifyHealth {
        health: i32,
    },
    IntensifySummon {
        card: u32,
        count: usize,
    },
    IntensifyCreep {
        card: u32,
    },
    IntensifyLure {},
    SummonFromDeck {
        card: u32,
    },
    CopiesToDeck {
        count: i32,
    },
    CopyLastSpell {
        count: i32,
        #[serde(default)]
        or_this: bool,
    },
    DrawAnother {},
    SummonEach {
        cards: Vec<u32>,
    },
    CloneToHand {},
    DrawIfTiles {
        tile: u32,
        at_least: usize,
        count: i32,
    },
    DamageAllButOne {},
    StealDeck {},
    // Those from here on are only for Duelyst II.
    DamageWithSource {
        amount: i32,
    },
    KillInGeneralsRow {},
    DispelAroundGeneral {},
    GrowNow {},
    EggsBehindAllies {},
    CopyEnemyHand {},
    EggOrHatch {
        mana: i32,
    },
    Renew {},
    ToBehindGeneral {},
    AlliesDamageNearby {
        amount: i32,
    },
    EquipOpponent {
        card: u32,
    },
    ToDeck {},
    DamageMinionsByHealth {},
    RotateAround {
        damage: i32,
    },
    PushEnemies {},
    EndTurn {},
    Bargain {
        /// For the free tiles, for the enemy minions and for your general.
        spells: [u32; 3],
        cost: u32,
    },
    SummonAboveAndBelow {
        card: u32,
    },
    DestroyFirstInHand {},
    Swallow {},
    ComeBackAsMine {
        with: Vec<Spec>,
    },
    TakeTurn {},
    Drain {
        tile: u32,
    },
    StealMinion {
        buff: Spec,
    },
    RepeatMinion {
        whose: Whose,
        #[serde(default)]
        with: Vec<Spec>,
        #[serde(default)]
        as_egg: bool,
    },
    Exchange {},
    RemakeArtifact {},
    PutInHand {
        card: u32,
    },
    ReviveWith {
        ability: ModifierType,
        count: usize,
    },
    SpreadStun {},
}

// ---- Modifiers: abilities, buffs and ongoing effects ----

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stat {
    Atk,
    #[serde(rename = "maxHP")]
    MaxHp,
    Speed,
    Reach,
    Attacks,
    Moves,
    ManaCost,
}
impl Stat {
    pub const ALL: [Stat; 7] = [Stat::Atk, Stat::MaxHp, Stat::Speed, Stat::Reach, Stat::Attacks, Stat::Moves, Stat::ManaCost];
    pub const fn as_str(self) -> &'static str {
        match self {
            Stat::Atk => "atk",
            Stat::MaxHp => "maxHP",
            Stat::Speed => "speed",
            Stat::Reach => "reach",
            Stat::Attacks => "attacks",
            Stat::Moves => "moves",
            Stat::ManaCost => "manaCost",
        }
    }
}

/// By `Stat`. A buff of 0 isn't the same as none: it can be absolute.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Buffs(pub [Option<i32>; 7]);
impl Buffs {
    pub fn get(&self, stat: Stat) -> Option<i32> {
        self.0[stat as usize]
    }
    pub fn of(stats: &[(Stat, i32)]) -> Buffs {
        let mut buffs = Buffs::default();
        for &(stat, by) in stats {
            buffs.0[stat as usize] = Some(by);
        }
        buffs
    }
    /// The original leaves out a stat that is 0.
    pub fn without_zeros(atk: i32, max_hp: i32) -> Buffs {
        let mut buffs = Buffs::default();
        buffs.0[Stat::Atk as usize] = Some(atk).filter(|&n| n != 0);
        buffs.0[Stat::MaxHp as usize] = Some(max_hp).filter(|&n| n != 0);
        buffs
    }
}
impl<'de> Deserialize<'de> for Buffs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut buffs = Buffs::default();
        for (name, by) in BTreeMap::<String, i32>::deserialize(deserializer)? {
            let stat = Stat::ALL.into_iter().find(|s| s.as_str() == name);
            buffs.0[stat.ok_or_else(|| D::Error::custom(format!("no stat called {name}")))? as usize] = Some(by);
        }
        Ok(buffs)
    }
}

/// Gives modifiers to other cards for as long as it is active.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Aura {
    pub to: Side,
    pub radius: i32,
    pub generals: bool,
    /// Where the cards it affects are. On the board if empty.
    #[serde(default)]
    pub reaches: Vec<Location>,
    pub kind: Option<Kind>,
    /// Include the card it is on.
    #[serde(default, rename = "self")]
    pub itself: bool,
    pub race: Option<u32>,
    pub having: Option<ModifierType>,
    pub having_kind: Option<ModifierType>,
    /// Those joined to its card by others that it could affect, wherever they are. Only for Duelyst II.
    #[serde(default)]
    pub joined: bool,
    #[serde(default)]
    pub beside_generals_column: bool,
    #[serde(default)]
    pub tribal: bool,
    pub only: Option<Vec<u32>>,
    /// Only cards that cost this much as printed. Only for Duelyst II.
    pub min_cost: Option<i32>,
    #[serde(default)]
    pub grants: Vec<Spec>,
}

/// A modifier's definition. They are never changed once made, so all that is made from one shares it.
pub type Spec = Arc<ModifierSpec>;

/// For a copy: what the copied one had been through. See `types.ts`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CopyOf {
    pub ends: i32,
    pub starts: i32,
    pub source_card: Option<Ix>,
    pub list: Option<u32>,
    pub gained: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Token {
    pub token: u32,
    pub ability: Spec,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Builds {
    pub card: u32,
    pub turns: i32,
    #[serde(default)]
    pub with: Vec<Spec>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reveal {
    pub card: u32,
    #[serde(default)]
    pub with: Vec<Spec>,
    pub damage: Option<i32>,
}

/// What a modifier is, before it is attached to anything. What each field means is in `types.ts`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModifierSpec {
    #[serde(rename = "type")]
    pub ty: ModifierType,
    pub buffs: Option<Buffs>,
    #[serde(default)]
    pub rebased: Vec<Stat>,
    #[serde(default)]
    pub absolute: Vec<Stat>,
    #[serde(default)]
    pub fixed: Vec<Stat>,
    #[serde(default)]
    pub heals: bool,
    #[serde(default)]
    pub works_in: Vec<Location>,
    pub cloneable: Option<bool>,
    /// Never part of a card's definition.
    #[serde(skip)]
    pub copy_of: Option<CopyOf>,
    pub removable: Option<bool>,
    pub original_card: Option<u32>,
    pub duration_end_turn: Option<i32>,
    pub duration_start_turn: Option<i32>,
    #[serde(default)]
    pub extra_draws: i32,
    #[serde(default)]
    pub extra_replaces: i32,
    #[serde(default, deserialize_with = "by_number")]
    pub spells: BTreeMap<u32, u32>,
    #[serde(default)]
    pub affects: Vec<Who>,
    #[serde(default)]
    pub gives: Vec<Spec>,
    #[serde(default)]
    pub or_gives: Vec<Spec>,
    pub bonus_mana: Option<i32>,
    /// How many more mana crystals its player can have. Only for Duelyst II.
    #[serde(default)]
    pub bonus_mana_limit: i32,
    /// Changes all damage, and not only the first each turn. Only for Duelyst II.
    #[serde(default)]
    pub every_time: bool,
    /// Whose turns don't wear out this artifact. Only for Duelyst II.
    #[serde(default)]
    pub safe_on: Vec<Who>,
    /// Its duration counts only its owner's turns. Only for Duelyst II.
    #[serde(default)]
    pub own_turns: bool,
    /// Doesn't work next to another that changes the same by as much. Only for Duelyst II.
    #[serde(default)]
    pub just_one: bool,
    pub aura: Option<Box<Aura>>,
    #[serde(default)]
    pub backstab_bonus: i32,
    pub amount: Option<i32>,
    pub durability: Option<i32>,
    pub summon: Option<u32>,
    #[serde(default)]
    pub summon_with: Vec<Spec>,
    pub at: Option<Position>,
    pub exhaustion: Option<Exhaustion>,
    #[serde(default)]
    pub summon_one_of: Vec<u32>,
    #[serde(default)]
    pub summon_from: Vec<PoolFilter>,
    #[serde(default)]
    pub with_self: bool,
    #[serde(default)]
    pub cards: Vec<u32>,
    pub count: Option<i32>,
    #[serde(default)]
    pub nearby: bool,
    pub radius: Option<i32>,
    pub kind: Option<Kind>,
    pub race: Option<u32>,
    pub card: Option<u32>,
    pub summon_for: Option<Player>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub also_allies: bool,
    #[serde(default)]
    pub also_generals: bool,
    pub reaching: Option<Box<Aura>>,
    pub sentinel: Option<Token>,
    pub build: Option<Token>,
    pub builds: Option<Builds>,
    pub reveal: Option<Reveal>,
    /// As Duelyst II has it, where the original's ability of that name does something else.
    #[serde(default)]
    pub duelyst2: bool,
    /// Where it summons, from where its card is, unless that is next to it. Only for Duelyst II.
    #[serde(default)]
    pub tiles: Vec<Position>,
    /// The modifier whose Attack and health Soul Arbiter has swapped. Never part of a card's definition.
    #[serde(skip)]
    pub swapped: Option<u32>,
}
impl ModifierSpec {
    pub fn new(ty: ModifierType) -> ModifierSpec {
        ModifierSpec { ty, ..Default::default() }
    }
    /// A plain buff.
    pub fn buff(buffs: Buffs) -> ModifierSpec {
        ModifierSpec { buffs: Some(buffs), ..Default::default() }
    }
    pub fn buff_of(&self, stat: Stat) -> Option<i32> {
        self.buffs.as_ref().and_then(|b| b.get(stat))
    }
    /// For an ability that can't do without it.
    pub fn amt(&self) -> i32 {
        self.amount.expect("an ability with an amount")
    }
    pub fn summons(&self) -> u32 {
        self.summon.unwrap_or_else(|| panic!("{:?} should name a card", self.ty))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Exhaustion {
    pub exhausted: bool,
    pub moves_made: i32,
    pub attacks_made: i32,
}

/// Something in a list that copies share: an ability yet to be given, or a number to remember.
#[derive(Clone, Debug)]
pub enum Listed {
    Spec(Spec),
    Number(i32),
}
pub type SharedList = Vec<Listed>;

/// Something an uncontrollable unit has decided to do.
#[derive(Clone, Copy, Debug)]
pub struct PetAction {
    /// Rather than move.
    pub attack: bool,
    pub source: Ix,
    pub target: Ix,
    pub to: Position,
}
#[derive(Clone, Debug, Default)]
pub struct Pets {
    pub to_act: Vec<Ix>,
    pub plan: Vec<PetAction>,
}
#[derive(Clone, Debug)]
pub struct Coverage {
    pub cards: Vec<Ix>,
    pub leaving: Vec<Ix>,
    pub stale: bool,
}

/// What only a few modifiers have.
#[derive(Clone, Debug, Default)]
pub struct Rare {
    pub cost: Option<i32>,
    pub turns_left: Option<i32>,
    pub counted: Option<i32>,
    pub counted_before: Option<i32>,
    pub absorbed: Option<i32>,
    pub saved_from: Option<i32>,
    pub cards_left: Option<Vec<u32>>,
    pub fulfilled: bool,
    pub tally: Option<Vec<i32>>,
    pub brought_by: Option<Ix>,
    pub list: Option<SharedList>,
    pub list_from: Option<u32>,
    pub saved_list: Option<SharedList>,
    pub saved_with: Option<Vec<Spec>>,
    /// What this was before Soul Arbiter first swapped it, which is what a copy gets.
    pub unswapped: Option<Spec>,
    pub pets: Option<Pets>,
    pub pets_called: Vec<Ix>,
}

/// A modifier on a card. What each field means is in `types.ts`.
#[derive(Clone, Debug)]
pub struct Modifier {
    pub spec: Spec,
    pub index: u32,
    pub active: bool,
    pub was_active: bool,
    pub removed: bool,
    pub depleted: bool,
    pub met: bool,
    pub from_aura: bool,
    pub inherent: bool,
    pub used: bool,
    pub triggered: bool,
    pub fleeting: bool,
    pub ends: i32,
    pub starts: i32,
    pub parent: Option<u32>,
    pub applied_by: i32,
    pub source_card: Option<Ix>,
    pub coverage: Option<Box<Coverage>>,
    pub rare: Option<Box<Rare>>,
}
impl std::ops::Deref for Modifier {
    type Target = ModifierSpec;
    fn deref(&self) -> &ModifierSpec {
        &self.spec
    }
}
impl Modifier {
    pub fn rare_mut(&mut self) -> &mut Rare {
        self.rare.get_or_insert_default()
    }
    pub fn counted(&self) -> Option<i32> {
        self.rare.as_ref()?.counted
    }
    pub fn fulfilled(&self) -> bool {
        self.rare.as_ref().is_some_and(|r| r.fulfilled)
    }
    pub fn list_from(&self) -> Option<u32> {
        self.rare.as_ref()?.list_from
    }
}

// ---- Game state ----

#[derive(Clone, Debug)]
pub struct Card {
    /// In the one sequence that numbers cards, modifiers and actions.
    pub index: u32,
    pub id: u32,
    pub kind: Kind,
    pub owner: Option<Player>,
    pub location: Location,
    pub misfiled: bool,
    pub at: Position,
    pub general: bool,
    pub was_general: bool,
    pub played: bool,
    pub removed: bool,
    pub exhausted: bool,
    pub awaiting_cleanup: Option<i32>,
    pub spell: Option<u32>,
    pub base_hp: Option<i32>,
    pub damage: i32,
    pub moves_made: i32,
    pub attacks_made: i32,
    pub modifiers: Vec<Modifier>,
    pub dropped: Vec<Modifier>,
    pub unattached: Vec<Spec>,
    pub arrived: Option<i32>,
    pub played_by: Option<i32>,
    pub played_in: Option<i32>,
    pub gives: Option<Vec<Spec>>,
    pub follow_up_of: Option<Ix>,
    /// Which of its spells Dark Bargain cast.
    pub bargain: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opt {
    Corners,
    OneStep,
    Generals,
    Left,
    Right,
    ChangingHands,
    Forced,
    FromDeck,
    OnlyGenerals,
    /// Doesn't use up a move.
    Free,
    /// A minion in a hand or deck then counts as one that died. Only for Duelyst II.
    Destroyed,
    /// Into the deck of its source's owner, though the card becomes the acting player's. Only for Duelyst II.
    IntoSourcesDeck,
}

#[derive(Clone, Copy, Debug)]
pub struct Parent {
    pub index: i32,
    pub ty: ActionType,
}

/// What each field means is in `types.ts`.
#[derive(Clone, Debug)]
pub struct Action {
    pub index: i32,
    pub ty: ActionType,
    pub player: Player,
    pub parent: Option<Parent>,
    pub root: Option<i32>,
    pub source: Option<Ix>,
    pub target: Option<Ix>,
    pub to: Option<Position>,
    pub trigger: Option<ModifierType>,
    pub causes: Vec<u32>,
    pub from: Option<Position>,
    pub slots: Vec<usize>,
    /// The units that this moved and where they were, if it moves several at once.
    pub moved: Vec<(Ix, Position)>,
    pub cost: i32,
    pub played_as: Option<Ix>,
    pub replaced: Option<Ix>,
    pub cast: Option<Arc<FollowUp>>,
    pub aimed_at: Option<Ix>,
    pub counted: Option<i32>,
    pub damaging: bool,
    pub immediate: bool,
    pub amount: Option<i32>,
    pub bonus: i32,
    pub multiplier: i32,
    pub absorbed: i32,
    pub redirected: i32,
    pub no_strikeback: bool,
    /// Does nothing.
    pub ignored: bool,
    pub damage: Option<i32>,
    pub healed: i32,
    pub newest_then: Option<i64>,
    pub around: Option<Position>,
    pub in_front_of: Option<Ix>,
    pub behind: Option<Ix>,
    pub spell: Option<u32>,
    pub option: Option<Opt>,
    pub exhaustion: Option<Exhaustion>,
    pub modifier: Option<ActionModifier>,
}

/// The modifier an action applies or removes.
#[derive(Clone, Debug)]
pub struct ActionModifier {
    pub index: u32,
    pub ty: ModifierType,
    /// Until it is attached.
    pub new: Option<Box<Modifier>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Overwatch,
    Before,
    Action,
    After,
    Cleanup,
    AfterCleanup,
    Active,
    RemoveAura,
    AddAura,
    EndTurnAging,
    StartTurnAging,
}

#[derive(Clone, Copy, Debug)]
pub struct PhaseEvent {
    pub phase: Phase,
    pub action: Act,
}

/// A card waiting for its second choice.
#[derive(Clone, Debug)]
pub struct PendingFollowUp {
    pub card: Option<Ix>,
    pub choice: Arc<FollowUp>,
    /// Where the earlier choices went.
    pub chosen: Vec<Position>,
    /// The game before the card was played, restored if the player cancels.
    pub snapshot: Arc<GameState>,
}

#[derive(Clone, Debug)]
pub struct DeckBefore {
    pub cards: Vec<Ix>,
    pub since: u32,
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub mana: i32,
    pub max_mana: i32,
    pub has_starting_hand: bool,
    pub winner: bool,
    pub spell_active: bool,
    pub spell: Option<Ix>,
    pub replaces_made: i32,
    pub no_two_alike: bool,
    pub hand: Vec<Option<Ix>>,
    pub deck: Vec<Ix>,
    pub deck_before: Option<DeckBefore>,
    pub receivers: Vec<Ix>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    New,
    Active,
    Over,
}
impl Status {
    pub const fn as_str(self) -> &'static str {
        match self {
            Status::New => "new",
            Status::Active => "active",
            Status::Over => "over",
        }
    }
}

/// A card and whoever did something with it.
#[derive(Clone, Copy, Debug)]
pub struct By {
    pub card: Ix,
    pub player: Player,
}
#[derive(Clone, Copy, Debug)]
pub struct Put {
    pub card: Ix,
    pub player: Player,
    pub ty: ActionType,
}
/// A unit that a spell destroyed, or gave Attack to. `spell` is the action that cast it.
#[derive(Clone, Copy, Debug)]
pub struct Done {
    pub action: i32,
    pub ty: ActionType,
    pub player: Player,
    pub card: Ix,
    pub spell: i32,
}
/// `total` is unknown after a cancelled choice, and worked out again when next asked for.
#[derive(Clone, Copy, Debug)]
pub struct DamageRecord {
    pub ty: ActionType,
    pub source: Option<Ix>,
    pub amount: i32,
    pub total: Option<i32>,
}

/// What each field means is in `types.ts`. Cards are shared with other states until they change, so copying one is cheap.
#[derive(Clone, Debug)]
pub struct GameState {
    pub status: Status,
    pub turn: i32,
    pub turn_ended: bool,
    pub turns_of: Vec<Player>,
    pub extra_turn: Option<bool>,
    pub current: Player,
    pub players: [PlayerState; 2],
    /// In the order they were made. None ever goes.
    pub cards: Vec<Arc<Card>>,
    pub board: Vec<Ix>,
    pub neutral_receivers: Vec<Ix>,
    /// Those of the step being worked out. Between steps, only those that `unresolved` or `buffer` refer to.
    pub actions: Vec<Action>,
    pub unresolved: Vec<Act>,
    pub follow_up: Option<PendingFollowUp>,
    pub buffering: bool,
    pub buffer: Vec<PhaseEvent>,
    pub fallen: Vec<Vec<Ix>>,
    pub fallen_by_cause: Vec<Vec<Ix>>,
    /// How many of `fallen` there were in each step with any. Only for Duelyst II.
    pub fallen_per_step: Vec<Vec<usize>>,
    pub heals: [i32; 2],
    pub healed_this_turn: bool,
    pub damage_this_turn: Vec<DamageRecord>,
    pub spells_this_turn: i32,
    /// Of any kind, without second choices.
    pub cards_this_turn: i32,
    /// Those that were units.
    pub units_this_turn: i32,
    pub summoned_this_turn: Vec<Ix>,
    /// Only for Duelyst II.
    pub summoned_last_turn: Vec<Ix>,
    pub attackers: Vec<Vec<Ix>>,
    pub spells_cast: Vec<Ix>,
    pub minions_played: Vec<By>,
    pub units_summoned: Vec<By>,
    pub put_on_board: Vec<Put>,
    pub handed_to: Vec<By>,
    pub forgotten: Vec<By>,
    pub done_by_spells: Vec<Done>,
    pub lists: BTreeMap<u32, SharedList>,
    pub next_index: u32,
    pub rng: u32,
}

// ---- Setting up, commands and events ----

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WornSetup {
    pub id: u32,
    pub durability: Option<i32>,
    pub triggered: Option<i32>,
}
/// What a player has in a position.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlayerSetup {
    pub general: u32,
    pub at: Position,
    pub health: Option<i32>,
    pub max_health: Option<i32>,
    pub mana: i32,
    #[serde(default)]
    pub hand: Vec<u32>,
    #[serde(default)]
    pub deck: Vec<u32>,
    #[serde(default)]
    pub artifacts: Vec<WornSetup>,
    #[serde(default)]
    pub spell_ready: bool,
    pub spell_cost: Option<i32>,
    #[serde(default)]
    pub mechaz0r_parts: i32,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedBuffs {
    #[serde(default)]
    pub atk: i32,
    #[serde(default)]
    pub health: i32,
}
/// A minion, a building or a tile.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlacedCard {
    pub id: u32,
    /// 1 or 2. Left out for a mana tile, which is nobody's.
    pub player: Option<u8>,
    pub at: Position,
    pub health: Option<i32>,
    pub buffs: Option<PlacedBuffs>,
    pub provoke: Option<bool>,
    pub rooted: Option<bool>,
    pub frenzy: Option<bool>,
    pub dying_wish: Option<u32>,
    pub spent: Option<bool>,
    pub exhausted: Option<bool>,
}
/// A game to start in the middle, with player 1 to move.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PositionSetup {
    pub players: [PlayerSetup; 2],
    #[serde(default)]
    pub board: Vec<PlacedCard>,
    #[serde(default)]
    pub seed: u32,
}

/// In JSON as in TypeScript. Players are 1 and 2 there.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Command {
    Mulligan {
        player: u8,
        indices: Vec<usize>,
    },
    Move {
        from: Position,
        to: Position,
    },
    Attack {
        from: Position,
        to: Position,
    },
    Play {
        hand: usize,
        at: Position,
    },
    /// Casts the Bloodbound Spell.
    Spell {
        at: Position,
    },
    Followup {
        at: Position,
    },
    CancelFollowup,
    Replace {
        hand: usize,
    },
    EndTurn,
}

#[derive(Clone, Copy, Debug)]
pub struct CardRef {
    pub id: u32,
    pub at: Option<Position>,
}
/// What happened, for animation, logs and comparison. Listed as actions finish.
#[derive(Clone, Debug)]
pub struct GameEvent {
    pub ty: ActionType,
    pub started: u32,
    pub depth: u32,
    pub parent: Option<ActionType>,
    pub player: Player,
    pub source: Option<CardRef>,
    pub target: Option<CardRef>,
    pub to: Option<Position>,
    pub damage: Option<i32>,
    pub modifier: Option<ModifierType>,
}

#[derive(Clone, Copy, Debug)]
pub struct RandomDraw {
    pub value: f64,
    pub max: usize,
    pub result: f64,
}

/// Optional hooks for tools.
pub trait Observer {
    /// Whether to describe what happens at all. A search has no use for it.
    fn wants_events(&self) -> bool {
        true
    }
    fn on_action(&mut self, _event: &GameEvent, _state: &GameState) {}
    fn on_draw(&mut self, _draw: RandomDraw) {}
    /// Decides what a draw gives, from 0 up to but not including `max`, for a tool that tries every outcome.
    fn choose(&mut self, _max: usize) -> Option<usize> {
        None
    }
}
