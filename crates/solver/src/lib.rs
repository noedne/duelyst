//! Finds a way to win this turn, or proves that there is none. A win must work whatever is drawn at random.
//!
//! ```ignore
//! let start = engine.create_position(&puzzle, None)?;
//! let found = solve(&engine, &start, Limits::default());
//! let first_commands = Solver::new(&engine, start.current, Limits::default()).solve_each(&start);
//! ```

mod check;
pub mod key;
mod novel;
mod practise;
mod puzzle;
mod solve;

pub use key::{Key, Keys};
pub use novel::{Novel, explore};
pub use practise::{Practice, practise, wait_for};
pub use puzzle::{Puzzle, benchmark, challenge_engine, read_puzzles, use_challenge_rules};
pub use solve::{Limits, Plan, STYLES, Solution, Solver, Style, Verdict, solve};
