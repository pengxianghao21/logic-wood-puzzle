// Persistence: save/load game state.
//
// save_game/load_game need both TilingState (board, tray, mode) and
// MetaState (language). best_times persistence moved to MetaState.

use serde::{Deserialize, Serialize};
use std::time::Instant;

use super::block::{Block, BlockType};
use super::board::{Board, BoardPos};
use super::state::{GameMode, GamePhase, TilingState};
use crate::core::Language;
use crate::meta::MetaState;

#[derive(Serialize, Deserialize)]
struct SaveData {
    mode: GameMode,
    board_active_cols: usize,
    placed: Vec<SavedPlacement>,
    tray: Vec<SavedTrayBlock>,
    elapsed_secs: f64,
    language: Language,
}

#[derive(Serialize, Deserialize)]
struct SavedPlacement {
    block_id: usize,
    block_type: BlockType,
    rotation: u8,
    flipped: bool,
    origin_row: usize,
    origin_col: usize,
}

#[derive(Serialize, Deserialize)]
struct SavedTrayBlock {
    block_id: usize,
    block_type: BlockType,
    rotation: u8,
    flipped: bool,
}

impl TilingState {
    pub fn save_game(&self, meta: &MetaState) {
        if let Some(dir) = MetaState::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let save = SaveData {
                mode: self.mode,
                board_active_cols: self.board.active_cols,
                placed: self
                    .board
                    .placed_blocks
                    .iter()
                    .map(|pb| SavedPlacement {
                        block_id: pb.block_id,
                        block_type: pb.block.block_type,
                        rotation: pb.block.rotation,
                        flipped: pb.block.flipped,
                        origin_row: pb.origin.row,
                        origin_col: pb.origin.col,
                    })
                    .collect(),
                tray: self
                    .tray_blocks
                    .iter()
                    .map(|(id, b)| SavedTrayBlock {
                        block_id: *id,
                        block_type: b.block_type,
                        rotation: b.rotation,
                        flipped: b.flipped,
                    })
                    .collect(),
                elapsed_secs: self.elapsed_secs,
                language: meta.language.clone(),
            };
            let path = dir.join("save.json");
            if let Ok(json) = serde_json::to_string_pretty(&save) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    pub fn load_game(&mut self, meta: &mut MetaState) -> bool {
        let save: SaveData = match MetaState::data_dir()
            .and_then(|dir| std::fs::read_to_string(dir.join("save.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
        {
            Some(s) => s,
            None => return false,
        };

        self.mode = save.mode;
        self.phase = GamePhase::Playing;
        self.board = Board::new(save.board_active_cols);
        meta.language = save.language;
        self.elapsed_secs = save.elapsed_secs;
        self.start_time = Some(Instant::now() - std::time::Duration::from_secs_f64(save.elapsed_secs));

        for sp in &save.placed {
            let mut block = Block::new(sp.block_type);
            block.rotation = sp.rotation;
            block.flipped = sp.flipped;
            block.apply_transform();
            let origin = BoardPos {
                row: sp.origin_row,
                col: sp.origin_col,
            };
            self.board.try_place(sp.block_id, &block, origin);
        }

        self.tray_blocks = save
            .tray
            .iter()
            .map(|st| {
                let mut block = Block::new(st.block_type);
                block.rotation = st.rotation;
                block.flipped = st.flipped;
                block.apply_transform();
                (st.block_id, block)
            })
            .collect();

        self.undo_stack.clear();
        self.redo_stack.clear();
        self.dragging = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.solution_anim = None;
        self.status_message = None;

        if let Some(dir) = MetaState::data_dir() {
            let _ = std::fs::remove_file(dir.join("save.json"));
        }

        true
    }
}
