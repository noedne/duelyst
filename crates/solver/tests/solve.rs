mod common;

use common::*;
use duelyst_kernel::Engine;
use duelyst_kernel::types::*;
use duelyst_solver::{Limits, Puzzle, STYLES, Solver, Verdict, solve};
use std::sync::atomic::{AtomicUsize, Ordering};

fn verdict(wins: bool) -> Verdict {
    if wins { Verdict::Win } else { Verdict::None }
}

/// Whether there is a win whatever is drawn, by trying everything in every order. It looks at each position by itself.
/// None if that is too much.
fn try_everything(engine: &Engine, state: &GameState, left: &mut u32) -> Option<bool> {
    if state.status == Status::Over {
        return Some(state.players[0].winner);
    }
    for command in engine.legal_commands(state) {
        if matches!(command, Command::EndTurn | Command::CancelFollowup) {
            continue;
        }
        let all = results(engine, state, &command, *left as usize)?;
        *left = left.checked_sub(all.len() as u32)?;
        let mut sure = true;
        for after in &all {
            if !try_everything(engine, after, left)? {
                sure = false;
                break;
            }
        }
        if sure {
            return Some(true);
        }
    }
    Some(false)
}

/// A general and little else on each side, close together, with cards of every kind.
fn small_position(engine: &Engine, seed: u32) -> PositionSetup {
    let mut dice = Dice(seed);
    let mut cards: Vec<&Definition> = engine.context.cards.values().filter(|card| !card.general && card.kind != Kind::Tile).collect();
    cards.sort_by_key(|card| card.id);
    let minions: Vec<&Definition> = cards.iter().copied().filter(|card| card.kind == Kind::Unit && card.hp > 0).collect();
    let mut tiles: Vec<Position> = (3..7).flat_map(|x| (1..4).map(move |y| at(x, y))).filter(|&tile| tile != at(3, 2) && tile != at(5, 2)).collect();
    let mut place = |dice: &mut Dice, player| {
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
    };
    let board = vec![place(&mut dice, 1), place(&mut dice, 2)];
    let mut player = |general, tile, health, hand| PlayerSetup {
        general,
        at: tile,
        health: Some(health),
        max_health: None,
        mana: 4,
        hand,
        deck: vec![dice.pick(&cards).id],
        artifacts: Vec::new(),
        spell_ready: false,
        spell_cost: None,
        mechaz0r_parts: 0,
    };
    let mine = player(101, at(3, 2), 20, Vec::new());
    let theirs = player(1, at(5, 2), 2, Vec::new());
    let mut position = PositionSetup { players: [mine, theirs], board, seed: 0 };
    position.players[0].hand = vec![dice.pick(&cards).id, dice.pick(&cards).id];
    if !seed.is_multiple_of(4) {
        // Few of the others without a win can be tried to the end.
        position.players[0].hand.pop();
        position.board.remove(0);
    }
    position.players[1].health = Some(2 + dice.below(12) as i32);
    position
}

#[test]
fn finds_a_win_exactly_when_trying_everything_does() {
    finds_what_trying_everything_does(&engine());
}
#[test]
fn finds_a_win_exactly_when_trying_everything_does_with_decks_in_order() {
    finds_what_trying_everything_does(&challenge_engine());
}
fn finds_what_trying_everything_does(engine: &Engine) {
    let (won, not) = (AtomicUsize::new(0), AtomicUsize::new(0));
    on_all_cores(&(1..=500).collect::<Vec<u32>>(), |&seed| {
        let start = engine.create_position(&small_position(engine, seed), None).unwrap();
        let Some(expected) = try_everything(engine, &start, &mut 4000) else { return };
        for style in STYLES {
            let found = solve(engine, &start, Limits { style, outcomes: 4000, ..Default::default() });
            assert_eq!(found.result, verdict(expected), "seed {seed}");
            if let Some(plan) = found.plan {
                assert!(wins(engine, &start, &plan), "seed {seed}");
            }
        }
        if expected { &won } else { &not }.fetch_add(1, Ordering::Relaxed);
    });
    println!("{won:?} with a win, {not:?} without");
    assert!(won.into_inner() > 40 && not.into_inner() > 200);
}

#[test]
fn never_claims_that_a_puzzle_has_no_win() {
    // Nor does any position on the way to one that is known. With a draw still to come, that one isn't certain.
    let engine = challenge_engine();
    let won = AtomicUsize::new(0);
    let on_the_way = |Puzzle { name, position, solution, .. }: Puzzle| {
        let mut state = engine.create_position(&PositionSetup { seed: 1, ..position }, None).unwrap();
        let mut found = Vec::new();
        for (i, command) in solution.iter().enumerate() {
            found.extend(STYLES.map(|style| (format!("{name} after {i} commands"), state.clone(), style)));
            if results(&engine, &state, command, 1).is_none() {
                found.clear();
            }
            state = engine.step(&state, command, None).unwrap().0;
        }
        assert!(state.players[0].winner, "{name}");
        found
    };
    on_all_cores(&puzzles().into_iter().flat_map(on_the_way).collect::<Vec<_>>(), |(name, state, style)| {
        let found = solve(&engine, state, Limits { style: *style, commands: 3000, ..Default::default() });
        assert_ne!(found.result, Verdict::None, "{name}, {style:?}");
        if let Some(plan) = found.plan {
            assert!(wins(&engine, state, &plan), "{name}, {style:?}");
            won.fetch_add(1, Ordering::Relaxed);
        }
    });
    println!("{won:?} won");
    assert!(won.into_inner() > 300);
}

#[test]
fn a_win_that_needs_spells_in_a_certain_order_is_not_ruled_out_by_the_other_order() {
    // Your general is walled in, so Mist Walking has to make room for Alcuin Loremaster, who returns the last spell cast.
    // That has to be Greater Fortitude, for your archer. Cast the other way round, everything is in the same place, but there is no win.
    let engine = engine();
    let id = |name: &str| engine.context.cards.values().find(|card| card.name == name).unwrap().id;
    let around = [(0, 1), (1, 0), (1, 1), (0, 2), (1, 2), (2, 1), (2, 2), (3, 1), (4, 0), (4, 1), (7, 4), (8, 3), (7, 3)];
    let place = |name, player, (x, y)| PlacedCard {
        id: id(name),
        player: Some(player),
        at: at(x, y),
        health: None,
        buffs: None,
        provoke: None,
        rooted: None,
        frenzy: None,
        dying_wish: None,
        spent: None,
        exhausted: None,
    };
    let mut position = small_position(&engine, 1);
    let [mine, theirs] = &mut position.players;
    (mine.at, mine.mana, mine.hand) = (at(0, 0), 6, vec![id("GreaterFortitude"), id("MistWalking"), id("AlcuinLoremaster")]);
    (theirs.at, theirs.health) = (at(8, 0), Some(6));
    position.board = around.into_iter().map(|tile| place("Terradon", 2, tile)).chain([place("Widowmaker", 1, (8, 4))]).collect();
    let start = engine.create_position(&position, None).unwrap();
    for style in STYLES {
        let found = solve(&engine, &start, Limits { style, ..Default::default() });
        assert!(wins(&engine, &start, &found.plan.expect("a win")));
    }
}

#[test]
fn forgetting_does_not_change_an_answer() {
    let engine = engine();
    on_all_cores(&answered(), |Answered { name, wins, position }| {
        let start = engine.create_position(position, None).unwrap();
        for room in [30, usize::MAX] {
            let found = solve(&engine, &start, Limits { room, commands: 200_000, ..Default::default() });
            assert_eq!(found.result, verdict(*wins), "{name}, with room for {room}");
        }
    });
}

#[test]
fn there_is_a_win_exactly_when_some_first_command_leads_to_one() {
    let engine = engine();
    let begun = AtomicUsize::new(0);
    let some: Vec<Answered> = answered().into_iter().step_by(4).collect();
    on_all_cores(&some, |Answered { name, wins: is_won, position }| {
        let start = engine.create_position(position, None).unwrap();
        let mut solver = Solver::new(&engine, 0, Limits { commands: 500, ..Default::default() });
        let each = solver.solve_each(&start);
        for (command, solution) in &each {
            // What it learnt from the others must not matter.
            let alone = Solver::new(&engine, 0, Limits { commands: 500, ..Default::default() }).solve_after(&start, command);
            assert!([alone.result, solution.result].contains(&Verdict::Unknown) || alone.result == solution.result, "{name}, {command:?}");
            if let Some(plan) = &solution.plan {
                assert!(wins(&engine, &start, plan), "{name}, {command:?}: the plan doesn't win");
                begun.fetch_add(1, Ordering::Relaxed);
            }
        }
        // Without a win, none leads to one. With one, not all of them can be proven to fail.
        let wrong = if *is_won { Verdict::None } else { Verdict::Win };
        assert!(if *is_won { each.iter().any(|(_, s)| s.result != wrong) } else { each.iter().all(|(_, s)| s.result != wrong) }, "{name}");
        solver.limits.commands = 200_000;
        assert_eq!(solver.solve(&start).result, verdict(*is_won), "{name}, asked last");
    });
    assert!(begun.into_inner() > 50);
}

#[test]
fn a_win_must_work_whatever_is_drawn() {
    // The Ironcliffe Guardian holds your general back. Twin Strike hits two enemy minions at random.
    let engine = engine();
    let twin_strike = engine.context.cards.values().find(|card| card.name == "TwinStrike").unwrap().id;
    let start = |minions: usize| {
        let mut position = small_position(&engine, 1);
        let [mine, theirs] = &mut position.players;
        (mine.mana, mine.hand) = (3, vec![twin_strike]);
        (theirs.at, theirs.health) = (at(4, 2), Some(2));
        let place = |id, tile, health| PlacedCard {
            id,
            player: Some(2),
            at: tile,
            health,
            buffs: None,
            provoke: None,
            rooted: None,
            frenzy: None,
            dying_wish: None,
            spent: None,
            exhausted: None,
        };
        position.board = vec![place(17, at(3, 1), Some(2)), place(14, at(8, 0), None), place(14, at(8, 4), None)];
        position.board.truncate(minions);
        engine.create_position(&position, None).unwrap()
    };
    assert_eq!(solve(&engine, &start(3), Limits::default()).result, Verdict::None); // one of the three is spared
    assert!(wins(&engine, &start(2), &solve(&engine, &start(2), Limits::default()).plan.expect("a win")));
    // Too many results to look at is not a proof, whatever is asked later.
    let mut solver = Solver::new(&engine, 0, Limits { outcomes: 1, ..Default::default() });
    for _ in 0..3 {
        assert_eq!(solver.solve(&start(3)).result, Verdict::Unknown);
    }
}

#[test]
fn runs_out_of_time_rather_than_guess() {
    let engine = engine();
    let start = engine.create_position(&puzzle("AdvancedLyonarChallenge2"), None).unwrap();
    let found = solve(&engine, &start, Limits { commands: 500, ..Default::default() });
    assert!(found.result == Verdict::Unknown && found.plan.is_none() && found.steps == 500);
}
