//! The puzzles that the solver is tried on. Most are the original's, some of which it broke by changing cards later. Those
//! have a changed version, with older cards or another number on the board, that can be won as it was meant to be.

use duelyst_kernel::Engine;
use duelyst_kernel::types::*;
use serde::Deserialize;
use serde_json::{Map, Value};

const CHANGED: &str = "Changed";

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Puzzle {
    pub name: String,
    pub position: PositionSetup,
    /// What is different about some cards, by number: fields to replace, or to leave out where null.
    #[serde(default)]
    pub cards: Map<String, Value>,
    /// Whether what happens at the end of the turn counts. Most of the original's challenges start over instead.
    #[serde(default)]
    pub ends_turn: bool,
    /// A line that wins. Nothing if none is known.
    #[serde(default)]
    pub solution: Vec<Command>,
}

/// From files like `packages/parity/puzzles.json`.
pub fn read_puzzles(files: &[&str]) -> Result<Vec<Puzzle>, String> {
    let mut all = Vec::new();
    for file in files {
        all.extend(serde_json::from_str::<Vec<Puzzle>>(file).map_err(|why| why.to_string())?);
    }
    Ok(all)
}

/// Each puzzle once: the changed version where there is one.
pub fn benchmark(all: &[Puzzle]) -> Vec<Puzzle> {
    let is_replaced = |puzzle: &Puzzle| all.iter().any(|other| other.name.strip_suffix(CHANGED) == Some(&puzzle.name));
    all.iter().filter(|puzzle| !is_replaced(puzzle)).cloned().collect()
}

/// With the rules of the original's challenges, and the puzzle's own cards.
pub fn challenge_engine(cards: &str, puzzle: &Puzzle) -> Result<Engine, String> {
    let mut engine = if puzzle.cards.is_empty() { Engine::from_json(cards) } else { Engine::from_json(&with_changes(cards, &puzzle.cards)?) }
        .map_err(|why| why.to_string())?;
    use_challenge_rules(&mut engine);
    Ok(engine)
}

pub fn use_challenge_rules(engine: &mut Engine) {
    engine.context.rules.friendly_fire = false; // the game itself never offers it
    engine.context.rules.decks_in_order = true;
}

fn with_changes(cards: &str, changes: &Map<String, Value>) -> Result<String, String> {
    let mut game: Value = serde_json::from_str(cards).map_err(|why| why.to_string())?;
    let all = game["cards"].as_array_mut().ok_or("no list of cards")?;
    for (id, change) in changes {
        let is_it = |card: &&mut Value| card["id"].as_u64() == id.parse().ok();
        let card = all.iter_mut().find(is_it).and_then(Value::as_object_mut).ok_or(format!("no card {id}"))?;
        for (field, value) in change.as_object().ok_or(format!("card {id}: no fields to change"))? {
            if value.is_null() {
                card.remove(field);
            } else {
                card.insert(field.clone(), value.clone());
            }
        }
    }
    Ok(game.to_string())
}
