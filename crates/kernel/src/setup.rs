//! How games begin: dealt from two decks, or set up in the middle from a description of the position. As `setup.ts`.

use crate::actions::equip;
use crate::board::*;
use crate::lifecycle::{apply, apply_from, sync};
use crate::names::ModifierType as T;
use crate::queries::*;
use crate::resolver::R;
use crate::rules::{MANA_TILE_ID, MECHAZ0R_PARTS};
use crate::types::*;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

pub fn new_state(ctx: &Context, seed: u32, mana: [i32; 2]) -> GameState {
    let player = |own: i32| PlayerState {
        mana: own,
        max_mana: own,
        has_starting_hand: false,
        winner: false,
        spell_active: false,
        spell: None,
        replaces_made: 0,
        no_two_alike: false,
        hand: vec![None; ctx.rules.hand_size],
        deck: Vec::new(),
        deck_before: None,
        receivers: Vec::new(),
    };
    GameState {
        status: Status::New,
        turn: 0,
        turn_ended: false,
        turns_of: Vec::new(),
        current: 0,
        players: mana.map(player),
        cards: Vec::new(),
        board: Vec::new(),
        neutral_receivers: Vec::new(),
        actions: Vec::new(),
        unresolved: Vec::new(),
        follow_up: None,
        buffering: false,
        buffer: Vec::new(),
        fallen: Vec::new(),
        fallen_by_cause: Vec::new(),
        fallen_per_step: Vec::new(),
        heals: [0, 0],
        healed_this_turn: false,
        damage_this_turn: Vec::new(),
        spells_this_turn: 0,
        cards_this_turn: 0,
        units_this_turn: 0,
        summoned_this_turn: Vec::new(),
        summoned_last_turn: Vec::new(),
        attackers: Vec::new(),
        spells_cast: Vec::new(),
        minions_played: Vec::new(),
        units_summoned: Vec::new(),
        put_on_board: Vec::new(),
        handed_to: Vec::new(),
        forgotten: Vec::new(),
        done_by_spells: Vec::new(),
        lists: BTreeMap::new(),
        extra_turn: None,
        next_index: 1,
        rng: seed,
    }
}

fn is_varied(ids: &[u32]) -> bool {
    ids.iter().collect::<HashSet<_>>().len() == ids.len()
}

/// Deals the opening hands. Each deck is a list of card IDs, general first.
pub fn create_game(r: &mut R, decks: &[Vec<u32>; 2]) -> Result<(), String> {
    let (ctx, rules) = (r.ctx, &r.ctx.rules);
    for deck in decks {
        if let Some(id) = deck.iter().find(|id| !ctx.cards.contains_key(id)) {
            return Err(format!("Unknown card: {id}")); // now, not in the middle of the game
        }
        if !deck.first().is_some_and(|&id| ctx.definition(id).general) {
            return Err("A deck must start with a general".into());
        }
        if deck.len() <= rules.opening_hand {
            return Err("Deck is too small".into());
        }
    }
    for owner in [0, 1] {
        let x = if owner == 0 { 0 } else { rules.board.columns - 1 };
        place_general(r, owner, decks[owner as usize][0], at(x, rules.board.rows / 2));
    }
    for owner in [0, 1] {
        let deck = &decks[owner as usize];
        let mut ids = deck[1..].to_vec();
        let add = |r: &mut R, id: u32, location: Location| {
            let card = create_card(r, id, owner, Vec::new());
            r.card_mut(card).location = location;
            arrive(r, card);
            card
        };
        r.state.player_mut(owner).no_two_alike = is_varied(deck);
        // Only one of these starts in hand, after the others and whatever it is.
        let starts_in_hand = |&id: &u32| ctx.definition(id).abilities.iter().any(|spec| spec.ty == T::ModifierStartsInHand);
        if let Some(first) = ids.iter().position(starts_in_hand) {
            let card = add(r, ids.remove(first), Location::Hand);
            r.state.player_mut(owner).hand[rules.opening_hand] = Some(card);
        }
        for slot in 0..rules.opening_hand {
            let id = ids.remove(r.next_in_deck(ids.len()));
            let card = add(r, id, Location::Hand);
            r.state.player_mut(owner).hand[slot] = Some(card);
        }
        let deck: Vec<Ix> = ids.into_iter().map(|id| add(r, id, Location::Deck)).collect();
        r.state.player_mut(owner).deck.extend(deck);
        ready_spell(r, owner, None);
    }
    for &tile in &rules.mana_tiles {
        let card = create_mana_tile(r);
        place_on_board(r, card, tile, |_| {});
    }
    Ok(())
}

/// As after Sand Trap.
fn stuck() -> ModifierSpec {
    ModifierSpec {
        absolute: vec![Stat::Speed],
        fixed: vec![Stat::Speed],
        works_in: vec![Location::Board],
        ..ModifierSpec::buff(Buffs::of(&[(Stat::Speed, 0)]))
    }
}

/// As Keshrai Fanblade does. It ends with its owner's first turn, and the second player's comes after the other's.
fn dearer_spells(owner: Player, more: i32) -> ModifierSpec {
    let change = ModifierSpec { buffs: Some(Buffs::of(&[(Stat::ManaCost, more)])), ..ModifierSpec::new(T::ModifierManaCostChange) };
    let aura = Aura {
        to: Side::Ally,
        kind: Some(Kind::Spell),
        reaches: vec![Location::Hand, Location::Spell],
        grants: vec![Arc::new(change)],
        ..Aura::default()
    };
    ModifierSpec {
        bonus_mana: Some(0),
        duration_end_turn: Some(i32::from(owner) + 1),
        aura: Some(Box::new(aura)),
        ..ModifierSpec::new(T::PlayerModifierManaModifier)
    }
}

fn create_mana_tile(r: &mut R) -> Ix {
    create_tile(r, MANA_TILE_ID, ModifierSpec::new(T::ModifierCollectableBonusMana))
}

/// A general in its place. What each player has to begin with hangs on this.
fn place_general(r: &mut R, owner: Player, id: u32, place: Position) -> Ix {
    let general = create_card(r, id, owner, Vec::new());
    let c = r.card_mut(general);
    (c.general, c.exhausted) = (true, false);
    c.unattached.insert(0, Arc::new(ModifierSpec::new(T::PlayerModifierBattlePetManager)));
    place_on_board(r, general, place, |_| {});
    general
}

/// Sets up a position. Everything is in its place before any of it works, so the order of the description matters only
/// where the order cards were played in does: for what is triggered first, and which artifact is oldest. Nothing here
/// counts as played or summoned, so no Opening Gambit goes off.
pub fn create_position(r: &mut R, setup: &PositionSetup) -> Result<(), String> {
    let prefix = |why: String| if why.starts_with("Unknown card") { why } else { format!("Not a position: {why}") };
    check_position(r.ctx, setup).map_err(prefix)?;
    let players = &setup.players;
    let mut health: Vec<(Ix, i32)> = Vec::new();
    for owner in [0, 1] {
        let own = &players[owner as usize];
        let general = place_general(r, owner, own.general, own.at);
        if own.max_health.is_some() {
            r.card_mut(general).base_hp = own.max_health;
        }
        health.extend(own.health.map(|wanted| (general, wanted)));
        ready_spell(r, owner, None);
    }
    for owner in [0, 1] {
        let own = &players[owner as usize];
        for (slot, &id) in own.hand.iter().enumerate() {
            let card = create_card(r, id, owner, Vec::new());
            r.state.player_mut(owner).hand[slot] = Some(card);
            arrive_in(r, card, Location::Hand);
        }
        for &id in &own.deck {
            let card = create_card(r, id, owner, Vec::new());
            r.state.player_mut(owner).deck.push(card);
            arrive_in(r, card, Location::Deck);
        }
        let all = [&[own.general], &own.hand[..], &own.deck[..]].concat();
        let player = r.state.player_mut(owner);
        (player.has_starting_hand, player.no_two_alike) = (true, is_varied(&all));
    }
    for owner in [0, 1] {
        for (n, worn) in players[owner as usize].artifacts.iter().enumerate() {
            wear(r, owner, worn, n as i32 - 10);
        }
    }
    for PlacedCard { id, player, at, health: wanted, buffs, provoke, rooted, frenzy, dying_wish, spent, exhausted } in &setup.board {
        let card = if *id == MANA_TILE_ID { create_mana_tile(r) } else { create_card(r, *id, u8::from(*player == Some(2)), Vec::new()) };
        if *spent == Some(true) {
            r.card_mut(card).unattached.clear();
        }
        place_on_board(r, card, *at, |_| {});
        if r.is_unit(card) {
            r.card_mut(card).exhausted = exhausted.unwrap_or(false);
        }
        if let Some(PlacedBuffs { atk, health }) = buffs {
            apply(r, card, ModifierSpec::buff(Buffs::without_zeros(*atk, *health)));
        }
        if *provoke == Some(true) {
            apply(r, card, crate::keywords::provoke());
        }
        if *rooted == Some(true) {
            apply(r, card, stuck());
        }
        if *frenzy == Some(true) {
            apply(r, card, crate::keywords::frenzy());
        }
        if dying_wish.is_some() {
            apply(r, card, ModifierSpec { summon: *dying_wish, ..ModifierSpec::new(T::ModifierDyingWishSpawnEntity) });
        }
        health.extend(wanted.map(|wanted| (card, wanted)));
    }
    for owner in [0, 1] {
        let general = r.state.general_of(owner);
        if let Some(more) = players[owner as usize].spell_cost {
            apply(r, general, dearer_spells(owner, more));
        }
        for _ in 0..players[owner as usize].mechaz0r_parts {
            apply(r, general, ModifierSpec { amount: Some(1), ..ModifierSpec::new(T::PlayerModifierMechazorBuildProgress) });
            // The first brings what counts them. The next would bring another if that didn't work yet, and it has to count all at once.
            for modifier in &mut r.card_mut(general).modifiers {
                if modifier.ty.as_str().ends_with("MechazorBuildProgress") {
                    modifier.active = true;
                }
            }
        }
    }
    for card in r.state.all_cards().filter(|&card| r.card(card).played).collect::<Vec<_>>() {
        // Bond and Intensify act as they start working, so they have done that already. Opening Gambits see to this themselves.
        for modifier in &mut r.card_mut(card).modifiers {
            if ["ModifierBond", "ModifierIntensify"].iter().any(|start| modifier.ty.as_str().starts_with(start)) {
                modifier.active = true;
            }
        }
    }
    r.state.status = Status::Active;
    wake(r);
    for (card, wanted) in health {
        let max_hp = r.stats(card).max_hp;
        if wanted > max_hp {
            return Err(format!("{} can't have {wanted} health, only {max_hp}", r.ctx.definition(r.card(card).id).name));
        }
        r.card_mut(card).damage = max_hp - wanted;
    }
    for owner in [0, 1] {
        let spell = spell_of(r.ctx, r.state.general(owner)); // Sunbreaker may have changed it
        if let Some(first) = r.state.player(owner).spell
            && Some(r.card(first).id) != spell
        {
            r.card_mut(first).modifiers.clear(); // gone at once, so an aura has nothing to take back from it later
            ready_spell(r, owner, spell);
        }
        r.state.player_mut(owner).spell_active = players[owner as usize].spell_ready;
    }
    wake(r); // for what depends on who is hurt, and what a changed spell costs
    Ok(())
}

/// Lets every ability see how things are now, oldest first.
fn wake(r: &mut R) {
    let mut all: Vec<(u32, Ix)> = Vec::new();
    for card in r.state.all_cards() {
        all.extend(r.card(card).modifiers.iter().map(|m| (m.index, card)));
    }
    all.sort_unstable();
    for (index, card) in all {
        if r.is_attached(card, index) {
            sync(r, card, index);
        }
    }
}

/// What an artifact has that buffs its general more and more.
const GROWING: T = T::ModifierDeathWatchBuffSelf;

/// Gives a general an artifact it has been wearing. The card itself is gone, as after playing it, and counts as
/// played, by an action before the first: that says which is oldest, and lets Metalmeld remake it.
fn wear(r: &mut R, owner: Player, &WornSetup { id, durability, triggered }: &WornSetup, played_by: i32) {
    let card = create_card(r, id, owner, Vec::new());
    r.card_mut(card).played_by = Some(played_by);
    let general = r.state.general_of(owner);
    place_on_board(r, card, r.at(general), |r| equip(r, card));
    remove_from(&mut r.state.board, card);
    remove_from(receiver_list(r, card), card);
    let c = r.card_mut(card);
    (c.removed, c.location) = (true, Location::Void);
    let given = r.card(general).modifiers.iter().filter(|m| m.source_card == Some(card) && m.ty == GROWING).map(|m| m.index);
    for index in given.collect::<Vec<_>>() {
        let growing = r.m(general, index);
        for spec in (0..triggered.unwrap_or(0)).flat_map(|_| &growing.gives) {
            apply_from(r, general, spec.clone(), &growing);
        }
    }
    if durability.is_some() {
        for modifier in &mut r.card_mut(general).modifiers {
            if modifier.source_card == Some(card) && modifier.durability.is_some() {
                Arc::make_mut(&mut modifier.spec).durability = durability;
            }
        }
    }
}

/// Refuses what no game could contain.
fn check_position(ctx: &Context, setup: &PositionSetup) -> Result<(), String> {
    fn check(right: bool, why: impl FnOnce() -> String) -> Result<(), String> {
        if right { Ok(()) } else { Err(why()) }
    }
    let rules = &ctx.rules;
    let known = |id: u32| ctx.cards.get(&id).ok_or_else(|| format!("Unknown card: {id}"));
    let kind_of = |id: u32| if id == MANA_TILE_ID { Ok(Kind::Tile) } else { known(id).map(|definition| definition.kind) };
    let is_general = |id: u32| ctx.cards.get(&id).is_some_and(|definition| definition.general);
    let mut taken: HashSet<(&'static str, Position)> = HashSet::new();
    let mut place = |kind: Kind, tile: Position| {
        check(ctx.on_board(tile), || format!("{},{} is off the board", tile.x, tile.y))?;
        check(taken.insert((kind.as_str(), tile)), || format!("two {}s on {},{}", kind.as_str(), tile.x, tile.y))
    };
    for own in &setup.players {
        known(own.general)?;
        check(is_general(own.general), || format!("card {} is not a general", own.general))?;
        place(Kind::Unit, own.at)?;
        check(own.health.is_none_or(|n| n >= 1) && own.max_health.is_none_or(|n| n >= 1), || "a general needs at least 1 health".into())?;
        check(own.spell_cost.is_none_or(|n| n >= 1), || format!("spells that cost {} more", own.spell_cost.unwrap_or(0)))?;
        check((0..MECHAZ0R_PARTS).contains(&own.mechaz0r_parts), || format!("{} parts of MECHAZ0R", own.mechaz0r_parts))?;
        check((0..=rules.max_mana).contains(&own.mana), || format!("{} mana", own.mana))?;
        check(own.hand.len() <= rules.hand_size, || format!("{} cards in a hand", own.hand.len()))?;
        for &id in own.hand.iter().chain(&own.deck) {
            check(kind_of(id)? != Kind::Tile && !is_general(id), || format!("card {id} can't be in a hand or deck"))?;
        }
        check(own.artifacts.len() <= rules.max_artifacts, || format!("{} artifacts", own.artifacts.len()))?;
        for &WornSetup { id, durability, triggered } in &own.artifacts {
            check(kind_of(id)? == Kind::Artifact, || format!("card {id} is not an artifact"))?;
            let grows = ctx.definition(id).gives.iter().any(|spec| spec.ty == GROWING);
            check(triggered.is_none() || grows, || format!("artifact {id} has nothing to trigger"))?;
            check(triggered.is_none_or(|n| n >= 0), || format!("an artifact triggered {} times", triggered.unwrap_or(0)))?;
            let durability = durability.unwrap_or(1);
            check((1..=rules.artifact_durability).contains(&durability), || format!("an artifact with durability {durability}"))?;
        }
    }
    for &PlacedCard { id, player, at, health, ref buffs, provoke, rooted, frenzy, dying_wish, spent, exhausted } in &setup.board {
        let kind = kind_of(id)?;
        check(matches!(kind, Kind::Unit | Kind::Tile), || format!("card {id} can't stay on the board"))?;
        check(kind != Kind::Unit || !is_general(id), || format!("a second general, card {id}"))?;
        check(player.is_none() == (id == MANA_TILE_ID), || {
            format!("card {id} {}", if player.is_none() { "belongs to nobody" } else { "can't belong to a player" })
        })?;
        check(player.is_none_or(|p| p == 1 || p == 2), || "a player other than 1 and 2".into())?;
        check(kind != Kind::Tile || (health.is_none() && buffs.is_none() && exhausted.is_none()), || format!("tile {id} has no stats"))?;
        check(kind != Kind::Tile || (provoke.is_none() && rooted.is_none()), || format!("tile {id} can't provoke or move"))?;
        check(kind != Kind::Tile || (frenzy.is_none() && dying_wish.is_none()), || format!("tile {id} can't attack or die"))?;
        if let Some(wish) = dying_wish {
            check(kind_of(wish)? == Kind::Unit && !is_general(wish), || format!("card {wish} can't be summoned by a Dying Wish"))?;
        }
        check(spent.is_none() || id == MANA_TILE_ID, || format!("card {id} holds no mana to use"))?;
        check(health.is_none_or(|n| n >= 1), || format!("card {id} has {} health", health.unwrap_or(0)))?;
        place(kind, at)?;
    }
    for tile in setup.board.iter().filter(|placed| placed.id == MANA_TILE_ID && placed.spent != Some(true)).map(|placed| placed.at) {
        check(!taken.contains(&("unit", tile)), || format!("a unit on {},{} would have taken the mana there", tile.x, tile.y))?;
    }
    Ok(())
}
