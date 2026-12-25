//! The rules of Duelyst. The same engine as `packages/kernel`, for tools that try many moves: a state shares its cards
//! with the states it came from until they change, and a listener for events is only told when it asks.
//!
//! Its files and functions have the names they have there, and the reasons for the rules are written there.
//!
//! ```ignore
//! let engine = Engine::from_json(&cards)?;
//! let mut game = engine.create_game(&decks, 1, None)?;
//! game = engine.step(&game, &Command::EndTurn, None)?.0;
//! ```

mod actions;
mod behaviour;
mod board;
mod building;
mod combat;
mod coreshatter;
mod counter;
mod duelyst2;
mod events;
mod gambits;
mod intensify;
pub mod keywords;
mod legality;
mod lifecycle;
mod modifiers;
pub mod names;
mod ongoing;
mod pets;
mod pools;
pub mod queries;
mod reactions;
mod resolver;
mod rollback;
pub mod rules;
mod setup;
mod sharing;
mod spawning;
mod spells;
mod trials;
mod turns;
pub mod types;
mod what;
mod when;
mod wishes;

use names::ActionType as A;
use queries::{Context, cost_of, pending_choice};
use resolver::{R, Request, Resolver, act};
use std::sync::Arc;
use types::*;

pub struct Engine {
    pub context: Context,
}

/// What `scripts/export-cards.ts` writes.
#[derive(serde::Deserialize)]
struct Exported {
    cards: Vec<Definition>,
    pool: Vec<PoolEntry>,
    rules: Ruleset,
}

pub type Stepped = (GameState, Vec<GameEvent>);

impl Engine {
    /// The pool is needed only by cards that pick one of the original's cards at random.
    pub fn new(cards: Vec<Definition>, pool: Vec<PoolEntry>, rules: Ruleset) -> Engine {
        Engine { context: Context { rules, cards: cards.into_iter().map(|card| (card.id, card)).collect(), pool } }
    }
    /// Takes the cards and rules as `scripts/export-cards.ts` writes them.
    pub fn from_json(exported: &str) -> Result<Engine, serde_json::Error> {
        let Exported { cards, pool, rules } = serde_json::from_str(exported)?;
        Ok(Engine::new(cards, pool, rules))
    }

    /// Each deck is a list of card IDs, general first.
    pub fn create_game<'a>(&'a self, decks: &[Vec<u32>; 2], seed: u32, observer: Option<&'a mut (dyn Observer + 'a)>) -> Result<GameState, String> {
        let mana = self.context.rules.starting_mana;
        let mut r = Resolver::new(&self.context, setup::new_state(&self.context, seed, [mana, mana + 1]), observer);
        setup::create_game(&mut r, decks)?;
        Ok(r.state)
    }
    /// A game that starts in the middle, such as a puzzle. Player 1 is to move, on the first turn.
    pub fn create_position<'a>(&'a self, position: &PositionSetup, observer: Option<&'a mut (dyn Observer + 'a)>) -> Result<GameState, String> {
        let mana = [0, 1].map(|p: usize| position.players[p].mana);
        let mut r = Resolver::new(&self.context, setup::new_state(&self.context, position.seed, mana), observer);
        setup::create_position(&mut r, position)?;
        Ok(r.state)
    }

    /// Applies a command, or says why it can't be played. There are events only with an observer that wants them.
    pub fn step<'a>(&'a self, state: &GameState, command: &Command, observer: Option<&'a mut (dyn Observer + 'a)>) -> Result<Stepped, &'static str> {
        if let Some(why) = legality::why_illegal(&self.context, state, command) {
            return Err(why);
        }
        Ok(self.step_legal(state, command, observer))
    }
    /// As `step`, for a command that came from `legal_commands`.
    pub fn step_legal<'a>(&'a self, state: &GameState, command: &Command, observer: Option<&'a mut (dyn Observer + 'a)>) -> Stepped {
        let mut r = Resolver::new(&self.context, state.clone(), observer);
        let request = to_action(&mut r, command);
        open_follow_up(&mut r, state, &request);
        let player = if let Command::Mulligan { player, .. } = command { player - 1 } else { r.state.current };
        r.run(request, player);
        forget_actions(&mut r.state);
        (r.state, r.events)
    }

    pub fn why_illegal(&self, state: &GameState, command: &Command) -> Option<&'static str> {
        legality::why_illegal(&self.context, state, command)
    }
    pub fn legal_commands(&self, state: &GameState) -> Vec<Command> {
        legality::legal_commands(&self.context, state)
    }
    /// Where the current player can move the unit on a tile. Much faster than looking through every legal command.
    pub fn moves_from(&self, state: &GameState, from: Position) -> Vec<Position> {
        legality::moves_from(&self.context, state, from)
    }
}

/// Turns a command, already known to be legal, into the action that carries it out.
fn to_action(r: &mut R, command: &Command) -> Request {
    let me = r.state.current;
    let from_hand = |r: &mut R, ty: A, card: Ix, at: Position| {
        if r.owner(card) != Some(me) {
            r.card_mut(card).owner = Some(me);
        }
        Request { cost: cost_of(r.ctx, r.card(card)), ..act(ty).on(card).to(at) }
    };
    let unit_at = |r: &R, at: Position| r.state.unit_at(at).expect("a unit there");
    match command {
        Command::Mulligan { indices, .. } => Request { slots: indices.clone(), ..act(A::DrawStartingHandAction) },
        Command::Move { from, to } => {
            let unit = unit_at(r, *from);
            act(A::MoveAction).from(unit).on(unit).to(*to)
        }
        Command::Attack { from, to } => act(A::AttackAction).from(unit_at(r, *from)).on(unit_at(r, *to)),
        Command::Play { hand, at } => {
            let card = r.state.player(me).hand[*hand].expect("a card in that slot");
            from_hand(r, A::PlayCardFromHandAction, card, *at)
        }
        Command::Spell { at } => {
            let card = r.state.player(me).spell.expect("a Bloodbound Spell");
            from_hand(r, A::PlaySignatureCardAction, card, *at)
        }
        Command::Followup { at } => {
            let (card, choice) = pending_choice(&r.state).expect("a choice to make");
            let choice = choice.clone();
            let target = board::create_card(r, choice.spell, me, Vec::new());
            Request { cast: Some(choice), ..act(A::PlayCardAction).from(card).to(*at).on(target) }
        }
        Command::CancelFollowup => act(A::RollbackToSnapshotAction),
        Command::Replace { hand } => Request { slots: vec![*hand], ..act(A::ReplaceCardFromHandAction) },
        Command::EndTurn => act(A::EndTurnAction),
    }
}

/// Playing a card that needs a second choice saves the game first, so the player can cancel,
/// and holds back reactions until the choice is made.
fn open_follow_up(r: &mut R, before: &GameState, request: &Request) {
    let Some(card) = request.target else { return };
    if request.ty == A::PlayCardAction
        && let Some(pending) = &mut r.state.follow_up
    {
        // The choice is made. There may be another.
        pending.chosen.extend(request.to);
        if pending.choice.times > 1 {
            Arc::make_mut(&mut pending.choice).times -= 1;
        } else if let Some(then) = pending.choice.then.clone() {
            if !then.same_source {
                pending.card = Some(card);
            }
            pending.choice = then;
        } else {
            pending.card = None;
        }
    } else if matches!(request.ty, A::PlayCardFromHandAction | A::PlaySignatureCardAction)
        && let Some(choice) = &r.ctx.definition(r.card(card).id).follow_up
    {
        r.state.follow_up =
            Some(PendingFollowUp { card: Some(card), choice: choice.clone(), chosen: Vec::new(), snapshot: Arc::new(before.clone()) });
        r.state.buffering = true;
    }
}

/// Keeps only the actions that something still refers to.
fn forget_actions(state: &mut GameState) {
    let mut kept: Vec<Act> = Vec::new();
    let mut renumber = |act: &mut Act| {
        let place = kept.iter().position(|other| other == act).unwrap_or_else(|| {
            kept.push(*act);
            kept.len() - 1
        });
        *act = Act(place as u32);
    };
    state.unresolved.iter_mut().for_each(&mut renumber);
    state.buffer.iter_mut().for_each(|event| renumber(&mut event.action));
    state.actions = kept.into_iter().map(|act| state.actions[act.0 as usize].clone()).collect();
}
