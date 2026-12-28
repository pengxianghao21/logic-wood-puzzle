// Games module: each game variant lives in its own sub-module.
// Phase B games land here as their plugins ship.

pub mod memory;
pub mod sokoban;
pub mod sudoku;
pub mod tiling;

// LOG-32: cross-game victory-condition integration tests (solvable /
// non-trivial / win-trigger). Compiled only under `cargo test`.
#[cfg(test)]
mod victory_integration_tests;

// Deterministic Monkey stability fuzzing + 4-game release performance budgets.
#[cfg(test)]
mod stability_and_perf_tests;
