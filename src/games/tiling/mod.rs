// Tiling game: block placement puzzle on a grid.
//
// Moved from the flat top-level layout (block.rs / board.rs / solver.rs /
// game/) into games/tiling/ so the module tree reflects the GamePlugin
// architecture. All tiling-specific logic — board, blocks, solver, state,
// drag input — lives here.

pub mod animation;
pub mod block;
pub mod blueprint_io;
pub mod board;
pub mod creative;
pub mod daily;
#[allow(dead_code)] // LOG-7: offline scoring API; consumed by tests now, level-gen in Phase B.
pub mod difficulty;
pub mod hint;
pub mod i18n;
pub mod input;
pub mod persistence;
pub mod solver;
pub mod stages;
pub mod state;

pub use animation::{DragState, HintHighlight, PlaceAnimation, SolutionAnimation, UndoAction};
pub use block::{Block, GrainDirection, NotchPos, TextureSig};
#[allow(unused_imports)] // Wave-2 UI public API
pub use blueprint_io::{
    discover_blueprints_in_dir, export_blueprint_to_dir, export_blueprint_to_path, import_blueprint_from_path,
    verify_blueprint_exact_solvability, BlueprintEditorState, BlueprintError, BlueprintVerifyStatus, CustomBlueprint,
    BLUEPRINT_SCHEMA_VERSION,
};
pub use board::{Board, BoardPos};
#[allow(unused_imports)] // Wave-2 UI public API
pub use creative::{CreativeCategory, CreativePattern};
#[allow(unused_imports)] // Wave-2 UI public API
pub use daily::{daily_puzzle_for_date, DailyPuzzle};
pub use hint::TilingHintProvider;
pub use i18n::{I18n, I18nKey};
pub use input::TilingInput;
pub use solver::Solver;
#[allow(unused_imports)] // Wave-2 UI public API
pub use stages::{
    all_stages, stage_by_index, stage_index_by_key, stages_in_chapter, StageChapter, TilingStage, STAGE_COUNT,
};
pub use state::{GameMode, GamePhase, LadderLevel, TilingState, TutorialStep};

// --- Layout constants (tiling-specific, shared with ui/draw.rs) ---

pub(crate) const CELL_SIZE: f32 = 45.0;
pub(crate) const GRID_LINE_WIDTH: f32 = 0.5;
pub(crate) const BOARD_OFFSET_X: f32 = 24.0;
pub(crate) const BOARD_OFFSET_Y: f32 = 14.0;
pub(crate) const TRAY_OFFSET_X: f32 = 36.0;
pub(crate) const TRAY_BLOCK_SPACING: f32 = 8.0;
pub(crate) const TRAY_CELL_SIZE: f32 = 22.0;
pub(crate) const INVALID_FLASH_FRAMES: u32 = 20;
pub(crate) const TRAY_COLUMNS: usize = 3;
pub(crate) const TRAY_COL_WIDTH: f32 = 120.0;

// --- Layout helpers ---

fn tray_block_height(block: &Block) -> f32 {
    let max_row = block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
    (max_row + 1.0) * TRAY_CELL_SIZE + GRID_LINE_WIDTH
}

pub(crate) fn compute_tray_layout(blocks: &[(usize, Block)], tray_start_x: f32) -> Vec<(usize, f32, f32)> {
    let mut positions = Vec::new();
    if blocks.is_empty() {
        return positions;
    }
    let blocks_per_col = blocks.len().div_ceil(TRAY_COLUMNS);
    for (i, (id, _block)) in blocks.iter().enumerate() {
        let col_idx = i / blocks_per_col;
        let row_idx = i % blocks_per_col;
        let x = tray_start_x + col_idx as f32 * TRAY_COL_WIDTH;
        let mut y = BOARD_OFFSET_Y + 22.0;
        for j in 0..row_idx {
            let prev_i = col_idx * blocks_per_col + j;
            if prev_i < blocks.len() {
                y += tray_block_height(&blocks[prev_i].1) + TRAY_BLOCK_SPACING;
            }
        }
        positions.push((*id, x, y));
    }
    positions
}

/// Snap pixel coordinates to the nearest grid cell.
#[cfg(test)]
pub(crate) fn snap_to_grid(px: f32, py: f32, cell_size: f32, rows: usize, active_cols: usize) -> BoardPos {
    let col = (px / cell_size).floor().max(0.0).min((active_cols as f32) - 1.0) as usize;
    let row = (py / cell_size).floor().max(0.0).min((rows as f32) - 1.0) as usize;
    BoardPos { row, col }
}

// --- Canvas interaction state ---

/// Tiling-specific canvas state (invalid-placement flash, hover tracking, smooth scroll-wheel accum).
#[derive(Debug, Default)]
pub struct TilingCanvasState {
    pub invalid_flash_remaining: u32,
    pub invalid_cells: Vec<(usize, usize)>,
    pub hover_pos: Option<(f32, f32)>,
    pub wheel_accum: f32,
}

// --- GamePlugin registration ---

use crate::core::{GameKind, GamePlugin};

/// Plugin descriptor for the tiling game, registered in the meta Registry.
#[derive(Debug)]
pub struct TilingPlugin;

impl GamePlugin for TilingPlugin {
    fn id(&self) -> GameKind {
        GameKind::Tiling
    }

    fn display_name(&self) -> &'static str {
        "Tiling Puzzle"
    }

    fn level_list(&self) -> Vec<String> {
        let mut levels = Vec::with_capacity(STAGE_COUNT + 3);
        levels.push("Full Board (6x11)".into());
        for stage in all_stages() {
            levels.push(format!(
                "Stage {:02}: {} (6x{})",
                stage.index + 1,
                stage.name_en,
                stage.active_cols
            ));
        }
        levels.push("Daily Puzzle".into());
        levels.push("Free Play".into());
        levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta::registry::Registry;

    #[test]
    fn test_tiling_plugin_registered_in_registry() {
        let mut registry = Registry::new();
        registry.register(Box::new(TilingPlugin));
        let plugin = registry.get(GameKind::Tiling);
        assert!(plugin.is_some());
        assert_eq!(plugin.unwrap().id(), GameKind::Tiling);
        assert_eq!(plugin.unwrap().display_name(), "Tiling Puzzle");
        assert_eq!(plugin.unwrap().level_list().len(), STAGE_COUNT + 3);
    }
}
