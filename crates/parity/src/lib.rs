//! Replays the recorded games of `packages/parity/recorded` on the Rust engine. A recording is a script and a short
//! hash of everything a comparison looks at, described in `packages/parity/src/recording.ts`.

pub mod view;

use duelyst_kernel::Engine;
use duelyst_kernel::queries::{Context, fallen_minions};
use duelyst_kernel::types::*;
use sha2::{Digest, Sha256};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub decks: Option<[Vec<u32>; 2]>,
    pub seed: u32,
    pub starting_mana: Option<i32>,
    pub position: Option<PositionSetup>,
    pub commands: Vec<Command>,
    /// Rules that the original doesn't have. See `packages/parity/src/record-rust.ts`.
    pub rules: Option<Ruleset>,
    /// The commands before which the next turn is made an extra one, by their place in the list.
    #[serde(default)]
    pub extra_turns: Vec<usize>,
    /// Of random draws, only the values are in the hashes: the reference alone doesn't say what all of them were for.
    #[serde(default)]
    pub only_values: bool,
    #[serde(default)]
    pub hashes: String,
    /// Commands that can't be played after so many others, and why.
    #[serde(default)]
    pub refused: Vec<(usize, Command, String)>,
}
/// A game that can't be set up, and why.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct BadSetup {
    pub decks: Option<[Vec<u32>; 2]>,
    pub position: Option<PositionSetup>,
    pub why: String,
}

/// Characters for each hash.
const SIZE: usize = 4;

pub fn hash_of(seen: &str) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let hash = Sha256::digest(seen);
    let bits = u32::from_be_bytes([0, hash[0], hash[1], hash[2]]);
    [18, 12, 6, 0].map(|shift| DIGITS[(bits >> shift & 63) as usize] as char).iter().collect()
}

struct Watching<'a> {
    ctx: &'a Context,
    only_values: bool,
    draws: Vec<String>,
    steps: Vec<String>,
}
impl Watching<'_> {
    fn take_draws(&mut self) -> String {
        view::list(std::mem::take(&mut self.draws))
    }
    fn take_steps(&mut self) -> String {
        view::list(std::mem::take(&mut self.steps))
    }
}
impl Observer for Watching<'_> {
    fn on_action(&mut self, event: &GameEvent, state: &GameState) {
        self.steps.push(format!("{{event:{},view:{}}}", view::event(event), comparable(self.ctx, state)));
    }
    fn on_draw(&mut self, draw: RandomDraw) {
        self.draws.push(if self.only_values { view::value_drawn(draw) } else { view::draw(draw) });
    }
}

fn comparable(ctx: &Context, state: &GameState) -> String {
    view::state(ctx, state, state.status == Status::Over)
}
fn moves(engine: &Engine, state: &GameState) -> String {
    if state.status != Status::Active {
        return "[]".into();
    }
    let mut moves: Vec<String> = engine.legal_commands(state).iter().map(view::command).collect();
    moves.sort_unstable();
    view::list(moves.into_iter().map(|command| format!("\"{}\"", command.replace('"', "\\\""))))
}

/// Plays a script, for as long as `keep` accepts what is seen at each point.
pub fn play(engine: &mut Engine, script: &Recording, mut keep: impl FnMut(String) -> bool) -> Result<(), String> {
    let usual = engine.context.rules.clone();
    if let Some(rules) = &script.rules {
        engine.context.rules = rules.clone();
    }
    if let Some(mana) = script.starting_mana {
        engine.context.rules.starting_mana = mana;
    }
    let result = play_on(engine, script, &mut keep);
    engine.context.rules = usual;
    result
}
fn play_on(engine: &Engine, script: &Recording, keep: &mut dyn FnMut(String) -> bool) -> Result<(), String> {
    let ctx = &engine.context;
    let mut watching = Watching { ctx, only_values: script.only_values, draws: Vec::new(), steps: Vec::new() };
    let mut state = if let Some(position) = &script.position {
        engine.create_position(&PositionSetup { seed: script.seed, ..position.clone() }, Some(&mut watching))?
    } else {
        engine.create_game(script.decks.as_ref().ok_or("no decks")?, script.seed, Some(&mut watching))?
    };
    if !keep(view::list([watching.take_draws(), view::state(ctx, &state, false)])) {
        return Ok(());
    }
    for (played, command) in script.commands.iter().enumerate() {
        for (_, refused, why) in script.refused.iter().filter(|(after, ..)| *after == played) {
            if engine.why_illegal(&state, refused) != Some(why.as_str()) {
                return Err(format!("{refused:?} should be refused: {why}"));
            }
        }
        if script.extra_turns.contains(&played) {
            state.extra_turn = Some(true);
        }
        let before = moves(engine, &state);
        watching.steps.clear();
        let result = engine.step(&state, command, Some(&mut watching));
        state = match result {
            Ok((state, _)) => state,
            Err(why) => {
                keep(view::list([view::text("refused"), view::text(why)]));
                return Ok(());
            }
        };
        let fallen_of = |player| fallen_minions(ctx, &state, player, None).into_iter().map(|card| state.card(card).id.to_string());
        let fallen = if state.status == Status::Active { view::list([0, 1].map(|player| view::list(fallen_of(player)))) } else { "[]".into() };
        if !keep(view::list([before, watching.take_steps(), watching.take_draws(), comparable(ctx, &state), fallen])) {
            return Ok(());
        }
    }
    keep(view::list([moves(engine, &state)]));
    Ok(())
}

/// A recorded game that goes another way after so many commands, counting the one that does.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Difference {
    pub command: usize,
    pub game: String,
    pub why: String,
}

fn first_difference(engine: &mut Engine, name: &str, game: &Recording) -> Option<Difference> {
    let mut at = 0;
    let mut same = true;
    let played = catch_unwind(AssertUnwindSafe(|| {
        play(engine, game, |seen| {
            same = game.hashes.get(at * SIZE..(at + 1) * SIZE) == Some(&hash_of(&seen));
            at += usize::from(same);
            same
        })
    }));
    let why = match played {
        Ok(Ok(())) if same && at * SIZE == game.hashes.len() => return None,
        Ok(Ok(())) => "it goes another way".into(),
        Ok(Err(why)) => why,
        Err(_) => "it crashes".into(),
    };
    Some(Difference { command: at, game: name.into(), why })
}

/// Plays every game on all cores. Gives those that differ, the shortest first.
pub fn replay(engine: impl Fn() -> Engine + Sync, games: &[(String, Recording)]) -> Vec<Difference> {
    let next = AtomicUsize::new(0);
    let found = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..thread::available_parallelism().map_or(1, usize::from) {
            scope.spawn(|| {
                let mut playing = engine();
                while let Some((name, game)) = games.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let difference = first_difference(&mut playing, name, game);
                    if difference.as_ref().is_some_and(|difference| difference.why.contains("crashes")) {
                        playing = engine(); // its rules may be those of that game
                    }
                    found.lock().expect("no crash while holding it").extend(difference);
                }
            });
        }
    });
    let mut found = found.into_inner().expect("no crash while holding it");
    found.sort_unstable();
    found
}
