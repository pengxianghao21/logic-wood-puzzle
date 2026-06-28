// Core game kinds and progression primitives.
// Skeletons — concrete fields filled in #5 (meta/progression).

use serde::{Deserialize, Serialize};

/// Which game is active. Used by the Registry to look up the right GamePlugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameKind {
    Tiling,
    Memory,
    Sudoku,
    Sokoban,
}

/// Progression tier (skeleton for #5 — wood-coin/level system).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tier(pub u32);

/// Star rating for a completed level (skeleton for #5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stars(pub u8);
