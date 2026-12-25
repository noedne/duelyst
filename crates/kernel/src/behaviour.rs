//! What an ability can hook into, and questions abilities ask about the action in front of them. As `behaviour.ts`,
//! which says when each hook is called.

use crate::board::{any_unit_still_at, tile_at, unit_still_at};
use crate::names::{ActionType as A, ModifierType as T};
use crate::queries::*;
use crate::resolver::{M, R, Request};
use crate::types::*;
use std::sync::LazyLock;

/// What every hook must be, to be in a table that all threads share.
pub trait S: Send + Sync + 'static {}
impl<F: Send + Sync + 'static> S for F {}

pub type Hook = Box<dyn Fn(&mut R, Ix, &M, Act) + Send + Sync>;
pub type TurnHook = Box<dyn Fn(&mut R, Ix, &M) + Send + Sync>;
pub type Condition = Box<dyn Fn(&mut R, Ix, &M) -> bool + Send + Sync>;
pub type Refusal = Box<dyn Fn(&mut R, Ix, &M, &Request) -> bool + Send + Sync>;
/// `gone` holds the cards already thrown away, which no longer stand in the way.
pub type ThrownAway = Box<dyn Fn(&mut R, Ix, &M, &[Ix]) + Send + Sync>;

/// Where a card must be for an ability to work.
#[derive(Clone, Copy, Default)]
pub enum Works {
    /// An aura works nowhere else, whatever its table entry says.
    #[default]
    OnBoard,
    Everywhere,
    In(&'static [Location]),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    OpeningGambit,
    DyingWish,
}
/// Part of what its card is, so turning into something and back keeps it, as does going back to hand.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Identity {
    #[default]
    No,
    Yes,
    /// Only one that names the card it undoes.
    IfOriginalCard,
}

macro_rules! behaviour {
    (settings { $($(#[$sdoc:meta])* $setting:ident: $sty:ty,)* } hooks { $($hook:ident: $hty:ident($($arg:ty),*) $(-> $ret:ty)?,)* }) => {
        #[derive(Default)]
        pub struct Behaviour {
            $($(#[$sdoc])* pub $setting: $sty,)*
            $(pub $hook: Option<$hty>,)*
            /// Which of the hooks it has that are looked for all the time.
            hooks: u32,
        }
        /// Each sets one part, for abilities made from another.
        impl Behaviour {
            $(pub fn $setting(mut self, value: $sty) -> Self { self.$setting = value; self })*
            $(pub fn $hook(mut self, hook: impl Fn(&mut R, Ix, &M $(, $arg)*) $(-> $ret)? + S) -> Self { self.$hook = Some(Box::new(hook)); self })*
        }
    };
}
behaviour! {
    settings {
        active_in: Works,
        /// Can a dispel not remove it?
        lasting: bool,
        /// Does a copy of the unit not get it?
        not_copied: bool,
        /// Reacts to this kind of action even if it caused it itself, which nothing else does.
        reacts_to_itself: Option<A>,
        /// Only those that agree on whether the trial is completed count towards each other's limit.
        apart_if_completed: bool,
        keyword: Option<Keyword>,
        /// Hidden from the opponent, so it is re-created when the card changes sides.
        hidden: bool,
        /// How many of these one card can have working at once. 0 is no limit.
        limit: usize,
        identity: Identity,
        /// Copies of it share one list. See `lifecycle::list_mut`.
        shares_list: bool,
    }
    hooks {
        modify: Hook(Act),
        overwatch: Hook(Act),
        before: Hook(Act),
        action: Hook(Act),
        after_cleanup: Hook(Act),
        after: Hook(Act),
        refuses: Refusal(&Request) -> bool,
        progress: TurnHook(),
        grow: TurnHook(),
        end_turn: TurnHook(),
        start_turn: TurnHook(),
        turn_ended: TurnHook(),
        attaching: TurnHook(),
        // Once attached and working.
        attached: TurnHook(),
        met: Condition() -> bool,
        expired: TurnHook(),
        owner_changed: TurnHook(),
        general_lost: TurnHook(),
        aura_shrinks: TurnHook(),
        aura_grows: TurnHook(),
        counting: TurnHook(),
        recount: TurnHook(),
        removing: TurnHook(),
        // Once its card no longer has it.
        removed: TurnHook(),
        thrown_away: ThrownAway(&[Ix]),
        activated: TurnHook(),
        deactivated: TurnHook(),
        refreshed: TurnHook(),
    }
}

/// Bits for `Behaviour::has`.
pub struct Hooks;
impl Hooks {
    pub const MODIFY: u32 = 1;
    pub const OVERWATCH: u32 = 2;
    pub const BEFORE: u32 = 4;
    pub const ACTION: u32 = 8;
    pub const AFTER_CLEANUP: u32 = 16;
    pub const AFTER: u32 = 32;
    pub const END_TURN: u32 = 64;
    pub const START_TURN: u32 = 128;
    pub const TURN_ENDED: u32 = 256;
    pub const GENERAL_LOST: u32 = 512;
    /// Any of those called as auras are refreshed.
    pub const AURAS: u32 = 1024;
}
impl Behaviour {
    pub fn new() -> Behaviour {
        Behaviour::default()
    }
    /// Whether it has any of these hooks.
    pub fn has(&self, hooks: u32) -> bool {
        self.hooks & hooks != 0
    }
    fn count_hooks(&mut self) {
        let there = [
            (self.modify.is_some(), Hooks::MODIFY),
            (self.overwatch.is_some(), Hooks::OVERWATCH),
            (self.before.is_some(), Hooks::BEFORE),
            (self.action.is_some(), Hooks::ACTION),
            (self.after_cleanup.is_some(), Hooks::AFTER_CLEANUP),
            (self.after.is_some(), Hooks::AFTER),
            (self.end_turn.is_some(), Hooks::END_TURN),
            (self.start_turn.is_some(), Hooks::START_TURN),
            (self.turn_ended.is_some(), Hooks::TURN_ENDED),
            (self.general_lost.is_some(), Hooks::GENERAL_LOST),
            (self.recount.is_some() || self.aura_shrinks.is_some() || self.aura_grows.is_some(), Hooks::AURAS),
        ];
        self.hooks = there.into_iter().filter(|(has, _)| *has).map(|(_, bit)| bit).sum();
    }
}

/// Collects what each ability does. Naming one twice, or not at all, is an error.
pub struct Table(Vec<Option<Behaviour>>);
impl Table {
    pub fn set(&mut self, ty: T, mut behaviour: Behaviour) {
        behaviour.count_hooks();
        let old = self.0[ty as usize].replace(behaviour);
        assert!(old.is_none(), "{} is in the tables twice", ty.as_str());
    }
    /// For abilities that other files read, and that do nothing themselves.
    pub fn marks(&mut self, types: &[T]) {
        for &ty in types {
            self.set(ty, Behaviour::new());
        }
    }
}

static BEHAVIOURS: LazyLock<Vec<Behaviour>> = LazyLock::new(|| {
    let mut table = Table(T::ALL.iter().map(|_| None).collect());
    for fill in [
        crate::gambits::fill,
        crate::wishes::fill,
        crate::combat::fill,
        crate::turns::fill,
        crate::reactions::fill,
        crate::ongoing::fill,
        crate::building::fill,
        crate::intensify::fill,
        crate::coreshatter::fill,
        crate::trials::fill,
        crate::pools::fill,
        crate::duelyst2::fill,
        crate::modifiers::fill,
    ] {
        fill(&mut table);
    }
    let named = table.0.into_iter().zip(T::ALL);
    named.map(|(behaviour, ty)| behaviour.unwrap_or_else(|| panic!("{} is missing from the tables", ty.as_str()))).collect()
});

/// What an ability does. The state holds only data.
pub fn of(ty: T) -> &'static Behaviour {
    &BEHAVIOURS[ty as usize]
}

pub fn works_where(spec: &ModifierSpec, location: Location) -> bool {
    if !spec.works_in.is_empty() {
        return spec.works_in.contains(&location);
    }
    if spec.aura.is_some() {
        return location == Location::Board;
    }
    match of(spec.ty).active_in {
        Works::OnBoard => location == Location::Board,
        Works::Everywhere => location != Location::Void,
        Works::In(places) => places.contains(&location),
    }
}

// ---- Questions about an action ----

impl R<'_> {
    pub fn source_of(&self, action: Act) -> Option<Ix> {
        self.action(action).source
    }
    pub fn target_of(&self, action: Act) -> Option<Ix> {
        self.action(action).target
    }
    /// For an ability that has made sure there is one.
    pub fn hit(&self, action: Act) -> Ix {
        self.action(action).target.expect("an action with a target")
    }
    pub fn is_unit(&self, card: Ix) -> bool {
        self.card(card).kind == Kind::Unit
    }
    pub fn target_is(&self, action: Act, kind: Kind) -> bool {
        self.target_of(action).is_some_and(|card| self.card(card).kind == kind)
    }
    /// By whoever this card belongs to.
    pub fn is_mine(&self, action: Act, card: Ix) -> bool {
        self.owner(card) == Some(self.action(action).player)
    }
}

/// An attack of any kind: chosen, caused by an ability, or forced by a spell.
pub const fn is_attack(ty: A) -> bool {
    matches!(ty, A::AttackAction | A::ForcedAttackAction)
}
pub const fn is_damage(ty: A) -> bool {
    is_attack(ty) || matches!(ty, A::DamageAction | A::RandomDamageAction | A::HurtingDamageAction | A::DamageAsAttackAction)
}
/// An attack a player chose, rather than one caused by an ability.
pub fn is_chosen_attack(action: &Action, by: Ix) -> bool {
    action.ty == A::AttackAction && action.parent.is_none() && action.source == Some(by)
}
/// One a spell makes it do. Most abilities count that as if it had been chosen.
pub fn is_forced_attack(action: &Action, by: Ix) -> bool {
    action.ty == A::ForcedAttackAction && action.source == Some(by)
}

/// What an action's damage comes to, with everything that has changed it so far.
pub fn damage_of(r: &R, action: Act) -> i32 {
    let a = r.action(action);
    if a.ty == A::HurtingDamageAction {
        return r.ctx.rules.fatigue_damage; // nothing can change or prevent fatigue
    }
    (((base_damage(r, a.ty, a.source, a.amount.unwrap_or(0)) + a.bonus).max(0)) * a.multiplier - a.absorbed).max(0)
}
/// The same for one of which only this is known.
pub fn plain_damage(r: &R, ty: A, source: Option<Ix>, amount: i32) -> i32 {
    if ty == A::HurtingDamageAction { r.ctx.rules.fatigue_damage } else { base_damage(r, ty, source, amount).max(0) }
}
fn base_damage(r: &R, ty: A, source: Option<Ix>, amount: i32) -> i32 {
    if is_attack(ty) || ty == A::DamageAsAttackAction { r.stats(source.expect("an attacker")).atk } else { amount }
}

/// Done by a spell itself, rather than by something that reacted to it.
pub fn is_spell_damage(r: &R, action: Act) -> bool {
    let a = r.action(action);
    is_damage(a.ty) && a.causes.is_empty() && r.root_card().is_some_and(|card| r.card(card).kind == Kind::Spell)
}
/// It hurt somebody.
pub fn hurts(action: &Action) -> bool {
    is_damage(action.ty) && action.damage.is_some_and(|damage| damage > 0)
}
/// Damage this card has just dealt.
pub fn dealt_by(action: &Action, card: Ix) -> bool {
    hurts(action) && action.source == Some(card)
}
pub const fn is_play(ty: A) -> bool {
    matches!(ty, A::PlayCardFromHandAction | A::PlayCardAction | A::PlayCardSilentlyAction | A::CloneEntityAction)
}

/// Friends that have an ability, working or not, and stand next to a card or to another of these. It can be one itself.
pub fn joined_to(r: &R, card: Ix, having: T) -> Vec<Ix> {
    let mut joined: Vec<Ix> = Vec::new();
    let mut to_look_at = vec![card];
    while let Some(next) = to_look_at.pop() {
        for tile in r.ctx.all_tiles().filter(|&tile| is_adjacent(tile, r.at(next))) {
            let friend = unit_still_at(r, tile).filter(|&unit| r.is_friend(unit, card) && carries(r.card(unit), having));
            if let Some(unit) = friend.filter(|_| joined.iter().all(|&other| r.at(other) != tile)) {
                joined.push(unit);
                to_look_at.push(unit);
            }
        }
    }
    joined
}

/// Cards an aura reaches, in the order it reaches them.
pub fn covered_by(r: &R, card: Ix, aura: &Aura) -> Vec<Ix> {
    if aura.joined {
        return joined_to(r, card, aura.having.expect("what joins them"));
    }
    let reaches = |place| if aura.reaches.is_empty() { place == Location::Board } else { aura.reaches.contains(&place) };
    let me = r.card(card);
    let mut found: Vec<Ix> = Vec::new();
    if reaches(Location::Board) {
        let tiles = r.ctx.all_tiles().filter(|t| (t.x - me.at.x).abs() <= aura.radius && (t.y - me.at.y).abs() <= aura.radius);
        found.extend(tiles.filter_map(|t| if aura.kind == Some(Kind::Tile) { tile_at(r, t) } else { any_unit_still_at(r, t) }));
    }
    if reaches(Location::Hand) {
        found.extend(r.state.players.iter().flat_map(|p| p.hand.iter().flatten()));
    }
    if reaches(Location::Spell) {
        found.extend(r.state.players.iter().filter_map(|p| p.spell));
    }
    if aura.itself && !found.contains(&card) {
        found.push(card); // even once it has left the board
    }
    let column = aura.beside_generals_column.then(|| r.at(r.state.general_of(r.player_of(card))));
    let is_reached = |&ix: &Ix| {
        let c = r.card(ix);
        (if ix == card { aura.itself } else { aura.to == Side::Any || (c.owner == me.owner) == (aura.to == Side::Ally) })
            && (aura.generals || !c.general)
            && aura.kind.is_none_or(|kind| c.kind == kind)
            && aura.only.as_ref().is_none_or(|only| only.contains(&c.id))
            && aura.race.is_none_or(|race| belongs_to(r.ctx, c, race))
            && aura.having.is_none_or(|ty| has(c, ty))
            && aura.having_kind.is_none_or(|ty| has_kind(c, ty))
            && aura.min_cost.is_none_or(|cost| r.ctx.definition(c.id).cost >= cost)
            && (!aura.tribal || has_tribe(r.ctx, c))
            && column.is_none_or(|column| c.at.x == column.x && (c.at.y - column.y).abs() <= 1)
    };
    found.retain(is_reached);
    found
}
