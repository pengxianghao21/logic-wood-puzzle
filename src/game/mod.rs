// Game module: 游戏模式管理、状态机

mod animation;
mod creative;
mod i18n;
mod persistence;
mod state;

pub use animation::{DragState, HintHighlight, PlaceAnimation, SolutionAnimation, UndoAction, WinAnimation};
pub use creative::CreativePattern;
pub use i18n::{I18n, I18nKey};

use crate::block::Block;
use crate::board::Board;
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// 游戏模式
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum GameMode {
    FullBoard,
    Ladder(LadderLevel),
    FreePlay,
}

/// 阶梯闯关级别
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LadderLevel {
    Level1, // 6×4 = 24 cells
    Level2, // 6×6 = 36 cells
    Level3, // 6×9 = 54 cells
    Level4, // 6×10 = 60 cells
    Level5, // 6×11 = 66 cells (full)
}

/// 游戏阶段
#[derive(Clone, Debug, PartialEq)]
pub enum GamePhase {
    ModeSelection,
    Tutorial(TutorialStep),
    Playing,
    Won,
}

/// 教程步骤
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TutorialStep {
    Welcome,     // 步骤1：欢迎 + 拖拽说明
    Rotate,      // 步骤2：旋转说明
    Remove,      // 步骤3：右键移除说明
    Hint,        // 步骤4：提示功能说明
    Ready,       // 步骤5：开始游戏
}

/// 语言
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Language {
    Chinese,
    English,
}

/// 游戏状态
#[derive(Clone, Debug)]
pub struct GameState {
    pub phase: GamePhase,
    pub mode: GameMode,
    pub board: Board,
    pub tray_blocks: Vec<(usize, Block)>,
    pub dragging: Option<DragState>,
    pub selected_block: Option<usize>,
    /// 提示高亮
    pub hint_highlight: Option<HintHighlight>,
    /// 分层提示级别（0=无, 1=区域, 2=类型, 3=位置）
    pub hint_level: u8,
    /// 求解动画
    pub solution_anim: Option<SolutionAnimation>,
    /// 状态消息（如"无解"提示）
    pub status_message: Option<String>,
    /// 撤销栈
    pub undo_stack: Vec<UndoAction>,
    /// 重做栈
    pub redo_stack: Vec<UndoAction>,
    /// 计时器开始时间
    pub start_time: Option<Instant>,
    /// 已用时间（秒）
    pub elapsed_secs: f64,
    /// 各模式最佳成绩（秒）
    pub best_times: std::collections::HashMap<String, f64>,
    /// 语言
    pub language: Language,
    /// CJK 字体是否可用
    pub cjk_available: bool,
    /// 音效开关
    pub sound_enabled: bool,
    /// 本局使用提示次数
    pub hint_count: u32,
    /// 本局放置尝试次数（含失败）
    pub attempt_count: u32,
    /// 是否显示快捷键帮助
    pub show_help: bool,
    /// 创意模式当前图案
    pub creative_pattern: Option<CreativePattern>,
    /// 放置成功微弹动画
    pub place_anim: Option<PlaceAnimation>,
    /// 胜利粒子动画
    pub win_anim: Option<WinAnimation>,
    /// 上次休息提醒时的已用秒数（None=从未提醒）
    pub break_reminder_at: Option<f64>,
    /// 是否正在显示休息提醒
    pub show_break_reminder: bool,
}

impl GameState {
    /// 创建新游戏状态（模式选择阶段）
    pub fn new() -> Self {
        let best_times = Self::load_best_times();
        GameState {
            phase: GamePhase::ModeSelection,
            mode: GameMode::FullBoard,
            board: Board::new(12),
            tray_blocks: Vec::new(),
            dragging: None,
            selected_block: None,
            hint_highlight: None,
            hint_level: 0,
            solution_anim: None,
            status_message: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            start_time: None,
            elapsed_secs: 0.0,
            best_times,
            language: Language::Chinese,
            cjk_available: false,
            sound_enabled: true,
            hint_count: 0,
            attempt_count: 0,
            show_help: false,
            creative_pattern: None,
            place_anim: None,
            win_anim: None,
            break_reminder_at: None,
            show_break_reminder: false,
        }
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::BoardPos;
    use proptest::prelude::*;

    fn arb_game_mode() -> impl Strategy<Value = GameMode> {
        prop_oneof![
            Just(GameMode::FullBoard),
            Just(GameMode::Ladder(LadderLevel::Level1)),
            Just(GameMode::Ladder(LadderLevel::Level2)),
            Just(GameMode::Ladder(LadderLevel::Level3)),
            Just(GameMode::Ladder(LadderLevel::Level4)),
            Just(GameMode::Ladder(LadderLevel::Level5)),
            Just(GameMode::FreePlay),
        ]
    }

    // Property 8: Block Area Conservation
    // 每种游戏配置的积木总面积等于活跃底盘面积
    // **Validates: Requirements 7.5**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_block_area_conservation(mode in arb_game_mode()) {
            let mut state = GameState::new();
            state.start_game(mode);

            let board_area = state.active_area();
            let block_area = state.tray_total_area();

            prop_assert_eq!(block_area, board_area,
                "Block total area ({}) must equal active board area ({})",
                block_area, board_area);
        }
    }

    // === Unit Tests ===
    // **Validates: Requirements 7.2, 7.3, 7.4, 9.1**

    #[test]
    fn test_fullboard_mode() {
        let mut state = GameState::new();
        state.start_game(GameMode::FullBoard);
        assert_eq!(state.phase, GamePhase::Playing);
        assert_eq!(state.board.rows, 6);
        assert_eq!(state.board.active_cols, 11);
        assert_eq!(state.tray_blocks.len(), 19);
    }

    #[test]
    fn test_ladder_level1() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level1));
        assert_eq!(state.board.active_cols, 4);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 4);
    }

    #[test]
    fn test_ladder_level2() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level2));
        assert_eq!(state.board.active_cols, 6);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 6);
    }

    #[test]
    fn test_ladder_level3() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level3));
        assert_eq!(state.board.active_cols, 9);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 9);
    }

    #[test]
    fn test_ladder_level4() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level4));
        assert_eq!(state.board.active_cols, 10);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 10);
    }

    #[test]
    fn test_ladder_level5() {
        let mut state = GameState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level5));
        assert_eq!(state.board.active_cols, 11);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 11);
    }

    #[test]
    fn test_reset_clears_board_restores_tray() {
        let mut state = GameState::new();
        state.start_game(GameMode::FullBoard);
        let tray_count = state.tray_blocks.len();

        // Place a block
        let (id, block) = state.tray_blocks[0].clone();
        let origin = BoardPos { row: 0, col: 0 };
        if state.board.is_valid_placement(&block, origin) {
            state.board.try_place(id, &block, origin);
            state.tray_blocks.remove(0);
        }

        // Reset
        state.reset();
        assert_eq!(state.tray_blocks.len(), tray_count);
        assert!(!state.board.is_full());
        assert_eq!(state.phase, GamePhase::Playing);
    }

    // Property 9: Tray-Board Round-Trip
    // 放置后移除积木恢复托盘状态
    // **Validates: Requirements 8.2, 8.3**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_tray_board_round_trip(mode in arb_game_mode()) {
            let mut state = GameState::new();
            state.start_game(mode);

            // Skip FreePlay since it has no win condition but same blocks
            let tray_count_before = state.tray_blocks.len();
            if tray_count_before == 0 {
                return Ok(());
            }

            // Pick the first block from tray
            let (block_id, block) = state.tray_blocks[0].clone();

            // Try to place it at (0,0)
            let origin = BoardPos { row: 0, col: 0 };
            if state.board.is_valid_placement(&block, origin) {
                // Place block on board
                state.board.try_place(block_id, &block, origin);
                // Remove from tray
                state.tray_blocks.remove(0);

                prop_assert_eq!(state.tray_blocks.len(), tray_count_before - 1,
                    "Tray should have one fewer block after placement");

                // Now remove from board and return to tray
                let removed = state.board.remove_block(block_id);
                prop_assert!(removed.is_some(), "Should be able to remove placed block");

                let removed = removed.unwrap();
                state.tray_blocks.insert(0, (removed.block_id, removed.block));

                prop_assert_eq!(state.tray_blocks.len(), tray_count_before,
                    "Tray should be restored after round-trip");

                // Verify the board cells are empty again
                for &(dr, dc) in &block.cells {
                    let r = (origin.row as i8 + dr) as usize;
                    let c = (origin.col as i8 + dc) as usize;
                    prop_assert_eq!(state.board.grid[r][c], None,
                        "Cell ({},{}) should be empty after removal", r, c);
                }
            }
        }
    }
}
