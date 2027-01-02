//! What the model knows of a position: the units on the board and those that can still arrive, the cards, and the mana.

mod mixtures;

use crate::cards::*;
use duelyst_kernel::Engine;
use duelyst_kernel::names::ModifierType as T;
use duelyst_kernel::queries::{
    available_mana, cost_of, is_behind, mana_limit, mechaz0r_progress, replaces_allowed, replaces_from, stats_of, worn_artifacts,
};
use duelyst_kernel::rules::MECHAZ0R_PARTS;
use duelyst_kernel::rules::{D2_EGG, EGG};
use duelyst_kernel::types::{Card, Definition, GameState, Ix, Kind, Player, Side, Stat};
use std::collections::BTreeSet;
use std::rc::Rc;

/// A place on the board, numbered from the bottom left corner, column by column.
pub type Tile = usize;
pub const COLUMNS: i32 = 9;
pub const ROWS: i32 = 5;
pub const TILES: usize = 45;
pub fn tile(x: i32, y: i32) -> Option<Tile> {
    ((0..COLUMNS).contains(&x) && (0..ROWS).contains(&y)).then_some((x * ROWS + y) as usize)
}
pub fn xy(tile: Tile) -> (i32, i32) {
    (tile as i32 / ROWS, tile as i32 % ROWS)
}
pub fn at(tile: Tile) -> duelyst_kernel::types::Position {
    let (x, y) = xy(tile);
    duelyst_kernel::types::Position { x, y }
}
/// As many parts as a MECHAZ0R takes.
pub const PARTS: i64 = MECHAZ0R_PARTS as i64;
/// Our half of the board or theirs, without the middle column.
pub fn is_on_half_of(mine: bool, tile: Tile) -> bool {
    let middle = COLUMNS / 2;
    if mine { xy(tile).0 < middle } else { xy(tile).0 > middle }
}
fn tile_at(at: duelyst_kernel::types::Position) -> Tile {
    tile(at.x, at.y).expect("a tile on the board")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arrives {
    /// It is there from the start.
    Already,
    /// From the hand, as this copy of a card.
    Played { kind: usize, copy: usize },
    /// By a spell, as this one of those that it can bring.
    Summoned { nth: usize },
    /// By a spell, in front of this unit.
    InFrontOf { kind: usize, unit: usize },
    /// From the hand, as a copy of one of those in `Unit::like`.
    CopyOf { kind: usize },
    /// Next to this unit of ours, by a card, as the first or the second that is like it.
    CloneOf { kind: usize, unit: usize, nth: usize },
    /// Where this unit dies.
    LeftBy { unit: usize },
    /// In the place of a unit on the same side, by a card. They are used in order.
    Becomes,
    /// In the place of an enemy like it, which dies.
    Taken,
    /// Next to our General when that does damage, by chance where. There is only one.
    Beside,
    /// Next to our General by a spell, by chance where, as this one of those that it can bring.
    Scattered { nth: usize },
}

impl Arrives {
    pub fn is_copy(self) -> bool {
        matches!(self, Arrives::CopyOf { .. } | Arrives::CloneOf { .. })
    }
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub id: u32,
    pub name: String,
    pub general: bool,
    pub race: Option<u32>,
    pub traits: Traits,
    /// What silence leaves it with: what is printed on it, or what replaced that for good.
    pub base: Buff,
    pub printed: Buff,
    pub arrives: Arrives,
    /// For `Arrives::CopyOf`, all those that it can be a copy of. They have the same card, and the same that the model never changes.
    pub like: Vec<usize>,
    pub at: Option<Tile>,
    pub mine: bool,
    /// It came to the board on our side, so it hears of anything before the enemy's, even after it changes sides.
    pub hears_first: bool,
    /// Without what a neighbour or an artifact adds.
    pub atk: i64,
    pub hp: i64,
    pub max_hp: i64,
    pub moved: bool,
    pub attacked: bool,
    /// With Celerity: it can move and attack once more after this.
    pub again: bool,
    /// How many cards it still makes cheaper this turn.
    pub fresh: i64,
    /// It came this turn. If it has Rush, it is tired once it is silenced.
    pub new: bool,
    /// What hatches from it, if it is an egg with nothing else to it.
    pub inside: Option<u32>,
    /// Something hatches from it, also if the model doesn't know what.
    pub full: bool,
    /// It is in an egg at the start: all else says what it will be. See `State::eggs`.
    pub egg: bool,
    /// The model knows all that it can do once it has hatched.
    pub hatches: bool,
    /// What it is given when `Does::Renew` makes it as its card says. Nothing here if the model can't tell.
    pub renewed: Option<Renewed>,
    /// The most that these can become.
    pub most_atk: i64,
    pub most_hp: i64,
}
impl Unit {
    /// After what the model stops following the line. What theirs do only in their turn is nothing to us.
    pub fn baffles(&self) -> Baffles {
        if self.traits.baffles.ours && !self.mine { Baffles::default() } else { self.traits.baffles }
    }
    /// Something can happen after which the model doesn't know how it goes on.
    pub fn baffled_later(&self) -> bool {
        self.traits.moons || self.baffles() != Baffles::default()
    }
}

/// All copies of a card.
#[derive(Clone, Debug)]
pub struct Copies {
    pub rule: Rc<Rule>,
    pub in_hand: i64,
    /// The most that can be played.
    pub most: i64,
    /// For minions: the units they become, by copy.
    pub units: Vec<usize>,
}

/// An artifact on our General, or one that can still come there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Worn {
    pub gives: Artifact,
    /// Nothing if it isn't there yet.
    pub durability: i64,
    /// The kind of card that brings it.
    pub kind: Option<usize>,
    /// The enemy whose death brings it.
    pub left_by: Option<usize>,
    /// Whether it has absorbed damage in this turn.
    pub used: bool,
    /// The attack that it has given for deaths so far. All of it goes when it breaks.
    pub reaped: i64,
    /// The card that it is. Only for the engine's own artifacts is there none.
    pub id: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Position {
    pub units: Vec<Unit>,
    /// Ours and theirs.
    pub general: usize,
    pub enemy: usize,
    pub kinds: Vec<Copies>,
    /// By kind, the next to be drawn first.
    pub deck: Vec<usize>,
    pub mana: i64,
    /// Mana tiles don't bring it above this.
    pub most_mana: i64,
    /// How much more there can be: what hatches gives mana even then.
    pub extra_mana: i64,
    /// The most that can still be gained from what hatches.
    pub hatching: i64,
    /// The card that an egg is here.
    pub egg: u32,
    pub mana_tiles: Vec<Tile>,
    /// Where one was, or where the enemy's Shadow Creep is. Something can still be aimed at them.
    pub used_tiles: Vec<Tile>,
    /// Some of them are the enemy's Shadow Creep.
    pub their_creep: bool,
    /// Our Shadow Creep, with its place in `creeps`.
    pub creep: Vec<(Tile, usize)>,
    /// Every kind of it that there is or can be on our side.
    pub creeps: Vec<Creep>,
    /// Whether all that happens as the turn ends is known, as far as it can win.
    pub knows_end: bool,
    /// Damage when the one cursed unit dies.
    pub curse: Curse,
    pub worn: Vec<Worn>,
    /// The artifacts of the enemy General.
    pub theirs: Vec<Worn>,
    /// It stops following a line at some deaths that it can follow with less on the board.
    pub gives_up: bool,
    /// The kind that is our Bloodbound Spell, if it is ready.
    pub bloodbound: Option<usize>,
    /// Of an artifact that has just been played.
    pub full_durability: i64,
    /// Whether what makes our next spell cheaper, on our General already, also works for the Bloodbound Spell.
    pub thrift_reaches: bool,
    /// The parts of MECHAZ0R that the enemy has and that we have.
    pub parts: i64,
    pub our_parts: i64,
    /// The kind of card that five of them bring to the enemy's hand, if that can come to ours from there.
    pub built: Option<usize>,
    /// The enemy's hand, by kind, if it can come to ours.
    pub their_hand: Vec<usize>,
    /// How many of ours there can be that give a card for each spell that does damage. Others aren't counted.
    pub collectors: usize,
    /// More such cards can come than the model has.
    pub endless: bool,
    /// What a unit is given for each death by a card that does that.
    pub growth: Buff,
    /// The spell that was cast last, whoever did it.
    pub last_spell: Option<u32>,
    /// How often anyone was hurt this turn.
    pub hits: i64,
    /// Whether a card could be replaced. The model leaves that out, so then it can't say that there is no win.
    pub could_replace: bool,
}

/// Fills in what a definition says of a unit that isn't there yet.
fn newcomer(card: &Definition, arrives: Arrives) -> Known<Unit> {
    let traits = traits_of(card)?;
    let base = Buff { atk: card.atk.into(), hp: card.hp.into() };
    Ok(Unit {
        id: card.id,
        name: card.name.clone(),
        general: false,
        race: card.race,
        traits,
        base,
        printed: base,
        arrives,
        like: Vec::new(),
        at: None,
        mine: true,
        hears_first: true,
        atk: base.atk,
        hp: 0,
        max_hp: base.hp,
        moved: !traits.rush,
        attacked: !traits.rush,
        again: traits.celerity || traits.infiltrates_twice,
        fresh: traits.forges_times,
        new: true,
        inside: None,
        full: false,
        egg: false,
        hatches: false,
        renewed: None,
        most_atk: 0,
        most_hp: 0,
    })
}

/// An egg of either game, also one with nothing in it.
pub fn is_egg(id: u32) -> bool {
    id == EGG || id == D2_EGG
}
fn is_egg_with_something(ty: T) -> bool {
    matches!(ty, T::ModifierEgg | T::ModifierD2Egg)
}

fn on_board(engine: &Engine, state: &GameState, ix: Ix, me: Player) -> Known<Unit> {
    let card = state.card(ix);
    let ctx = &engine.context;
    let definition = ctx.definition(card.id);
    let mut traits = Traits::default();
    // What Infiltrate gives is worked out in the same way.
    let is_infiltrate = |index: u32| card.modifiers.iter().any(|m| m.index == index && m.ty == T::ModifierInfiltrate);
    let is_from_infiltrate = |m: &duelyst_kernel::types::Modifier| m.parent.is_some_and(is_infiltrate);
    for m in card.modifiers.iter().filter(|m| m.active) {
        // What Zeal gives is worked out from where the unit stands.
        let is_from_zeal = m.ty == T::ModifierDealDamageWatchDrawCard && m.parent.is_some();
        // So is who provokes because of another.
        let is_emboldened = m.ty == T::ModifierProvoke && m.from_aura;
        if m.durability.is_none() && !is_from_zeal && !is_from_infiltrate(m) && !is_emboldened {
            traits.learn(m).map_err(|why| format!("{}: {why}", definition.name))?;
        }
    }
    // Its own doesn't count as long as another gives it the same, but does again after that.
    traits.provoke |= card.modifiers.iter().any(|m| m.ty == T::ModifierProvoke && !m.from_aura);
    if !card.modifiers.iter().any(|m| m.active && m.ty == T::ModifierStrikeback) {
        return Err(format!("{}: it doesn't strike back", definition.name));
    }
    if traits.silenced {
        (traits.by_deaths, traits.growth) = (Buff::default(), traits.by_deaths);
    }
    traits.rooted = definition.speed == 0;
    traits.resized = card.modifiers.iter().any(|m| m.active && m.absolute == [Stat::MaxHp]);
    let replaces = |m: &duelyst_kernel::types::Modifier| m.absolute.contains(&Stat::Atk) || m.rebased.contains(&Stat::Atk);
    traits.rearmed = card.modifiers.iter().any(|m| m.active && m.ty != T::ModifierAttackEqualsHealth && replaces(m));
    let mine = card.owner == Some(me);
    let stats = stats_of(ctx, card);
    let usual_reach = if traits.ranged { stats.reach > 8 } else { stats.reach == 1 };
    let usual_speed = if traits.stays() { 0 } else { 2 + if traits.flying { 14 } else { 0 } - i32::from(traits.slow) };
    if !traits.still && card.modifiers.iter().any(|m| m.active && m.fixed.contains(&Stat::Atk)) {
        return Err(format!("{}: an attack that can't change", definition.name));
    }
    let is_twice = |m: &duelyst_kernel::types::Modifier| m.active && is_from_infiltrate(m) && m.ty == T::ModifierTranscendance;
    let usual_rounds = if traits.celerity || card.modifiers.iter().any(is_twice) { 2 } else { 1 };
    let rounds = if traits.celerity || traits.infiltrates_twice { 2 } else { 1 };
    if (stats.speed, stats.moves, stats.attacks, usual_reach) != (usual_speed, usual_rounds, usual_rounds, true) {
        return Err(format!("{}: unusual stats: {stats:?}", definition.name));
    }
    let banded: i32 = card.modifiers.iter().filter(|m| m.active && m.ty == T::ModifierBanded).filter_map(|m| m.buff_of(Stat::Atk)).sum();
    let worn: i32 = card.modifiers.iter().filter(|m| m.active && m.durability.is_some()).filter_map(|m| m.buff_of(Stat::Atk)).sum();
    let reaping = card.modifiers.iter().filter(|m| m.active && m.durability.is_some() && m.ty == T::ModifierDeathWatchBuffSelf);
    let worn = worn + reaping.map(|m| attack_from(card, m.index)).sum::<i32>();
    let has_backing = state.board_cards().any(|(_, other)| other.kind == Kind::Unit && is_behind(other.at, card));
    let backed = card.modifiers.iter().filter(|m| m.active && m.ty == T::ModifierSituationalBuffSelfIfUnitBehind && has_backing);
    let backed: i32 = backed.flat_map(|m| &m.gives).filter_map(|spec| spec.buff_of(Stat::Atk)).sum();
    let infiltrating = card.modifiers.iter().filter(|m| m.active && is_from_infiltrate(m));
    let infiltrating: i32 = infiltrating.filter_map(|m| m.buff_of(Stat::Atk)).sum();
    // By an artifact, or by another unit.
    let is_backing = |index: u32| card.modifiers.iter().any(|m| m.index == index && m.ty == T::ModifierSituationalBuffSelfIfUnitBehind);
    let is_counted =
        |m: &duelyst_kernel::types::Modifier| is_from_infiltrate(m) || m.parent.is_some_and(is_backing) || card.general && m.durability.is_some();
    let from_auras = card.modifiers.iter().filter(|m| m.active && m.from_aura && m.ty == T::Modifier && !is_counted(m));
    let counts = |index: u32| card.modifiers.iter().any(|m| m.index == index && m.ty == T::ModifierApplyModifiersToSelfByDynamicBoardCount);
    let company = card.modifiers.iter().filter(|m| m.active && m.ty == T::Modifier && m.parent.is_some_and(counts));
    let company: i32 = company.filter_map(|m| m.buff_of(Stat::Atk)).sum();
    let from_auras: i32 = from_auras.filter_map(|m| m.buff_of(Stat::Atk)).sum();
    // Whatever replaces a General's stats for good is as if printed on it.
    let for_good =
        |m: &&duelyst_kernel::types::Modifier| m.active && m.ty == T::Modifier && m.removable == Some(false) && m.rebased == [Stat::Atk, Stat::MaxHp];
    // So are attack and health that changed places, and those of a unit that came back on our side.
    let absolute = |m: &&duelyst_kernel::types::Modifier| m.active && m.removable == Some(false) && m.absolute == [Stat::Atk, Stat::MaxHp];
    let printed = |stat: Stat, or: i32| {
        if let Some(value) = card.modifiers.iter().filter(absolute).filter_map(|m| m.buff_of(stat)).next_back() {
            return value.into();
        }
        let replaced = card.modifiers.iter().filter(|_| card.general).filter(for_good).filter_map(|m| m.buff_of(stat)).next_back();
        replaced.unwrap_or(or).into()
    };
    // The engine keeps count of attack below 0, and so does the model. See `State::atk`.
    let lessens = |m: &&duelyst_kernel::types::Modifier| m.active && m.buff_of(Stat::Atk).is_some_and(|by| by < 0);
    traits.lessened = !traits.still && card.modifiers.iter().any(|m| lessens(&m));
    let below = if traits.lessened {
        if traits.rearmed || card.modifiers.iter().filter(lessens).any(|m| m.from_aura) {
            return Err(format!("{}: less attack, in a way that isn't known", definition.name));
        }
        let all = card.modifiers.iter().filter(|m| m.active).filter_map(|m| m.buff_of(Stat::Atk));
        (definition.atk + all.sum::<i32>()).min(0)
    } else {
        0
    };
    let ready = !card.exhausted && mine && state.current == me;
    // A move counts as an attack given up, unless it is the first, and an attack as a move. So there are two rounds.
    // For a unit that can only do so on their half this says how often it has moved and attacked, wherever it stands.
    let again = rounds == 2 && card.attacks_made == 0 && card.moves_made <= 1;
    let rounds_over = if again { 0 } else { rounds - 1 };
    let gives = |index: u32| card.modifiers.iter().any(|m| m.active && m.index == index && m.ty == T::ModifierCardControlledPlayerModifiers);
    let left = |m: &duelyst_kernel::types::Modifier| match m.ty {
        _ if !m.active || m.triggered || !m.parent.is_some_and(gives) => 0,
        T::PlayerModifierManaModifierOncePerTurn => 1,
        T::PlayerModifierManaModifierXPerTurn => i64::from(m.count.unwrap_or(1) - m.counted().unwrap_or(0)),
        _ => 0,
    };
    let fresh = if traits.forges_times > 0 { state.general(card.owner.expect("an owner")).modifiers.iter().map(left).sum() } else { 0 };
    Ok(Unit {
        id: card.id,
        name: definition.name.clone(),
        general: card.general,
        race: definition.race,
        traits,
        // A puzzle can give a General other health than its card does, which silence leaves as it is.
        printed: Buff { atk: definition.atk.into(), hp: definition.hp.into() },
        base: Buff { atk: printed(Stat::Atk, definition.atk), hp: printed(Stat::MaxHp, card.base_hp.unwrap_or(definition.hp)) },
        arrives: Arrives::Already,
        like: Vec::new(),
        at: Some(tile_at(card.at)),
        mine,
        hears_first: state.player(me).receivers.contains(&ix),
        atk: if traits.still {
            0
        } else {
            (stats.atk + below
                - banded
                - worn
                - backed
                - from_auras
                - company
                - infiltrating
                - if traits.bonded { stats.hp - definition.atk } else { 0 })
            .into()
        },
        hp: stats.hp.into(),
        max_hp: stats.max_hp.into(),
        // The enemy's can only become ours too tired to do anything.
        moved: !ready || card.moves_made > rounds_over || card.attacks_made > rounds_over,
        attacked: !ready || card.attacks_made > rounds_over,
        again,
        fresh,
        new: card.arrived == Some(state.turn),
        inside: card.modifiers.iter().filter(|m| m.active && is_egg_with_something(m.ty) && m.summon_with.is_empty()).find_map(|m| m.summon),
        full: card.modifiers.iter().any(|m| m.active && is_egg_with_something(m.ty)),
        egg: false,
        hatches: false,
        renewed: None,
        most_atk: 0,
        most_hp: 0,
    })
}

/// A mana tile that hasn't been used.
/// All that this player can still spend in this turn, with the tiles on the board.
pub fn most_mana_now(state: &GameState, player: Player) -> i64 {
    i64::from(available_mana(state, player)) + state.board_cards().filter(|(_, card)| has_mana(card)).count() as i64
}
fn has_mana(card: &Card) -> bool {
    card.kind == Kind::Tile && matches!(&card.modifiers[..], [m] if m.ty == T::ModifierCollectableBonusMana)
}
/// A mana tile without its mana: it stays on the board.
fn is_used_up(definition: &Definition, tile: &Card) -> bool {
    matches!(&definition.abilities[..], [one] if one.ty == T::ModifierCollectableBonusMana) && tile.modifiers.is_empty()
}

/// What can still be gained in this turn from what hatches: once for each card that does it, also for those that bring it back.
fn for_hatching(engine: &Engine, state: &GameState) -> i64 {
    let (ctx, us) = (&engine.context, state.player(state.current));
    let gives = |rule: &Rule| rule.does().find_map(|does| if let Does::Egg { mana } = does { Some(*mana) } else { None }).unwrap_or(0);
    let cast = state.spells_cast.last().copied();
    let held = us.hand.iter().flatten().chain(&us.deck).filter_map(|&card| rule_of(ctx, state.card(card).id).ok());
    let mut held: Vec<Rule> = held.collect();
    let before = cast.and_then(|card| rule_of(ctx, state.card(card).id).ok());
    // A card that takes the enemy's hand brings what is in there.
    if held.iter().chain(&before).any(|rule| rule.does().any(|does| *does == Does::StealHand)) {
        let theirs = state.player(1 - state.current).hand.iter().flatten();
        held.extend(theirs.filter_map(|&card| rule_of(ctx, state.card(card).id).ok()));
    }
    let before = before.map_or(0, |rule| gives(&rule));
    let each = held.iter().map(gives).max().unwrap_or(0).max(before);
    let back = held.iter().filter(|rule| rule.gambit == Some(Gambit::RetrieveSpell)).count();
    let cards = held.iter().filter(|rule| gives(rule) > 0).count() + back;
    // The first of them has to put something in an egg, if nobody is in one.
    let is_full = state.board_cards().any(|(_, card)| card.modifiers.iter().any(|m| m.active && is_egg_with_something(m.ty)));
    each * (cards as i64 - i64::from(!is_full)).max(0)
}

/// A kind of Shadow Creep. As our turn ends, it hurts an enemy that stands on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Creep {
    pub id: u32,
    pub damage: i64,
    /// So much more for each other tile of this kind that we have.
    pub for_each: i64,
}
/// Shadow Creep, and nothing more.
fn creep_of(definition: &Definition) -> Option<Creep> {
    let mut creep = Creep { id: definition.id, damage: 0, for_each: 0 };
    for spec in &definition.abilities {
        match (spec.ty, &spec.aura) {
            (T::ModifierStackingShadows, None) if creep.damage == 0 => creep.damage = spec.amount.unwrap_or(1).into(),
            (T::ModifierStackingShadowsDebuff, _) => {}
            (T::ModifierStackingShadowsBonusDamageEqualNumberTiles, None) if creep.for_each == 0 => creep.for_each = 1,
            (T::Modifier, Some(aura)) if creep.for_each == 0 && aura.to == Side::Ally && aura.radius >= COLUMNS => {
                let is_own = aura.kind == Some(Kind::Tile) && aura.only.as_deref() == Some(&[definition.id]) && aura.reaches.is_empty();
                let [bonus] = &aura.grants[..] else { return None };
                if !is_own || bonus.ty != T::ModifierStackingShadowsBonusDamage || !bonus.duelyst2 {
                    return None;
                }
                creep.for_each = bonus.amt().into();
            }
            _ => return None,
        }
    }
    (definition.kind == Kind::Tile && creep.damage > 0).then_some(creep)
}
fn is_creep(definition: &Definition) -> bool {
    creep_of(definition).is_some()
}

/// The attack that a card has from one of its own modifiers.
fn attack_from(card: &Card, index: u32) -> i32 {
    card.modifiers.iter().filter(|m| m.active && m.parent == Some(index)).filter_map(|m| m.buff_of(Stat::Atk)).sum()
}

fn worn_by(state: &GameState, player: Player) -> Known<Vec<Worn>> {
    let general = state.general(player);
    let each = worn_artifacts(state, general).into_iter().map(|(card, parts)| {
        let id = card.map(|card| state.card(card).id);
        let mut one = Worn { gives: Artifact::default(), durability: i64::MAX, kind: None, left_by: None, used: false, reaped: 0, id };
        for (place, m) in general.modifiers.iter().filter(|m| parts.contains(&m.index)).enumerate() {
            one.durability = one.durability.min(m.durability.expect("durability").into());
            learn_artifact(&mut one.gives, m, place == 0)?;
            one.used |= m.ty == T::ModifierAbsorbDamage && m.used;
            if m.ty == T::ModifierDeathWatchBuffSelf {
                one.reaped += i64::from(attack_from(general, m.index));
            }
        }
        Ok(one)
    });
    each.collect()
}

struct ToCome {
    kinds: Vec<Copies>,
    deck: Vec<usize>,
    bloodbound: Option<usize>,
    built: Option<usize>,
    their_hand: Vec<usize>,
    collectors: usize,
    endless: bool,
}

/// How many parts of MECHAZ0R a player has. Each that was built has used up five.
fn parts_of(state: &GameState, player: Player) -> i64 {
    mechaz0r_progress(state.general(player), false).into()
}

fn makes_cheaper_cards(traits: &Traits) -> bool {
    traits.makes_cheaper() || traits.forges || traits.forges_times > 0
}

/// Every kind of card that can come to hand, those that are drawn, and which kind is the Bloodbound Spell.
fn cards_to_come(engine: &Engine, state: &GameState, units: &[Unit]) -> Known<ToCome> {
    let (ctx, me) = (&engine.context, state.current);
    let us = state.player(me);
    let mut kinds: Vec<Copies> = Vec::new();
    let dearer: i64 = state.general(me).modifiers.iter().filter(|m| m.active).filter_map(|m| dearer_by(m)).sum();
    let place_of = |kinds: &mut Vec<Copies>, id: u32| -> Known<usize> {
        if let Some(place) = kinds.iter().position(|kind| kind.rule.id == id) {
            return Ok(place);
        }
        let mut rule = rule_of(ctx, id)?;
        if rule.is_spell() {
            rule.cost += dearer;
        }
        kinds.push(Copies { rule: Rc::new(rule), in_hand: 0, most: 0, units: Vec::new() });
        Ok(kinds.len() - 1)
    };
    let makes_cheaper = |rule: &Rule| {
        let works = |unit: &&Unit| unit.mine && (unit.fresh > 0 || unit.traits.forges) && unit.traits.forges_for.has(rule);
        units.iter().filter(works).count() as i32
    };
    let cheapens = units.iter().filter(|unit| unit.traits.cheapens && unit.mine).count() as i64;
    // On our General: our next spell is cheaper, and whether that can be the Bloodbound Spell.
    let thrift = state.general(me).modifiers.iter().filter(|m| m.active).find_map(|m| thrift_of(m));
    let (thrift, thrift_reaches) = (i32::from(thrift.is_some()), i32::from(thrift == Some(true)));
    let mut coming = Vec::new();
    let (mut built, mut their_hand) = (None, Vec::new());
    let mut retrievals = 0;
    // Whoever of ours can go back to the hand, and how many cards can do that. A card that the model can't play isn't among them.
    let (mut bodies, mut returners) = (BTreeSet::new(), 0);
    // The card that gives a copy of one of ours, if it can be played. Once, as a copy of that card itself would give the next one.
    let mut keeper = None;
    let theirs: Vec<u32> = units.iter().filter(|unit| !unit.mine && !unit.general).map(|unit| unit.id).collect();
    let mut fresh_bodies: Vec<u32> = units.iter().filter(|unit| unit.mine && !unit.general).map(|unit| unit.id).collect();
    // A unit on the board can leave another that isn't printed on its card.
    let left = units.iter().filter(|unit| unit.mine).filter_map(|unit| unit.traits.leaves);
    fresh_bodies.extend(left.filter(|&left| ctx.definition(left).kind == Kind::Unit));
    // An artifact that we wear can bring one too.
    fresh_bodies.extend(worn_by(state, me)?.iter().filter_map(|worn| worn.gives.spawns));
    let mana = most_mana_now(state, me) + for_hatching(engine, state);
    // Those that there is no mana for, unless something can make minions cheaper.
    let discount = units.iter().filter(|unit| unit.mine).map(|unit| unit.traits.discount).sum::<i64>();
    // Those that wait to make cards cheaper are refused with such a card, also with one that comes back to the hand later.
    let mut cheap = discount > 0 || units.iter().any(|unit| unit.traits.flash || unit.traits.makes_cheaper());
    let mut too_dear = Vec::new();
    for card in state.hand_of(me) {
        let card = state.card(card);
        let kind = place_of(&mut kinds, held_id(card))?;
        let rule = &kinds[kind].rule;
        let flash = if units.iter().any(|unit| unit.mine && unit.traits.flash) { FLASH } else { 0 };
        let less = match () {
            () if rule.is_spell() => (makes_cheaper(rule) + thrift).min(rule.cost as i32),
            () if rule.is_unit => (flash + cheapens + discount + i64::from(makes_cheaper(rule))).min(rule.cost) as i32,
            () => makes_cheaper(rule).min(rule.cost as i32),
        };
        if i64::from(cost_of(ctx, card) + less) != rule.cost {
            return Err(format!("{}: a changed cost", rule.name));
        }
        kinds[kind].in_hand += 1;
        coming.push(kind);
    }
    let hand = coming.len() as i64;
    // The Bloodbound Spell is played like a card from the hand, but takes no place in it.
    let mut bloodbound = None;
    if let Some(spell) = us.spell.filter(|_| us.spell_active) {
        let card = state.card(spell);
        let before = kinds.len();
        let kind = place_of(&mut kinds, card.id)?;
        let discount = thrift_reaches.min(kinds[kind].rule.cost as i32);
        if kind < before || i64::from(cost_of(ctx, card) + discount) != kinds[kind].rule.cost {
            return Err(format!("{}: a Bloodbound Spell with a changed cost, or also in hand", kinds[kind].rule.name));
        }
        kinds[kind].in_hand += 1;
        coming.push(kind);
        bloodbound = Some(kind);
    }
    let deck = us.deck.iter().rev().map(|&card| place_of(&mut kinds, state.card(card).id)).collect::<Known<Vec<usize>>>()?;
    // Only those that can be drawn, by cards that may themselves have to be drawn.
    let (mut played, mut drawn, mut gained) = (0, 0, 0);
    // The enemy's hand in place of ours, and what played minions bring only then: the place they left was in the hand before.
    let (mut stolen, mut later) = (None, 0);
    // Ours that draw when they die. An empty deck gives nothing, and does no harm.
    let mut draws: i64 = units.iter().filter(|unit| unit.mine).map(|unit| unit.traits.wills).sum();
    gained += draws;
    // Blows can draw the whole deck. After that they draw nothing.
    let mut blows = units.iter().any(|unit| unit.traits.scholar > 0 && unit.mine);
    let mut all_drawn = blows;
    if all_drawn {
        coming.extend(&deck);
        drawn = deck.len();
    }
    while drawn < deck.len().min(draws as usize) {
        coming.push(deck[drawn]);
        drawn += 1;
    }
    // Ours that give a card for each spell that does damage, also those that are played or taken by then.
    let each = |copies: &Copies| std::iter::repeat_n(copies.rule.printed(), copies.in_hand.max(1) as usize);
    let of_hand = kinds.iter().filter(|copies| copies.rule.is_unit).flat_map(each).map(|id| ctx.definition(id));
    let of_hand: Vec<u32> = of_hand.filter_map(|card| traits_of(card).ok()?.collects).collect();
    // Also with a spell that only comes back.
    let last = state.spells_cast.last().and_then(|&card| rule_of(ctx, state.card(card).id).ok());
    let can = |wanted: fn(&Does) -> bool| kinds.iter().map(|copies| &*copies.rule).chain(&last).any(|rule| rule.does().any(wanted));
    let takes = can(|does| does.changes_sides() || matches!(does, Does::Take(_)));
    let hatches = can(|does| matches!(does, Does::Egg { .. }));
    let hatched = |unit: &Unit| traits_of(ctx.definition(unit.inside.filter(|_| hatches)?)).ok()?.collects;
    let of_board = units.iter().filter(|unit| unit.mine || takes);
    // Whoever is taken comes back as its card says, also if it was silenced.
    let again = |unit: &Unit| if takes && !unit.mine { traits_of(ctx.definition(unit.id)).ok()?.collects } else { None };
    let mut gifts: Vec<u32> = of_board.filter_map(|unit| unit.traits.collects.or_else(|| hatched(unit)).or_else(|| again(unit))).collect();
    gifts.extend(of_hand);
    let gifts = gifts.into_iter().map(|id| place_of(&mut kinds, id)).collect::<Known<Vec<usize>>>()?;
    let (mut given_by_gifts, mut endless) = (0, false);
    // Ours that come back to the hand when they die, and those that they come back as.
    let returning: Vec<u32> = units.iter().filter(|unit| unit.mine).filter_map(|unit| unit.traits.returns).collect();
    gained += returning.len() as i64;
    for id in returning {
        coming.push(place_of(&mut kinds, id)?);
    }
    while played < coming.len() {
        let kind = coming[played];
        let rule = kinds[kind].rule.clone();
        if rule.is_kept() && !can_be_kept(ctx, rule.id) {
            return Err(format!("{}: a copy in the hand that does more than the model knows", rule.name));
        }
        if rule.is_unit && kinds[kind].most == 0 && traits_of(ctx.definition(rule.printed()))?.returns.is_some() {
            // Each time it is played costs mana, so there is an end to it.
            if rule.cost == 0 || traits_of(ctx.definition(rule.printed()))?.returns != Some(rule.printed()) {
                return Err(format!("{}: a card for a death, without an end", rule.name));
            }
            coming.extend(std::iter::repeat_n(kind, (mana / rule.cost - 1).max(0) as usize));
        }
        for does in rule.does() {
            match does {
                Does::Transform(id) | Does::Summon(id) | Does::SummonInFrontOfEnemies(id) | Does::Scatter(id, _) => fresh_bodies.push(*id),
                Does::Take(_) | Does::Exchange | Does::Convert | Does::SourceBecomesCopy => fresh_bodies.extend(&theirs),
                _ => {}
            }
        }
        if rule.is_unit {
            fresh_bodies.push(rule.printed());
        }
        fresh_bodies.extend(rule.artifact.as_ref().and_then(|gives| gives.spawns));
        let returns =
            rule.stages.iter().any(|stage| stage.does.contains(&Does::ReturnToHand) && !matches!(stage.pick, Pick::Unit { side: Side::Enemy, .. }));
        let mut back = Vec::new();
        if returns {
            returners += 1;
            back.extend(&bodies);
        }
        if rule.does().any(|does| *does == Does::CopyToHand) {
            if keeper.is_some() || units.iter().any(|unit| unit.id == rule.printed()) {
                return Err(format!("{}: more than one", rule.name));
            }
            keeper = Some(rule.id);
            back.extend(bodies.iter().map(|&id| kept(id)).filter(|&id| can_be_kept(ctx, id)));
        }
        if returners > 0 || rule.is_unit || !fresh_bodies.is_empty() {
            while let Some(id) = fresh_bodies.pop() {
                let is_known = rule_of(ctx, id).is_ok() && traits_of(ctx.definition(id)).is_ok();
                if !is_known || !bodies.insert(id) {
                    continue;
                }
                fresh_bodies.extend(traits_of(ctx.definition(id))?.leaves.filter(|&left| ctx.definition(left).kind == Kind::Unit));
                back.extend(std::iter::repeat_n(id, returners));
                if keeper.is_some_and(|keeper| keeper != id) && can_be_kept(ctx, id) {
                    back.push(kept(id));
                }
            }
        }
        cheap |= rule.is_unit && traits_of(ctx.definition(rule.printed()))?.makes_cheaper()
            || rule.does().any(|does| matches!(does, Does::Flash | Does::Discount(_)));
        for id in back {
            let kind = place_of(&mut kinds, id)?;
            let cost = kinds[kind].rule.cost;
            let already = coming.iter().filter(|&&other| other == kind).count() as i64;
            if cost == 0 || already < mana / cost {
                coming.push(kind);
            } else {
                too_dear.push(kind);
            }
        }
        if cheap {
            coming.append(&mut too_dear);
        }
        // Each spell that can have been the last one comes once more for each of those that bring it back.
        if rule.is_spell() && kinds[kind].most == 0 {
            coming.extend(std::iter::repeat_n(kind, retrievals));
        }
        if rule.gambit == Some(Gambit::RetrieveSpell) {
            retrievals += 1;
            coming.extend((0..kinds.len()).filter(|&kind| kinds[kind].rule.is_spell() && kinds[kind].most > 0));
            // It can also be one from before.
            if let Some(&last) = state.spells_cast.last() {
                let last = place_of(&mut kinds, state.card(last).id)?;
                if kinds[last].most == 0 {
                    coming.push(last);
                }
            }
        }
        played += 1;
        kinds[kind].most += 1;
        if played > 40 {
            return Err(format!("{}: no end of cards", rule.name));
        }
        let wills = if rule.is_unit { traits_of(ctx.definition(rule.printed()))?.wills } else { 0 };
        draws += rule.draws() + wills;
        blows |= rule.does().any(|does| *does == Does::Scholar);
        // Some can come from anywhere in the deck.
        let fetched = rule.fetches().map_or(0, |(_, count)| count);
        all_drawn |= blows || fetched > 0;
        if rule.does().any(|does| *does == Does::StealHand) {
            // A second one brings back the same, or what has been added by then.
            their_hand.clear();
            for card in state.hand_of(1 - me) {
                let card = state.card(card);
                if cost_of(ctx, card) != ctx.definition(card.id).cost {
                    return Err(format!("{}: a changed cost in the enemy's hand", ctx.definition(card.id).name));
                }
                their_hand.push(place_of(&mut kinds, card.id)?);
            }
            let theirs = || units.iter().filter(|unit| !unit.mine);
            if parts_of(state, 1 - me) + theirs().map(|unit| unit.traits.parts).sum::<i64>() >= PARTS {
                let id = theirs().find_map(|unit| unit.traits.builds).ok_or("more parts of MECHAZ0R than it takes")?;
                built = Some(place_of(&mut kinds, id)?);
            }
            let cards = their_hand.iter().copied().chain(built);
            if bloodbound.is_some_and(|spell| cards.clone().any(|kind| kind == spell)) {
                return Err("our Bloodbound Spell in the enemy's hand".into());
            }
            coming.extend(cards.clone());
            stolen = Some(cards.count() as i64);
        }
        let copies = rule.does().any(|does| *does == Does::CopyToHand);
        let mut added =
            i64::from(returns) + i64::from(copies) + rule.draws() + fetched + wills + i64::from(rule.gambit == Some(Gambit::RetrieveSpell));
        if rule.is_spell() && rule.does().any(Does::hurts) {
            // What is given is such a spell too, and gives the next one. So its mana is the limit, or if that isn't one then this is, and the
            // model doesn't know what comes after that.
            const MOST_GIFTS: i64 = 16;
            let goes_on = if gifts.contains(&kind) {
                let is_cheaper = |unit: &Unit| makes_cheaper_cards(&unit.traits) || unit.fresh > 0;
                let can_be_free = cheap || thrift > 0 || rule.cost == 0 || units.iter().any(is_cheaper);
                endless |= can_be_free;
                given_by_gifts += 1;
                given_by_gifts <= if can_be_free { MOST_GIFTS } else { mana / rule.cost }
            } else {
                true
            };
            if goes_on {
                coming.extend(&gifts);
            }
            added += gifts.len() as i64;
        }
        for (id, count) in rule.gives() {
            let kind = place_of(&mut kinds, id)?;
            coming.extend(std::iter::repeat_n(kind, count as usize));
            added += count;
        }
        // Every card but the Bloodbound Spell leaves a free place.
        let freed = i64::from(bloodbound != Some(kind));
        gained += (added - freed).max(0);
        let returns = i64::from(rule.is_unit && traits_of(ctx.definition(rule.printed()))?.returns.is_some());
        later += (added - wills - freed).max(0) + wills + returns - (added - freed).max(0);
        while drawn < if all_drawn { deck.len() } else { deck.len().min(draws as usize) } {
            coming.push(deck[drawn]);
            drawn += 1;
        }
    }
    if blows {
        gained += deck.len() as i64;
    }
    let largest_hand = gained + hand.max(stolen.map_or(0, |stolen| stolen + later));
    if largest_hand > ctx.rules.hand_size as i64 {
        return Err("a hand that can get too full".into());
    }
    // Found only after those were counted.
    let is_cheaper = |rule: &Rule| {
        let by_unit = rule.is_unit && traits_of(ctx.definition(rule.printed())).is_ok_and(|traits| makes_cheaper_cards(&traits));
        by_unit || rule.does().any(|does| matches!(does, Does::Thrift { .. }))
    };
    endless |= given_by_gifts > 0 && kinds.iter().any(|copies| is_cheaper(&copies.rule));
    Ok(ToCome { kinds, deck: deck[..drawn].to_vec(), bloodbound, built, their_hand, collectors: gifts.len(), endless })
}

/// Whether the model knows the card that `Does::CopyToHand` gives for this unit. An egg would still have something in it.
fn can_be_kept(ctx: &duelyst_kernel::queries::Context, id: u32) -> bool {
    let id = printed_id(id);
    !is_egg(id) && rule_of(ctx, id).is_ok() && traits_of(ctx.definition(id)).is_ok_and(|traits| traits.returns.is_none())
}

/// The units that the cards can bring, and their artifacts.
fn add_newcomers(engine: &Engine, units: &mut Vec<Unit>, kinds: &mut [Copies], artifacts: &mut Vec<Worn>) -> Known<()> {
    let ctx = &engine.context;
    let already = units.len();
    for (kind, copies) in kinds.iter_mut().enumerate() {
        let rule = copies.rule.clone();
        if let Some(gives) = rule.artifact {
            if copies.most > 1 {
                return Err(format!("{}: more than one", rule.name));
            }
            artifacts.extend((0..copies.most).map(|_| Worn {
                gives,
                durability: 0,
                kind: Some(kind),
                left_by: None,
                used: false,
                reaped: 0,
                id: Some(rule.id),
            }));
        }
        if rule.is_unit {
            for copy in 0..copies.most as usize {
                copies.units.push(units.len());
                let mut new = newcomer(ctx.definition(rule.printed()), Arrives::Played { kind, copy })?;
                if rule.is_kept() {
                    (new.base, new.atk, new.max_hp) = (KEPT_STATS, KEPT_STATS.atk, KEPT_STATS.hp);
                    new.traits.rearmed = true;
                }
                units.push(new);
            }
        }
        if let Some((id, times)) = rule.summons() {
            for nth in (0..copies.most).flat_map(|_| 0..times) {
                copies.units.push(units.len());
                units.push(newcomer(ctx.definition(id), Arrives::Summoned { nth })?);
            }
        }
        if let Some((id, count)) = rule.scatters() {
            for nth in (0..copies.most).flat_map(|_| 0..count) {
                copies.units.push(units.len());
                units.push(newcomer(ctx.definition(id), Arrives::Scattered { nth })?);
            }
        }
        for does in rule.does() {
            if let Does::SummonInFrontOfEnemies(id) = does {
                if copies.most > 1 {
                    return Err(format!("{}: more than one", rule.name));
                }
                for unit in 0..already {
                    if !units[unit].mine {
                        units.push(newcomer(ctx.definition(*id), Arrives::InFrontOf { kind, unit })?);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Whether a tile has no more than its card says, but for what creep of its own kind gives it.
fn is_as_printed(definition: &Definition, tile: &Card) -> bool {
    let is_given = |m: &&duelyst_kernel::types::Modifier| m.from_aura && m.ty == T::ModifierStackingShadowsBonusDamage;
    let by_others = tile.modifiers.iter().filter(is_given).count();
    let gives = creep_of(definition).is_some_and(|creep| creep.for_each > 0);
    tile.modifiers.len() - by_others == definition.abilities.len() && (gives || by_others == 0)
}

/// The units that others leave where they die, and those that they leave in turn.
fn add_those_left(engine: &Engine, units: &mut Vec<Unit>) -> Known<()> {
    const MOST: usize = 80;
    let mut next = 0;
    while next < units.len() {
        let (unit, mine) = (next, units[next].mine);
        next += 1;
        if let Some(left) = units[unit].traits.fells
            && !(mine && is_creep(engine.context.definition(left)))
        {
            return Err(format!("{}: something other than our Shadow Creep where it kills", units[unit].name));
        }
        let Some(left) = units[unit].traits.leaves else { continue };
        let card = engine.context.definition(left);
        if card.kind == Kind::Unit {
            (units[unit].traits.leaves, units[unit].traits.leaves_unit) = (None, Some(left));
            let new = newcomer(card, Arrives::LeftBy { unit })?;
            let ready = mine && new.traits.rush;
            let mut new = Unit { mine, hears_first: mine, moved: !ready, attacked: !ready, ..new };
            // An egg hatches in a turn to come.
            new.traits.later |= new.traits.rooted;
            units.push(new);
        } else if !is_creep(card) || !mine {
            return Err(format!("{}: it leaves something other than a unit or our Shadow Creep", units[unit].name));
        }
        if units.len() > MOST {
            return Err("no end of units".into());
        }
    }
    Ok(())
}

/// An egg with a unit in it is that unit, as long as nothing else has been given to the egg, other than its stats when it was taken.
fn look_inside(engine: &Engine, unit: &mut Unit) {
    let Some(card) = unit.inside.map(|id| engine.context.definition(id)) else { return };
    if unit.traits != (Traits { later: true, rooted: true, rearmed: unit.traits.rearmed, ..Traits::default() }) {
        return;
    }
    if let Ok(new) = newcomer(card, unit.arrives) {
        // Whatever the model doesn't follow once it has hatched is left out.
        let traits = if can_hatch(engine, &new) { new.traits } else { Traits::default() };
        let traits = Traits { later: true, ..traits };
        *unit = Unit {
            id: new.id,
            name: new.name,
            race: new.race,
            // What it was given when it was taken is there for good.
            base: if unit.traits.rearmed { unit.base } else { new.base },
            printed: new.printed,
            traits,
            egg: true,
            again: new.again,
            fresh: new.fresh,
            ..unit.clone()
        };
    }
}
/// Whether the model knows all that a unit can do once it has hatched: it comes to the board then, after all others, and has nothing
/// but what its card says. So it is left out whether anything depends on the order.
fn can_hatch(engine: &Engine, unit: &Unit) -> bool {
    let card = engine.context.definition(unit.id);
    let Ok(printed) = traits_of(card) else { return false };
    let Traits { provoke, ranged, frenzy, blast, flying, warded, backstab, hampers, waits, collects, later, .. } = printed;
    let known = Traits { provoke, ranged, frenzy, blast, flying, warded, backstab, hampers, waits, collects, later, ..Traits::default() };
    printed == known && Traits { later, ..unit.traits } == printed && (unit.base == unit.printed || unit.egg || unit.arrives == Arrives::Taken)
}

/// What a card says of those abilities that a unit can also be given, or lose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Renewed {
    pub provoke: bool,
    pub frenzy: bool,
    pub blast: bool,
    pub flying: bool,
    pub warded: bool,
}
/// What a unit has once it is renewed, if the model knows that. It comes to the board then, after all others, so as in `can_hatch()` what
/// depends on the order is left out. All else that it can do has to be what its card says already, as the model never adds that.
fn renewed(engine: &Engine, unit: &Unit) -> Option<Renewed> {
    let printed = traits_of(engine.context.definition(unit.id)).ok().filter(|_| !is_egg(unit.id) && !unit.egg && !unit.full)?;
    let Traits { provoke, frenzy, blast, flying, warded, ranged, backstab, hampers, waits, collects, rush, slow, .. } = printed;
    let known = Traits { provoke, frenzy, blast, flying, warded, ranged, backstab, hampers, waits, collects, rush, slow, ..Traits::default() };
    // An artifact can make it do something as a later turn starts. It isn't known to end if that breaks, which only makes the model careful.
    let Traits { rearmed, resized, lessened, silenced, later, .. } = printed;
    let now = Traits { provoke, frenzy, blast, flying, warded, rearmed, resized, lessened, silenced, later, ..unit.traits };
    (printed == known && now == printed).then_some(Renewed { provoke, frenzy, blast, flying, warded })
}

/// The units that cards bring in the place of others: for each copy of a card one on each side, where any can be chosen.
fn add_transformed(engine: &Engine, units: &mut Vec<Unit>, kinds: &[Copies]) -> Known<()> {
    let does = kinds.iter().filter(|copies| copies.most > 0).flat_map(|copies| copies.rule.stages.iter().map(move |stage| (copies.most, stage)));
    let mut found = does.filter_map(|(most, stage)| match stage.does[..] {
        [Does::Transform(card)] => Some((most, stage, card)),
        _ => None,
    });
    let Some((most, stage, card)) = found.next() else { return Ok(()) };
    if found.next().is_some() {
        return Err("two different cards that transform units".into());
    }
    let Pick::Unit { side, .. } = stage.pick else { return Err("a unit transformed without being chosen".into()) };
    let card = engine.context.definition(card);
    let new = newcomer(card, Arrives::Becomes)?;
    if new.traits != (Traits { provoke: new.traits.provoke, hides: new.traits.hides, ..Traits::default() }) {
        return Err(format!("{}: a unit transformed into one with abilities", card.name));
    }
    for (mine, other) in [(true, Side::Enemy), (false, Side::Ally)] {
        if side != other {
            units.extend((0..most).map(|_| Unit { mine, hears_first: mine, moved: false, attacked: false, ..new.clone() }));
        }
    }
    Ok(())
}

/// The units that come back on our side when a card kills an enemy: for each copy of the card one of each kind.
fn add_taken(engine: &Engine, units: &mut Vec<Unit>, kinds: &[Copies]) -> Known<()> {
    let theirs: BTreeSet<u32> = units.iter().filter(|unit| !unit.mine && !unit.general).map(|unit| unit.id).collect();
    for copies in kinds {
        for does in copies.rule.does() {
            let Does::Take(buff) = *does else { continue };
            for &id in &theirs {
                let new = Unit { base: buff, atk: buff.atk, max_hp: buff.hp, ..newcomer(engine.context.definition(id), Arrives::Taken)? };
                units.extend((0..copies.most).map(|_| new.clone()));
            }
        }
    }
    Ok(())
}

/// Two for each unit of ours that a card can copy.
fn add_clones(units: &mut Vec<Unit>, kinds: &[Copies]) -> Known<()> {
    let mut found = kinds.iter().enumerate().filter(|(_, copies)| copies.most > 0 && copies.rule.clones());
    let Some((kind, copies)) = found.next() else { return Ok(()) };
    if copies.most > 1 || found.next().is_some() {
        return Err(format!("{}: more than one", copies.rule.name));
    }
    for unit in (0..units.len()).filter(|&unit| units[unit].mine && !units[unit].general).collect::<Vec<_>>() {
        for nth in 0..2 {
            let ready = units[unit].traits.rush;
            let arrives = Arrives::CloneOf { kind, unit, nth };
            let fresh = units[unit].traits.forges_times;
            units.push(Unit {
                arrives,
                at: None,
                fresh,
                hears_first: true,
                new: true,
                hp: 0,
                moved: !ready,
                attacked: !ready,
                ..units[unit].clone()
            });
        }
    }
    Ok(())
}

/// Whom a card of this kind can become a copy of: only enemies, or any minion.
fn side_to_copy(copies: &Copies) -> Option<Side> {
    let stage = copies.rule.stages.iter().find(|stage| copies.most > 0 && stage.does.contains(&Does::SourceBecomesCopy))?;
    if let Pick::Unit { side, .. } = stage.pick { Some(side) } else { None }
}
/// For each card that becomes a copy, one unit for all those that only differ in what the model follows, such as health. Those can be copies
/// that another such card has become. What the model doesn't know of a copy of one of ours has none: see `Position::can_become_unknown()`.
fn add_copies(units: &mut Vec<Unit>, kinds: &[Copies]) -> Known<()> {
    let first = units.len();
    for (kind, copies) in kinds.iter().enumerate() {
        let Some(side) = side_to_copy(copies) else { continue };
        if copies.most > 1 {
            return Err(format!("{}: more than one", copies.rule.name));
        }
        for unit in 0..first {
            let other = &units[unit];
            let is_enemy = !other.mine && other.arrives == Arrives::Already;
            let is_itself = copies.units.contains(&unit);
            if other.general || is_itself || !(is_enemy || side != Side::Enemy && is_usual_to_copy(&other.traits)) {
                continue;
            }
            let arrives = Arrives::CopyOf { kind };
            let (atk, max_hp, other) = (other.atk, other.max_hp, other.clone());
            let place = (first..units.len()).find(|&new| units[new].arrives == arrives && has_same_card(&units[new], &other));
            if let Some(place) = place {
                let new = &mut units[place];
                new.like.push(unit);
                (new.atk, new.max_hp) = (new.atk.max(atk), new.max_hp.max(max_hp));
                continue;
            }
            let ready = other.traits.rush;
            units.push(Unit {
                arrives,
                like: vec![unit],
                at: None,
                mine: true,
                hears_first: true,
                new: true,
                hp: 0,
                moved: !ready,
                attacked: !ready,
                ..other
            });
        }
    }
    // What one of these cards has become, another can copy, if it isn't only for enemies.
    for new in first..units.len() {
        let Arrives::CopyOf { kind } = units[new].arrives else { continue };
        if side_to_copy(&kinds[kind]) == Some(Side::Enemy) {
            continue;
        }
        let is_other = |&other: &usize| units[other].arrives != units[new].arrives && has_same_card(&units[other], &units[new]);
        let others: Vec<usize> = (first..units.len()).filter(is_other).collect();
        units[new].like.extend(others);
    }
    // What a copy leaves is its own: see `add_those_left()`.
    for new in &mut units[first..] {
        if let Some(left) = new.traits.leaves_unit.take() {
            new.traits.leaves = Some(left);
        }
    }
    Ok(())
}
/// Whether one copy can stand for both: all else about them is part of the state.
fn has_same_card(a: &Unit, b: &Unit) -> bool {
    (a.id, a.traits, a.base, a.inside, a.full, a.egg) == (b.id, b.traits, b.base, b.inside, b.full, b.egg)
}
/// Whether all that a unit can do has been tried with a copy of one of ours.
fn is_usual_to_copy(traits: &Traits) -> bool {
    let Traits { provoke, frenzy, blast, flying, warded, ranged, hampers, waits, rush, slow, .. } = *traits;
    let Traits { rearmed, lessened, silenced, stunned, later, .. } = *traits;
    let known = Traits { provoke, frenzy, blast, flying, warded, ranged, hampers, waits, rush, slow, ..Traits::default() };
    *traits == Traits { rearmed, lessened, silenced, stunned, later, ..known }
}

/// The artifacts that the enemy General gets when a minion dies. Of ours the model doesn't follow it.
fn equip_those_left(engine: &Engine, units: &mut [Unit], theirs: &mut Vec<Worn>) -> Known<()> {
    for (u, unit) in units.iter_mut().enumerate() {
        let Some(id) = unit.traits.equips else { continue };
        if unit.mine {
            stop_at_its_death(unit);
            continue;
        }
        let mut gives = Artifact::default();
        for (place, spec) in engine.context.definition(id).gives.iter().enumerate() {
            learn_artifact(&mut gives, spec, place == 0)?;
        }
        theirs.push(Worn { gives, durability: 0, kind: None, left_by: Some(u), used: false, reaped: 0, id: Some(id) });
    }
    Ok(())
}
fn stop_at_its_death(unit: &mut Unit) {
    unit.traits.equips = None;
    unit.traits.baffles.dies = true;
}

/// How it starts when known rules are refused together, and not a card by itself.
pub const UNTRIED: &str = "not tried together: ";

impl Position {
    /// Reads a state of the engine, for the player whose turn it is.
    pub fn read(engine: &Engine, state: &GameState) -> Known<Position> {
        let ctx = &engine.context;
        let me = state.current;
        let rules = &ctx.rules;
        if (rules.board.columns, rules.board.rows) != (COLUMNS, ROWS) || rules.friendly_fire || !rules.decks_in_order {
            return Err("other rules than a puzzle's".into());
        }
        if me != 0 {
            return Err("the second player's turn".into());
        }
        if state.follow_up.is_some() {
            return Err("a choice that is still open".into());
        }
        let us = state.player(me);
        let mut their_creep = false;
        let (mut units, mut mana_tiles, mut used_tiles, mut creep) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (ix, card) in state.board_cards() {
            match card.kind {
                Kind::Unit => units.push(on_board(engine, state, ix, me)?),
                Kind::Tile if is_used_up(ctx.definition(card.id), card) => used_tiles.push(tile_at(card.at)),
                Kind::Tile if has_mana(card) => mana_tiles.push(tile_at(card.at)),
                Kind::Tile if is_creep(ctx.definition(card.id)) && is_as_printed(ctx.definition(card.id), card) => {
                    // The enemy's hurts nobody in our turn. All that it does is that something can be aimed at it.
                    if card.owner == Some(me) {
                        creep.push((tile_at(card.at), card.id));
                    } else {
                        used_tiles.push(tile_at(card.at));
                        their_creep = true;
                    }
                }
                _ => return Err(format!("{} on the board", ctx.definition(card.id).name)),
            }
        }
        let find = |mine: bool| units.iter().position(|unit| unit.general && unit.mine == mine).ok_or("no General");
        let (general, enemy) = (find(true)?, find(false)?);
        if units.iter().filter(|unit| unit.general).count() != 2 {
            return Err("more than two Generals".into());
        }

        let mut artifacts = worn_by(state, me)?;
        let mut theirs = worn_by(state, 1 - me)?;
        let ToCome { mut kinds, deck, bloodbound, built, their_hand, collectors, endless } = cards_to_come(engine, state, &units)?;
        if kinds.iter().any(|copies| copies.most > 0 && copies.rule.does().any(|does| matches!(does, Does::Egg { .. }))) {
            units.iter_mut().for_each(|unit| look_inside(engine, unit));
        }
        add_newcomers(engine, &mut units, &mut kinds, &mut artifacts)?;
        let spawns: Vec<u32> = artifacts.iter().filter_map(|worn| worn.gives.spawns).collect();
        if let [id, ref more @ ..] = spawns[..] {
            if !more.is_empty() {
                return Err("two artifacts that bring units".into());
            }
            units.push(newcomer(ctx.definition(id), Arrives::Beside)?);
        }
        add_transformed(engine, &mut units, &kinds)?;
        add_taken(engine, &mut units, &kinds)?;
        add_clones(&mut units, &kinds)?;
        add_those_left(engine, &mut units)?;
        add_copies(&mut units, &kinds)?;
        add_those_left(engine, &mut units)?;
        equip_those_left(engine, &mut units, &mut theirs)?;
        // Also those that a death brings.
        for worn in &theirs {
            let known = Artifact {
                atk: worn.gives.atk,
                absorbs: worn.gives.absorbs,
                heals: worn.gives.heals,
                reaps: worn.gives.reaps,
                later: worn.gives.later,
                backstab: worn.gives.backstab,
                banner: worn.gives.banner,
                // Only for attacks in its own turn.
                blast: worn.gives.blast,
                // To their deck.
                reshuffles: worn.gives.reshuffles,
                // Not in ours.
                safe: worn.gives.safe,
                ..Artifact::default()
            };
            if worn.gives != known {
                return Err("an artifact on the enemy General that does something else in our turn".into());
            }
        }
        for unit in units.iter_mut().filter(|unit| !unit.general) {
            unit.hatches = can_hatch(engine, unit);
            unit.renewed = renewed(engine, unit);
        }
        // Whatever else one makes as the turn ends isn't known.
        for unit in &mut units {
            unit.traits.later |= unit.traits.spreads.is_some_and(|id| !is_creep(ctx.definition(id)));
        }
        let left = units.iter().flat_map(|unit| [unit.traits.leaves, unit.traits.fells, unit.traits.shades]).flatten();
        let made = kinds.iter().flat_map(|copies| copies.rule.does()).filter_map(|does| if let Does::Spread(id) = does { Some(*id) } else { None });
        let ids: BTreeSet<u32> = creep.iter().map(|&(_, id)| id).chain(left).chain(made).collect();
        let creeps = ids.into_iter().map(|id| {
            let card = ctx.definition(id);
            creep_of(card).ok_or_else(|| format!("{}: a tile that isn't only Shadow Creep", card.name))
        });
        let creeps = creeps.collect::<Known<Vec<Creep>>>()?;
        let kind_of = |id: u32| creeps.iter().position(|creep| creep.id == id).expect("a kind for each tile");
        let creep = creep.into_iter().map(|(tile, id)| (tile, kind_of(id))).collect();
        let ids = units.iter().map(|unit| unit.id).chain(kinds.iter().map(|copies| copies.rule.printed()));
        let more_replaces = ids.into_iter().any(|id| lets_replace(ctx.definition(id)));
        let theirs_too = more_replaces || replaces_from(state, me) != me;
        // Cards can also come to their deck: from an artifact that breaks, or a minion of ours that dies.
        let theirs_fills = theirs.iter().any(|worn| worn.gives.reshuffles) || units.iter().any(|unit| unit.traits.hampers);
        let has_deck = !us.deck.is_empty() || theirs_too && (theirs_fills || !state.player(1 - me).deck.is_empty());
        let could_replace = (has_deck || artifacts.iter().any(|worn| worn.gives.reshuffles))
            && (more_replaces || us.replaces_made < replaces_allowed(ctx, state, me));
        let (mana, most_mana): (i64, i64) = (available_mana(state, me).into(), mana_limit(ctx, state, me).into());
        let hatching = for_hatching(engine, state);
        // Their hand is counted once.
        let steals: i64 = kinds.iter().filter(|copies| copies.rule.does().any(|does| *does == Does::StealHand)).map(|copies| copies.most).sum();
        if steals > 1 && kinds.iter().any(|copies| copies.rule.does().any(|does| matches!(does, Does::Egg { mana } if *mana > 0))) {
            return Err("mana for what hatches, with a hand that can be taken twice".into());
        }
        let extra_mana = (mana - most_mana).max(0) + hatching;
        // After a choice that was taken back it isn't known.
        let hits = state.damage_this_turn.iter().map(|record| record.total.map(|total| i64::from(total > 0)));
        let hits = hits.sum::<Option<i64>>();
        let mut position = Position {
            units,
            general,
            enemy,
            kinds,
            deck,
            mana,
            most_mana,
            extra_mana,
            hatching,
            egg: if ctx.cards.contains_key(&D2_EGG) { D2_EGG } else { EGG },
            mana_tiles,
            used_tiles,
            their_creep,
            creep,
            creeps,
            knows_end: false,
            curse: Curse::default(),
            worn: artifacts,
            theirs,
            gives_up: false,
            bloodbound,
            parts: parts_of(state, 1 - me),
            our_parts: parts_of(state, me),
            built,
            their_hand,
            collectors,
            endless,
            full_durability: rules.artifact_durability.into(),
            could_replace,
            growth: Buff::default(),
            hits: hits.unwrap_or(0),
            last_spell: state.spells_cast.last().map(|&spell| state.card(spell).id),
            thrift_reaches: state.general(me).modifiers.iter().any(|m| m.active && thrift_of(m) == Some(true)),
        };
        if hits.is_none() && position.counts_hits() {
            return Err("damage before a choice that was taken back".into());
        }
        let curses = |does: &Does| if let Does::Curse(curse) = does { Some(*curse) } else { None };
        let printed = position.units.iter().map(|unit| unit.traits.curse).find(|curse| curse.damage > 0);
        let given = position.does().find_map(|(_, does)| curses(does));
        position.curse = printed.or(given).unwrap_or_default();
        let growth = position.does().find_map(|(_, does)| if let Does::Grow(buff) = does { Some(*buff) } else { None });
        let already = position.units.iter().map(|unit| unit.traits.growth).find(|growth| *growth != Buff::default());
        position.growth = already.or(growth).unwrap_or_default();
        let watches = |t: &Traits| t.later || t.vanishes || t.mourns > 0 || t.laments > 0;
        // Whoever Consuming Rebirth brings back as the turn ends can do something then too. It doesn't matter if it has an
        // ability that is only known on the board: it was there.
        let pending = [me, 1 - me].into_iter().flat_map(|player| &state.general(player).modifiers);
        let pending = pending.filter(|m| m.active && m.ty == T::PlayerModifierEndTurnRespawnEntityWithBuff).filter_map(|m| m.summon);
        let pending: Vec<u32> = pending.collect();
        // It is a new minion as well, for which others can hurt a General.
        let stung = (!pending.is_empty() || position.has(|does| *does == Does::Consume)) && position.any_unit(|unit| unit.traits.stings > 0);
        let brings_back = !pending.is_empty();
        let comes_back = pending.into_iter().any(|id| {
            let mut traits = Traits::default();
            ctx.definition(id).abilities.iter().any(|spec| traits.learn(spec).is_ok() && watches(&traits))
        });
        // Only creep hurts and kills units then, always the enemy's. Whatever comes of that can hurt our General or save theirs.
        let changes = position.has(Does::changes_sides);
        let grieves = !position.creeps.is_empty()
            && position.any_unit(|unit| {
                let b = unit.baffles();
                let is_hurt = (!unit.mine || changes) && (b.hurt || b.dies || b.others_hurt || b.general_hurt);
                unit.traits.sirens > 0 || unit.traits.moons || b.foes_hurt || is_hurt
            });
        // Ours that hurt their General for each death are still there then, as long as nobody dies of anything but creep
        // and none of them is brought back by then.
        let consumes = position.has(|does| *does == Does::Consume);
        let is_simple = |unit: &Unit| unit.mine && !changes && !consumes && position.curse == Curse::default();
        // Then nobody dies, so that it makes no difference who watches for that or is taken away.
        let is_quiet = position.creeps.is_empty() && !brings_back && !consumes;
        let acts = |t: &Traits| t.vanishes || t.laments > 0;
        position.knows_end = !comes_back
            && !position.lays_eggs()
            && !grieves
            && !stung
            && !position.any_unit(|unit| unit.traits.later || !is_quiet && (acts(&unit.traits) || unit.traits.mourns > 0 && !is_simple(unit)))
            && !position.worn.iter().chain(&position.theirs).any(|worn| worn.gives.later || worn.gives.absorbs > 0);
        position.set_limits();
        if let Err(why) = position.check_mixtures() {
            if position.theirs.iter().all(|worn| worn.left_by.is_none()) {
                return Err(why);
            }
            // Then the model stops at these deaths.
            position.gives_up = true;
            position.theirs.retain(|worn| worn.left_by.is_none());
            position.units.iter_mut().filter(|unit| unit.traits.equips.is_some()).for_each(stop_at_its_death);
            position.set_limits();
            position.check_mixtures()?;
        }
        if position.units.iter().any(|unit| unit.traits.parts > 0) && state.hand_of(1 - me).len() >= ctx.rules.hand_size {
            return Err("parts of MECHAZ0R, with a full hand".into());
        }
        Ok(position)
    }

    fn does(&self) -> impl Iterator<Item = (&Copies, &Does)> {
        self.kinds.iter().flat_map(|copies| copies.rule.does().map(move |does| (copies, does)))
    }
    pub fn has(&self, wanted: impl Fn(&Does) -> bool) -> bool {
        self.does().any(|(_, does)| wanted(does))
    }
    /// The kind of card that this is, if it can come to our hand.
    pub fn kind_of(&self, id: u32) -> Option<usize> {
        self.kinds.iter().position(|copies| copies.rule.id == id)
    }
    /// How many cards can bring a unit back to the hand.
    pub fn returners(&self) -> i64 {
        self.does().filter(|(_, does)| **does == Does::ReturnToHand).map(|(copies, _)| copies.most).sum()
    }
    /// Whether a card can come to cost less than now.
    pub fn can_make_cheaper(&self) -> bool {
        self.any_unit(|unit| unit.traits.makes_cheaper() || unit.traits.flash || unit.traits.discount > 0)
            || self.has(|does| matches!(does, Does::Flash | Does::Discount(_)))
            || self.can_thrift()
    }
    fn returns_to_hand(&self) -> bool {
        self.has(|does| *does == Does::ReturnToHand)
    }
    /// Whether something can happen after which the model doesn't know how it goes on. It leaves those lines out, so then it
    /// can't say that there is no win.
    pub fn loses_track(&self) -> bool {
        self.any_unit(Unit::baffled_later)
            || self.can_hatch_unknown()
            || self.endless
            || self.any_unit(|unit| unit.mine && unit.traits.mourns > 0) && self.kinds.iter().any(|copies| copies.rule.holds_hearers_back())
            || self.returns_to_hand()
                && self.any_unit(|unit| (unit.mine || self.has(Does::changes_sides)) && !unit.general && self.kind_of(unit.id).is_none())
            || self.can_copy_unknown()
            || self.can_become_unknown()
            || self.renews() && self.any_unit(|unit| !unit.general && unit.renewed.is_none())
    }
    /// Whether one of ours can be copied to the hand as a card that the model doesn't know. Who does that can't choose itself, and there is
    /// no other like it: see `cards_to_come()`.
    fn can_copy_unknown(&self) -> bool {
        let Some((keeper, _)) = self.does().find(|(_, does)| **does == Does::CopyToHand) else { return false };
        let can_be_ours = |unit: &Unit| (unit.mine || self.has(Does::changes_sides)) && !unit.general;
        self.any_unit(|unit| can_be_ours(unit) && unit.id != keeper.rule.id && self.kind_of(kept(unit.id)).is_none())
    }
    /// Whether a card can become a copy of something that the model doesn't know as a copy.
    pub fn can_become_unknown(&self) -> bool {
        self.kinds.iter().enumerate().filter(|(_, copies)| side_to_copy(copies) == Some(Side::Any)).any(|(kind, copies)| {
            let is_known = |unit: usize| self.any_unit(|new| new.arrives == Arrives::CopyOf { kind } && new.like.contains(&unit));
            // Neither what this card brings is there when it is played, nor what has become a copy of that.
            let of_this = |u: usize| {
                let unit = &self.units[u];
                let is_of_it = unit.arrives.is_copy() && !unit.like.is_empty() && unit.like.iter().all(|like| copies.units.contains(like));
                copies.units.contains(&u) || unit.arrives == Arrives::CopyOf { kind } || is_of_it
            };
            (0..self.units.len()).any(|u| !self.units[u].general && !of_this(u) && !is_known(u))
        })
    }
    /// Whether a card can become a copy of one of ours.
    pub fn copies_ours(&self) -> bool {
        self.kinds.iter().any(|copies| side_to_copy(copies) == Some(Side::Any))
    }
    /// Whether something can hatch that the model doesn't follow. Only an egg that is there already needs no second card.
    fn can_hatch_unknown(&self) -> bool {
        let cards: i64 = self.does().filter(|(_, does)| matches!(does, Does::Egg { .. })).map(|(copies, _)| copies.most).sum();
        let is_full = |unit: &Unit| unit.egg || unit.full;
        let can = |unit: &Unit| !unit.general && (is_full(unit) || cards > 1 && !is_egg(unit.id));
        cards > 0 && self.any_unit(|unit| can(unit) && !unit.hatches)
    }
    /// Whether the model follows two things that chance decides, as far as they don't matter: where an enemy goes that jumps when it is
    /// hurt, and whom one of ours hits when it is hurt. Everything here has to be known not to depend on it. Elsewhere it loses track.
    pub fn is_plain(&self) -> bool {
        self.units.iter().all(|unit| unit.traits.is_plain() && !(unit.mine && unit.traits.jumps))
            && self.kinds.iter().all(|copies| copies.rule.is_plain())
            && [&self.mana_tiles, &self.used_tiles].iter().all(|tiles| tiles.is_empty())
            && self.creep.is_empty()
            && self.worn.is_empty()
            && self.theirs.is_empty()
            && self.curse == Curse::default()
            && self.growth == Buff::default()
    }
    /// The unit that comes when our General does damage.
    pub fn spawned(&self) -> Option<usize> {
        self.units.iter().position(|unit| unit.arrives == Arrives::Beside)
    }
    /// Whether any unit comes next to our General by chance.
    pub fn leaves_to_chance(&self) -> bool {
        self.any_unit(|unit| matches!(unit.arrives, Arrives::Beside | Arrives::Scattered { .. }))
    }
    /// Whether the next card of the deck can be drawn. Then it matters where in the deck each card is.
    pub fn draws(&self) -> bool {
        self.kinds.iter().any(|copies| copies.rule.draws() > 0)
            || self.any_unit(|unit| unit.mine && unit.traits.wills > 0)
            || self.can_draw_by_blows()
    }
    /// Whether new minions on our side can get something.
    pub fn can_bless(&self) -> bool {
        self.units[self.general].traits.blessed > 0 || self.kinds.iter().any(|copies| copies.rule.gambit == Some(Gambit::Bless))
    }
    /// How many units can be healed in a turn, at most, counting each time.
    pub fn most_heals(&self) -> i64 {
        let heals = |stage: &Stage| {
            let each = if stage.group.is_some() { self.units.len() as i64 } else { 1 };
            stage.does.iter().filter(|does| matches!(does, Does::Heal(_) | Does::HealOurGeneral(_) | Does::Martyr)).count() as i64 * each
        };
        let of = |rule: &Rule| i64::from(matches!(rule.gambit, Some(Gambit::HealOurGeneral(_)))) + rule.stages.iter().map(heals).sum::<i64>();
        self.kinds.iter().map(|copies| copies.most * of(&copies.rule)).sum()
    }
    /// Whether a minion can come cheaper and hurt.
    pub fn can_flash(&self) -> bool {
        self.units[self.general].traits.flash || self.has(|does| *does == Does::Flash)
    }
    /// Whether it matters how often anyone was hurt.
    pub fn counts_hits(&self) -> bool {
        self.has(|does| matches!(does, Does::BuffPerHit(_)))
    }
    /// How often that can be in one step, at most.
    pub fn most_hits_at_once(&self) -> i64 {
        let units = self.units.len() as i64;
        let at_death = |t: &Traits| t.mourns > 0 || t.sirens > 0 || t.laments > 0 || t.curse.damage > 0;
        let by_deaths = if self.any_unit(|unit| at_death(&unit.traits)) || self.has(|does| matches!(does, Does::Curse(_))) { 2 * units } else { 0 };
        // A unit has 8 neighbours at most, and each that is hurt can strike back.
        let blows = if self.has(|does| matches!(does, Does::Blast | Does::Frenzy)) || self.any_unit(|unit| unit.traits.blast || unit.traits.frenzy) {
            16
        } else {
            2
        };
        let blows = if self.worn.iter().any(|worn| worn.gives.blast) { 16 } else { blows };
        let by_cards = self.kinds.iter().any(|copies| copies.rule.gambit.is_some() || copies.rule.stages.iter().any(|stage| stage.group.is_some()));
        let stung = self.units.iter().filter(|unit| unit.traits.stings > 0).count() as i64 * 2;
        blows.max(if by_cards || self.has(|does| matches!(does, Does::DamageAround(_))) { units } else { 2 })
            + by_deaths
            + stung
            + self.cheapening()
            + 1
    }
    /// How much less our next minion can cost, if all that says so comes together. `can_flash()` and `cheapening()` aren't in it.
    pub fn most_discount(&self) -> i64 {
        let of = |(copies, does): (&Copies, &Does)| if let Does::Discount(less) = does { copies.most * less } else { 0 };
        self.units[self.general].traits.discount + self.does().map(of).sum::<i64>()
    }
    /// How many of ours can make our minions cheaper and hurt them.
    pub fn cheapening(&self) -> i64 {
        self.units.iter().filter(|unit| unit.mine && unit.traits.cheapens).count() as i64
    }
    /// Whether a spell can come cheaper.
    pub fn can_thrift(&self) -> bool {
        self.units[self.general].traits.thrift || self.has(|does| matches!(does, Does::Thrift { .. }))
    }
    /// Whether a kind of card is a spell that this works for. One that costs nothing uses it up as well.
    pub fn is_thrifty(&self, kind: usize) -> bool {
        self.kinds[kind].rule.is_spell() && (self.bloodbound != Some(kind) || self.thrift_for_bloodbound())
    }
    /// Whether that can be our Bloodbound Spell.
    pub fn thrift_for_bloodbound(&self) -> bool {
        self.thrift_reaches || self.has(|does| *does == Does::Thrift { bloodbound: true })
    }
    /// What we get for each that hatches.
    pub fn mana_for_hatching(&self) -> i64 {
        self.does().find_map(|(_, does)| if let Does::Egg { mana } = does { Some(*mana) } else { None }).unwrap_or(0)
    }
    /// Whether a unit can be put in an egg, or hatch.
    pub fn lays_eggs(&self) -> bool {
        self.has(|does| matches!(does, Does::Egg { .. }))
    }
    /// Whether a unit can be made as its card says.
    pub fn renews(&self) -> bool {
        self.has(|does| *does == Does::Renew)
    }
    /// Whether the last spell can come back to the hand.
    pub fn retrieves(&self) -> bool {
        self.kinds.iter().any(|copies| copies.most > 0 && copies.rule.gambit == Some(Gambit::RetrieveSpell))
    }
    /// Whether a unit can be silenced.
    fn silences(&self) -> bool {
        self.has(|does| matches!(does, Does::Silence | Does::Egg { .. } | Does::Renew)) || self.dispels() || self.any_unit(|unit| unit.traits.hushes)
    }
    /// Whether all that is on some tiles can be, whoever it belongs to.
    /// Whether a unit can have less attack than its card says.
    pub fn lessens(&self) -> bool {
        self.has(|does| matches!(does, Does::Buff(buff) | Does::BuffTribe { buff, .. } if buff.atk < 0)) || self.any_unit(|unit| unit.traits.lessened)
    }
    fn dispels(&self) -> bool {
        self.has(|does| matches!(does, Does::Dispel(_))) || self.kinds.iter().any(|copies| copies.rule.gambit == Some(Gambit::DispelNearby))
    }
    /// Whether something other than the next card can come from the deck.
    pub fn fetches(&self) -> bool {
        self.kinds.iter().any(|copies| copies.most > 0 && copies.rule.fetches().is_some())
    }
    pub fn any_unit(&self, wanted: impl Fn(&Unit) -> bool) -> bool {
        self.units.iter().any(wanted)
    }

    /// How large a unit can get, whatever happens. The model relies on this, so it must never be too little.
    fn set_limits(&mut self) {
        // Shadow Nova makes four, and who leaves one where it dies or kills one for each.
        let novas: i64 = self.does().filter(|(_, does)| matches!(does, Does::Spread(_))).map(|(copies, _)| copies.most).sum();
        let makes = self.any_unit(|unit| unit.traits.leaves.is_some() || unit.traits.fells.is_some());
        let most_creep = (self.creep.len() as i64 + 4 * novas + if makes { self.units.len() as i64 } else { 0 }).min(TILES as i64);
        const MOST_WOUNDS: i64 = 100;
        let mut given = Buff::default();
        for (copies, does) in self.does() {
            if let Does::Buff(buff) | Does::BuffTribe { buff, .. } | Does::Rebase(buff) = does {
                given.atk += copies.most * buff.atk.max(0);
                given.hp += copies.most * buff.hp.max(0);
            }
        }
        for copies in &self.kinds {
            if let Some(Gambit::Buff { buff, .. }) = copies.rule.gambit {
                given.atk += copies.most * buff.atk.max(0);
                given.hp += copies.most * buff.hp.max(0);
            }
        }
        let hits = self.hits + self.most_steps() as i64 * self.most_hits_at_once();
        for (copies, does) in self.does() {
            if let Does::BuffPerHit(buff) = does {
                given.atk += copies.most * buff.atk * hits;
                given.hp += copies.most * buff.hp * hits;
            }
        }
        for (copies, does) in self.does() {
            if let Does::BuffPerArtifact(atk) = does {
                given.atk += copies.most * atk * self.worn.len() as i64;
            }
        }
        let blessings: i64 = self.kinds.iter().filter(|copies| copies.rule.gambit == Some(Gambit::Bless)).map(|copies| copies.most).sum();
        let blessings = blessings + self.units[self.general].traits.blessed;
        given.atk += blessings * BLESSING.atk;
        given.hp += blessings * BLESSING.hp;
        let heals = self.most_heals();
        let readies: i64 = self.does().filter(|(_, does)| **does == Does::Ready).map(|(copies, _)| copies.most).sum();
        let added: i64 = self.does().filter(|(_, does)| **does == Does::AddHealthToAttack).map(|(copies, _)| copies.most).sum();
        let equal = self.has(|does| *does == Does::HealthBecomesAttack);
        let swaps = self.has(|does| *does == Does::SwapStats);
        let banners: i64 = self.worn.iter().chain(&self.theirs).map(|worn| worn.gives.banner).sum();
        let others = self.units.len() as i64;
        let spells: i64 = self.kinds.iter().filter(|copies| copies.rule.is_spell()).map(|copies| copies.most).sum();
        let grown: i64 = self.does().filter(|(_, does)| matches!(does, Does::Grow(_))).map(|(copies, _)| copies.most).sum();
        let grown = grown + i64::from(self.any_unit(|unit| unit.traits.growth != Buff::default()));
        given.atk += grown * others * self.growth.atk;
        given.hp += grown * others * self.growth.hp;
        // Attack can become 1.
        let least = i64::from(self.worn.iter().any(|worn| worn.gives.weakens));
        let summons = self.units.iter().filter(|unit| unit.arrives != Arrives::Already).count() as i64;
        for unit in &self.units {
            given.atk += spells * unit.traits.tutors.atk;
            given.hp += spells * unit.traits.tutors.hp;
        }
        // Whoever changes sides hears of the other spells from then on.
        let takes = self.has(Does::changes_sides);
        let lays = self.lays_eggs() || self.renews();
        for unit in &mut self.units {
            let t = &unit.traits;
            let grows = |part: fn(&Buff) -> i64| {
                (1 + readies) * (1 + i64::from(t.celerity || t.infiltrates_twice)) * part(&t.by_attacking)
                    + others * part(&t.by_deaths)
                    + summons * part(&t.by_summons)
                    + heals * part(&t.by_heals)
                    + if unit.mine && !takes { 0 } else { spells * part(&t.by_their_spells) }
                    + if unit.mine || takes { spells * part(&t.by_spells) } else { 0 }
            };
            // A unit has 8 neighbours at most.
            let fed = match unit.arrives {
                Arrives::Played { kind, .. } => match self.kinds[kind].rule.gambit {
                    Some(Gambit::Sacrifice(buff)) => Buff { atk: 8 * buff.atk, hp: 8 * buff.hp },
                    _ => Buff::default(),
                },
                _ => Buff::default(),
            };
            let shades = if t.shades.is_some() { most_creep } else { 0 };
            unit.most_atk = unit.atk.max(unit.base.atk).max(if lays { unit.printed.atk } else { 0 }).max(least)
                + shades
                + given.atk
                + grows(|buff| buff.atk)
                + fed.atk;
            let grown = given.hp + shades + grows(|buff| buff.hp) + fed.hp;
            unit.most_hp = unit.max_hp.max(unit.hp).max(unit.base.hp).max(if lays { unit.printed.hp } else { 0 }) + grown;
            unit.most_atk += added * unit.most_hp;
            if t.avenges() || t.by_hits > 0 {
                // Each blow takes at least 1 of someone's health. More attack than this makes no difference.
                unit.most_atk += (t.by_wounds + t.by_hits + i64::from(t.rages)) * MOST_WOUNDS;
            }
            if swaps {
                // Either can be where the other was.
                let (atk, hp) = (
                    unit.atk.max(unit.base.atk).max(if lays { unit.printed.atk } else { 0 }),
                    unit.max_hp.max(unit.hp).max(unit.base.hp).max(if lays { unit.printed.hp } else { 0 }),
                );
                let top = atk.max(hp) + (unit.most_atk - atk) + (unit.most_hp - hp);
                (unit.most_atk, unit.most_hp) = (top, top);
            }
            if equal {
                unit.most_hp = unit.most_hp.max(unit.most_atk + t.zeal + t.infiltrates + banners + grown);
            }
        }
        // It starts with all that the other has gained by then, and can gain as much again.
        for u in 0..self.units.len() {
            if let Arrives::CloneOf { unit, .. } = self.units[u].arrives {
                let like = &self.units[unit];
                let more = (like.most_atk - like.atk, like.most_hp - like.max_hp);
                self.units[u].most_atk += more.0;
                self.units[u].most_hp += more.1;
            }
        }
        // The same for these, which can also be copies of each other.
        let times = self.kinds.iter().filter(|copies| side_to_copy(copies).is_some()).count() as i64;
        for u in 0..self.units.len() {
            if matches!(self.units[u].arrives, Arrives::CopyOf { .. }) {
                let first = self.units[u].like.iter().map(|&v| &self.units[v]).filter(|unit| !unit.arrives.is_copy());
                let most = first.fold((0, 0), |most, unit| (most.0.max(unit.most_atk), most.1.max(unit.most_hp)));
                let unit = &self.units[u];
                let most =
                    (most.0.max(unit.atk) + times * (unit.most_atk - unit.atk), most.1.max(unit.max_hp) + times * (unit.most_hp - unit.max_hp));
                (self.units[u].most_atk, self.units[u].most_hp) = most;
            }
        }
    }

    /// Whether one of our units can be cursed. A curse changes sides with its unit.
    fn can_curse_ours(&self) -> bool {
        let exchange = self.has(Does::changes_sides);
        let only_theirs = |stage: &Stage| !exchange && matches!(stage.pick, Pick::Unit { side: Side::Enemy, .. });
        let is_given = |stage: &Stage| stage.does.iter().any(|does| matches!(does, Does::Curse(_))) && !only_theirs(stage);
        self.any_unit(|unit| (unit.mine || exchange) && unit.traits.curse.damage > 0)
            || self.kinds.iter().any(|copies| copies.rule.stages.iter().any(is_given))
    }

    // What can come from more than one place, for `check_mixtures`. Whoever adds another place adds it here.

    /// Whether a unit can do no damage to Generals.
    fn can_be_harmless(&self) -> bool {
        self.has(|does| *does == Does::Harmless) || self.any_unit(|unit| unit.traits.harmless || unit.traits.spurs)
    }
    /// Whether one of our units can provoke.
    fn can_provoke_for_us(&self) -> bool {
        let given = self.kinds.iter().any(|copies| copies.rule.gambit == Some(Gambit::Provoke)) || self.has(|does| *does == Does::Provoke);
        let given = given || self.can_bless();
        given || self.any_unit(|unit| unit.mine && unit.traits.provoke)
    }
    /// Whether nothing can hurt a unit.
    fn can_be_immune(&self) -> bool {
        self.has(|does| *does == Does::Immune) || self.any_unit(|unit| unit.traits.immune)
    }
    /// Whether a unit can draw a card for each blow.
    fn can_draw_by_blows(&self) -> bool {
        self.has(|does| *does == Does::Scholar) || self.any_unit(|unit| unit.traits.scholar > 0)
    }
    /// Whether an artifact gives a General something for deaths.
    fn can_reap(&self) -> bool {
        self.worn.iter().chain(&self.theirs).any(|worn| worn.gives.reaps > 0)
    }
    /// Whether a unit can get something for the death of others.
    fn can_grow_by_deaths(&self) -> bool {
        let grows = |t: &Traits| t.by_deaths != Buff::default() || t.growth != Buff::default();
        self.has(|does| matches!(does, Does::Grow(_))) || self.any_unit(|unit| grows(&unit.traits)) || self.can_reap()
    }

    /// Enough steps for everything that can be done: each card that there is mana for, and a move and an attack for each unit.
    pub fn most_steps(&self) -> usize {
        self.most_cards() + self.most_actions()
    }
    /// How many cards there can be mana for.
    pub fn most_cards(&self) -> usize {
        // Whoever is taken makes them cheaper too.
        let takes = self.has(Does::changes_sides);
        let forges = |rule: &Rule| {
            self.units.iter().filter(|unit| unit.traits.forges && (unit.mine || takes) && unit.traits.forges_for.has(rule)).count() as i64
        };
        let cheapening = self.cheapening();
        let cost = |copies: &Copies| match copies.rule.is_unit {
            true => (copies.rule.cost - cheapening - forges(&copies.rule)).max(0),
            false => (copies.rule.cost - forges(&copies.rule)).max(0),
        };
        // Only one of those that can be given comes, whichever it is.
        let given = self.kinds.iter().filter(|copies| copies.rule.is_kept() && copies.most > copies.in_hand).map(cost).min();
        let most = |copies: &Copies| if copies.rule.is_kept() { copies.in_hand } else { copies.most };
        let costs = self.kinds.iter().flat_map(|copies| std::iter::repeat_n(cost(copies), most(copies) as usize));
        let mut costs: Vec<i64> = costs.chain(given).collect();
        costs.sort_unstable();
        let once: i64 = self.units.iter().filter(|unit| unit.mine || takes).map(|unit| unit.fresh).sum();
        let flashes: i64 = self.does().filter(|(_, does)| **does == Does::Flash).map(|(copies, _)| copies.most).sum();
        let flashes = flashes + i64::from(self.units[self.general].traits.flash);
        let thrifts: i64 = self.does().filter(|(_, does)| matches!(does, Does::Thrift { .. })).map(|(copies, _)| copies.most).sum();
        let thrifts = thrifts + i64::from(self.units[self.general].traits.thrift);
        let mut mana = self.mana + self.hatching + self.mana_tiles.len() as i64 + once + flashes * FLASH + thrifts + self.most_discount();
        let cards = costs.into_iter().take_while(|cost| {
            mana -= cost;
            mana >= 0
        });
        cards.count()
    }
    /// How many moves and attacks there can be.
    pub fn most_actions(&self) -> usize {
        let rounds = if self.any_unit(|unit| unit.traits.celerity || unit.traits.infiltrates_twice) { 2 } else { 1 };
        // Only one of those that can be given to our hand comes, whichever it is.
        let is_given = |unit: &Unit| match unit.arrives {
            Arrives::Played { kind, copy } => self.kinds[kind].rule.is_kept() && copy as i64 >= self.kinds[kind].in_hand,
            _ => false,
        };
        // A card becomes only one of those that it can be a copy of, and isn't there itself then.
        let copied = |unit: &Unit| if let Arrives::CopyOf { kind } = unit.arrives { Some(kind) } else { None };
        let ours = self.units.iter().filter(|unit| unit.mine && !is_given(unit) && copied(unit).is_none()).count();
        let ours = ours + usize::from(self.units.iter().any(is_given));
        // For one unit, or for all of ours.
        let readied = |stage: &Stage| if stage.group.is_some_and(|group| group.minions) { ours } else { 1 };
        let readies = |copies: &Copies| {
            let stages = copies.rule.stages.iter().filter(|stage| stage.does.contains(&Does::Ready));
            stages.map(|stage| 2 * rounds * readied(stage)).sum::<usize>()
        };
        let most = |copies: &Copies| if copies.rule.is_kept() { copies.in_hand } else { copies.most };
        let by_given = self.kinds.iter().filter(|copies| copies.most > most(copies)).map(readies).max().unwrap_or(0);
        let readies = self.kinds.iter().map(|copies| most(copies) as usize * readies(copies)).sum::<usize>() + by_given;
        // Whoever has Rush is ready as soon as it changes sides.
        let rushing = self.units.iter().filter(|unit| unit.traits.rush && !unit.general).count();
        let exchanges = self.does().filter(|(_, does)| does.changes_sides()).map(|(copies, _)| copies.most as usize).sum::<usize>();
        let readies = readies + 2 * rushing * exchanges;
        // A wall that is transformed can move.
        let transforms = self
            .does()
            .filter(|(_, does)| matches!(does, Does::Transform(_) | Does::Egg { .. }))
            .map(|(copies, _)| copies.most as usize)
            .sum::<usize>();
        let actions = |unit: &Unit| {
            usize::from(!unit.moved && !unit.traits.stays())
                + usize::from(!unit.attacked)
                + if unit.again && !unit.attacked { 2 } else { 0 }
                + if unit.mine && unit.traits.spurs { 2 * rounds } else { 0 }
        };
        let (given, others): (Vec<&Unit>, Vec<&Unit>) =
            self.units.iter().filter(|unit| !matches!(unit.arrives, Arrives::Becomes) && copied(unit).is_none()).partition(|unit| is_given(unit));
        let of_copies = (0..self.kinds.len()).map(|kind| self.units.iter().filter(|unit| copied(unit) == Some(kind)).map(actions).max().unwrap_or(0));
        let given = given.into_iter().map(actions).max().unwrap_or(0);
        readies + 2 * transforms + others.into_iter().map(actions).sum::<usize>() + given + of_copies.sum::<usize>()
    }
}
