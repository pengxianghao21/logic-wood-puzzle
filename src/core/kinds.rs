// Core game kinds. Progression primitives (Tier/Stars) land with #5
// (meta/progression); re-adding them then is a one-line change.

/// Which game is active. Used by the Registry to look up the right GamePlugin.
///
/// Variants beyond `Tiling` are forward declarations for the Phase B games
/// (memory / sudoku / sokoban); they are constructed when their plugins land.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameKind {
    Tiling,
    Memory,
    Sudoku,
    Sokoban,
}
