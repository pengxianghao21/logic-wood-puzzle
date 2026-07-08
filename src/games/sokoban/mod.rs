// Sokoban game (推箱子): sequential push puzzle on a grid.
//
// Mirrors the games/tiling/ layout: plugin descriptor, state, input parsing,
// level data, i18n, persistence. The game logic (state machine, XSB parser,
// BFS par solver, deadlock check) is fully headless-testable; the iced canvas
// rendering + main-menu game-picker is the Phase B UI refactor the codebase
// defers for Memory/Sudoku too (see ui/mod.rs game-picker TODO).
//
// `dead_code`: the logic is complete and unit-tested, but the bin only
// registers SokobanPlugin — it does not call the game logic until the Phase B
// game-picker wires the iced canvas. Mirrors `#[allow(dead_code)]` on GameKind.

#![allow(dead_code)]

pub mod i18n;
pub mod input;
pub mod level;
pub mod persistence;
pub mod state;

pub use state::SokobanState;

use crate::core::{GameKind, GamePlugin};
use level::{library, Direction};

// --- Layout constants (shared with the future Phase B canvas renderer) ---

pub(crate) const SOKO_CELL_SIZE: f32 = 44.0;
pub(crate) const SOKO_BOARD_OFFSET_X: f32 = 40.0;
pub(crate) const SOKO_BOARD_OFFSET_Y: f32 = 24.0;

/// Canvas interaction state for Sokoban (hover cell for click-to-move).
#[derive(Debug, Default)]
pub struct SokobanCanvasState {
    pub hover_cell: Option<(usize, usize)>,
}

/// Messages emitted by Sokoban's `Game::handle_event`. The Phase B game-picker
/// will bridge these into the UI update loop; until then the trait is impl'd
/// and unit-tested in isolation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SokobanMessage {
    Move(Direction),
    Undo,
    Redo,
    Reset,
    /// Click on a cell translated to a move direction (adjacent cells only).
    ClickMove(Direction),
}

/// Plugin descriptor for the Sokoban game, registered in the meta Registry.
#[derive(Debug)]
pub struct SokobanPlugin;

impl GamePlugin for SokobanPlugin {
    fn id(&self) -> GameKind {
        GameKind::Sokoban
    }

    fn display_name(&self) -> &'static str {
        "推箱仓库 / Sokoban"
    }

    fn level_list(&self) -> Vec<String> {
        library().into_iter().map(|l| l.key).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta::registry::Registry;

    #[test]
    fn plugin_registered_in_registry() {
        let mut registry = Registry::new();
        registry.register(Box::new(SokobanPlugin));
        let plugin = registry.get(GameKind::Sokoban);
        assert!(plugin.is_some());
        let plugin = plugin.unwrap();
        assert_eq!(plugin.id(), GameKind::Sokoban);
        assert_eq!(plugin.display_name(), "推箱仓库 / Sokoban");
        let levels = plugin.level_list();
        assert_eq!(levels.len(), 12, "MVP ships 12 levels");
        assert!(levels.iter().any(|k| k == "sokoban_intro_1"));
        assert!(levels.iter().any(|k| k == "sokoban_beginner_6"));
    }

    #[test]
    fn level_list_keys_match_library() {
        let plugin_levels = SokobanPlugin.level_list();
        let lib_levels: Vec<String> = library().into_iter().map(|l| l.key).collect();
        assert_eq!(plugin_levels, lib_levels);
    }
}
