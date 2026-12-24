//! Finds a way to win this turn, or proves that there is none. The same search as `packages/solver`, where the reasons are.

pub mod key;
mod solve;

pub use key::{Key, Keys};
pub use solve::{Limits, Plan, STYLES, Solution, Solver, Style, Verdict, solve};
