// Sokoban game: sequential wooden-box push puzzle on a grid.
//
// Mirrors the `games/tiling/` layout: plugin descriptor, state, input parsing,
// level data, i18n, and persistence. Wired into the collection game-picker and
// iced canvas renderer in `src/ui/`; game logic (state machine, XSB parser,
// BFS par solver, corner-deadlock check) remains fully headless-testable.
//
// `dead_code`: some forward-declared difficulty tiers and persistence helpers
// are exercised by unit tests ahead of future level packs.

#![allow(dead_code)]

pub mod difficulty;
pub mod hint;
pub mod i18n;
pub mod input;
pub mod level;
pub mod pack;
pub mod persistence;
pub mod state;

#[allow(unused_imports)]
pub use difficulty::SokobanDifficultyScorer;
pub use hint::SokobanHintProvider;
#[allow(unused_imports)]
pub use pack::{LevelPack, PackError};
pub use state::SokobanState;

use crate::core::{GameKind, GamePlugin};
use level::{library, Direction};

// --- Layout constants (shared with the iced canvas renderer in `src/ui/draw.rs`) ---

pub(crate) const SOKO_CELL_SIZE: f32 = 44.0;
pub(crate) const SOKO_BOARD_OFFSET_X: f32 = 40.0;
pub(crate) const SOKO_BOARD_OFFSET_Y: f32 = 24.0;

/// Canvas interaction state for Sokoban (hover cell for click-to-move).
#[derive(Debug, Default)]
pub struct SokobanCanvasState {
    pub hover_cell: Option<(usize, usize)>,
}

/// Messages emitted by Sokoban's `Game::handle_event` and bridged into the UI
/// update loop in `src/ui/mod.rs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SokobanMessage {
    Move(Direction),
    Undo,
    Redo,
    Reset,
    /// Click on an orthogonally adjacent cell (walk or push).
    ClickMove(Direction),
    /// Click on a clear straight-line corridor cell (`steps >= 2`, P2).
    ClickLineMove(Direction, usize),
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
        assert_eq!(levels.len(), 54, "v0.4 ships 54 chaptered levels");
        assert!(levels.iter().any(|k| k == "sokoban_intro_1"));
        assert!(levels.iter().any(|k| k == "sokoban_intro_12"));
        assert!(levels.iter().any(|k| k == "sokoban_beginner_6"));
        assert!(levels.iter().any(|k| k == "sokoban_beginner_14"));
        assert!(levels.iter().any(|k| k == "sokoban_intermediate_1"));
        assert!(levels.iter().any(|k| k == "sokoban_intermediate_14"));
        assert!(levels.iter().any(|k| k == "sokoban_advanced_1"));
        assert!(levels.iter().any(|k| k == "sokoban_advanced_14"));
    }

    #[test]
    fn level_list_keys_match_library() {
        let plugin_levels = SokobanPlugin.level_list();
        let lib_levels: Vec<String> = library().into_iter().map(|l| l.key).collect();
        assert_eq!(plugin_levels, lib_levels);
    }
}
