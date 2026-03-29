// 持久化：存档和最佳成绩

use serde::{Deserialize, Serialize};
use std::time::Instant;

use crate::block::{Block, BlockType};
use crate::board::{Board, BoardPos};

use super::{GameMode, GamePhase, GameState, Language};

/// 存档数据结构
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

impl GameState {
    /// 获取持久化目录
    fn data_dir() -> Option<std::path::PathBuf> {
        dirs::data_dir().map(|d| d.join("logic-wood-puzzle"))
    }

    /// 检查是否有存档
    pub fn data_dir_has_save() -> bool {
        Self::data_dir()
            .map(|dir| dir.join("save.json").exists())
            .unwrap_or(false)
    }

    /// 加载最佳成绩
    pub(super) fn load_best_times() -> std::collections::HashMap<String, f64> {
        Self::data_dir()
            .and_then(|dir| {
                let path = dir.join("best_times.json");
                std::fs::read_to_string(path).ok()
            })
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// 保存最佳成绩
    pub(super) fn save_best_times(times: &std::collections::HashMap<String, f64>) {
        if let Some(dir) = Self::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("best_times.json");
            if let Ok(json) = serde_json::to_string_pretty(times) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    /// 保存游戏状态
    pub fn save_game(&self) {
        if let Some(dir) = Self::data_dir() {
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
                language: self.language.clone(),
            };
            let path = dir.join("save.json");
            if let Ok(json) = serde_json::to_string_pretty(&save) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    /// 加载游戏状态
    pub fn load_game(&mut self) -> bool {
        let save: SaveData = match Self::data_dir()
            .and_then(|dir| std::fs::read_to_string(dir.join("save.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
        {
            Some(s) => s,
            None => return false,
        };

        self.mode = save.mode;
        self.phase = GamePhase::Playing;
        self.board = Board::new(save.board_active_cols);
        self.language = save.language;
        self.elapsed_secs = save.elapsed_secs;
        // 恢复 start_time 使计时器从保存的时间继续
        self.start_time = Some(Instant::now() - std::time::Duration::from_secs_f64(save.elapsed_secs));

        // 恢复已放置的积木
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

        // 恢复托盘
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

        // 删除存档文件
        if let Some(dir) = Self::data_dir() {
            let _ = std::fs::remove_file(dir.join("save.json"));
        }

        true
    }
}
