//! What the model knows of a position: the units on the board and those that can still arrive, the cards, and the mana.

use crate::cards::*;
use duelyst_kernel::Engine;
use duelyst_kernel::names::ModifierType as T;
use duelyst_kernel::queries::{
    available_mana, cost_of, is_behind, mana_limit, mechaz0r_progress, replaces_allowed, replaces_from, stats_of, worn_artifacts,
};
use duelyst_kernel::rules::MECHAZ0R_PARTS;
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
    /// From the hand, as a copy of this unit.
    CopyOf { kind: usize, unit: usize },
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
}

impl Arrives {
    /// The unit that it is a copy of.
    pub fn like(self) -> Option<usize> {
        match self {
            Arrives::CopyOf { unit, .. } | Arrives::CloneOf { unit, .. } => Some(unit),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub id: u32,
    pub name: String,
    pub general: bool,
    pub race: Option<u32>,
    pub traits: Traits,
    /// What is printed on it.
    pub base: Buff,
    pub arrives: Arrives,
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
    /// Whether it has absorbed damage in this turn.
    pub used: bool,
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
    pub mana_tiles: Vec<Tile>,
    /// Where one was, or where the enemy's Shadow Creep is. Something can still be aimed at them.
    pub used_tiles: Vec<Tile>,
    /// Our Shadow Creep.
    pub creep: Vec<Tile>,
    /// Whether all that happens as the turn ends is known, as far as it can win.
    pub knows_end: bool,
    /// Damage when the one cursed unit dies.
    pub curse: Curse,
    pub worn: Vec<Worn>,
    /// The artifacts of the enemy General.
    pub theirs: Vec<Worn>,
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
    /// What a unit is given for each death by a card that does that.
    pub growth: Buff,
    /// The spell that was cast last, whoever did it.
    pub last_spell: Option<u32>,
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
        arrives,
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
        most_atk: 0,
        most_hp: 0,
    })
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
        base: Buff { atk: printed(Stat::Atk, definition.atk), hp: printed(Stat::MaxHp, card.base_hp.unwrap_or(definition.hp)) },
        arrives: Arrives::Already,
        at: Some(tile_at(card.at)),
        mine,
        hears_first: state.player(me).receivers.contains(&ix),
        atk: if traits.still {
            0
        } else {
            (stats.atk - banded - worn - backed - from_auras - company - infiltrating - if traits.bonded { stats.hp - definition.atk } else { 0 })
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
        most_atk: 0,
        most_hp: 0,
    })
}

/// A mana tile that hasn't been used.
fn has_mana(card: &Card) -> bool {
    card.kind == Kind::Tile && matches!(&card.modifiers[..], [m] if m.ty == T::ModifierCollectableBonusMana)
}
/// A mana tile without its mana: it stays on the board.
fn is_used_up(definition: &Definition, tile: &Card) -> bool {
    matches!(&definition.abilities[..], [one] if one.ty == T::ModifierCollectableBonusMana) && tile.modifiers.is_empty()
}

/// Shadow Creep, and nothing more.
fn is_creep(definition: &Definition) -> bool {
    let known = |ty: T| matches!(ty, T::ModifierStackingShadows | T::ModifierStackingShadowsDebuff);
    let has = definition.abilities.iter().any(|spec| spec.ty == T::ModifierStackingShadows && spec.amount.unwrap_or(1) == 1);
    definition.kind == Kind::Tile && has && definition.abilities.iter().all(|spec| known(spec.ty))
}

fn worn_by(state: &GameState, player: Player) -> Known<Vec<Worn>> {
    let general = state.general(player);
    let each = worn_artifacts(state, general).into_iter().map(|(card, parts)| {
        let id = card.map(|card| state.card(card).id);
        let mut one = Worn { gives: Artifact::default(), durability: i64::MAX, kind: None, used: false, id };
        for (place, m) in general.modifiers.iter().filter(|m| parts.contains(&m.index)).enumerate() {
            one.durability = one.durability.min(m.durability.expect("durability").into());
            learn_artifact(&mut one.gives, m, place == 0)?;
            one.used |= m.ty == T::ModifierAbsorbDamage && m.used;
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
}

/// How many parts of MECHAZ0R a player has. Each that was built has used up five.
fn parts_of(state: &GameState, player: Player) -> i64 {
    mechaz0r_progress(state.general(player), false).into()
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
    let theirs: Vec<u32> = units.iter().filter(|unit| !unit.mine && !unit.general).map(|unit| unit.id).collect();
    let mut fresh_bodies: Vec<u32> = units.iter().filter(|unit| unit.mine && !unit.general).map(|unit| unit.id).collect();
    // A unit on the board can leave another that isn't printed on its card.
    let left = units.iter().filter(|unit| unit.mine).filter_map(|unit| unit.traits.leaves);
    fresh_bodies.extend(left.filter(|&left| ctx.definition(left).kind == Kind::Unit));
    let mana = i64::from(available_mana(state, me)) + state.board_cards().filter(|(_, card)| has_mana(card)).count() as i64;
    // Those that there is no mana for, unless something can make minions cheaper.
    let mut cheap = units.iter().any(|unit| unit.traits.cheapens || unit.traits.flash || unit.traits.forges_for_minions());
    let mut too_dear = Vec::new();
    for card in state.hand_of(me) {
        let card = state.card(card);
        let kind = place_of(&mut kinds, card.id)?;
        let rule = &kinds[kind].rule;
        let flash = if units.iter().any(|unit| unit.mine && unit.traits.flash) { FLASH } else { 0 };
        let discount = match () {
            () if rule.is_spell() => (makes_cheaper(rule) + thrift).min(rule.cost as i32),
            () if rule.is_unit => (flash + cheapens + i64::from(makes_cheaper(rule))).min(rule.cost) as i32,
            () => makes_cheaper(rule).min(rule.cost as i32),
        };
        if i64::from(cost_of(ctx, card) + discount) != rule.cost {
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
    // Ours that come back to the hand when they die, and those that they come back as.
    let returning: Vec<u32> = units.iter().filter(|unit| unit.mine).filter_map(|unit| unit.traits.returns).collect();
    gained += returning.len() as i64;
    for id in returning {
        coming.push(place_of(&mut kinds, id)?);
    }
    while played < coming.len() {
        let kind = coming[played];
        let rule = kinds[kind].rule.clone();
        if rule.is_unit && kinds[kind].most == 0 && traits_of(ctx.definition(rule.id))?.returns.is_some() {
            // Each time it is played costs mana, so there is an end to it.
            if rule.cost == 0 || traits_of(ctx.definition(rule.id))?.returns != Some(rule.id) {
                return Err(format!("{}: a card for a death, without an end", rule.name));
            }
            coming.extend(std::iter::repeat_n(kind, (mana / rule.cost - 1).max(0) as usize));
        }
        for does in rule.does() {
            match does {
                Does::Transform(id) | Does::Summon(id) | Does::SummonInFrontOfEnemies(id) => fresh_bodies.push(*id),
                Does::Take(_) | Does::Exchange | Does::Convert => fresh_bodies.extend(&theirs),
                _ => {}
            }
        }
        if rule.is_unit {
            fresh_bodies.push(rule.id);
        }
        let returns =
            rule.stages.iter().any(|stage| stage.does.contains(&Does::ReturnToHand) && !matches!(stage.pick, Pick::Unit { side: Side::Enemy, .. }));
        let mut back = Vec::new();
        if returns {
            returners += 1;
            back.extend(&bodies);
        }
        if returners > 0 || rule.is_unit || !fresh_bodies.is_empty() {
            while let Some(id) = fresh_bodies.pop() {
                let is_known = rule_of(ctx, id).is_ok() && traits_of(ctx.definition(id)).is_ok();
                if !is_known || !bodies.insert(id) {
                    continue;
                }
                fresh_bodies.extend(traits_of(ctx.definition(id))?.leaves.filter(|&left| ctx.definition(left).kind == Kind::Unit));
                back.extend(std::iter::repeat_n(id, returners));
            }
        }
        let helps = |t: Traits| t.cheapens || t.forges_for_minions();
        cheap |= rule.is_unit && helps(traits_of(ctx.definition(rule.id))?) || rule.does().any(|does| *does == Does::Flash);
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
        let wills = if rule.is_unit { traits_of(ctx.definition(rule.id))?.wills } else { 0 };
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
        let mut added = i64::from(returns) + rule.draws() + fetched + wills + i64::from(rule.gambit == Some(Gambit::RetrieveSpell));
        for (id, count) in rule.gives() {
            let kind = place_of(&mut kinds, id)?;
            coming.extend(std::iter::repeat_n(kind, count as usize));
            added += count;
        }
        // Every card but the Bloodbound Spell leaves a free place.
        let freed = i64::from(bloodbound != Some(kind));
        gained += (added - freed).max(0);
        let returns = i64::from(rule.is_unit && traits_of(ctx.definition(rule.id))?.returns.is_some());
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
    Ok(ToCome { kinds, deck: deck[..drawn].to_vec(), bloodbound, built, their_hand })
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
            artifacts.extend((0..copies.most).map(|_| Worn { gives, durability: 0, kind: Some(kind), used: false, id: Some(rule.id) }));
        }
        if rule.is_unit {
            for copy in 0..copies.most as usize {
                copies.units.push(units.len());
                units.push(newcomer(ctx.definition(rule.id), Arrives::Played { kind, copy })?);
            }
        }
        if let Some((id, times)) = rule.summons() {
            for nth in (0..copies.most).flat_map(|_| 0..times) {
                copies.units.push(units.len());
                units.push(newcomer(ctx.definition(id), Arrives::Summoned { nth })?);
            }
        }
        for does in rule.does() {
            if *does == Does::SourceBecomesCopy {
                if copies.most > 1 {
                    return Err(format!("{}: more than one", rule.name));
                }
                for unit in 0..already {
                    if !units[unit].mine && !units[unit].general {
                        let like = units[unit].clone();
                        let ready = like.traits.rush;
                        let arrives = Arrives::CopyOf { kind, unit };
                        units.push(Unit {
                            arrives,
                            at: None,
                            mine: true,
                            hears_first: true,
                            new: true,
                            hp: 0,
                            moved: !ready,
                            attacked: !ready,
                            ..like
                        });
                    }
                }
            }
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

/// The units that others leave where they die, and those that they leave in turn.
fn add_those_left(engine: &Engine, units: &mut Vec<Unit>) -> Known<()> {
    const MOST: usize = 80;
    let mut next = 0;
    while next < units.len() {
        let (unit, mine) = (next, units[next].mine);
        next += 1;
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
            units.push(Unit { arrives, at: None, hears_first: true, new: true, hp: 0, moved: !ready, attacked: !ready, ..units[unit].clone() });
        }
    }
    Ok(())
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
        let (mut units, mut mana_tiles, mut used_tiles, mut creep) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (ix, card) in state.board_cards() {
            match card.kind {
                Kind::Unit => units.push(on_board(engine, state, ix, me)?),
                Kind::Tile if is_used_up(ctx.definition(card.id), card) => used_tiles.push(tile_at(card.at)),
                Kind::Tile if has_mana(card) => mana_tiles.push(tile_at(card.at)),
                Kind::Tile if is_creep(ctx.definition(card.id)) && card.modifiers.len() == ctx.definition(card.id).abilities.len() => {
                    // The enemy's hurts nobody in our turn. All that it does is that something can be aimed at it.
                    if card.owner == Some(me) { &mut creep } else { &mut used_tiles }.push(tile_at(card.at));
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
        let theirs = worn_by(state, 1 - me)?;
        for worn in &theirs {
            let known = Artifact {
                atk: worn.gives.atk,
                absorbs: worn.gives.absorbs,
                heals: worn.gives.heals,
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

        let ToCome { mut kinds, deck, bloodbound, built, their_hand } = cards_to_come(engine, state, &units)?;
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
        let ids = units.iter().map(|unit| unit.id).chain(kinds.iter().map(|copies| copies.rule.id));
        let more_replaces = ids.into_iter().any(|id| lets_replace(ctx.definition(id)));
        let theirs_too = more_replaces || replaces_from(state, me) != me;
        // Cards can also come to their deck: from an artifact that breaks, or a minion of ours that dies.
        let theirs_fills = theirs.iter().any(|worn| worn.gives.reshuffles) || units.iter().any(|unit| unit.traits.hampers);
        let has_deck = !us.deck.is_empty() || theirs_too && (theirs_fills || !state.player(1 - me).deck.is_empty());
        let could_replace = (has_deck || artifacts.iter().any(|worn| worn.gives.reshuffles))
            && (more_replaces || us.replaces_made < replaces_allowed(ctx, state, me));
        let (mana, most_mana) = (available_mana(state, me).into(), mana_limit(ctx, state, me).into());
        if mana > most_mana {
            return Err("more mana than there can be".into());
        }
        let mut position = Position {
            units,
            general,
            enemy,
            kinds,
            deck,
            mana,
            most_mana,
            mana_tiles,
            used_tiles,
            creep,
            knows_end: false,
            curse: Curse::default(),
            worn: artifacts,
            theirs,
            bloodbound,
            parts: parts_of(state, 1 - me),
            our_parts: parts_of(state, me),
            built,
            their_hand,
            full_durability: rules.artifact_durability.into(),
            could_replace,
            growth: Buff::default(),
            last_spell: state.spells_cast.last().map(|&spell| state.card(spell).id),
            thrift_reaches: state.general(me).modifiers.iter().any(|m| m.active && thrift_of(m) == Some(true)),
        };
        let curses = |does: &Does| if let Does::Curse(curse) = does { Some(*curse) } else { None };
        let printed = position.units.iter().map(|unit| unit.traits.curse).find(|curse| curse.damage > 0);
        let given = position.does().find_map(|(_, does)| curses(does));
        position.curse = printed.or(given).unwrap_or_default();
        let growth = position.does().find_map(|(_, does)| if let Does::Grow(buff) = does { Some(*buff) } else { None });
        let already = position.units.iter().map(|unit| unit.traits.growth).find(|growth| *growth != Buff::default());
        position.growth = already.or(growth).unwrap_or_default();
        let watches = |t: &Traits| t.later || t.mourns > 0 || t.laments > 0;
        // Whoever Consuming Rebirth brings back as the turn ends can do something then too. It doesn't matter if it has an
        // ability that is only known on the board: it was there.
        let pending = [me, 1 - me].into_iter().flat_map(|player| &state.general(player).modifiers);
        let pending = pending.filter(|m| m.active && m.ty == T::PlayerModifierEndTurnRespawnEntityWithBuff).filter_map(|m| m.summon);
        let pending: Vec<u32> = pending.collect();
        // It is a new minion as well, for which others can hurt a General.
        let stung = (!pending.is_empty() || position.has(|does| *does == Does::Consume)) && position.any_unit(|unit| unit.traits.stings > 0);
        let comes_back = pending.into_iter().any(|id| {
            let mut traits = Traits::default();
            ctx.definition(id).abilities.iter().any(|spec| traits.learn(spec).is_ok() && watches(&traits))
        });
        position.knows_end = !comes_back
            && !stung
            && !position.any_unit(|unit| watches(&unit.traits))
            && !position.worn.iter().chain(&position.theirs).any(|worn| worn.gives.later || worn.gives.absorbs > 0);
        position.set_limits();
        position.check_mixtures()?;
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
    fn returns_to_hand(&self) -> bool {
        self.has(|does| *does == Does::ReturnToHand)
    }
    /// Whether something can happen after which the model doesn't know how it goes on. It leaves those lines out, so then it
    /// can't say that there is no win.
    pub fn loses_track(&self) -> bool {
        self.any_unit(Unit::baffled_later)
            || self.returns_to_hand()
                && self.any_unit(|unit| (unit.mine || self.has(Does::changes_sides)) && !unit.general && self.kind_of(unit.id).is_none())
    }
    /// Whether the model follows two things that chance decides, as far as they don't matter: where an enemy goes that jumps when it is
    /// hurt, and whom one of ours hits when it is hurt. Everything here has to be known not to depend on it. Elsewhere it loses track.
    pub fn is_plain(&self) -> bool {
        self.units.iter().all(|unit| unit.traits.is_plain() && !(unit.mine && unit.traits.jumps))
            && self.kinds.iter().all(|copies| copies.rule.is_plain())
            && [&self.mana_tiles, &self.used_tiles, &self.creep].iter().all(|tiles| tiles.is_empty())
            && self.worn.is_empty()
            && self.theirs.is_empty()
            && self.curse == Curse::default()
            && self.growth == Buff::default()
    }
    /// The unit that comes when our General does damage.
    pub fn spawned(&self) -> Option<usize> {
        self.units.iter().position(|unit| unit.arrives == Arrives::Beside)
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
    /// Whether the last spell can come back to the hand.
    pub fn retrieves(&self) -> bool {
        self.kinds.iter().any(|copies| copies.most > 0 && copies.rule.gambit == Some(Gambit::RetrieveSpell))
    }
    /// Whether a unit can be silenced.
    fn silences(&self) -> bool {
        self.has(|does| *does == Does::Silence) || self.dispels() || self.any_unit(|unit| unit.traits.hushes)
    }
    /// Whether all that is on some tiles can be, whoever it belongs to.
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
            unit.most_atk = unit.atk.max(unit.base.atk).max(least) + given.atk + grows(|buff| buff.atk);
            let grown = given.hp + grows(|buff| buff.hp);
            unit.most_hp = unit.max_hp.max(unit.hp).max(unit.base.hp) + grown;
            unit.most_atk += added * unit.most_hp;
            if t.avenges() || t.by_hits > 0 {
                // Each blow takes at least 1 of someone's health. More attack than this makes no difference.
                unit.most_atk += (t.by_wounds + t.by_hits + i64::from(t.rages)) * MOST_WOUNDS;
            }
            if swaps {
                // Either can be where the other was.
                let (atk, hp) = (unit.atk.max(unit.base.atk), unit.max_hp.max(unit.hp).max(unit.base.hp));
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
    /// Whether a unit can get something for the death of others.
    fn can_grow_by_deaths(&self) -> bool {
        let grows = |t: &Traits| t.by_deaths != Buff::default() || t.growth != Buff::default();
        self.has(|does| matches!(does, Does::Grow(_))) || self.any_unit(|unit| grows(&unit.traits))
    }

    /// Abilities that wait for something that can't happen here, as far as the model knows them.
    fn check_waits(&self, exchange: bool) -> Known<()> {
        let refuse = |why: &str| Err(format!("{UNTRIED}{why}"));
        let any = |wanted: fn(&Waits) -> bool| self.any_unit(|unit| wanted(&unit.traits.waits));
        let mine = |wanted: fn(&Waits) -> bool| self.any_unit(|unit| (unit.mine || exchange) && wanted(&unit.traits.waits));
        let worn = |wanted: fn(&Artifact) -> bool| self.worn.iter().chain(&self.theirs).any(|worn| wanted(&worn.gives));
        if any(|waits| waits.healing) {
            let heals = |does: &Does| matches!(does, Does::Heal(_) | Does::HealOurGeneral(_) | Does::Martyr | Does::Rebase(_));
            let by_trait = |unit: &Unit| {
                let t = &unit.traits;
                t.mourns > 0 || t.sirens > 0 || t.laments > 0 || t.leeches > 0 || t.drains || t.tends > 0
            };
            let by_gambit = self.kinds.iter().any(|copies| matches!(copies.rule.gambit, Some(Gambit::HealOurGeneral(_))));
            if self.has(heals) || by_gambit || self.any_unit(by_trait) || worn(|gives| gives.heals > 0) {
                return refuse("a unit that prevents healing or waits for it, with something that heals");
            }
        }
        if any(|waits| waits.stun)
            && (self.has(|does| *does == Does::Stun) || self.any_unit(|unit| unit.traits.chills.is_some()) || worn(|gives| gives.freezes))
        {
            return refuse("a unit that waits for a stun, with something that stuns");
        }
        let moves =
            |does: &Does| matches!(does, Does::SwapWithSource | Does::ToFrontOfGeneral | Does::ToBehindGeneral | Does::SourceGoes | Does::Rotate(_));
        let follows = self.worn.iter().any(|worn| worn.gives.leads); // an enemy too
        let moved = exchange || follows || self.has(moves) || self.any_unit(|unit| unit.traits.joined);
        if moved && self.any_unit(|unit| (!unit.mine || exchange) && unit.traits.waits.moves) {
            return refuse("an enemy that does something when it is moved, with something that moves it");
        }
        for (u, unit) in self.units.iter().enumerate() {
            let is_guided = |(v, other): (usize, &Unit)| v != u && other.mine == unit.mine && other.race == unit.traits.waits.tribe;
            if unit.traits.waits.tribe.is_some() && (exchange || self.units.iter().enumerate().any(is_guided)) {
                return refuse("a unit that does something with another of a tribe, with one of those");
            }
        }
        for (u, unit) in self.units.iter().enumerate() {
            let Waits { summons, summons_of, .. } = unit.traits.waits;
            let is_new = |(v, other): (usize, &Unit)| {
                let counts = summons || summons_of.is_some() && other.race == summons_of;
                v != u && other.mine == unit.mine && other.arrives != Arrives::Already && counts
            };
            // Only a card of ours that brings one of the tribe wakes it.
            if unit.mine && unit.traits.hurls > 0 && !summons && !exchange {
                let brings = |copies: &&Copies| {
                    let of_tribe = |id: u32| self.units.iter().any(|other| other.id == id && other.race == summons_of);
                    copies.rule.is_unit && copies.rule.race == summons_of || copies.rule.summons().is_some_and(|(id, _)| of_tribe(id))
                };
                let does_more = |copies: &Copies| {
                    let rule = &copies.rule;
                    rule.gambit.is_some() || if rule.is_unit { !rule.stages.is_empty() } else { rule.does().count() > 1 }
                };
                if self.any_unit(|other| !other.mine && other.traits.jealous) {
                    return refuse("damage to an enemy for each new minion, with one that grows for it");
                }
                let given = |does: &Does| matches!(does, Does::Deadly | Does::Scholar);
                let watched = self.any_unit(|other| other.traits.baffles.foes_hurt);
                if self.has(given) || unit.traits.deadly || unit.traits.scholar > 0 || watched {
                    return refuse("damage to an enemy for each new minion, with something that comes of a unit's damage");
                }
                // There can be several of them if one is played again.
                let several = self.units.iter().filter(|other| other.mine && other.traits.hurls > 0).count() > 1;
                let counts = |t: &Traits| t.by_hits > 0 && several || t.chills == Some(Chills::WhoeverHurtsIt);
                if self.any_unit(|other| !other.mine && counts(&other.traits)) {
                    return refuse("damage to an enemy for each new minion, with one that does something for each hit");
                }
                let is_left =
                    |other: &Unit| other.mine && other.race == summons_of && matches!(other.arrives, Arrives::LeftBy { .. } | Arrives::Taken);
                if self.kinds.iter().any(|copies| copies.rule.clones()) || self.kinds.iter().filter(brings).any(does_more) || self.any_unit(is_left) {
                    return refuse("damage to an enemy for each new minion, with one that brings more than itself");
                }
                continue;
            }
            if (summons || summons_of.is_some()) && (exchange || self.units.iter().enumerate().any(is_new)) {
                return refuse("a unit that waits for new minions on its side, with one of those");
            }
        }
        let holds = |wanted: fn(&Rule) -> bool| self.kinds.iter().any(|copies| wanted(&copies.rule));
        if mine(|waits| waits.spells) && holds(Rule::is_spell) {
            return refuse("a unit that waits for a spell, with a spell");
        }
        let returns = self.worn.iter().any(|worn| worn.gives.reshuffles); // when it breaks
        if mine(|waits| waits.artifacts) && (returns || holds(|rule| rule.artifact.is_some())) {
            return refuse("a unit that waits for an artifact, with an artifact");
        }
        // It isn't in hand itself any more when it dies.
        let held = |waits: fn(&Waits) -> bool, wanted: fn(&Rule) -> bool| {
            let there = self.any_unit(|unit| (unit.mine || exchange) && waits(&unit.traits.waits) && !matches!(unit.arrives, Arrives::Played { .. }));
            let cards: i64 = self.kinds.iter().filter(|copies| wanted(&copies.rule)).map(|copies| copies.most).sum();
            mine(waits) && cards > i64::from(!there)
        };
        if held(|waits| waits.wishes, |rule| rule.wishes) {
            return refuse("cheaper cards with a Dying Wish");
        }
        if held(|waits| waits.dear_minions, |rule| rule.is_unit && rule.cost >= 4) {
            return refuse("cheaper minions that cost 4 or more");
        }
        let takes = self.has(|does| matches!(does, Does::Take(_)));
        let acts = |unit: &Unit| unit.traits.waits.ours && (exchange || takes || unit.mine && !unit.traits.baffles.ours);
        if self.any_unit(acts) {
            return refuse("a unit on our side that does something in our turn");
        }
        if any(|waits| waits.ours) && self.any_unit(|unit| unit.traits.parts > 0) {
            return refuse("cards for the enemy, with parts of MECHAZ0R");
        }
        Ok(())
    }

    /// Rules that are known one by one, but whose meeting hasn't been compared with the engine.
    fn check_mixtures(&self) -> Known<()> {
        let refuse = |why: &str| Err(format!("{UNTRIED}{why}"));
        let exchange = self.has(Does::changes_sides);
        // Minions that change sides bring what they can do.
        let mine = |wanted: fn(&Traits) -> bool| self.any_unit(|unit| (unit.mine || exchange && !unit.general) && wanted(&unit.traits));
        let theirs = |wanted: fn(&Traits) -> bool| self.any_unit(|unit| (!unit.mine || exchange && !unit.general) && wanted(&unit.traits));
        let all = |wanted: fn(&Traits) -> bool| self.any_unit(|unit| wanted(&unit.traits));
        // Those that can change sides themselves. Taking control is only done to enemies.
        let both_ways = self.has(|does| *does == Does::Exchange);
        let changes =
            |wanted: fn(&Traits) -> bool| exchange && self.any_unit(|unit| !unit.general && (both_ways || !unit.mine) && wanted(&unit.traits));
        let takes = self.has(|does| matches!(does, Does::Take(_)));
        let grows = |does: &Does| matches!(does, Does::Grow(_));
        let clones = self.has(|does| *does == Does::Clone);
        // Copies of enemies, and of any unit. Where only the first matters, or the others are compared, it says so.
        let copies_theirs = self.has(|does| *does == Does::SourceBecomesCopy);
        let copies = copies_theirs || clones;
        // Whoever a card can copy has this.
        let copied = |wanted: fn(&Traits) -> bool| copies_theirs && all(wanted) || clones && mine(wanted);
        let worn_blast = self.worn.iter().filter(|worn| worn.gives.blast).count();
        let blast = self.has(|does| *does == Does::Blast) || mine(|t| t.blast) || worn_blast > 0;
        // Given for good, which has only been compared with plain attacks.
        if mine(|t| t.doubles && (t.spills() || t.joined)) {
            return refuse("double damage to minions, with an attack that does more");
        }
        if clones {
            // The model has a place for a copy of each of these only.
            let from_card =
                |unit: &Unit| matches!(unit.arrives, Arrives::Already | Arrives::Played { .. } | Arrives::Summoned { .. } | Arrives::CloneOf { .. });
            if self.any_unit(|unit| unit.mine && !from_card(unit)) || mine(|t| t.resized) {
                return refuse("copies of our units, with units that come in an unusual way or have changed health");
            }
        }
        let rebases: i64 = self.does().filter(|(_, does)| matches!(does, Does::Rebase(_))).map(|(copies, _)| copies.most).sum();
        let from_health = |does: &Does| matches!(does, Does::AttackFollowsHealth | Does::HealthBecomesAttack);
        if rebases > 1 || rebases > 0 && (self.silences() || self.has(from_health)) {
            return refuse("other stats for our General, with something else that changes them");
        }
        let wills = |unit: &Unit| unit.mine && unit.traits.wills > 0 && !matches!(unit.arrives, Arrives::Already | Arrives::Played { .. });
        if exchange && all(|t| t.wills > 0) || self.any_unit(wills) {
            return refuse("cards for a death, with units that change sides or come in another way");
        }
        let cursed = self.units.iter().filter(|unit| unit.traits.curse.damage > 0).count() as i64;
        let curses: i64 = self.does().filter(|(_, does)| matches!(does, Does::Curse(_))).map(|(copies, _)| copies.most).sum();
        // In which order those came that weren't there from the start isn't known.
        let sirens = |t: &Traits| t.sirens > 0 || t.laments > 0;
        let new_siren = |mine: bool| self.any_unit(|unit| unit.mine == mine && sirens(&unit.traits) && unit.arrives != Arrives::Already);
        if new_siren(true) && (self.can_curse_ours() || exchange || new_siren(false)) {
            return refuse("healing for a death, with something else that comes of it");
        }
        // Those die tile by tile.
        let both_sirens = mine(|t| t.sirens > 0 || t.laments > 0) && theirs(|t| t.sirens > 0 || t.laments > 0);
        let by_row = self.kinds.iter().flat_map(|copies| &copies.rule.stages).any(|stage| stage.group.is_some_and(|group| group.row));
        if both_sirens && (by_row || self.has(|does| matches!(does, Does::Rotate(_)))) {
            return refuse("healing and damage for our General at once, with a card that kills tile by tile");
        }
        if all(|t| t.burns > 0) {
            if all(|t| t.mourns > 0 || t.teleports) || self.can_grow_by_deaths() || all(|t| t.laments > 0) || mine(|t| t.sirens > 0) {
                return refuse("damage for healing, with something else that comes of a death");
            }
            if all(|t| t.leaves_unit.is_some()) {
                return refuse("damage for healing, with a unit that another leaves");
            }
            // Who dies of that has still heard of those who died of the card before it healed.
            let heals_after = |does: &Does| matches!(does, Does::HealOurGeneral(_));
            if self.any_unit(Unit::baffled_later) && self.has(heals_after) {
                return refuse("damage for healing, with a unit that brings others for a death");
            }
            // It would be next to them by then.
            let heals = |rule: &Rule| {
                let by_gambit = matches!(rule.gambit, Some(Gambit::HealOurGeneral(_)));
                rule.is_unit && (by_gambit || rule.does().any(|does| matches!(does, Does::Heal(_) | Does::HealOurGeneral(_))))
            };
            if theirs(|t| t.burns > 0) && self.kinds.iter().any(|copies| heals(&copies.rule)) {
                return refuse("damage for healing, with a minion that heals as it arrives");
            }
            if mine(|t| t.burns > 0) && theirs(|t| t.burns > 0) || theirs(|t| t.burns > 0) && !self.worn.is_empty() {
                return refuse("damage for healing on both sides, or to a General with artifacts");
            }
        }
        if self.spawned().is_some() {
            let twice = blast || self.has(|does| matches!(does, Does::Ready | Does::Blast));
            let moves = exchange
                || copies
                || all(|t| t.teleports)
                || cursed + curses > 0
                || self.worn.iter().any(|worn| worn.gives.leads || worn.gives.backed != 0);
            // The two could want the same tile.
            let leaves = theirs(|t| t.leaves_unit.is_some());
            if twice || moves || leaves {
                return refuse("a unit that damage brings, with something else that depends on it");
            }
        }
        let each_blow = self.can_draw_by_blows();
        // Whoever strikes something icy is stunned even if that does nothing.
        let each_blow = each_blow || all(|t| t.chills == Some(Chills::WhoeverHurtsIt));
        if each_blow && self.can_be_immune() {
            return refuse("a unit that nothing hurts, with something that comes of each blow");
        }
        if self.can_be_immune()
            && (cursed + curses > 0
                || exchange
                || copies
                || all(|t| t.mourns > 0 || t.sirens > 0 || t.laments > 0 || t.burns > 0)
                || theirs(Traits::spills))
        {
            return refuse("a unit that nothing hurts, with something else that comes of damage");
        }
        if self.theirs.len() > 1 && self.kinds.iter().any(|copies| copies.rule.gambit == Some(Gambit::RemoveArtifact) || copies.rule.raids) {
            return refuse("one of several artifacts, by chance which");
        }
        // Each hit wears their artifacts down by itself.
        let hits = |rule: &Rule| {
            let from_gambit = matches!(rule.gambit, Some(Gambit::DamageNearby(_) | Gambit::DamageInFront(_) | Gambit::DamageGenerals { .. }));
            usize::from(from_gambit) + rule.does().filter(|does| matches!(does, Does::Damage(_) | Does::DamageAround(_))).count()
        };
        let several = self.kinds.iter().any(|copies| hits(&copies.rule) > 1);
        // What tramples a minion comes to the General besides the blow itself, if that reaches it too.
        let can_blast = self.has(|does| matches!(does, Does::Blast | Does::Frenzy));
        let tramples = |unit: &Unit| {
            let t = &unit.traits;
            (unit.mine || exchange && !unit.general) && t.spills() && (t.frenzy || t.blast || can_blast)
        };
        let several = several || self.any_unit(tramples);
        let counted = !self.theirs.is_empty() || theirs(|t| t.by_wounds > 0);
        if all(|t| t.by_hits > 0) && (several || blast && mine(|t| t.joined) || all(|t| t.burns > 0 || t.joined)) {
            return refuse("attack for each hit, with several at once");
        }
        // Two of those can hurt our General for one healing.
        if mine(|t| t.by_wounds > 0) && theirs(|t| t.burns > 0) {
            return refuse("attack for each hit to our General, with several at once");
        }
        if theirs(|t| t.by_hits > 0) && self.worn.iter().any(|worn| worn.gives.weakens) {
            return refuse("attack that becomes 1, for a unit that gains some at the same time");
        }
        // Whoever is hurt as it arrives.
        if mine(|t| t.by_hits > 0) && (self.can_flash() || self.cheapening() > 0) {
            return refuse("attack for each hit, with minions that are hurt as they arrive");
        }
        let watches = |t: &Traits| t.avenges() || t.by_hits > 0 || t.stings > 0 || t.jealous;
        if all(watches) && (exchange || copies) {
            return refuse("a unit that watches for damage or the other player's minions, with copies or units that change sides");
        }
        if all(|t| t.avenges() || t.by_hits > 0 || t.stings > 0) && self.can_be_immune() {
            return refuse("a unit that nothing hurts, with others that watch for damage");
        }
        if theirs(|t| t.stings > 0) {
            let heals = |t: &Traits| t.mourns > 0 || t.sirens > 0 || t.laments > 0 || t.leeches > 0 || t.drains || t.leaves_unit.is_some();
            let heals = all(heals) || self.worn.iter().any(|worn| worn.gives.heals > 0);
            if heals || cursed + curses > 0 || self.spawned().is_some() {
                return refuse("damage for each new minion, with something else that hasn't been tried");
            }
        }
        // It isn't known whether whoever such a spell kills still hears of the new unit.
        let brings_and_kills = |copies: &Copies| {
            let brings = |does: &Does| matches!(does, Does::Summon(_) | Does::SummonInFrontOfEnemies(_) | Does::SummonAgain | Does::Clone);
            copies.rule.is_spell() && copies.rule.does().any(brings) && copies.rule.does().any(Does::can_kill)
        };
        if theirs(|t| t.stings > 0) && self.kinds.iter().any(brings_and_kills) {
            return refuse("damage for each new minion, with a spell that also kills");
        }
        // What a unit does that comes after a death isn't followed, and this could end the game.
        if all(|t| t.stings > 0) && self.any_unit(Unit::baffled_later) {
            return refuse("damage for each new minion, with a unit that brings some after a death");
        }
        // The artifacts are repaired before the damage comes.
        if theirs(|t| t.stings > 0) && self.kinds.iter().any(|copies| copies.rule.gambit == Some(Gambit::RefreshArtifacts)) {
            return refuse("damage for each new minion, with one that repairs artifacts");
        }
        // Only what an enemy leaves where it dies comes to their side.
        if mine(|t| t.stings > 0) && theirs(|t| t.leaves_unit.is_some()) {
            return refuse("damage for each new enemy, with one that another leaves");
        }
        if counted && (several || cursed + curses > 0 || mine(|t| t.mourns > 0 || t.laments > 0 || t.burns > 0 || t.joined)) {
            return refuse("an artifact on the enemy General that can take several hits at once");
        }
        if self.worn.iter().chain(&self.theirs).any(|worn| worn.gives.heals > 0) && all(|t| t.burns > 0) {
            return refuse("healing for a kill, with something else that comes of it");
        }
        // Everybody hit by a Blast strikes back, and only the last blow is the one that kills.
        if blast && self.theirs.iter().any(|worn| worn.gives.heals > 0) {
            return refuse("healing for a kill by the enemy General, with others that strike back too");
        }
        if copies && all(|t| t.sirens > 0 || t.laments > 0) || (exchange || copies) && all(|t| t.burns > 0 || t.emboldens.is_some() || t.rooted) {
            return refuse("an ability that hasn't been tried with copies or units that change sides");
        }
        if self.can_be_harmless() && (exchange || copies) {
            return refuse("no damage to Generals, with something that hasn't been tried");
        }
        if copies && (self.has(|does| *does == Does::HealthBecomesAttack) || theirs(|t| t.resized)) {
            return refuse("a copy of a unit with changed health");
        }
        if all(|t| t.still) {
            let changes = |does: &Does| {
                matches!(does, Does::SwapStats | Does::AttackFollowsHealth | Does::HealthBecomesAttack | Does::AddHealthToAttack)
                    || does.changes_sides()
            };
            if self.has(changes) {
                return refuse("a structure, with something that changes its attack or its side");
            }
        }
        let baffles = |wanted: fn(&Baffles) -> bool| self.any_unit(|unit| wanted(&unit.baffles()));
        if baffles(|b| *b != Baffles::default()) {
            // A cursed unit can be somewhere else by the time that it hurts its neighbours, or have more of them.
            if cursed + curses > 0 {
                return refuse("curses, with a unit that does something the model doesn't follow");
            }
            if (exchange || takes) && baffles(|b| b.general_hurt || b.others_hurt || b.foes_hurt) {
                return refuse("a unit that watches its side for damage, with changed sides");
            }
            // What hurts it can be silenced, killed or alone before it has done the rest.
            let does_more = |t: &Traits| t.spills() || t.drains || t.tends > 0 || t.spite > 0 || t.joined;
            if baffles(|b| b.hurt && !b.risky) && all(does_more) {
                return refuse("a unit that does something when it is hurt, with an attack that does more");
            }
            // The engine asks for the second choice when the first has done its damage, and whoever that was may be elsewhere or alive.
            let hurts_first = |rule: &Rule| {
                let first = rule.stages.iter().rev().skip(1);
                first.flat_map(|stage| &stage.does).any(|does| matches!(does, Does::Damage(_) | Does::DamageAround(_) | Does::Kill | Does::Take(_)))
            };
            let by_damage = |b: &Baffles| b.hurt || b.dies || b.foes_hurt || b.general_hurt || b.others_hurt;
            if baffles(by_damage) && self.kinds.iter().any(|copies| hurts_first(&copies.rule)) {
                return refuse("a unit that does something the model doesn't follow, with a card that hurts and then lets us choose");
            }
            // The engine counts its damage to an empty tile too.
            // Who is moved and hurt at once can be saved by what it gets for having moved.
            let moves = mine(|t| t.joined) || self.has(|does| matches!(does, Does::Rotate(_)));
            if baffles(|b| b.moves) && moves {
                return refuse("a unit that does something for moving, with something that moves and hurts");
            }
            if baffles(|b| b.foes_hurt) && self.has(|does| matches!(does, Does::Rotate(_))) {
                return refuse("a unit that watches the other side for damage, with Firewhirl");
            }
            // That it would have been hurt can be enough.
            if self.can_be_immune() && baffles(|b| b.hurt) {
                return refuse("a unit that does something when it is hurt, with damage that is prevented");
            }
        }
        // That the enemy General has dearer cards is nothing to us.
        let on_us = |unit: &Unit| unit.traits.hampers && unit.mine == unit.general;
        if self.any_unit(on_us) || exchange && all(|t| t.hampers) {
            return refuse("dearer cards for us");
        }
        if all(|t| t.drains) {
            let watches = |t: &Traits| t.burns > 0 || t.by_heals != Buff::default() || t.mourns > 0 || t.sirens > 0 || t.laments > 0;
            if exchange || all(watches) || cursed + curses > 0 || self.can_be_immune() || all(|t| t.drains && (t.spills() || t.joined)) {
                return refuse("healing by damage, with something else that comes of it");
            }
            // Which of the two comes first would matter to the enemy General.
            let several = blast || mine(|t| t.frenzy) || self.has(|does| *does == Does::Frenzy);
            if theirs(|t| t.drains) && (several || mine(|t| t.spills() || t.joined)) {
                return refuse("healing for the enemy by striking back, with an attack that hits several");
            }
        }
        if self.any_unit(|unit| unit.traits.waits != Waits::default()) {
            self.check_waits(exchange)?;
        }
        if all(|t| t.company.is_some()) {
            let changes = |does: &Does| matches!(does, Does::HealthBecomesAttack | Does::AddHealthToAttack | Does::SwapStats | Does::Rotate(_));
            let weakens = self.worn.iter().any(|worn| worn.gives.weakens) || self.has(|does| *does == Does::Blind);
            if exchange || copies || weakens || self.spawned().is_some() || self.has(changes) {
                return refuse("attack for others on its side, with something that hasn't been tried");
            }
        }
        if all(|t| t.tends > 0) {
            let watches = |t: &Traits| t.burns > 0 || t.by_heals != Buff::default() || t.mourns > 0 || t.sirens > 0 || t.laments > 0;
            if exchange || copies || all(watches) || cursed + curses > 0 || theirs(Traits::spills) {
                return refuse("healing by an attack, with something else that comes of it");
            }
        }
        // It would hurt our General once more, by itself.
        if theirs(|t| t.spite > 0) && (blast || !self.worn.is_empty() || mine(|t| t.avenges()) || self.can_be_immune() || exchange) {
            return refuse("damage by striking back, with something else that comes of it");
        }
        // Each would hurt our General by itself.
        if theirs(|t| t.pierces > 0) && blast {
            return refuse("damage by striking back for each that it hits, with Blast");
        }
        if self.has(|does| *does == Does::Fly) && all(|t| t.rooted || t.still) {
            return refuse("Flying for a unit without speed");
        }
        // Whoever strikes back does so as usual.
        if theirs(|t| t.doubles || t.harmless) || exchange && self.any_unit(|unit| !unit.general && unit.traits.doubles) {
            return refuse("an enemy whose damage is changed for good");
        }
        let doublings: i64 = self.does().filter(|(_, does)| **does == Does::Double).map(|(copies, _)| copies.most).sum();
        if doublings + i64::from(all(|t| t.doubles)) > 1 {
            return refuse("double damage to minions more than once");
        }
        if both_ways && all(|t| t.forges || t.forges_times > 0)
            || changes(|t| t.zeal > 0 || t.joined || t.double_to_minions || t.by_summons != Buff::default())
        {
            return refuse("an ability that hasn't been tried on both sides");
        }
        if exchange && self.has(|does| matches!(does, Does::SummonInFrontOfEnemies(_))) {
            return refuse("units in front of enemies, with units that change sides");
        }
        // Only those that are there from the start have a place for one in front of them.
        let new_enemy = |unit: &Unit| !unit.mine && unit.arrives != Arrives::Already;
        if self.has(|does| matches!(does, Does::SummonInFrontOfEnemies(_))) && self.any_unit(new_enemy) {
            return refuse("units in front of enemies, with enemies that come later");
        }
        let only_theirs = |stage: &Stage| !stage.does.contains(&Does::Silence) || matches!(stage.pick, Pick::Unit { side: Side::Enemy, .. });
        let only_theirs = self.kinds.iter().flat_map(|copies| &copies.rule.stages).all(only_theirs) && !self.dispels();
        if !only_theirs && mine(|t| t.celerity) {
            return refuse("silencing a unit that has or had two attacks");
        }
        let follows = self.has(|does| *does == Does::AttackFollowsHealth) || all(|t| t.bonded);
        let changes_health = |does: &Does| matches!(does, Does::HealthBecomesAttack | Does::SourceBecomesCopy) || does.changes_sides();
        if follows && self.silences() || (follows || self.has(|does| *does == Does::AddHealthToAttack)) && self.has(changes_health) {
            return refuse("attack from health, with changed health or sides");
        }
        if follows && (all(|t| t.rearmed) || self.has(|does| matches!(does, Does::Take(_)))) {
            return refuse("attack that follows health, with attack that is replaced");
        }
        let replaced = |unit: &Unit| unit.traits.company.is_some() && (unit.traits.rearmed || unit.arrives == Arrives::Taken);
        if self.any_unit(replaced) {
            return refuse("a unit that gets attack for others, with attack that is replaced");
        }
        if all(|t| t.backstab > 0 && t.doubles) {
            return refuse("Backstab with double damage to minions");
        }
        if follows && (all(|t| t.doubles) || self.has(|does| *does == Does::Double)) {
            return refuse("attack that follows health, with an attack that does more");
        }
        // One of ours takes over what the other has by then, and nothing else.
        if copies_theirs
            && self.silences()
            && self.any_unit(|unit| !unit.mine && (unit.traits.ranged || unit.traits.frenzy || unit.traits.blast || unit.traits.flying))
        {
            return refuse("a copy of a silenced unit with a way to attack or move");
        }
        if copies
            && (exchange
                || all(|t| {
                    t.mourns > 0
                        || t.double_to_minions
                        || t.joined
                        || t.spills()
                        || t.drains
                        || t.still
                        || t.forges
                        || t.backstab > 0
                        || t.zeal > 0
                        || t.by_summons != Buff::default()
                }))
        {
            return refuse("a copy of a unit with an ability that hasn't been tried on our side");
        }
        if exchange && self.has(|does| matches!(does, Does::Martyr | Does::Fly | Does::Unafraid)) || changes(|t| t.unafraid || t.flying) {
            return refuse("an ability that hasn't been tried with units that change sides");
        }
        let on_generals = |stage: &Stage| stage.does.contains(&Does::Blast) && !matches!(stage.pick, Pick::Unit { generals: false, .. });
        let given = self.kinds.iter().any(|copies| copies.rule.stages.iter().any(on_generals));
        if worn_blast > 1 || worn_blast == 1 && (given || self.units[self.general].traits.blast) {
            return refuse("Blast for our General from two sides");
        }
        if self.kinds.iter().filter(|copies| copies.rule.stages.iter().any(|stage| stage.pick == Pick::Middle)).count() > 1 {
            return refuse("two different cards that turn part of the board");
        }
        if self.worn.iter().any(|worn| worn.gives.leads) && (self.can_provoke_for_us() || exchange || !self.mana_tiles.is_empty()) {
            return refuse("a unit that follows our General, with something that hasn't been tried");
        }
        let infiltrates = |t: &Traits| t.infiltrates > 0 || t.infiltrates_twice || t.returns.is_some();
        if copied(infiltrates) || changes(infiltrates) {
            return refuse("Infiltrate, with copies or units that change sides");
        }
        if all(|t| t.infiltrates_twice && t.celerity) {
            return refuse("Infiltrate with Celerity");
        }
        let theirs_gets = |t: &Traits| t.wills > 0 || t.returns.is_some() || t.scholar > 0 || t.waits.ours;
        if self.has(|does| *does == Does::StealHand) && self.any_unit(|unit| !unit.mine && theirs_gets(&unit.traits)) {
            return refuse("cards for the enemy, with a card that takes them");
        }
        let parts = |mine: bool| self.units.iter().filter(|unit| unit.mine == mine).map(|unit| unit.traits.parts).sum::<i64>();
        if self.our_parts + parts(true) >= PARTS || self.parts + parts(false) >= 2 * PARTS || all(|t| t.parts > 0) && (exchange || copies) {
            return refuse("parts of MECHAZ0R that change sides, or enough for one of ours or for two of theirs");
        }
        let from_hand = |unit: &Unit| matches!(unit.arrives, Arrives::Already | Arrives::Played { .. } | Arrives::Becomes);
        if all(|t| t.spurs) && (exchange || copies || self.units.iter().any(|unit| !from_hand(unit))) {
            return refuse("a unit that makes the next minion ready, with minions that don't come from the hand");
        }
        let cheapening = self.cheapening();
        if all(|t| t.cheapens) && (exchange || copies_theirs) {
            return refuse("cheaper minions, with something that hasn't been tried");
        }
        let hushes = |copies: &Copies| {
            let does = |does: &Does| matches!(does, Does::Silence | Does::Dispel(_));
            copies.rule.is_unit && (copies.rule.gambit == Some(Gambit::DispelNearby) || copies.rule.does().any(does))
        };
        if (cheapening > 0 || mine(|t| t.spurs)) && self.kinds.iter().any(hushes) {
            return refuse("a unit that does something to new minions, with one that can silence it as it arrives");
        }
        let moves = |does: &Does| matches!(does, Does::SwapWithSource | Does::SourceGoes | Does::ToFrontOfGeneral | Does::ToBehindGeneral);
        let aims = |stage: &Stage| !matches!(stage.pick, Pick::Unit { side: Side::Enemy, .. });
        let moves = |rule: &Rule| {
            rule.is_unit && rule.does().any(moves) && rule.stages.iter().any(|stage| !matches!(stage.pick, Pick::Tile { .. }) && aims(stage))
        };
        if mine(|t| t.spurs) && self.kinds.iter().any(|copies| moves(&copies.rule)) {
            return refuse("a unit that makes the next minion ready, with one that moves it as it arrives");
        }
        if cheapening > 0 {
            let icy = |unit: &Unit| unit.mine && unit.arrives != Arrives::Already && unit.traits.chills == Some(Chills::WhoeverHurtsIt);
            if self.can_draw_by_blows() || self.any_unit(icy) {
                return refuse("cheaper minions that are hurt, with something that comes of it");
            }
        }
        if self.can_flash() || cheapening > 0 {
            if all(|t| t.returns.is_some()) {
                return refuse("a cheaper minion, with one that comes back");
            }
            if copies_theirs {
                return refuse("a cheaper minion that is hurt, with copies");
            }
            // It dies as it arrives.
            let toll = cheapening + if self.can_flash() { FLASH } else { 0 };
            let is_frail = |unit: &&Unit| matches!(unit.arrives, Arrives::Played { .. }) && unit.base.hp <= toll;
            let does_more = |unit: &Unit| {
                let t = &unit.traits;
                let swaps = self.kinds.iter().any(|copies| copies.rule.id == unit.id && copies.rule.does().any(|does| *does == Does::SwapWithSource));
                t.leaves.is_some()
                    || t.leaves_unit.is_some()
                    || t.curse.damage > 0
                    || t.wills > 0
                    || t.sirens > 0
                    || t.laments > 0
                    || t.teleports
                    || t.returns.is_some()
                    || swaps
            };
            // Whether it has the time to take a mana tile depends on what else happens before it dies. Only one of the two ways leaves it that
            // for sure, and an Opening Gambit if that finds something to do. For a spell that comes back this is known.
            let opens = |rule: &Rule| rule.opens && rule.gambit != Some(Gambit::RetrieveSpell);
            let is_unsure = |unit: &Unit| {
                let of_card = matches!(unit.arrives, Arrives::Played { kind, .. } if opens(&self.kinds[kind].rule));
                is_frail(&unit) && (cheapening > 0 || of_card)
            };
            if self.can_flash() && !self.mana_tiles.is_empty() && self.any_unit(is_unsure) {
                return refuse("a minion that dies as it arrives, with mana tiles that it may take first");
            }
            let watches = |t: &Traits| t.mourns > 0 || t.burns > 0 || t.stings > 0 || t.by_summons != Buff::default();
            let mut frail = self.units.iter().filter(is_frail).peekable();
            if frail.peek().is_some() && (all(watches) || self.can_grow_by_deaths()) || frail.any(does_more) {
                return refuse("a minion that dies as it arrives, with something that hasn't been tried");
            }
        }
        let watches =
            |t: &Traits| t.tutors != Buff::default() || t.by_spells != Buff::default() || t.by_their_spells != Buff::default() || t.leeches > 0;
        if all(watches) {
            // The spell already sees what they have gained.
            let looks = |does: &Does| matches!(does, Does::HealthBecomesAttack | Does::Martyr | Does::Rebase(_));
            let by_attack = |stage: &Stage| stage.group.is_some_and(|group| group.most_atk.is_some());
            if self.has(looks) || self.kinds.iter().any(|copies| copies.rule.stages.iter().any(by_attack)) {
                return refuse("a unit that grows with each spell, with a spell that looks at that");
            }
            if both_ways || copies || exchange && all(|t| t.leeches > 0) {
                return refuse("a unit that watches for spells, with copies or units that change sides");
            }
        }
        // If the spell destroys it, it does its damage after all.
        if mine(|t| t.leeches > 0) && self.can_be_harmless() {
            return refuse("damage for each spell, from a unit that may do none to Generals");
        }
        if mine(|t| t.leeches > 0) && (counted || all(|t| t.burns > 0) || theirs(|t| t.mourns > 0 || t.sirens > 0 || t.laments > 0)) {
            return refuse("damage and healing for each spell, with something else that comes of it");
        }
        // It heals what they have just done.
        let heals_theirs = |stage: &Stage| {
            let is_ours = matches!(stage.pick, Pick::Unit { side: Side::Ally, .. }) || stage.group.is_some_and(|group| group.side == Side::Ally);
            stage.does.iter().any(|does| matches!(does, Does::Heal(_))) && !is_ours
        };
        let spells = self.kinds.iter().filter(|copies| copies.rule.is_spell());
        if mine(|t| t.leeches > 0) && spells.flat_map(|copies| &copies.rule.stages).any(heals_theirs) {
            return refuse("damage for each spell, with a spell that can heal the enemy General");
        }
        if mine(|t| t.hushes) && (exchange || copies) {
            return refuse("silence before a blow, with copies or units that change sides");
        }
        if theirs(|t| t.hushes) && (self.can_be_immune() || mine(|t| t.celerity || t.infiltrates_twice || t.spills() || t.joined)) {
            return refuse("silence by striking back, with something that hasn't been tried");
        }
        if all(|t| t.lures) && (exchange || copies) {
            return refuse("a unit that lures others, with copies or units that change sides");
        }
        if self.can_thrift() && all(|t| (t.forges || t.forges_times > 0) && t.forges_for == Goods::Spells) {
            return refuse("spells made cheaper in two ways");
        }
        let growths: i64 = self.does().filter(|(_, does)| grows(does)).map(|(copies, _)| copies.most).sum();
        if growths + self.units.iter().filter(|unit| unit.traits.growth != Buff::default()).count() as i64 > 1 {
            return refuse("more than one card that gives something for each death");
        }
        if copies && (growths > 0 || all(|t| t.growth != Buff::default())) {
            return refuse("something for each death, with copies");
        }
        let teleports = self.units.iter().filter(|unit| unit.traits.teleports).count();
        if teleports > 1 {
            return refuse("two units that bring a General where they die");
        }
        if teleports > 0 {
            let goes = |rule: &Rule| rule.does().any(|does| *does == Does::GeneralGoes) && rule.does().any(|does| matches!(does, Does::Damage(_)));
            let turns = self.has(|does| matches!(does, Does::Rotate(_))) || self.kinds.iter().any(|copies| goes(&copies.rule));
            if exchange || copies || turns || all(|t| t.joined) {
                return refuse("a unit that brings a General where it dies, with something else that moves units");
            }
        }
        if self.worn.iter().any(|worn| worn.gives.weakens) {
            let from_health = all(|t| t.bonded) || self.has(|does| matches!(does, Does::AttackFollowsHealth | Does::HealthBecomesAttack));
            if from_health
                || exchange
                || copies
                || self.theirs.iter().any(|worn| worn.gives.banner != 0)
                || theirs(|t| t.infiltrates > 0 || t.infiltrates_twice)
            {
                return refuse("attack that becomes 1, with something else that changes it");
            }
            // Which of the two counts would depend on what came first.
            if self.worn.iter().any(|worn| worn.gives.weakens_generals) && self.theirs.iter().any(|worn| worn.gives.atk != 0) {
                return refuse("attack that becomes 1, for a General with an artifact that gives some");
            }
        }
        if self.has(|does| *does == Does::Blind) {
            let from_health = all(|t| t.bonded) || self.has(|does| matches!(does, Does::AttackFollowsHealth | Does::HealthBecomesAttack));
            if from_health || exchange || copies || all(|t| t.infiltrates > 0 || t.infiltrates_twice) {
                return refuse("attack that becomes 0, with something else that changes it");
            }
        }
        if self.worn.iter().any(|worn| worn.gives.reshuffles) {
            let draws = self.kinds.iter().any(|copies| copies.rule.draws() > 0) || self.fetches() || self.can_draw_by_blows();
            if draws || mine(|t| t.wills > 0) {
                return refuse("an artifact that goes to the deck, with cards that are drawn");
            }
        }
        if self.retrieves() && self.bloodbound.is_some() {
            return refuse("a spell that comes back, with a Bloodbound Spell");
        }
        if mine(|t| t.collects) || (exchange || copies) && all(|t| t.collects) {
            return refuse("a card for each spell that does damage");
        }
        let swaps = self.has(|does| *does == Does::SwapStats);
        if swaps {
            let others = |does: &Does| matches!(does, Does::AttackFollowsHealth | Does::HealthBecomesAttack | Does::AddHealthToAttack);
            if self.has(others) || both_ways || copies || all(|t| t.bonded) {
                return refuse("attack and health that change places, with something else that changes them");
            }
        }
        if swaps && self.silences() {
            return refuse("attack and health that change places, with silence");
        }
        if takes
            && (exchange
                || copies
                || self.spawned().is_some()
                || theirs(|t| t.leaves_unit.is_some() || t.teleports || t.baffled_later() || t.returns.is_some()))
        {
            return refuse("an enemy that comes back on our side, with something that hasn't been tried");
        }
        // It would already act on the minion that brings it over, or on its own death.
        let watches = |t: &Traits| {
            t.cheapens
                || t.spurs
                || t.by_summons != Buff::default()
                || t.by_deaths != Buff::default()
                || t.growth != Buff::default()
                || t.avenges()
                || t.by_hits > 0
                || t.stings > 0
        };
        if takes && (theirs(watches) || self.has(grows)) {
            return refuse("an enemy that comes back on our side and watches for deaths or new minions");
        }
        if self.returns_to_hand() && (copies || self.has(|does| *does == Does::StealHand) || all(|t| t.returns.is_some())) {
            return refuse("a unit that goes back to the hand, with something that hasn't been tried");
        }
        let transforms = self.has(|does| matches!(does, Does::Transform(_)));
        if transforms && copies {
            return refuse("a unit that is transformed, with something that hasn't been tried");
        }
        if all(|t| t.rallies > 0) && (exchange || copies || self.has(|does| *does == Does::HealthBecomesAttack)) {
            return refuse("attack for all on a side, with something that hasn't been tried");
        }
        if self.worn.iter().any(|worn| worn.gives.absorbs > 0) {
            return refuse("an artifact on our General that absorbs damage");
        }
        // Only healing by a card is counted.
        let heals = |t: &Traits| t.by_heals != Buff::default();
        if all(heals) {
            let others = |t: &Traits| t.mourns > 0 || t.sirens > 0 || t.laments > 0 || t.leeches > 0;
            if all(others) || self.worn.iter().chain(&self.theirs).any(|worn| worn.gives.heals > 0) {
                return refuse("a unit that grows by healing, with healing by an ability");
            }
            // Which of the two comes first would matter.
            if all(|t| t.burns > 0) || cursed + curses > 0 {
                return refuse("a unit that grows by healing, with something else that comes of it");
            }
        }
        if self.has(|does| matches!(does, Does::Fetch(..))) && (all(|t| t.wills > 0) || self.can_draw_by_blows()) {
            return refuse("cards from anywhere in the deck, with cards for a death or a blow");
        }
        if all(Traits::forges_for_minions) && (cheapening > 0 || self.can_flash() || all(|t| t.returns.is_some())) {
            return refuse("minions made cheaper in two ways, or one that comes back");
        }
        if self.can_bless() {
            // A copy would get it once more. Whoever takes the place of another isn't new.
            let is_usual =
                |unit: &Unit| matches!(unit.arrives, Arrives::Already | Arrives::Played { .. } | Arrives::Summoned { .. } | Arrives::Becomes);
            if copies || self.has(|does| *does == Does::SummonAgain) || self.units.iter().any(|unit| !is_usual(unit)) {
                return refuse("something for each new minion, with one that comes in an unusual way");
            }
            if cheapening > 0 || self.can_flash() {
                return refuse("something for each new minion, with one that is hurt as it arrives");
            }
        }
        let absorbing = self.theirs.iter().filter(|worn| worn.gives.absorbs > 0).count();
        if absorbing > 0 {
            // It isn't known whether these do anything if no damage is left.
            let by_damage = self.worn.iter().any(|worn| worn.gives.spawns.is_some() || worn.gives.weakens);
            let by_damage = by_damage || self.can_draw_by_blows() || mine(|t| t.spills() || t.drains);
            if absorbing > 1 || by_damage || theirs(|t| t.immune) || self.has(|does| *does == Does::Immune) {
                return refuse("damage that is absorbed, with something that hasn't been tried");
            }
        }
        const MOST_WORN: usize = 3; // the next takes the place of the oldest
        if self.worn.len() > MOST_WORN {
            return refuse("too many artifacts");
        }
        let does_more = |t: &Traits| t.celerity || t.forges_times > 0;
        let celerity = |t: &Traits| t.celerity;
        if (exchange || copies) && self.can_draw_by_blows() || copies && all(does_more) || changes(celerity) {
            return refuse("an ability that hasn't been tried with copies or units that change sides");
        }
        if all(|t| t.chills.is_some()) && (cursed + curses > 0 || all(|t| t.joined)) {
            return refuse("a unit that stuns, with something that hasn't been tried");
        }
        if cursed + curses > 1 {
            return refuse("two cursed units");
        }
        if cursed + curses > 0 && (copies || mine(|t| t.joined)) {
            return refuse("a curse, with something that hasn't been tried");
        }
        // The curse is that unit's own damage, and kills as its blows do.
        let can_be_deadly = self.has(|does| *does == Does::Deadly) || all(|t| t.deadly);
        if can_be_deadly && all(|t| t.burns > 0 || t.cheapens) {
            return refuse("damage by an ability, from a unit whose damage kills");
        }
        // It dies of the blow in return before what it hits dies, and not after it as usual.
        if both_sirens && self.has(|does| *does == Does::Deadly) {
            return refuse("units on both sides that heal or hurt as they die, with damage that kills");
        }
        // Given later than its own abilities, it kills after those have acted: whoever it hits has already swapped places with it.
        if all(|t| t.joined) && self.has(|does| *does == Does::Deadly) {
            return refuse("a unit that swaps places by attacking, with damage that kills");
        }
        if cursed + curses > 0 && can_be_deadly {
            return refuse("a curse, with a unit whose blows kill");
        }
        if cursed + curses > 0 && all(|t| t.doubles_all) {
            return refuse("a curse, with a unit that doubles all its damage");
        }
        if cursed + curses > 0 && self.has(|does| matches!(does, Does::Rotate(_))) {
            return refuse("a curse, with units that turn before they are hurt");
        }
        // The model looks for the neighbours before the minion is there.
        let can_be_ours = self.can_curse_ours();
        // It would draw a card for each neighbour that its curse hurts.
        if can_be_ours && self.can_draw_by_blows() {
            return refuse("a curse on our own unit, with a card for each blow");
        }
        // Whoever is taken is an enemy as it dies.
        let hurts_ours = |does: &Does| does.can_kill() && !matches!(does, Does::Take(_));
        let hurts = |rule: &Rule| {
            rule.is_unit && (matches!(rule.gambit, Some(Gambit::DamageNearby(_) | Gambit::DamageInFront(_))) || rule.does().any(hurts_ours))
        };
        if can_be_ours && self.kinds.iter().any(|copies| hurts(&copies.rule)) {
            return refuse("a curse on our own unit, with a minion that hurts as it arrives");
        }
        // They kill tile by tile and hold those deaths back, which is only known for one on each side.
        let several = self.kinds.iter().any(|copies| copies.rule.holds_several_back());
        let grows_by_deaths = self.can_grow_by_deaths();
        if several
            && (all(|t| t.mourns > 0 || t.laments > 0) || both_sirens || cursed + curses > 0 || grows_by_deaths && all(|t| t.leaves_unit.is_some()))
        {
            return refuse("a minion that can kill several as it arrives, with something else that comes of a death");
        }
        let leaves = |t: &Traits| t.leaves.is_some() || t.leaves_unit.is_some();
        if exchange && all(leaves) || copied(leaves) {
            return refuse("a unit that leaves something, with copies or units that change sides");
        }
        let come_or_go = mine(|t| t.joined) || self.has(|does| matches!(does, Does::Rotate(_) | Does::SummonInFrontOfEnemies(_)));
        if come_or_go && all(|t| t.leaves_unit.is_some()) {
            return refuse("a unit that leaves another, where others come or go at the same time");
        }
        if self.can_draw_by_blows() && mine(|t| t.mourns > 0 || t.laments > 0 || t.burns > 0 || t.leeches > 0) {
            return refuse("cards for damage, with a unit that does it by an ability");
        }
        if self.can_draw_by_blows() && mine(|t| t.spills() || t.joined) {
            return refuse("a card for each blow, with an attack that does more");
        }
        let silence = self.silences();
        if silence && self.has(|does| *does == Does::HealthBecomesAttack) {
            return refuse("silence with changed health");
        }
        if self.bloodbound.is_some() && self.any_unit(|unit| unit.traits.forges && unit.traits.forges_for == Goods::Spells) {
            return refuse("a Bloodbound Spell that may be cheaper");
        }
        Ok(())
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
        let mut costs: Vec<i64> = self.kinds.iter().flat_map(|copies| std::iter::repeat_n(cost(copies), copies.most as usize)).collect();
        costs.sort_unstable();
        let once: i64 = self.units.iter().filter(|unit| unit.mine || takes).map(|unit| unit.fresh).sum();
        let flashes: i64 = self.does().filter(|(_, does)| **does == Does::Flash).map(|(copies, _)| copies.most).sum();
        let flashes = flashes + i64::from(self.units[self.general].traits.flash);
        let thrifts: i64 = self.does().filter(|(_, does)| matches!(does, Does::Thrift { .. })).map(|(copies, _)| copies.most).sum();
        let thrifts = thrifts + i64::from(self.units[self.general].traits.thrift);
        let mut mana = self.mana + self.mana_tiles.len() as i64 + once + flashes * FLASH + thrifts;
        let cards = costs.into_iter().take_while(|cost| {
            mana -= cost;
            mana >= 0
        });
        cards.count()
    }
    /// How many moves and attacks there can be.
    pub fn most_actions(&self) -> usize {
        let rounds = if self.any_unit(|unit| unit.traits.celerity || unit.traits.infiltrates_twice) { 2 } else { 1 };
        // For one unit, or for all of ours.
        let readied =
            |stage: &Stage| if stage.group.is_some_and(|group| group.minions) { self.units.iter().filter(|unit| unit.mine).count() } else { 1 };
        let readies = self.kinds.iter().flat_map(|copies| {
            let stages = copies.rule.stages.iter().filter(|stage| stage.does.contains(&Does::Ready));
            stages.map(move |stage| 2 * rounds * copies.most as usize * readied(stage))
        });
        let readies = readies.sum::<usize>();
        // Whoever has Rush is ready as soon as it changes sides.
        let rushing = self.units.iter().filter(|unit| unit.traits.rush && !unit.general).count();
        let exchanges = self.does().filter(|(_, does)| does.changes_sides()).map(|(copies, _)| copies.most as usize).sum::<usize>();
        let readies = readies + 2 * rushing * exchanges;
        // A wall that is transformed can move.
        let transforms = self.does().filter(|(_, does)| matches!(does, Does::Transform(_))).map(|(copies, _)| copies.most as usize).sum::<usize>();
        readies
            + 2 * transforms
            + 2 * rounds * self.units.iter().filter(|unit| unit.mine && unit.traits.spurs).count()
            + self
                .units
                .iter()
                .filter(|unit| !matches!(unit.arrives, Arrives::Becomes))
                .map(|unit| {
                    usize::from(!unit.moved && !unit.traits.stays()) + usize::from(!unit.attacked) + if unit.again && !unit.attacked { 2 } else { 0 }
                })
                .sum::<usize>()
    }
}
