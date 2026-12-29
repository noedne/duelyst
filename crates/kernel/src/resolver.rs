//! The resolution loop. As `resolver.ts`, which explains the order of phases. That order is deliberate and checked
//! against the original, so change it with care.
//!
//! Abilities hold on to cards and modifiers while the game changes under them. Here they hold their numbers instead,
//! `Ix` and `M`, and look them up again. A modifier that has been taken off stays in `limbo` until the step is over.

use crate::actions::{execute, prepare};
use crate::behaviour::{self, Hooks, damage_of, is_damage};
use crate::board;
use crate::events::emit;
use crate::lifecycle::sync;
use crate::names::{ActionType as A, ModifierType as T};
use crate::pets::let_pets_act;
use crate::queries::*;
use crate::rollback::{restore_snapshot, throw_away};
use crate::rules::{MECHAZ0R_PARTS, next_random, turns_until_spell};
use crate::trials::{is_stuck_in_hand, record_for_trials};
use crate::types::*;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// These put a card on the board.
pub const fn plays(ty: A) -> bool {
    use A::*;
    matches!(
        ty,
        PlayCardFromHandAction
            | PlaySignatureCardAction
            | PlayCardAction
            | PlayCardSilentlyAction
            | CloneEntityAction
            | CloneEntityAsTransformAction
            | PlayCardAsTransformAction
    )
}
pub const fn transforms(ty: A) -> bool {
    matches!(ty, A::CloneEntityAsTransformAction | A::PlayCardAsTransformAction)
}
/// Ways of playing a card that set off its Opening Gambit.
const fn is_played(ty: A) -> bool {
    matches!(ty, A::PlayCardFromHandAction | A::PlaySignatureCardAction | A::PlayCardAction)
}
/// What plays a card or puts it in a hand makes it that player's.
const fn claims(ty: A) -> bool {
    plays(ty) || matches!(ty, A::PutCardInHandAction)
}
const fn arrives(ty: A) -> bool {
    claims(ty) || matches!(ty, A::PutCardInDeckAction)
}
fn is_death(action: &Action) -> bool {
    action.ty == A::DieAction || action.option == Some(Opt::Destroyed)
}
/// These run at once, in the middle of whatever queued them.
const fn depth_first(ty: A) -> bool {
    matches!(ty, A::ApplyModifierAction | A::RemoveModifierAction | A::RevealHiddenCardAction | A::SwapGeneralAction)
}

/// Something to do. Whatever is left out follows from what is happening.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub ty: A,
    pub player: Option<Player>,
    pub source: Option<Ix>,
    pub target: Option<Ix>,
    pub to: Option<Position>,
    pub slots: Vec<usize>,
    pub cost: i32,
    pub cast: Option<Arc<FollowUp>>,
    pub amount: Option<i32>,
    pub around: Option<Position>,
    pub in_front_of: Option<Ix>,
    pub behind: Option<Ix>,
    pub spell: Option<u32>,
    pub option: Option<Opt>,
    pub exhaustion: Option<Exhaustion>,
    pub modifier: Option<ActionModifier>,
    /// ID of a card to create and play.
    pub summon: Option<u32>,
    /// Abilities to add to it.
    pub summon_with: Vec<Spec>,
    pub immediate: bool,
}
pub fn act(ty: A) -> Request {
    Request { ty, ..Request::default() }
}
impl Request {
    /// Whose doing it is, if not that of whoever's turn it is.
    pub fn by(mut self, player: impl Into<Option<Player>>) -> Self {
        self.player = player.into();
        self
    }
    pub fn from(mut self, source: impl Into<Option<Ix>>) -> Self {
        self.source = source.into();
        self
    }
    pub fn on(mut self, target: impl Into<Option<Ix>>) -> Self {
        self.target = target.into();
        self
    }
    pub fn to(mut self, to: Position) -> Self {
        self.to = Some(to);
        self
    }
    pub fn amount(mut self, amount: i32) -> Self {
        self.amount = Some(amount);
        self
    }
    pub fn summon(mut self, id: u32) -> Self {
        self.summon = Some(id);
        self
    }
    pub fn with(mut self, abilities: Vec<Spec>) -> Self {
        self.summon_with = abilities;
        self
    }
    pub fn option(mut self, option: Opt) -> Self {
        self.option = Some(option);
        self
    }
    pub fn at_once(mut self) -> Self {
        self.immediate = true;
        self
    }
}

/// A modifier, by its card and number, with its definition as it was when this was made. What has happened to it is
/// in `Resolver::modifier`.
#[derive(Clone, Debug)]
pub struct M {
    pub on: Ix,
    pub index: u32,
    pub spec: Spec,
}
impl std::ops::Deref for M {
    type Target = ModifierSpec;
    fn deref(&self) -> &ModifierSpec {
        &self.spec
    }
}

#[derive(Default)]
struct TurnPhases {
    drawn: bool,
    aged: bool,
    spell_checked: bool,
}

pub type R<'a> = Resolver<'a>;
pub struct Resolver<'a> {
    pub ctx: &'a Context,
    pub state: GameState,
    pub events: Vec<GameEvent>,
    observer: Option<&'a mut (dyn Observer + 'a)>,
    /// Every action of this step, in the order they were asked for.
    submitted: Vec<Act>,
    /// What is hatching in this step from copied eggs, by the egg they were copied from.
    pub hatching: BTreeMap<u32, Vec<Ix>>,
    /// Steps that nobody chose, still to come.
    steps: VecDeque<(Request, Player)>,
    /// Abilities currently triggering, innermost last.
    triggering: Vec<(Ix, u32, T)>,
    /// Modifiers taken off in this step.
    pub limbo: Vec<Modifier>,
    /// Whether a step is being worked out. Outside one, nothing can be submitted.
    pub running: bool,
    /// The turn the running step started in.
    step_turn: i32,
    /// Actions still to run in this step. The one running now is at the front, unless it jumped the queue.
    pub queue: VecDeque<Act>,
    pub executing: Option<Act>,
    /// The action whose consequences are being worked out.
    pub resolving: Option<Act>,
    /// Cards currently arriving on the board, innermost last.
    pub arriving: Vec<Ix>,
    unheard: Vec<Ix>,
    rollback_requested: bool,
    /// The action the current one interrupted.
    interrupted: Option<Act>,
    depth: u32,
    started: u32,
}

impl<'a> Resolver<'a> {
    pub fn new(ctx: &'a Context, state: GameState, observer: Option<&'a mut (dyn Observer + 'a)>) -> Self {
        Resolver {
            ctx,
            state,
            events: Vec::new(),
            observer,
            submitted: Vec::new(),
            hatching: BTreeMap::new(),
            steps: VecDeque::new(),
            triggering: Vec::new(),
            limbo: Vec::new(),
            running: false,
            step_turn: 0,
            queue: VecDeque::new(),
            executing: None,
            resolving: None,
            arriving: Vec::new(),
            unheard: Vec::new(),
            rollback_requested: false,
            interrupted: None,
            depth: 0,
            started: 0,
        }
    }

    // ---- Looking things up ----

    pub fn card(&self, ix: Ix) -> &Card {
        self.state.card(ix)
    }
    pub fn card_mut(&mut self, ix: Ix) -> &mut Card {
        self.state.card_mut(ix)
    }
    pub fn owner(&self, ix: Ix) -> Option<Player> {
        self.card(ix).owner
    }
    /// The owner of a card that is somebody's.
    pub fn player_of(&self, ix: Ix) -> Player {
        self.card(ix).owner.expect("a card with an owner")
    }
    pub fn at(&self, ix: Ix) -> Position {
        self.card(ix).at
    }
    pub fn is_general(&self, ix: Ix) -> bool {
        self.card(ix).general
    }
    pub fn stats(&self, ix: Ix) -> Stats {
        stats_of(self.ctx, self.card(ix))
    }
    pub fn action(&self, act: Act) -> &Action {
        &self.state.actions[act.0 as usize]
    }
    pub fn action_mut(&mut self, act: Act) -> &mut Action {
        &mut self.state.actions[act.0 as usize]
    }
    /// On its card still, though perhaps in the wrong list. See `Card::dropped`.
    fn attached(&self, on: Ix, index: u32) -> Option<&Modifier> {
        let card = self.card(on);
        card.modifiers.iter().chain(&card.dropped).find(|m| m.index == index)
    }
    pub fn is_attached(&self, on: Ix, index: u32) -> bool {
        self.attached(on, index).is_some()
    }
    pub fn modifier(&self, on: Ix, index: u32) -> &Modifier {
        self.attached(on, index).or_else(|| self.limbo.iter().rfind(|m| m.index == index)).expect("a modifier of this step")
    }
    pub fn modifier_mut(&mut self, on: Ix, index: u32) -> &mut Modifier {
        if self.is_attached(on, index) {
            let card = self.card_mut(on);
            return card.modifiers.iter_mut().chain(&mut card.dropped).find(|m| m.index == index).expect("just found");
        }
        self.limbo.iter_mut().rfind(|m| m.index == index).expect("a modifier of this step")
    }
    pub fn m(&self, on: Ix, index: u32) -> M {
        M { on, index, spec: self.modifier(on, index).spec.clone() }
    }
    /// Whether an ability that is only there because of an aura did this itself.
    pub fn is_by_aura(&self, act: Act) -> bool {
        let action = self.action(act);
        let Some(&by) = action.causes.first().filter(|_| action.trigger.is_some()) else { return false };
        let mut attached = self.state.cards.iter().flat_map(|card| card.modifiers.iter().chain(&card.dropped));
        attached.find(|m| m.index == by).or_else(|| self.limbo.iter().rfind(|m| m.index == by)).is_some_and(|m| m.from_aura)
    }
    /// The first ability of a kind on a card, working or not.
    pub fn find(&self, on: Ix, ty: T) -> Option<M> {
        self.card(on).modifiers.iter().find(|m| m.ty == ty).map(|m| M { on, index: m.index, spec: m.spec.clone() })
    }
    /// The abilities on a card that this is true for.
    pub fn those(&self, on: Ix, test: impl Fn(&Modifier) -> bool) -> Vec<u32> {
        self.card(on).modifiers.iter().filter(|m| test(m)).map(|m| m.index).collect()
    }
    /// What an ability gave its own card.
    pub fn given_to_self(&self, on: Ix, by: u32) -> Vec<u32> {
        self.those(on, |m| m.parent == Some(by))
    }

    /// Runs `then` with this card arriving: what its abilities do on the way comes from it.
    pub fn while_arriving(&mut self, card: Ix, then: impl FnOnce(&mut Self)) {
        self.arriving.push(card);
        then(self);
        self.arriving.pop();
    }
    /// The same for a card that is new to the game. It hears of nothing until it is there.
    pub fn while_new(&mut self, card: Ix, then: impl FnOnce(&mut Self)) {
        self.unheard.push(card);
        then(self);
        self.unheard.pop();
    }
    /// Runs `then` with this action as the one whose consequences are being worked out.
    pub fn while_resolving(&mut self, action: Act, then: impl FnOnce(&mut Self)) {
        let outer = self.resolving.replace(action);
        then(self);
        self.resolving = outer;
    }

    // ---- Steps ----

    /// Runs a player's action and everything that follows from it.
    pub fn run(&mut self, request: Request, player: Player) {
        let ty = request.ty;
        if ty == A::EndTurnAction && self.state.follow_up.is_some() {
            self.roll_back();
        }
        self.steps.clear();
        self.run_step(request, player);
        if self.rollback_requested {
            self.roll_back();
        }
        self.pets_after(ty, player, true);
        // Also when a card ended it.
        if self.state.turn_ended && self.state.status != Status::Over {
            self.state.turn_ended = false;
            let next = if self.state.extra_turn == Some(true) { player } else { opponent_of(player) };
            self.steps.push_back((act(A::StartTurnAction), next));
        }
        while let Some((request, player)) = self.steps.pop_front() {
            let ty = request.ty;
            self.run_step(request, player);
            self.pets_after(ty, player, false);
        }
    }

    fn pets_after(&mut self, ty: A, player: Player, chosen: bool) {
        self.deliver(
            |_, m| m.ty == T::PlayerModifierBattlePetManager,
            |_, _| {},
            |r, general, index| let_pets_act(r, general, index, ty, player, chosen),
        );
    }

    /// Adds something nobody chose, for once this step is over.
    pub fn add_step(&mut self, request: Request) {
        if self.state.status != Status::Over {
            self.steps.push_back((request, self.state.current));
        }
    }

    fn run_step(&mut self, request: Request, player: Player) {
        let root = request.ty;
        self.running = true;
        let turn = self.state.turn;
        let was_over = self.state.status == Status::Over;
        self.step_turn = turn;
        self.submitted.clear();
        self.hatching.clear();
        self.limbo.clear();
        self.queue.clear();
        let first = self.new_action(request, player, None);
        self.queue.push_back(first);
        self.submitted.push(first);
        let mut done = TurnPhases::default();
        while let Some(&next) = self.queue.front() {
            self.execute(next); // stays at the front of the queue while it runs
            if self.queue.len() == 1 {
                self.resolve();
                if self.queue.len() == 1 {
                    self.when_queue_empty(root, &mut done);
                }
            }
            self.queue.pop_front();
        }
        self.record_deaths(turn as usize);
        self.record_step(turn as usize);
        self.running = false;
        self.executing = None;
        if !was_over && self.state.status == Status::Over {
            throw_away(self); // the original ends the game by throwing it away
        }
    }

    /// The actions of this step that another caused.
    fn caused_by(&self, act: Act) -> Vec<Act> {
        let index = self.action(act).index;
        self.submitted.iter().copied().filter(|&a| self.action(a).parent.is_some_and(|p| p.index == index)).collect()
    }

    /// Remembers which minions died in this step. The order matters, since one can be picked at
    /// random later. The original goes through its tree of causes level by level, so this does too.
    fn record_deaths(&mut self, turn: usize) {
        for list in [&mut self.state.fallen, &mut self.state.fallen_by_cause] {
            if list.len() <= turn {
                list.resize(turn + 1, Vec::new());
            }
        }
        if !self.submitted.iter().any(|&a| is_death(self.action(a))) {
            return;
        }
        let deaths = self.deaths_this_step();
        if self.ctx.rules.latest_death_first {
            if self.state.fallen_per_step.len() <= turn {
                self.state.fallen_per_step.resize(turn + 1, Vec::new());
            }
            self.state.fallen_per_step[turn].push(deaths.len());
        }
        self.state.fallen[turn].extend(deaths);
        fn follow(r: &Resolver, act: Act, deaths: &mut Vec<Ix>) {
            let action = r.action(act);
            if is_death(action) {
                deaths.extend(action.target.filter(|&card| r.is_minion_lost(card)));
            }
            for next in r.caused_by(act) {
                follow(r, next, deaths);
            }
        }
        let mut deaths = Vec::new();
        follow(self, self.submitted[0], &mut deaths);
        self.state.fallen_by_cause[turn].extend(deaths);
    }

    /// What later cards ask about this turn or the last. The step that ends a turn is the last one in it.
    fn record_step(&mut self, turn: usize) {
        if self.state.attackers.len() <= turn {
            self.state.attackers.resize(turn + 1, Vec::new());
        }
        let actions = self.submitted.iter().map(|&a| self.action(a));
        let attackers: Vec<_> = actions.clone().filter(|a| a.ty == A::AttackAction).filter_map(|a| a.source).collect();
        let damage: Vec<_> = actions
            .filter(|a| is_damage(a.ty))
            .map(|a| DamageRecord { ty: a.ty, source: a.source, amount: a.amount.unwrap_or(0), total: a.damage })
            .collect();
        self.state.attackers[turn].extend(attackers);
        let is_summon = |a: &Action| plays(a.ty) && !transforms(a.ty) && a.target.is_some_and(|card| self.card(card).kind == Kind::Unit);
        if self.submitted.iter().any(|&a| is_summon(self.action(a))) {
            let summoned: Vec<_> =
                self.level_by_level().into_iter().map(|a| self.action(a)).filter(|a| is_summon(a)).filter_map(|a| a.target).collect();
            self.state.summoned_this_turn.extend(summoned);
        }
        if self.state.turn_ended {
            self.state.damage_this_turn.clear();
            self.state.spells_this_turn = 0;
            self.state.cards_this_turn = 0;
            self.state.units_this_turn = 0;
            self.state.summoned_last_turn = std::mem::take(&mut self.state.summoned_this_turn);
            return;
        }
        if self.is_spell_played() {
            self.state.spells_this_turn += 1;
        }
        let played = self.card_played().map(|card| card.kind);
        self.state.cards_this_turn += i32::from(played.is_some());
        self.state.units_this_turn += i32::from(played == Some(Kind::Unit));
        self.state.damage_this_turn.extend(damage);
    }

    fn is_spell_played(&self) -> bool {
        self.card_played().is_some_and(|card| card.kind == Kind::Spell)
    }
    /// The one that this step plays, unless that is a second choice.
    fn card_played(&self) -> Option<&Card> {
        let root = self.action(*self.submitted.first()?);
        root.target.filter(|_| plays(root.ty)).map(|card| self.card(card)).filter(|card| card.follow_up_of.is_none())
    }

    /// Spells a player has cast this turn, oldest first, without second choices or what cards cast.
    pub fn spells_cast_this_turn(&self, player: Player) -> Vec<Ix> {
        let now = board::turn_now(self);
        let cast = self.state.put_on_board.iter().filter(|put| put.player == player && is_from_hand(put.ty)).map(|put| put.card);
        cast.filter(|&card| self.card(card).kind == Kind::Spell && self.card(card).arrived == Some(now)).collect()
    }

    /// Of those that died in the latest step in which any such unit did, the first.
    pub fn latest_dead(&self, is_wanted: impl Fn(&Card) -> bool) -> Option<Ix> {
        let mut steps = Vec::new();
        for (fallen, counts) in self.state.fallen.iter().zip(&self.state.fallen_per_step) {
            let mut rest = &fallen[..];
            for &count in counts {
                let (step, later) = rest.split_at(count);
                steps.push(step.to_vec());
                rest = later;
            }
        }
        steps.push(self.deaths_this_step());
        let find = |step: &Vec<Ix>| step.iter().copied().find(|&unit| self.card(unit).removed && is_wanted(self.card(unit)));
        steps.iter().rev().find_map(find)
    }

    /// Cards the current player has played this turn, with the one being played.
    pub fn cards_played(&self) -> i32 {
        self.state.cards_this_turn + i32::from(self.card_played().is_some())
    }

    /// Spells played this turn, with the one being played.
    pub fn spells_played(&self) -> i32 {
        self.state.spells_this_turn + i32::from(self.is_spell_played())
    }

    /// How often damage was dealt this turn, counting what is still queued. After a cancelled choice the original
    /// works out old damage again: what changed it is forgotten, and an attack is worth its attacker's Attack now.
    pub fn times_damaged(&mut self) -> i32 {
        for i in 0..self.state.damage_this_turn.len() {
            let DamageRecord { ty, source, amount, total } = self.state.damage_this_turn[i];
            if total.is_none() {
                self.state.damage_this_turn[i].total = Some(behaviour::plain_damage(self, ty, source, amount));
            }
        }
        let before = self.state.damage_this_turn.iter().filter(|record| record.total > Some(0)).count();
        let now = self.submitted.iter().filter(|&&a| is_damage(self.action(a).ty));
        let now = now.filter(|&&a| self.action(a).damage.unwrap_or_else(|| damage_of(self, a)) > 0).count();
        (before + now) as i32
    }

    /// Minions that have died so far in this step, in the order the original lists them.
    fn deaths_this_step(&self) -> Vec<Ix> {
        let listed = self.level_by_level().into_iter().map(|a| self.action(a));
        listed.filter(|a| is_death(a)).filter_map(|a| a.target).filter(|&card| self.is_minion_lost(card)).collect()
    }

    /// This step's actions, level by level through the tree of what caused what, as the original lists them.
    fn level_by_level(&self) -> Vec<Act> {
        let mut listed = vec![self.submitted[0]];
        let mut level = self.caused_by(self.submitted[0]);
        while !level.is_empty() {
            let mut next = Vec::new();
            let mut i = 0;
            while i < level.len() {
                let action = level[i]; // gets longer as it goes
                listed.push(action);
                let caused = self.caused_by(action);
                if self.action(action).immediate {
                    level.extend(caused)
                } else {
                    next.extend(caused)
                }
                i += 1;
            }
            level = next;
        }
        listed
    }

    /// A player's dead minions, latest turn first. The original counts those that died earlier in this step too.
    pub fn fallen_minions(&self, player: Player) -> Vec<Ix> {
        let step = self.running.then(|| (self.step_turn, self.deaths_this_step()));
        fallen_minions(self.ctx, &self.state, player, step)
    }

    fn is_minion_lost(&self, card: Ix) -> bool {
        let card = self.card(card);
        // Only Duelyst II asks for dead tokens too.
        let counts = self.ctx.rules.latest_death_first || !is_token(self.ctx, card);
        card.kind == Kind::Unit && !card.general && !card.was_general && counts
    }

    fn when_queue_empty(&mut self, root: A, done: &mut TurnPhases) {
        if self.state.status == Status::Over {
            return;
        }
        if self.state.buffering {
            if root == A::RollbackToSnapshotAction {
                return;
            }
            if self.state.follow_up.is_none() {
                self.submit(act(A::StopBufferingEventsAction));
            } else if !self.has_valid_choice() {
                self.submit(act(A::EndFollowupAction));
            }
        } else if self.state.turn_ended {
            if !done.drawn {
                done.drawn = true;
                let extra: i32 = self.state.general(self.state.current).modifiers.iter().filter(|m| m.active).map(|m| m.extra_draws).sum();
                for _ in 0..self.ctx.rules.draw_per_turn + extra {
                    self.submit(act(A::DrawCardAction));
                }
            }
            self.age_all(Phase::EndTurnAging, done);
        } else if root == A::StartTurnAction {
            if !done.spell_checked {
                done.spell_checked = true;
                let current = self.state.current;
                let has_spell = spell_of(self.ctx, self.state.general(current)).is_some();
                if has_spell && !self.state.player(current).spell_active && turns_until_spell(current, self.state.turn, true) <= 0 {
                    self.submit(act(A::ActivateSignatureCardAction));
                }
            }
            self.age_all(Phase::StartTurnAging, done);
        }
    }
    fn age_all(&mut self, phase: Phase, done: &mut TurnPhases) {
        if !done.aged && self.queue.len() == 1 {
            done.aged = true;
            emit(self, phase, self.executing.expect("an action that ran last"));
        }
    }

    /// A random copy of a card in a player's deck.
    pub fn find_in_deck(&mut self, player: Player, id: u32) -> Option<Ix> {
        let copies: Vec<_> = self.state.player(player).deck.iter().copied().filter(|&card| self.card(card).id == id).collect();
        if copies.is_empty() { None } else { Some(copies[self.random_int(copies.len())]) }
    }

    fn has_valid_choice(&mut self) -> bool {
        let Some((card, choice)) = pending_choice(&self.state) else { return false };
        let choice = choice.clone();
        let player = self.state.current;
        let possible = match choice.needs {
            None => true,
            Some(Needs::Mechaz0r) => mechaz0r_progress(self.state.general(player), false) >= MECHAZ0R_PARTS,
            // The original picks a copy here already, then forgets it and picks again once the choice is made.
            Some(Needs::InDeck(id)) => self.find_in_deck(player, id).is_some(),
            Some(Needs::Spell) => self.state.spells_this_turn > 0,
            Some(Needs::FallenMinion) => !self.fallen_minions(player).is_empty(),
        };
        possible && self.ctx.all_tiles().any(|tile| can_target(self.ctx, &self.state, player, &choice.targets, tile, Some(card)))
    }

    // ---- Actions ----

    /// Queues an action caused by the current one, or runs it at once if it is depth-first.
    pub fn submit(&mut self, request: Request) {
        if self.state.status == Status::Over {
            return;
        }
        if !self.running && self.state.status == Status::New {
            return; // what an artifact does as it is put on, in a position where it is already worn
        }
        assert!(self.running, "Actions can only be submitted while resolving");
        if self.is_pointless(&request) || self.is_refused(&request) {
            return;
        }
        let parent = self.executing.map(|a| Parent { index: self.action(a).index, ty: self.action(a).ty });
        let wanted = request.target;
        let act = self.new_action(request, self.state.current, parent);
        let trigger = self.triggering.last().copied();
        let mut causes: Vec<u32> = trigger.map(|(_, index, _)| index).into_iter().collect();
        if let Some(resolving) = self.resolving {
            causes.extend(&self.action(resolving).causes);
        }
        let cause = trigger.map(|(card, ..)| card).or(self.arriving.last().copied());
        let from = cause.map(|card| self.at(card));
        let uncaused = causes.is_empty();
        let action = self.action_mut(act);
        action.trigger = trigger.map(|(_, _, ty)| ty);
        action.causes = causes;
        if action.source.is_none() && cause.is_some() {
            action.source = cause;
            action.from = from;
        }
        let (ty, player, target, immediate) = (action.ty, action.player, action.target, action.immediate);
        if ty == A::DamageAction
            && uncaused
            && let Some(executing) = self.executing
        {
            self.action_mut(executing).damaging = true;
        }
        if matches!(ty, A::EndFollowupAction | A::StopBufferingEventsAction)
            && let Some(pending) = &mut self.state.follow_up
        {
            pending.card = None;
        }
        // A card changes hands as soon as this is queued. So one that Joseki takes already counts as the other player's.
        if let Some(card) = wanted
            && (claims(ty) || self.action(act).option == Some(Opt::IntoSourcesDeck))
            && self.owner(card).is_some_and(|owner| owner != player)
        {
            self.card_mut(card).owner = Some(player);
        }
        // A new card is noticed that soon too.
        if ty == A::GenerateSignatureCardAction {
            self.state.player_mut(player).deck_before = None;
        } else if let Some(card) = target
            && arrives(ty)
        {
            board::notice_deck(self, card);
        }
        if let Some(card) = wanted
            && ty == A::PutCardInHandAction
        {
            let newest = self.card(card).modifiers.iter().map(|m| i64::from(m.index)).max().unwrap_or(-1);
            self.action_mut(act).newest_then = Some(newest);
        }
        self.submitted.push(act);
        if immediate { self.execute(act) } else { self.queue.push_back(act) }
    }

    fn new_action(&mut self, request: Request, player: Player, parent: Option<Parent>) -> Act {
        let owner = request.player.unwrap_or(player);
        let target = match request.summon {
            None => request.target,
            Some(id) => Some(board::create_card(self, id, owner, request.summon_with)),
        };
        if request.cast.is_some()
            && let (Some(source), Some(target)) = (request.source, target)
        {
            self.card_mut(target).follow_up_of = Some(source);
        }
        let action = Action {
            index: -1, // numbered when it runs, not when it is queued
            ty: request.ty,
            player: owner,
            parent,
            root: parent.map(|_| self.action(self.submitted[0]).index),
            source: request.source,
            target,
            to: request.to.or(target.map(|card| self.at(card))),
            trigger: None,
            causes: Vec::new(),
            from: request.source.map(|card| self.at(card)),
            slots: request.slots,
            moved: Vec::new(),
            cost: request.cost,
            played_as: None,
            replaced: None,
            cast: request.cast,
            aimed_at: None,
            counted: None,
            damaging: false,
            immediate: request.immediate || depth_first(request.ty),
            amount: request.amount,
            bonus: 0,
            multiplier: 1,
            absorbed: 0,
            redirected: 0,
            no_strikeback: false,
            ignored: false,
            damage: None,
            healed: 0,
            newest_then: None,
            around: request.around,
            in_front_of: request.in_front_of,
            behind: request.behind,
            spell: request.spell,
            option: request.option,
            exhaustion: request.exhaustion,
            modifier: request.modifier,
        };
        self.state.actions.push(action);
        Act(self.state.actions.len() as u32 - 1)
    }

    /// Effects can't target a unit that is gone or doomed, or summon onto an occupied tile.
    fn is_pointless(&self, request: &Request) -> bool {
        let taken = || request.to.is_some_and(|to| board::any_unit_still_at(self, to).is_some());
        if let Some(target) = request.target
            && plays(request.ty)
            && self.card(target).kind == Kind::Unit
        {
            return taken();
        }
        if let Some(id) = request.summon {
            return self.ctx.definition(id).kind == Kind::Unit && taken();
        }
        let Some(target) = request.target else { return false };
        if request.ty == A::RefreshExhaustionAction && self.is_rush_prevented(target) {
            return true;
        }
        let card = self.card(target);
        if matches!(request.ty, A::RemoveModifierAction | A::RevealHiddenCardAction) || !card.played {
            return false;
        }
        card.removed || (!(request.immediate || depth_first(request.ty)) && board::is_doomed(self, target))
    }

    /// Whether an ability on the target, or on what is acting, keeps it from happening.
    fn is_refused(&mut self, request: &Request) -> bool {
        if request.ty == A::HealAction && self.is_anyone_active(T::ModifierPreventAllHealing) {
            return true;
        }
        if let Some(target) = request.target
            && request.ty == A::RemoveCardFromHandAction
            && is_stuck_in_hand(self, target)
        {
            return true;
        }
        let source = request.source.filter(|_| request.source != request.target);
        for on in [request.target, source].into_iter().flatten() {
            for i in 0..self.card(on).modifiers.len() {
                let m = &self.card(on).modifiers[i];
                if m.active
                    && let Some(refuses) = &behaviour::of(m.ty).refuses
                {
                    let m = M { on, index: m.index, spec: m.spec.clone() };
                    if refuses(self, on, &m, request) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Night Watcher holds back Rush, but not other things that ready a unit.
    fn is_rush_prevented(&self, unit: Ix) -> bool {
        if self.is_general(unit) || self.triggering.last().is_none_or(|&(_, _, ty)| ty != T::ModifierFirstBlood) {
            return false;
        }
        self.is_anyone_active(T::ModifierInvalidateRush)
    }
    /// Counts those that have died, until the dead are cleared away.
    fn is_anyone_active(&self, ty: T) -> bool {
        let current = self.state.current;
        let hears = |player: Player| {
            let state = self.state.player(player);
            let deck = state.deck_before.as_ref().map_or(&state.deck, |before| &before.cards);
            state.receivers.iter().chain(state.hand.iter().flatten()).chain(deck).chain(&state.spell)
        };
        let neutral = self.state.neutral_receivers.iter().take(if self.state.buffering { 1 } else { usize::MAX });
        let mut all = hears(current).chain(hears(opponent_of(current))).chain(neutral);
        all.any(|&card| self.is_listening(card) && has(self.card(card), ty))
    }

    fn execute(&mut self, act: Act) {
        let immediate = self.action(act).immediate;
        let (interrupted, outer, resolving) = (self.interrupted, self.executing, self.resolving);
        self.executing = Some(act);
        self.interrupted = if immediate { outer } else { None };
        self.resolving = Some(act);
        let index = self.next_index() as i32; // clean-up order depends on this
        self.action_mut(act).index = index;
        if immediate {
            self.depth += 1;
        }
        let started = self.started;
        self.started += 1;
        self.state.unresolved.push(act);

        prepare(self, act);
        self.deliver(
            |_, m| behaviour::of(m.ty).has(Hooks::MODIFY),
            |_, _| {},
            |r, card, index| {
                if r.modifier(card, index).active {
                    let m = r.m(card, index);
                    let modify = behaviour::of(m.ty).modify.as_ref().expect("asked for");
                    r.trigger(&m, |r| modify(r, card, &m, act));
                }
            },
        );
        if self.action(act).ty == A::RevealHiddenCardAction {
            self.state.buffering = true;
        }
        emit(self, Phase::Overwatch, act);
        emit(self, Phase::Before, act);
        let (player, cost) = (self.action(act).player, self.action(act).cost);
        self.state.player_mut(player).mana -= cost;
        execute(self, act);
        record_for_trials(self, self.submitted[0], act);
        emit(self, Phase::Action, act);
        emit(self, Phase::After, act);
        self.record(act, started);

        if immediate {
            self.depth -= 1;
            self.executing = outer;
            self.interrupted = interrupted;
            self.resolving = resolving;
        }
    }

    fn record(&mut self, act: Act, started: u32) {
        let Some(observer) = self.observer.as_mut().filter(|o| o.wants_events()) else { return };
        let action = &self.state.actions[act.0 as usize];
        let ref_to = |card: Option<Ix>| {
            let card = self.state.card(card?);
            Some(CardRef { id: card.id, at: card.played.then_some(card.at) })
        };
        // The original finds these cards by their place in a hand or deck, and names no target.
        let by_slot = matches!(action.ty, A::RemoveCardFromHandAction | A::RemoveCardFromDeckAction);
        let in_hand = action.target.is_some_and(|card| !self.state.card(card).played);
        let event = GameEvent {
            ty: action.ty,
            started,
            depth: self.depth,
            parent: action.parent.map(|p| p.ty),
            player: action.player,
            source: ref_to(action.source),
            target: if by_slot { None } else { ref_to(action.target) },
            to: if by_slot { None } else { action.to.or(in_hand.then_some(at(-1, -1))) },
            damage: action.damage,
            modifier: action.modifier.as_ref().map(|m| m.ty),
        };
        observer.on_action(&event, &self.state);
        self.events.push(event);
    }

    // ---- Resolution, once the queue has emptied ----

    fn resolve(&mut self) {
        let mut actions = std::mem::take(&mut self.state.unresolved);
        if actions.is_empty() {
            return;
        }
        self.check_game_over();

        if matches!(self.action(actions[0]).ty, A::EndTurnAction | A::StartTurnAction) {
            actions.remove(0);
        }
        if !actions.is_empty() {
            let last = self.executing.expect("an action that ran last");
            for &action in &actions {
                emit(self, Phase::Cleanup, action);
            }
            for &action in &actions {
                emit(self, Phase::AfterCleanup, action);
            }
            emit(self, Phase::Active, last);
            emit(self, Phase::RemoveAura, last);
            emit(self, Phase::AddAura, last);
        }

        if self.state.status == Status::New && self.queue.len() == 1 && self.state.players.iter().all(|p| p.has_starting_hand) {
            self.state.status = Status::Active;
            for card in self.state.all_cards() {
                for index in self.those(card, |_| true) {
                    sync(self, card, index);
                }
            }
        }
    }

    pub fn check_game_over(&mut self) {
        if self.state.buffering || self.state.status == Status::Over {
            return;
        }
        let survivors = |r: &Self| -> Vec<Player> { [0, 1].into_iter().filter(|&p| !r.state.general(p).removed).collect() };
        if survivors(self).len() == 2 {
            return;
        }
        self.deliver(
            |_, m| behaviour::of(m.ty).has(Hooks::GENERAL_LOST),
            |_, _| {},
            |r, card, index| {
                if r.modifier(card, index).active {
                    let m = r.m(card, index);
                    behaviour::of(m.ty).general_lost.as_ref().expect("asked for")(r, card, &m);
                }
            },
        );
        let alive = survivors(self);
        if alive.len() == 2 {
            return;
        }
        if let [winner] = alive[..] {
            self.state.player_mut(winner).winner = true; // both dead is a draw
        }
        self.state.status = Status::Over;
    }

    // ---- Events ----

    fn is_listening(&self, ix: Ix) -> bool {
        let card = self.card(ix);
        (card.location != Location::Void || card.awaiting_cleanup.is_some()) && !self.unheard.contains(&ix)
    }

    /// Visits cards in event order: current player, opponent, then neutral. Only modifiers that `wants` is true for are
    /// visited. It must ask only what never changes, since the answer is from before the first of a card's is visited.
    pub fn deliver(
        &mut self,
        wants: impl Fn(Ix, &Modifier) -> bool,
        mut first: impl FnMut(&mut Self, Ix),
        mut visit: impl FnMut(&mut Self, Ix, u32),
    ) {
        let mut visit_card = |r: &mut Self, card: Ix| {
            if !r.is_listening(card) {
                return;
            }
            first(r, card);
            // On the stack, as this happens for every card at every phase.
            const FEW: usize = 24;
            let (mut few, mut count, mut more) = ([0; FEW], 0, Vec::new());
            for m in r.card(card).modifiers.iter().filter(|m| wants(card, m)) {
                if count < FEW {
                    few[count] = m.index;
                    count += 1;
                } else {
                    more.push(m.index);
                }
            }
            for index in few.into_iter().take(count).chain(more) {
                if r.is_attached(card, index) {
                    visit(r, card, index);
                }
            }
        };
        let current = self.state.current;
        for p in [current, opponent_of(current)] {
            let player = self.state.player(p);
            let mut cards = Vec::with_capacity(player.receivers.len() + player.hand.len() + player.deck.len() + 1);
            cards.extend(&player.receivers);
            cards.extend(player.hand.iter().flatten());
            cards.extend(player.deck_before.as_ref().map_or(&player.deck, |before| &before.cards));
            cards.extend(player.spell);
            for card in cards {
                visit_card(self, card);
            }
        }
        for card in self.state.neutral_receivers.clone() {
            visit_card(self, card);
            if self.state.buffering {
                break;
            }
        }
    }

    /// Whatever happens inside is this modifier's doing: its card is the source.
    pub fn trigger(&mut self, m: &M, run: impl FnOnce(&mut Self)) {
        self.trigger_by(m.on, m.index, m.ty, run);
    }
    pub fn trigger_by(&mut self, card: Ix, index: u32, ty: T, run: impl FnOnce(&mut Self)) {
        self.triggering.push((card, index, ty));
        run(self);
        self.triggering.pop();
    }

    // ---- Cancelling a follow-up: see rollback.rs ----

    pub fn request_rollback(&mut self) {
        self.rollback_requested = true;
    }

    /// Restores the game from before the card was played. Randomness is not rewound.
    fn roll_back(&mut self) {
        self.rollback_requested = false;
        restore_snapshot(self);
    }

    // ---- The step in progress ----

    /// The action running now came about because the turn ended. Units played since don't count.
    pub fn is_ending_turn(&self, card: Ix) -> bool {
        if !self.running || !self.state.turn_ended {
            return false;
        }
        // Usually the step itself ends the turn, but a card can too, and then not all that follows is because of it.
        let mut parent = self.executing.and_then(|executing| self.action(executing).parent);
        while let Some(Parent { index, ty }) = parent {
            if ty == A::EndTurnAction {
                return self.card(card).played_by.is_none_or(|played_by| played_by < index);
            }
            parent = self.submitted.iter().map(|&a| self.action(a)).find(|a| a.index == index).and_then(|a| a.parent);
        }
        false
    }

    /// The card whose play this step began with, or the one that asked for this second choice.
    pub fn root_card(&self) -> Option<Ix> {
        let step = self.action(*self.submitted.first()?);
        if !plays(step.ty) {
            return None;
        }
        Some(first_played(&self.state, step.target?))
    }

    /// The card being played right now, unless it is being summoned silently.
    pub fn card_being_played(&self) -> Option<Ix> {
        let executing = self.executing?;
        let interrupted = self.interrupted.filter(|&a| self.action(executing).ty == A::ApplyModifierAction && is_played(self.action(a).ty));
        let action = self.action(interrupted.unwrap_or(executing));
        action.target.filter(|_| is_played(action.ty))
    }

    // ---- The rest ----

    /// Numbers cards, modifiers and actions, in one sequence as the original does.
    pub fn next_index(&mut self) -> u32 {
        let index = self.state.next_index;
        self.state.next_index += 1;
        index
    }

    /// For the few places where the original flips a coin with Math.random.
    pub fn random(&mut self) -> f64 {
        let (next, value) = next_random(self.state.rng);
        self.state.rng = next;
        let Some(observer) = &mut self.observer else { return value };
        // Whatever asks only wants to know if it is over a half.
        let result = observer.choose(2).map_or(value, |chosen| (chosen as f64 + 0.5) / 2.0);
        observer.on_draw(RandomDraw { value, max: 1, result });
        result
    }

    /// Which of so many. With none to choose from it still uses up a number, and gives 0.
    pub fn random_int(&mut self, max: usize) -> usize {
        let (next, value) = next_random(self.state.rng);
        self.state.rng = next;
        let rolled = (value * max as f64) as usize;
        let Some(observer) = &mut self.observer else { return rolled };
        let result = observer.choose(max).unwrap_or(rolled);
        observer.on_draw(RandomDraw { value, max, result: result as f64 });
        result
    }
    /// The place of the next card to come out of a deck with this many.
    pub fn next_in_deck(&mut self, size: usize) -> usize {
        if self.ctx.rules.decks_in_order { size.saturating_sub(1) } else { self.random_int(size) }
    }
    pub fn pick<X: Copy>(&mut self, from: &[X]) -> X {
        from[self.random_int(from.len())]
    }
}

/// How a player plays a card: from their hand, or their Bloodbound Spell.
pub const fn is_from_hand(ty: A) -> bool {
    matches!(ty, A::PlayCardFromHandAction | A::PlaySignatureCardAction)
}
