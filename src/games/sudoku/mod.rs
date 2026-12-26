// Wood Sudoku game: 4×4 Starter, 6×6 Artisan, and 9×9 Classic wooden Sudoku.
//
// Exposes the `SudokuPlugin` descriptor alongside core trait implementations
// (`Game`, `HintProvider`, `DifficultyScorer`), bitmask MRV solver, curated
// 18-level unique-solution library, live state machine with pencil notes and
// lossless undo/redo, and zero-tofu bilingual i18n. Zero `crate::ui` imports.

#![allow(dead_code)]

pub mod board;
pub mod difficulty;
pub mod hint;
pub mod i18n;
pub mod input;
pub mod level;
pub mod solver;
pub mod state;

#[allow(unused_imports)]
pub use board::{mask_to_digits, SudokuGrid, SudokuSize};
#[allow(unused_imports)]
pub use difficulty::SudokuDifficultyScorer;
#[allow(unused_imports)]
pub use hint::{SudokuDirectionHint, SudokuExactMove, SudokuHintProvider};
#[allow(unused_imports)]
pub use i18n::{I18n as SudokuI18n, I18nKey as SudokuI18nKey};
#[allow(unused_imports)]
pub use input::{compute_sudoku_board_layout, pixel_to_cell, SudokuBoardLayout, SudokuCanvasState, SudokuInput};
#[allow(unused_imports)]
pub use level::{find, levels_for_size, library, library_count, SudokuLevel, LIBRARY_COUNT};
#[allow(unused_imports)]
pub use solver::{
    analyze_puzzle, count_solutions_capped, generate_unique_puzzle, has_unique_solution, solve, SolveMetrics,
};
#[allow(unused_imports)]
pub use state::{SudokuAction, SudokuPhase, SudokuState};

use crate::core::{GameKind, GamePlugin};

/// Plugin descriptor for Wood Sudoku, registered in the meta `Registry`.
#[derive(Debug)]
pub struct SudokuPlugin;

impl GamePlugin for SudokuPlugin {
    fn id(&self) -> GameKind {
        GameKind::Sudoku
    }

    fn display_name(&self) -> &'static str {
        "Wood Sudoku"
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
    fn sudoku_plugin_registered_in_registry() {
        let mut registry = Registry::new();
        registry.register(Box::new(SudokuPlugin));
        let plugin = registry.get(GameKind::Sudoku);
        assert!(plugin.is_some());
        let plugin = plugin.unwrap();
        assert_eq!(plugin.id(), GameKind::Sudoku);
        assert_eq!(plugin.display_name(), "Wood Sudoku");
        let levels = plugin.level_list();
        assert_eq!(levels.len(), 18);
        assert_eq!(levels[0], "sudoku_4x4_1");
        assert_eq!(levels[5], "sudoku_4x4_6");
        assert_eq!(levels[6], "sudoku_6x6_1");
        assert_eq!(levels[11], "sudoku_6x6_6");
        assert_eq!(levels[12], "sudoku_9x9_1");
        assert_eq!(levels[17], "sudoku_9x9_6");
    }

    #[test]
    fn all_four_plugins_coexist_in_registry() {
        let mut registry = Registry::new();
        registry.register(Box::new(crate::games::tiling::TilingPlugin));
        registry.register(Box::new(crate::games::memory::MemoryPlugin));
        registry.register(Box::new(crate::games::sokoban::SokobanPlugin));
        registry.register(Box::new(SudokuPlugin));
        assert_eq!(registry.all().count(), 4);
        assert!(registry.get(GameKind::Sudoku).is_some());
    }
}
