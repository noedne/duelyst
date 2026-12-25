//! One definition of what is legal, used for checking commands and for listing them. As `legality.ts`.

use crate::names::ModifierType as T;
use crate::queries::*;
use crate::types::*;
use std::collections::HashSet;
use std::sync::Arc;

/// Why something can't be done, or nothing if it can.
pub type Why = Option<&'static str>;

fn unless(allowed: bool, why: &'static str) -> Why {
    if allowed { None } else { Some(why) }
}

/// Why a unit can't move anywhere at all, whoever is asking.
fn why_held(unit: &Card) -> Why {
    if is_stunned(unit) {
        return Some("That unit is stunned");
    }
    if has(unit, T::ModifierProvoked) {
        return Some("That unit is provoked");
    }
    unless(can_move(unit), "That unit cannot move")
}

/// Why a unit can't move to a tile, whoever is asking.
pub fn why_cant_move(ctx: &Context, state: &GameState, unit: Ix, to: Position) -> Why {
    why_held(state.card(unit)).or_else(|| why_out_of_range(ctx, state, state.card(unit), to))
}
fn why_out_of_range(ctx: &Context, state: &GameState, unit: &Card, to: Position) -> Why {
    unless(tiles_in_reach(ctx, state, unit).contains(&to), "That tile is out of range")
}
fn tiles_in_reach(ctx: &Context, state: &GameState, unit: &Card) -> Vec<Position> {
    reachable_tiles(ctx, state, unit, |_| false)
}

/// A Battle Pet whose ability doesn't work, as when two Radiant Standards pick it, can be told what to do.
fn acts_by_itself(unit: &Card) -> bool {
    is_uncontrollable(unit) && has(unit, T::ModifierBattlePet)
}

/// Why a unit can't attack another, apart from being too weak or too tired to.
pub fn why_cant_attack(ctx: &Context, state: &GameState, unit_ix: Ix, target: Ix, place: Position) -> Why {
    let (unit, target) = (state.card(unit_ix), state.card(target));
    if is_stunned(unit) {
        return Some("That unit is stunned");
    }
    if !in_reach(ctx, unit, place) {
        return Some("That target is out of range");
    }
    if has(target, T::ModifierImmuneToAttacks) {
        return Some("That unit cannot be attacked");
    }
    if target.damage == 0 && has(target, T::ModifierImmuneToAttackIfNotDamaged) {
        return Some("That unit cannot be attacked while unhurt");
    }
    if has(target, T::ModifierImmuneToAttacksByMinions) && !unit.general {
        return Some("That unit cannot be attacked by minions");
    }
    if target.general && has(unit, T::ModifierCannotAttackGeneral) {
        return Some("That unit cannot attack generals");
    }
    if !target.general && has(unit, T::ModifierCanOnlyAttackGeneral) {
        return Some("That unit can only attack generals");
    }
    unless(!must_attack_elsewhere(state, unit_ix, target), "That unit is provoked by something else")
}

/// Why the current player can't move a unit anywhere at all.
fn why_must_stay(state: &GameState, unit: Option<Ix>) -> Why {
    let Some(unit) = unit.map(|ix| state.card(ix)).filter(|unit| unit.owner == Some(state.current)) else { return Some("Not your unit") };
    if acts_by_itself(unit) {
        return Some("That unit acts by itself");
    }
    if is_hidden(unit) {
        return Some("That unit cannot move");
    }
    why_held(unit)
}

/// Magesworn: neither player can cast spells that cost so little.
fn too_cheap_to_cast(ctx: &Context, state: &GameState, card: &Card) -> bool {
    let limits = state.board_cards().flat_map(|(_, c)| &c.modifiers).filter(|m| m.active && m.ty == T::ModifierCannotCastSpellsByCost);
    limits.map(|m| m.amt()).max().is_some_and(|most| cost_of(ctx, card) <= most)
}

fn why_cant_cast_bloodbound_spell(ctx: &Context, state: &GameState, tile: Position) -> Why {
    let me = state.current;
    let Some(spell) = state.player(me).spell.map(|ix| state.card(ix)) else { return Some("That general has no Bloodbound Spell") };
    if !state.player(me).spell_active {
        return Some("Your Bloodbound Spell is not ready");
    }
    if cost_of(ctx, spell) > available_mana(state, me) {
        return Some("Not enough mana");
    }
    if too_cheap_to_cast(ctx, state, spell) {
        return Some("That spell costs too little");
    }
    if state.board_cards().any(|(_, c)| c.owner != Some(me) && has(c, T::ModifierEnemyCannotCastBBS)) {
        return Some("An enemy prevents Bloodbound Spells");
    }
    why_cant_aim(ctx, state, spell, tile)
}
fn why_cant_aim(ctx: &Context, state: &GameState, spell: &Card, tile: Position) -> Why {
    if shrugs_off(ctx, state, spell.id, state.current, tile) {
        return Some("Immune to your spells");
    }
    let targets = ctx.definition(spell.id).targets.as_ref().expect("a spell with targets");
    unless(can_target(ctx, state, state.current, targets, tile, None), "Not a valid target")
}

fn why_cant_order_attack(ctx: &Context, state: &GameState, from: Position, to: Position) -> Why {
    let Some((ix, unit)) = state.unit_at(from).map(|ix| (ix, state.card(ix))).filter(|(_, unit)| unit.owner == Some(state.current)) else {
        return Some("Not your unit");
    };
    // Two units can end up on one tile, as when two Freeblades swap with the same minion. The
    // original then lets either attack that tile, which finds the same unit both times.
    let is_shared = || state.board_cards().any(|(other, c)| c.kind == Kind::Unit && other != ix && c.at == unit.at);
    let target = state.unit_at(to).filter(|&target| !is_hidden(state.card(target)) && (target != ix || is_shared()));
    let Some(target) = target else { return Some("Nothing to attack there") };
    if !ctx.rules.friendly_fire && state.card(target).owner == unit.owner {
        return Some("That is your own unit");
    }
    if acts_by_itself(unit) {
        return Some("That unit acts by itself");
    }
    let stats = stats_of(ctx, unit);
    if is_hidden(unit) || !is_ready(unit) || stats.atk <= 0 || stats.reach <= 0 {
        return Some("That unit cannot attack");
    }
    why_cant_attack(ctx, state, ix, target, state.card(target).at)
}

fn why_cant_play(ctx: &Context, state: &GameState, hand: usize, tile: Position) -> Why {
    let me = state.current;
    // It can still count as the other player's: see look_back() in trials.rs.
    let Some(card) = state.player(me).hand.get(hand).copied().flatten().map(|ix| state.card(ix)) else { return Some("No card in that slot") };
    let kind = ctx.definition(card.id).kind;
    if kind == Kind::Tile {
        return Some("Tiles cannot be played from hand");
    }
    if is_locked(state, card, Some(me)) {
        return Some("Its trial is not over");
    }
    if cost_of(ctx, card) > available_mana(state, me) {
        return Some("Not enough mana");
    }
    if state.cards_this_turn < 3 && carries(card, T::ModifierCannotBePlayedCataclysm) {
        return Some("Three other cards must be played first");
    }
    match kind {
        Kind::Artifact => unless(ctx.on_board(tile), "Not on the board"),
        Kind::Spell if too_cheap_to_cast(ctx, state, card) => Some("That spell costs too little"),
        Kind::Spell => why_cant_aim(ctx, state, card, tile),
        _ => unless(can_summon_at(ctx, state, card, me, tile), "Cannot summon there"),
    }
}

fn why_cant_replace(ctx: &Context, state: &GameState, hand: usize) -> Why {
    let player = state.player(state.current);
    let Some(card) = player.hand.get(hand).copied().flatten() else { return Some("No card in that slot") };
    if has(state.card(card), T::ModifierCannotBeReplaced) || has(state.card(card), T::ModifierFading) {
        return Some("That card cannot be replaced");
    }
    if player.replaces_made >= replaces_allowed(ctx, state, state.current) {
        return Some("No more replacing this turn");
    }
    let deck = &state.player(replaces_from(state, state.current)).deck;
    unless(!deck.is_empty(), "Your deck is empty")
}

fn why_cant_mulligan(ctx: &Context, state: &GameState, player: u8, indices: &[usize]) -> Why {
    let Some(player) = player.checked_sub(1).and_then(|p| state.players.get(p as usize)) else { return Some("No such player") };
    if state.status != Status::New {
        return Some("The game has already started");
    }
    if player.has_starting_hand {
        return Some("Already chose an opening hand");
    }
    if indices.len() > ctx.rules.mulligans {
        return Some("Can't replace that many cards");
    }
    if indices.iter().collect::<HashSet<_>>().len() != indices.len() {
        return Some("Same card chosen twice");
    }
    unless(indices.iter().all(|&i| player.hand.get(i).is_some_and(Option::is_some)), "No card in that slot")
}

/// While a card waits for its second target, only that target, cancelling or ending the turn will do.
fn why_cant_choose(ctx: &Context, state: &GameState, command: &Command, card: Ix, choice: &Arc<FollowUp>) -> Why {
    let tile = match command {
        Command::EndTurn | Command::CancelFollowup => return None,
        Command::Followup { at } => *at,
        _ => return Some("Choose a target for the card you just played"),
    };
    if !can_target(ctx, state, state.current, &choice.targets, tile, Some(card)) {
        return Some("Not a valid target");
    }
    let is_spell = state.card(first_played(state, card)).kind == Kind::Spell;
    unless(!is_spell || !shrugs_off(ctx, state, choice.spell, state.current, tile), "Immune to your spells")
}

/// Why a command can't be played right now, or nothing if it can.
pub fn why_illegal(ctx: &Context, state: &GameState, command: &Command) -> Why {
    if state.status == Status::Over {
        return Some("The game is over");
    }
    if let Command::Mulligan { player, indices } = command {
        return why_cant_mulligan(ctx, state, *player, indices);
    }
    if state.status != Status::Active {
        return Some("The game has not started");
    }
    if let Some((card, choice)) = pending_choice(state) {
        return why_cant_choose(ctx, state, command, card, choice);
    }
    match *command {
        Command::EndTurn | Command::Mulligan { .. } => None,
        Command::Spell { at } => why_cant_cast_bloodbound_spell(ctx, state, at),
        Command::Followup { .. } | Command::CancelFollowup => Some("There is no choice to make"),
        Command::Move { from, to } => {
            let unit = state.unit_at(from);
            why_must_stay(state, unit).or_else(|| why_out_of_range(ctx, state, state.card(unit?), to))
        }
        Command::Attack { from, to } => why_cant_order_attack(ctx, state, from, to),
        Command::Play { hand, at } => why_cant_play(ctx, state, hand, at),
        Command::Replace { hand } => why_cant_replace(ctx, state, hand),
    }
}

/// Where the current player can move the unit on this tile. Asking about each tile in turn is slow: each time looks at all of them.
pub fn moves_from(ctx: &Context, state: &GameState, from: Position) -> Vec<Position> {
    let unit = state.unit_at(from);
    match (why_must_stay(state, unit), unit) {
        (None, Some(unit)) => tiles_in_reach(ctx, state, state.card(unit)),
        _ => Vec::new(),
    }
}

/// Every legal command for the current player. Opening hands are chosen separately.
/// What could never be legal is left out before checking the rest, because checking is what takes the time.
pub fn legal_commands(ctx: &Context, state: &GameState) -> Vec<Command> {
    if state.status != Status::Active {
        return Vec::new();
    }
    let tiles: Vec<Position> = ctx.all_tiles().collect();
    let is_legal = |command: &Command| why_illegal(ctx, state, command).is_none();
    if pending_choice(state).is_some() {
        let choices = [Command::EndTurn, Command::CancelFollowup].into_iter().chain(tiles.iter().map(|&at| Command::Followup { at }));
        return choices.filter(is_legal).collect();
    }
    let mut legal = vec![Command::EndTurn];
    legal.extend(tiles.iter().map(|&at| Command::Spell { at }).filter(is_legal));
    let mut seen: Vec<Position> = Vec::new(); // units sharing a tile have the same commands, listed once
    for (_, unit) in state.board_cards().filter(|(_, c)| c.kind == Kind::Unit && c.owner == Some(state.current)) {
        let from = unit.at;
        if !is_ready(unit) || seen.contains(&from) {
            continue;
        }
        seen.push(from);
        let moves = moves_from(ctx, state, from);
        for &to in &tiles {
            if moves.contains(&to) {
                legal.push(Command::Move { from, to });
            }
            if state.unit_at(to).is_some() {
                legal.extend(Some(Command::Attack { from, to }).filter(is_legal));
            }
        }
    }
    let mana = available_mana(state, state.current);
    for (hand, card) in state.player(state.current).hand.iter().enumerate() {
        let Some(card) = *card else { continue };
        legal.extend(Some(Command::Replace { hand }).filter(is_legal));
        if cost_of(ctx, state.card(card)) <= mana {
            legal.extend(tiles.iter().map(|&at| Command::Play { hand, at }).filter(is_legal));
        }
    }
    legal
}
