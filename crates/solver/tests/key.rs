//! Checks that positions with the same key have the same future, and that different ones have different keys.

mod common;

use common::*;
use duelyst_kernel::Engine;
use duelyst_kernel::types::*;
use duelyst_solver::Keys;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// In the names of abilities and effects that depend on what has been played, summoned or lost.
/// Add to these with a card that looks back in a new way.
const LOOKS_BACK: [&str; 16] = [
    "LastSpell",
    "RecentSpell",
    "RandomSpell",
    "RepeatMinion",
    "ReviveWith",
    "Intensify",
    "RemakeArtifact",
    "LifeGive",
    "DeathKnell",
    "Sirocco",
    "SpellWatchAnywhere",
    "FateSonghai",
    "FateMagmar",
    "FateAbyssian",
    "FateLyonar",
    "ThisTurnsSummons",
];

/// What can be seen of a position, worked out without the key.
fn seen(state: &GameState) -> String {
    let show = |&card: &Ix| {
        let card = state.card(card);
        let modifiers: Vec<_> = card.modifiers.iter().map(|m| (m.ty, m.active, m.buffs, m.amount)).collect();
        (card.id, card.owner, card.at, card.damage, card.exhausted, card.moves_made, card.attacks_made, modifiers)
    };
    let board: Vec<_> = state.board.iter().map(show).collect();
    let players = state.players.each_ref().map(|player| {
        let hand: Vec<_> = player.hand.iter().map(|card| card.as_ref().map(show)).collect();
        let deck: Vec<_> = player.deck.iter().map(show).collect();
        (player.mana, player.max_mana, player.winner, player.spell_active, hand, deck)
    });
    format!("{:?} {board:?} {players:?}", state.status)
}

/// The state after two commands, or None if it isn't possible, or if anything is left to chance or still to be chosen.
fn both(engine: &Engine, start: &GameState, pair: [&Command; 2]) -> Option<GameState> {
    pair.into_iter().try_fold(start.clone(), |state, command| {
        engine.why_illegal(&state, command).is_none().then_some(())?;
        let after = results(engine, &state, command, 1)?.pop()?;
        (after.follow_up.is_none() && after.status == Status::Active).then_some(after)
    })
}

#[test]
fn positions_with_the_same_key_have_the_same_future() {
    let engine = engine();
    let mut cards: Vec<&Definition> = engine.context.cards.values().filter(|card| !card.general && card.kind != Kind::Tile).collect();
    cards.sort_by_key(|card| card.id);
    let looking_back: Vec<&Definition> =
        cards.iter().copied().filter(|card| LOOKS_BACK.iter().any(|name| format!("{card:?}").contains(name))).collect();
    for name in ["AlcuinLoremaster", "DejaVu"] {
        assert!(looking_back.iter().any(|card| card.name == name), "{name}");
    }
    let minions: Vec<&Definition> = cards.iter().copied().filter(|card| card.kind == Kind::Unit && card.hp > 0).collect();
    let mut generals: Vec<&Definition> = engine.context.cards.values().filter(|card| card.general && card.spell.is_some()).collect();
    generals.sort_by_key(|card| card.id);
    let (met, asked) = (AtomicUsize::new(0), AtomicUsize::new(0));

    on_all_cores(&(1..=3000).collect::<Vec<u32>>(), |&seed| {
        let mut dice = Dice(seed);
        let mut tiles: Vec<Position> =
            (2..8).flat_map(|x| (0..5).map(move |y| at(x, y))).filter(|&tile| tile != at(3, 2) && tile != at(6, 2)).collect();
        let board = [1, 2, 1, 2].map(|player| {
            let tile = tiles.swap_remove(dice.below(tiles.len()));
            PlacedCard {
                id: dice.pick(&minions).id,
                player: Some(player),
                at: tile,
                health: Some(1),
                buffs: None,
                provoke: None,
                rooted: None,
                frenzy: None,
                dying_wish: None,
                spent: None,
                exhausted: None,
            }
        });
        let mut player = |general_at, looks: usize| PlayerSetup {
            general: dice.pick(&generals).id,
            at: general_at,
            health: None,
            max_health: None,
            mana: 9,
            hand: (0..4).map(|i| if i < looks { dice.pick(&looking_back).id } else { dice.pick(&cards).id }).collect(),
            deck: vec![dice.pick(&cards).id, dice.pick(&cards).id],
            artifacts: Vec::new(),
            spell_ready: true,
            spell_cost: None,
            mechaz0r_parts: 0,
        };
        let players = [player(at(3, 2), 2), player(at(6, 2), 0)];
        let mut start = engine.create_position(&PositionSetup { players, board: board.into(), seed }, None).unwrap();
        start.players[0].mana = 30; // so that anything can be played
        let commands: Vec<Command> =
            engine.legal_commands(&start).into_iter().filter(|c| !matches!(c, Command::EndTurn | Command::Replace { .. })).collect();
        for _ in 0..6 {
            let pair = [dice.pick(&commands), dice.pick(&commands)];
            let (Some(one), Some(other)) = (both(&engine, &start, pair), both(&engine, &start, [pair[1], pair[0]])) else { continue };
            let mut keys = Keys::default();
            if pair[0] == pair[1] || keys.of(&one) != keys.of(&other) {
                continue;
            }
            met.fetch_add(1, Ordering::Relaxed);
            assert_eq!(seen(&one), seen(&other), "seed {seed}, {pair:?}");
            let next = engine.legal_commands(&one);
            assert_eq!(next, engine.legal_commands(&other), "seed {seed}, {pair:?}");
            // One use of each card, and a few others.
            let mut tried = Vec::new();
            for command in &next {
                let hand = if let Command::Play { hand, .. } = command { Some(*hand) } else { None };
                if matches!(command, Command::Replace { .. }) || if hand.is_some() { tried.contains(&hand) } else { dice.below(12) > 0 } {
                    continue;
                }
                tried.push(hand);
                let all = |state: &GameState| {
                    let mut all: Vec<String> = results(&engine, state, command, 200)?.iter().map(seen).collect();
                    all.sort_unstable();
                    all.dedup();
                    Some(all)
                };
                let Some(expected) = all(&one) else { continue };
                assert!(Some(expected) == all(&other), "seed {seed}: {command:?} differs after {pair:?} in either order");
                asked.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
    println!("{met:?} positions reached in two ways, {asked:?} commands compared");
    assert!(met.into_inner() > 1000);
}

#[test]
fn positions_that_differ_in_anything_that_matters_have_different_keys() {
    fn card(state: &mut GameState, index: Ix) -> &mut Card {
        Arc::make_mut(&mut state.cards[index.0 as usize])
    }
    fn minion(state: &mut GameState) -> &mut Card {
        let index = state.board.iter().copied().find(|&card| state.card(card).kind == Kind::Unit && !state.card(card).general);
        card(state, index.expect("a minion"))
    }
    fn wearer(state: &mut GameState) -> &mut Modifier {
        let index = state.board.iter().copied().find(|&card| state.card(card).modifiers.iter().any(|m| m.durability.is_some()));
        card(state, index.expect("someone with an artifact")).modifiers.iter_mut().find(|m| m.durability.is_some()).unwrap()
    }
    type Change = (&'static str, fn(&mut GameState));
    let changes: [Change; 24] = [
        ("health", |s| minion(s).damage += 1),
        ("exhausted", |s| minion(s).exhausted ^= true),
        ("moved", |s| minion(s).moves_made += 1),
        ("attacked", |s| minion(s).attacks_made += 1),
        ("place", |s| minion(s).at.y += 1),
        ("owner", |s| minion(s).owner = minion(s).owner.map(|owner| 1 - owner)),
        ("dispelled", |s| drop(minion(s).modifiers.pop())),
        ("durability", |s| Arc::make_mut(&mut wearer(s).spec).durability = Some(1)),
        ("active", |s| wearer(s).active ^= true),
        ("who came first", |s| s.board.swap(2, 3)),
        ("mana", |s| s.players[0].mana -= 1),
        ("mana cores", |s| s.players[0].max_mana -= 1),
        ("the spell", |s| s.players[0].spell_active ^= true),
        ("hand", |s| s.players[0].hand[0] = None),
        ("deck", |s| s.players[0].deck.truncate(1)),
        ("replaced", |s| s.players[0].replaces_made += 1),
        ("the dead", |s| s.fallen.push(vec![s.board[1]])),
        ("healed", |s| s.heals[0] += 1),
        ("cast", |s| s.spells_cast.push(s.board[0])),
        ("damage", |s| s.damage_this_turn.push(DamageRecord { ty: Default::default(), source: None, amount: 1, total: Some(1) })),
        ("put on the board", |s| s.put_on_board.push(Put { card: s.board[0], player: 0, ty: Default::default() })),
        ("a list that copies share", |s| drop(s.lists.insert(s.card(s.board[0]).modifiers[0].index, vec![Listed::Number(1)]))),
        ("who was played first", |s| {
            let last = *s.board.last().unwrap();
            card(s, s.board[0]).played_by = Some(9);
            card(s, last).played_by = Some(8);
        }),
        ("a minion played", |s| s.minions_played.push(By { card: s.board[0], player: 0 })),
    ];
    let engine = engine();
    let mut position = puzzle("AdvancedLyonarChallenge2");
    let bracers = engine.context.cards.values().find(|card| card.name == "SunstoneBracers").unwrap().id;
    position.players[0].artifacts = vec![WornSetup { id: bracers, durability: None, triggered: None }];
    position.players[0].deck = vec![bracers, bracers];
    let start = engine.create_position(&position, None).unwrap();
    let mut keys = Keys::default();
    let key = keys.of(&start);
    for (what, change) in changes {
        let mut state = start.clone();
        assert_eq!(keys.of(&state), key);
        change(&mut state);
        assert_ne!(keys.of(&state), key, "{what}");
    }
}
