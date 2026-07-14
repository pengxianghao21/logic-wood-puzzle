// TilingState: tiling-specific game state.
//
// Split from the former monolithic GameState. Game-agnostic fields
// (language, sound, best_times, break-reminder) moved to MetaState.
// TilingState owns only the board, tray, drag, undo/redo, and animation state.

use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::animation::{
    DragState, HintHighlight, Particle, ParticleKind, PlaceAnimation, SolutionAnimation, UndoAction, WinAnimation,
};
use super::block::{Block, BlockType};
use super::board::Board;
use super::creative::CreativePattern;
use crate::meta::MetaState;

/// Tiling game mode (internal to the tiling game, NOT the GameKind selection layer).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum GameMode {
    FullBoard,
    Ladder(LadderLevel),
    FreePlay,
}

/// Ladder challenge level.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LadderLevel {
    Level1, // 6x4 = 24 cells
    Level2, // 6x6 = 36 cells
    Level3, // 6x9 = 54 cells
    Level4, // 6x10 = 60 cells
    Level5, // 6x11 = 66 cells (full)
}

/// Game phase.
#[derive(Clone, Debug, PartialEq)]
pub enum GamePhase {
    ModeSelection,
    Tutorial(TutorialStep),
    Playing,
    Won,
}

/// Tutorial step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TutorialStep {
    Welcome,
    Rotate,
    Remove,
    Hint,
    Ready,
}

/// Tiling game state (board + tray + drag + undo/redo + animations).
#[derive(Clone, Debug)]
pub struct TilingState {
    pub phase: GamePhase,
    pub mode: GameMode,
    pub board: Board,
    pub tray_blocks: Vec<(usize, Block)>,
    pub dragging: Option<DragState>,
    pub selected_block: Option<usize>,
    pub hint_highlight: Option<HintHighlight>,
    pub hint_level: u8,
    pub solution_anim: Option<SolutionAnimation>,
    pub status_message: Option<String>,
    pub undo_stack: Vec<UndoAction>,
    pub redo_stack: Vec<UndoAction>,
    pub start_time: Option<Instant>,
    pub elapsed_secs: f64,
    pub hint_count: u32,
    pub attempt_count: u32,
    pub creative_pattern: Option<CreativePattern>,
    pub place_anim: Option<PlaceAnimation>,
    pub win_anim: Option<WinAnimation>,
    /// Last board interaction time (drag/place/remove/undo/redo). Drives the
    /// behavioral-deadlock nudge (LOG-8 §3.2).
    pub last_input_time: Option<Instant>,
    /// True once the deadlock nudge has fired for the current idle period; reset
    /// on the next input so it can fire again after another idle stretch.
    pub deadlock_nudge_shown: bool,
    /// True while the deadlock nudge overlay is visible (dismissed by input).
    pub show_deadlock_nudge: bool,
}

impl TilingState {
    pub fn new() -> Self {
        TilingState {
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
            hint_count: 0,
            attempt_count: 0,
            creative_pattern: None,
            place_anim: None,
            win_anim: None,
            last_input_time: None,
            deadlock_nudge_shown: false,
            show_deadlock_nudge: false,
        }
    }

    /// Tray start x-coordinate (depends on board width).
    pub fn tray_start_x(&self) -> f32 {
        super::BOARD_OFFSET_X + self.board.active_cols as f32 * super::CELL_SIZE + super::TRAY_OFFSET_X
    }

    pub fn start_game(&mut self, mode: GameMode) {
        self.mode = mode;
        self.phase = GamePhase::Playing;
        self.dragging = None;
        self.selected_block = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = Some(Instant::now());
        self.elapsed_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.creative_pattern = None;
        self.place_anim = None;
        self.win_anim = None;
        self.last_input_time = Some(Instant::now());
        self.deadlock_nudge_shown = false;
        self.show_deadlock_nudge = false;

        let (active_cols, blocks) = match &mode {
            GameMode::FullBoard => (11, Block::create_inventory()),
            GameMode::Ladder(level) => Self::ladder_config(level),
            GameMode::FreePlay => (11, Block::create_inventory()),
        };

        self.board = Board::new(active_cols);
        self.tray_blocks = blocks.into_iter().enumerate().collect();
    }

    pub fn ladder_config(level: &LadderLevel) -> (usize, Vec<Block>) {
        match level {
            LadderLevel::Level1 => {
                let blocks = vec![
                    Block::new(BlockType::C),
                    Block::new(BlockType::C),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::B),
                ];
                (4, blocks)
            }
            LadderLevel::Level2 => {
                let blocks = vec![
                    Block::new(BlockType::A),
                    Block::new(BlockType::A),
                    Block::new(BlockType::C),
                    Block::new(BlockType::C),
                    Block::new(BlockType::E),
                    Block::new(BlockType::E),
                    Block::new(BlockType::F),
                    Block::new(BlockType::G),
                    Block::new(BlockType::J),
                    Block::new(BlockType::Filler),
                ];
                (6, blocks)
            }
            LadderLevel::Level3 => {
                let blocks = vec![
                    Block::new(BlockType::A),
                    Block::new(BlockType::A),
                    Block::new(BlockType::B),
                    Block::new(BlockType::B),
                    Block::new(BlockType::C),
                    Block::new(BlockType::C),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::E),
                    Block::new(BlockType::E),
                    Block::new(BlockType::F),
                    Block::new(BlockType::G),
                    Block::new(BlockType::H),
                    Block::new(BlockType::H),
                    Block::new(BlockType::I),
                ];
                (9, blocks)
            }
            LadderLevel::Level4 => {
                let blocks = vec![
                    Block::new(BlockType::A),
                    Block::new(BlockType::A),
                    Block::new(BlockType::B),
                    Block::new(BlockType::B),
                    Block::new(BlockType::C),
                    Block::new(BlockType::C),
                    Block::new(BlockType::D),
                    Block::new(BlockType::D),
                    Block::new(BlockType::E),
                    Block::new(BlockType::E),
                    Block::new(BlockType::F),
                    Block::new(BlockType::G),
                    Block::new(BlockType::H),
                    Block::new(BlockType::H),
                    Block::new(BlockType::I),
                    Block::new(BlockType::J),
                    Block::new(BlockType::Filler),
                ];
                (10, blocks)
            }
            LadderLevel::Level5 => (11, Block::create_inventory()),
        }
    }

    pub fn reset(&mut self) {
        let mode = self.mode;
        self.start_game(mode);
    }

    pub fn new_game(&mut self) {
        self.phase = GamePhase::ModeSelection;
        self.board.clear();
        self.tray_blocks.clear();
        self.dragging = None;
        self.selected_block = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = None;
        self.elapsed_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.creative_pattern = None;
        self.place_anim = None;
        self.win_anim = None;
        self.last_input_time = None;
        self.deadlock_nudge_shown = false;
        self.show_deadlock_nudge = false;
    }

    pub fn start_creative(&mut self, pattern: CreativePattern) {
        self.mode = GameMode::FreePlay;
        self.phase = GamePhase::Playing;
        self.dragging = None;
        self.selected_block = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = Some(Instant::now());
        self.elapsed_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.place_anim = None;
        self.win_anim = None;
        self.last_input_time = Some(Instant::now());
        self.deadlock_nudge_shown = false;
        self.show_deadlock_nudge = false;
        self.creative_pattern = Some(pattern);

        self.board = Board::new(11);
        self.tray_blocks = Block::create_inventory().into_iter().enumerate().collect();
    }

    pub fn check_creative_complete(&self) -> bool {
        if let Some(ref pattern) = self.creative_pattern {
            let targets = pattern.target_cells();
            targets
                .iter()
                .all(|&(r, c)| r < self.board.rows && c < self.board.active_cols && self.board.grid[r][c].is_some())
        } else {
            false
        }
    }

    pub fn spawn_win_particles(&mut self) {
        let mut particles = Vec::new();
        let center_x = super::BOARD_OFFSET_X + (self.board.active_cols as f32 * super::CELL_SIZE) / 2.0;
        let center_y = super::BOARD_OFFSET_Y + (self.board.rows as f32 * super::CELL_SIZE) / 2.0;
        let chip_colors = [
            iced::Color::from_rgb(0.753, 0.576, 0.353), // #C0935A
            iced::Color::from_rgb(0.482, 0.294, 0.165), // #7B4B2A
        ];
        let spark_colors = [
            iced::Color::from_rgb(0.910, 0.769, 0.290), // #E8C44A
            iced::Color::from_rgb(0.910, 0.639, 0.235), // #E8A33C
        ];
        let total = 50;
        let mut seed: u32 = 12345;
        for i in 0..total {
            // ~60% wood shavings (3 of every 5), 40% sparkles — evenly interleaved.
            let is_chip = i % 5 < 3;
            let kind = if is_chip {
                ParticleKind::WoodShaving
            } else {
                ParticleKind::Sparkle
            };
            let palette = if is_chip { &chip_colors } else { &spark_colors };
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            let jitter = (seed % 100) as f32 * 0.01;
            let angle = (i as f32 / total as f32) * std::f32::consts::TAU + jitter;
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            let speed = 1.5 + (seed % 100) as f32 * 0.04;
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            let spin = ((seed % 100) as f32 / 100.0 - 0.5) * 0.4;
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            let rotation = (seed % 100) as f32 / 100.0 * std::f32::consts::TAU;
            particles.push(Particle {
                x: center_x,
                y: center_y,
                vx: angle.cos() * speed,
                // Outward radial burst with an upward bias (screen y grows downward).
                vy: angle.sin() * speed - 0.6,
                color: palette[i % palette.len()],
                life: 1.0,
                kind,
                rotation,
                spin,
            });
        }
        self.win_anim = Some(WinAnimation { particles, frame: 0 });
    }

    pub fn tick_win_anim(&mut self) {
        if let Some(ref mut anim) = self.win_anim {
            anim.tick();
            if anim.is_finished() {
                self.win_anim = None;
            }
        }
    }

    pub fn active_area(&self) -> usize {
        self.board.rows * self.board.active_cols
    }

    /// Record a board interaction (drag/place/remove/undo/redo). Resets the
    /// deadlock-idle timer and dismisses any visible nudge overlay.
    pub fn note_input(&mut self) {
        self.last_input_time = Some(Instant::now());
        self.deadlock_nudge_shown = false;
        self.show_deadlock_nudge = false;
    }

    pub fn tray_total_area(&self) -> usize {
        self.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum()
    }

    /// Update timer + break reminder (needs MetaState for reminder state).
    pub fn tick_timer(&mut self, meta: &mut MetaState) {
        if let Some(start) = self.start_time {
            self.elapsed_secs = start.elapsed().as_secs_f64();
            let last = meta.break_reminder_at.unwrap_or(0.0);
            if self.elapsed_secs - last >= 1800.0 && !meta.show_break_reminder {
                meta.show_break_reminder = true;
                meta.break_reminder_at = Some(self.elapsed_secs);
            }
        }
    }

    pub fn format_elapsed(&self) -> String {
        let secs = self.elapsed_secs as u64;
        let mins = secs / 60;
        let s = secs % 60;
        format!("{mins:02}:{s:02}")
    }

    pub fn mode_key(mode: &GameMode) -> String {
        match mode {
            GameMode::FullBoard => "full".to_string(),
            GameMode::Ladder(level) => format!("ladder_{level:?}"),
            GameMode::FreePlay => "free".to_string(),
        }
    }

    /// Best time for the current mode (needs MetaState for the best_times map).
    pub fn best_time_for_current(&self, meta: &MetaState) -> Option<f64> {
        let key = Self::mode_key(&self.mode);
        meta.best_times.get(&key).copied()
    }

    pub fn undo(&mut self) {
        if let Some(action) = self.undo_stack.pop() {
            match action.clone() {
                UndoAction::Place {
                    block_id,
                    block: _,
                    origin: _,
                    tray_index,
                } => {
                    if let Some(placed) = self.board.remove_block(block_id) {
                        let idx = tray_index.min(self.tray_blocks.len());
                        self.tray_blocks.insert(idx, (placed.block_id, placed.block));
                    }
                }
                UndoAction::Remove {
                    block_id,
                    block,
                    origin,
                } => {
                    if self.board.try_place(block_id, &block, origin) {
                        if let Some(idx) = self.tray_blocks.iter().position(|(id, _)| *id == block_id) {
                            self.tray_blocks.remove(idx);
                        }
                    }
                }
            }
            self.redo_stack.push(action);
            if self.phase == GamePhase::Won {
                self.phase = GamePhase::Playing;
            }
        }
    }

    pub fn redo(&mut self) {
        if let Some(action) = self.redo_stack.pop() {
            match action.clone() {
                UndoAction::Place {
                    block_id,
                    block,
                    origin,
                    tray_index: _,
                } => {
                    if let Some(idx) = self.tray_blocks.iter().position(|(id, _)| *id == block_id) {
                        self.tray_blocks.remove(idx);
                    }
                    self.board.try_place(block_id, &block, origin);
                    if self.mode != GameMode::FreePlay && self.board.is_full() {
                        self.phase = GamePhase::Won;
                    }
                }
                UndoAction::Remove {
                    block_id,
                    block: _,
                    origin: _,
                } => {
                    if let Some(placed) = self.board.remove_block(block_id) {
                        self.tray_blocks.push((placed.block_id, placed.block));
                    }
                }
            }
            self.undo_stack.push(action);
        }
    }
}

impl Default for TilingState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::board::BoardPos;
    use super::*;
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

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_block_area_conservation(mode in arb_game_mode()) {
            let mut state = TilingState::new();
            state.start_game(mode);

            let board_area = state.active_area();
            let block_area = state.tray_total_area();

            prop_assert_eq!(block_area, board_area,
                "Block total area ({}) must equal active board area ({})",
                block_area, board_area);
        }
    }

    #[test]
    fn test_fullboard_mode() {
        let mut state = TilingState::new();
        state.start_game(GameMode::FullBoard);
        assert_eq!(state.phase, GamePhase::Playing);
        assert_eq!(state.board.rows, 6);
        assert_eq!(state.board.active_cols, 11);
        assert_eq!(state.tray_blocks.len(), 19);
    }

    #[test]
    fn test_ladder_level1() {
        let mut state = TilingState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level1));
        assert_eq!(state.board.active_cols, 4);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 4);
    }

    #[test]
    fn test_ladder_level2() {
        let mut state = TilingState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level2));
        assert_eq!(state.board.active_cols, 6);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 6);
    }

    #[test]
    fn test_ladder_level3() {
        let mut state = TilingState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level3));
        assert_eq!(state.board.active_cols, 9);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 9);
    }

    #[test]
    fn test_ladder_level4() {
        let mut state = TilingState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level4));
        assert_eq!(state.board.active_cols, 10);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 10);
    }

    #[test]
    fn test_ladder_level5() {
        let mut state = TilingState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level5));
        assert_eq!(state.board.active_cols, 11);
        let area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(area, 6 * 11);
    }

    #[test]
    fn test_reset_clears_board_restores_tray() {
        let mut state = TilingState::new();
        state.start_game(GameMode::FullBoard);
        let tray_count = state.tray_blocks.len();

        let (id, block) = state.tray_blocks[0].clone();
        let origin = BoardPos { row: 0, col: 0 };
        if state.board.is_valid_placement(&block, origin) {
            state.board.try_place(id, &block, origin);
            state.tray_blocks.remove(0);
        }

        state.reset();
        assert_eq!(state.tray_blocks.len(), tray_count);
        assert!(!state.board.is_full());
        assert_eq!(state.phase, GamePhase::Playing);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_tray_board_round_trip(mode in arb_game_mode()) {
            let mut state = TilingState::new();
            state.start_game(mode);

            let tray_count_before = state.tray_blocks.len();
            if tray_count_before == 0 {
                return Ok(());
            }

            let (block_id, block) = state.tray_blocks[0].clone();

            let origin = BoardPos { row: 0, col: 0 };
            if state.board.is_valid_placement(&block, origin) {
                state.board.try_place(block_id, &block, origin);
                state.tray_blocks.remove(0);

                prop_assert_eq!(state.tray_blocks.len(), tray_count_before - 1,
                    "Tray should have one fewer block after placement");

                let removed = state.board.remove_block(block_id);
                prop_assert!(removed.is_some(), "Should be able to remove placed block");

                let removed = removed.unwrap();
                state.tray_blocks.insert(0, (removed.block_id, removed.block));

                prop_assert_eq!(state.tray_blocks.len(), tray_count_before,
                    "Tray should be restored after round-trip");

                for &(dr, dc) in &block.cells {
                    let r = (origin.row as i8 + dr) as usize;
                    let c = (origin.col as i8 + dc) as usize;
                    prop_assert_eq!(state.board.grid[r][c], None,
                        "Cell ({},{}) should be empty after removal", r, c);
                }
            }
        }
    }

    #[test]
    fn test_win_animation_spawns_mix_and_clears_after_completion() {
        let mut state = TilingState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level1));
        state.spawn_win_particles();

        let anim = state.win_anim.as_ref().expect("win animation should be spawned");
        assert_eq!(anim.frame, 0);
        assert_eq!(anim.particles.len(), 50);
        let chips = anim
            .particles
            .iter()
            .filter(|p| p.kind == super::super::animation::ParticleKind::WoodShaving)
            .count();
        assert_eq!(chips, 30, "60% of 50 particles should be wood shavings");

        // 36 ticks complete the 600ms sequence and clear the animation.
        for _ in 0..super::super::animation::WIN_TOTAL_FRAMES {
            state.tick_win_anim();
        }
        assert!(state.win_anim.is_none(), "win animation cleared after completion");
    }
}
