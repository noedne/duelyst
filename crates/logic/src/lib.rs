//! Looks for a win this turn with logic: the rules as constraints, and a solver that finds a line which keeps to them all,
//! or proves that there is none. See `rules.rs`.

pub mod answers;
pub mod cards;
pub mod check;
pub mod compare;
pub mod coverage;
pub mod cpsat;
pub mod lines;
pub mod model;
pub mod phases;
pub mod play;
pub mod position;
pub mod random;
pub mod rules;
