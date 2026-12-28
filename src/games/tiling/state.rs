// TilingState: tiling-specific game state.
//
// Split from the former monolithic GameState. Game-agnostic fields
// (language, sound, best_times, break-reminder) moved to MetaState.
// TilingState owns only the board, tray, drag, undo/redo, and animation state.

use std::time::Instant;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use super::animation::{
    DragState, HintHighlight, Particle, ParticleKind, PlaceAnimation, SolutionAnimation, UndoAction, WinAnimation,
};
use super::block::{Block, BlockType};
use super::blueprint_io::CustomBlueprint;
use super::board::Board;
use super::creative::CreativePattern;
use super::daily::daily_puzzle_for_date;
use super::hint::TilingHintProvider;
use super::stages::{stage_by_index, STAGE_COUNT};
use crate::core::{HintLevel, HintResult};
use crate::meta::MetaState;

/// Tiling game mode (internal to the tiling game, NOT the GameKind selection layer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameMode {
    FullBoard,
    Ladder(LadderLevel),
    Stage(usize),
    Daily(NaiveDate),
    FreePlay,
}

/// Ladder challenge level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Currently focused/selected block id in the tray or while dragging
    /// (drives on-screen Rotate/Flip buttons and keyboard rotation fallback).
    pub selected_block: Option<usize>,
    /// Cached first-piece cells for the zero-text `Ladder(Level1)` visual guide
    /// so rendering never invokes the solver per frame.
    starter_guide_cache: Option<Vec<(usize, usize)>>,
    pub hint_highlight: Option<HintHighlight>,
    pub hint_level: u8,
    /// Monotonic highest hint tier actively used in the current game.
    /// Unlike `hint_level` (which resets between moves), this persists across
    /// placements so star/coin scoring reflects actual hint usage.
    pub max_hint_used: Option<HintLevel>,
    pub solution_anim: Option<SolutionAnimation>,
    pub status_message: Option<String>,
    pub undo_stack: Vec<UndoAction>,
    pub redo_stack: Vec<UndoAction>,
    pub start_time: Option<Instant>,
    pub elapsed_secs: f64,
    /// Additional elapsed seconds carried over when a loaded save's timestamp
    /// exceeds OS monotonic uptime (`Instant::checked_sub` returned `None`).
    pub(super) timer_offset_secs: f64,
    /// Cumulative active play seconds from prior games in this session, used
    /// to keep the 30-minute break reminder accurate across game restarts.
    pub(super) session_play_secs: f64,
    /// Elapsed-seconds baseline within the current game excluded from the
    /// current session's break timer (set to loaded `elapsed_secs` on resume).
    pub(super) break_baseline_secs: f64,
    pub hint_count: u32,
    pub attempt_count: u32,
    pub creative_pattern: Option<CreativePattern>,
    pub custom_blueprint: Option<CustomBlueprint>,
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
            starter_guide_cache: None,
            hint_highlight: None,
            hint_level: 0,
            max_hint_used: None,
            solution_anim: None,
            status_message: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            start_time: None,
            elapsed_secs: 0.0,
            timer_offset_secs: 0.0,
            session_play_secs: 0.0,
            break_baseline_secs: 0.0,
            hint_count: 0,
            attempt_count: 0,
            creative_pattern: None,
            custom_blueprint: None,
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

    /// Records that a hint of `level` was actively used in the current game,
    /// keeping the monotonic maximum (`L1 < L2 < L3 < L4`).
    pub fn record_hint_used(&mut self, level: HintLevel) {
        let should_update = match self.max_hint_used {
            None => true,
            Some(prev) => hint_level_rank(level) > hint_level_rank(prev),
        };
        if should_update {
            self.max_hint_used = Some(level);
        }
    }

    /// Fold active play time from the outgoing game into `session_play_secs`
    /// before resetting `elapsed_secs`.
    pub(super) fn archive_session_play_time(&mut self) {
        let active = (self.elapsed_secs - self.break_baseline_secs).max(0.0);
        if active.is_finite() {
            self.session_play_secs += active;
        }
        self.break_baseline_secs = 0.0;
    }

    pub fn start_game(&mut self, mode: GameMode) {
        self.archive_session_play_time();
        let resolved_mode = match mode {
            GameMode::Stage(idx) => GameMode::Stage(idx.min(STAGE_COUNT - 1)),
            other => other,
        };
        self.mode = resolved_mode;
        self.phase = GamePhase::Playing;
        self.dragging = None;
        self.selected_block = None;
        self.starter_guide_cache = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.max_hint_used = None;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = Some(Instant::now());
        self.elapsed_secs = 0.0;
        self.timer_offset_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.creative_pattern = None;
        self.custom_blueprint = None;
        self.place_anim = None;
        self.win_anim = None;
        self.last_input_time = Some(Instant::now());
        self.deadlock_nudge_shown = false;
        self.show_deadlock_nudge = false;

        let (board, blocks) = match resolved_mode {
            GameMode::FullBoard => (Board::new(11), Block::create_inventory()),
            GameMode::Ladder(level) => {
                let (active_cols, blocks) = Self::ladder_config(&level);
                (Board::new(active_cols), blocks)
            }
            GameMode::Stage(idx) => {
                let stage = stage_by_index(idx).expect("stage index clamped to STAGE_COUNT");
                (stage.build_board(), stage.build_blocks())
            }
            GameMode::Daily(date) => {
                let daily = daily_puzzle_for_date(date);
                (daily.build_board(), daily.build_blocks())
            }
            GameMode::FreePlay => (Board::new(11), Block::create_inventory()),
        };

        self.board = board;
        self.tray_blocks = blocks.into_iter().enumerate().collect();
        self.starter_guide_cache = if matches!(
            resolved_mode,
            GameMode::Ladder(LadderLevel::Level1) | GameMode::Stage(0)
        ) {
            Self::compute_starter_guide_cells(&self.board, &self.tray_blocks)
        } else {
            None
        };
    }

    /// Start one of the 24 handcrafted stages by 0-based index (`0..STAGE_COUNT`).
    pub fn start_stage(&mut self, index: usize) {
        self.start_game(GameMode::Stage(index));
    }

    /// Start the deterministic local Daily Seed Challenge for `date`.
    pub fn start_daily(&mut self, date: NaiveDate) {
        self.start_game(GameMode::Daily(date));
    }

    fn compute_starter_guide_cells(board: &Board, remaining: &[(usize, Block)]) -> Option<Vec<(usize, usize)>> {
        match TilingHintProvider::l3_exact(board, remaining) {
            HintResult::Ok(exact) => {
                let mut cells = Vec::with_capacity(exact.block.cells.len());
                for &(dr, dc) in &exact.block.cells {
                    let r = exact.origin.row as i8 + dr;
                    let c = exact.origin.col as i8 + dc;
                    if r < 0 || c < 0 {
                        return None;
                    }
                    let (ru, cu) = (r as usize, c as usize);
                    if ru >= board.rows || cu >= board.active_cols {
                        return None;
                    }
                    cells.push((ru, cu));
                }
                cells.sort_unstable();
                (!cells.is_empty()).then_some(cells)
            }
            HintResult::DeadEnd => None,
        }
    }

    /// Rotate the active dragging block if dragging; otherwise rotate `selected_block`
    /// (falling back to the first unplaced tray block) in place. Returns `true` if a
    /// block was rotated so the UI can trigger `SoundEffect::Rotate`.
    #[allow(dead_code)] // Consumed by v0.3 UI on-screen Rotate button
    pub fn rotate_selected_block(&mut self) -> bool {
        if self.phase != GamePhase::Playing {
            return false;
        }
        if let Some(ref mut drag) = self.dragging {
            drag.block.rotate_cw();
            self.selected_block = Some(drag.block_id);
            return true;
        }
        if let Some(target_id) = self.selected_block {
            if let Some((_, block)) = self.tray_blocks.iter_mut().find(|(id, _)| *id == target_id) {
                block.rotate_cw();
                return true;
            }
        }
        if let Some((first_id, block)) = self.tray_blocks.first_mut() {
            self.selected_block = Some(*first_id);
            block.rotate_cw();
            return true;
        }
        self.selected_block = None;
        false
    }

    /// Flip the active dragging block horizontally if dragging; otherwise flip
    /// `selected_block` (falling back to the first unplaced tray block) in place.
    /// Returns `true` if a block was flipped so the UI can trigger `SoundEffect::Rotate`.
    #[allow(dead_code)] // Consumed by v0.3 UI on-screen Flip button
    pub fn flip_selected_block(&mut self) -> bool {
        if self.phase != GamePhase::Playing {
            return false;
        }
        if let Some(ref mut drag) = self.dragging {
            drag.block.flip_horizontal();
            self.selected_block = Some(drag.block_id);
            return true;
        }
        if let Some(target_id) = self.selected_block {
            if let Some((_, block)) = self.tray_blocks.iter_mut().find(|(id, _)| *id == target_id) {
                block.flip_horizontal();
                return true;
            }
        }
        if let Some((first_id, block)) = self.tray_blocks.first_mut() {
            self.selected_block = Some(*first_id);
            block.flip_horizontal();
            return true;
        }
        self.selected_block = None;
        false
    }

    /// Returns cached board cells for the first starter piece in `Ladder(Level1)` /
    /// `Stage(0)` when the board is still empty and playing, enabling a zero-text visual
    /// drop guide without re-running the solver per frame.
    #[allow(dead_code)] // Consumed by v0.3 UI canvas starter ghost
    pub fn starter_guide_cells(&self) -> Option<Vec<(usize, usize)>> {
        if self.phase == GamePhase::Playing
            && matches!(self.mode, GameMode::Ladder(LadderLevel::Level1) | GameMode::Stage(0))
            && self.board.placed_blocks.is_empty()
        {
            self.starter_guide_cache.clone()
        } else {
            None
        }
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

    /// Resets the current puzzle to its initial empty board and full tray,
    /// preserving the active creative pattern or custom blueprint when active.
    /// Pushes a pre-reset snapshot onto `undo_stack` when resetting an active board
    /// so accidental resets are 1-click recoverable (P5).
    pub fn reset(&mut self) {
        // Regression (monkey seed=1424031749): return any in-flight dragged block
        // to the tray before snapshotting `before_tray`, so Undo after Reset never
        // drops the dragged piece.
        if let Some(drag) = self.dragging.take() {
            let idx = drag
                .tray_index
                .unwrap_or(self.tray_blocks.len())
                .min(self.tray_blocks.len());
            self.tray_blocks.insert(idx, (drag.block_id, drag.block));
        }
        let recoverable = self.phase == GamePhase::Playing && !self.board.placed_blocks.is_empty();
        let before_placed = if recoverable {
            self.board.placed_blocks.clone()
        } else {
            Vec::new()
        };
        let before_tray = if recoverable {
            self.tray_blocks.clone()
        } else {
            Vec::new()
        };
        let prev_undo = if recoverable {
            std::mem::take(&mut self.undo_stack)
        } else {
            Vec::new()
        };

        if let Some(pattern) = self.creative_pattern.clone() {
            self.start_creative(pattern);
        } else if let Some(bp) = self.custom_blueprint.clone() {
            self.start_custom_blueprint(bp);
        } else {
            let mode = self.mode;
            self.start_game(mode);
        }

        if recoverable {
            let after_tray = self.tray_blocks.clone();
            self.undo_stack = prev_undo;
            self.undo_stack.push(UndoAction::Reset {
                before_placed,
                before_tray,
                after_tray,
            });
        }
    }

    pub fn new_game(&mut self) {
        self.archive_session_play_time();
        self.phase = GamePhase::ModeSelection;
        self.board.clear();
        self.tray_blocks.clear();
        self.dragging = None;
        self.selected_block = None;
        self.starter_guide_cache = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.max_hint_used = None;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = None;
        self.elapsed_secs = 0.0;
        self.timer_offset_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.creative_pattern = None;
        self.custom_blueprint = None;
        self.place_anim = None;
        self.win_anim = None;
        self.last_input_time = None;
        self.deadlock_nudge_shown = false;
        self.show_deadlock_nudge = false;
    }

    pub fn start_creative(&mut self, pattern: CreativePattern) {
        self.archive_session_play_time();
        self.mode = GameMode::FreePlay;
        self.phase = GamePhase::Playing;
        self.dragging = None;
        self.selected_block = None;
        self.starter_guide_cache = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.max_hint_used = None;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = Some(Instant::now());
        self.elapsed_secs = 0.0;
        self.timer_offset_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.place_anim = None;
        self.win_anim = None;
        self.last_input_time = Some(Instant::now());
        self.deadlock_nudge_shown = false;
        self.show_deadlock_nudge = false;
        self.creative_pattern = Some(pattern);
        self.custom_blueprint = None;

        self.board = Board::new(11);
        self.tray_blocks = Block::create_inventory().into_iter().enumerate().collect();
    }

    /// Starts FreePlay silhouette playback using a user-authored [`CustomBlueprint`]
    /// on the full 6×11 board with the complete 19-piece wooden inventory.
    #[allow(dead_code)] // Consumed by Wave 2 Blueprint Editor UI
    pub fn start_custom_blueprint(&mut self, bp: CustomBlueprint) {
        self.archive_session_play_time();
        self.mode = GameMode::FreePlay;
        self.phase = GamePhase::Playing;
        self.dragging = None;
        self.selected_block = None;
        self.starter_guide_cache = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.max_hint_used = None;
        self.solution_anim = None;
        self.status_message = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.start_time = Some(Instant::now());
        self.elapsed_secs = 0.0;
        self.timer_offset_secs = 0.0;
        self.hint_count = 0;
        self.attempt_count = 0;
        self.place_anim = None;
        self.win_anim = None;
        self.last_input_time = Some(Instant::now());
        self.deadlock_nudge_shown = false;
        self.show_deadlock_nudge = false;
        self.creative_pattern = None;
        self.custom_blueprint = Some(bp);

        self.board = Board::new(11);
        self.tray_blocks = Block::create_inventory().into_iter().enumerate().collect();
    }

    /// Returns target silhouette cells from either the active built-in
    /// [`CreativePattern`] or the active [`CustomBlueprint`], if any.
    pub fn active_target_cells(&self) -> Option<Vec<(usize, usize)>> {
        if let Some(ref pattern) = self.creative_pattern {
            Some(pattern.target_cells())
        } else {
            self.custom_blueprint.as_ref().map(|bp| bp.cells.clone())
        }
    }

    pub fn check_creative_complete(&self) -> bool {
        let Some(targets) = self.active_target_cells() else {
            return false;
        };
        !targets.is_empty()
            && targets
                .iter()
                .all(|&(r, c)| r < self.board.rows && c < self.board.active_cols && self.board.grid[r][c].is_some())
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
        self.board.playable_cell_count()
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

    /// Updates the puzzle timer and triggers the 30-minute break reminder
    /// across continuous multi-game sessions.
    pub fn tick_timer(&mut self, meta: &mut MetaState) {
        const BREAK_REMINDER_INTERVAL_SECS: f64 = 1800.0;
        if let Some(start) = self.start_time {
            self.elapsed_secs = self.timer_offset_secs + start.elapsed().as_secs_f64();
            let active_in_game = (self.elapsed_secs - self.break_baseline_secs).max(0.0);
            let session_secs = self.session_play_secs + active_in_game;
            // Rebase stale thresholds (e.g. from a replaced TilingState) so the
            // next 30-minute interval never becomes unreachable.
            let last = match meta.break_reminder_at {
                Some(prev) if prev > session_secs => {
                    meta.break_reminder_at = Some(0.0);
                    0.0
                }
                Some(prev) => prev,
                None => 0.0,
            };
            if session_secs - last >= BREAK_REMINDER_INTERVAL_SECS && !meta.show_break_reminder {
                meta.show_break_reminder = true;
                meta.break_reminder_at = Some(session_secs);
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
            GameMode::Stage(idx) => stage_by_index(*idx)
                .map(|s| s.key.to_string())
                .unwrap_or_else(|| format!("tiling_stage_{:02}", idx + 1)),
            GameMode::Daily(date) => format!("tiling_daily_{}", date.format("%Y-%m-%d")),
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
                        if self.selected_block == Some(block_id) {
                            self.selected_block = None;
                        }
                    }
                }
                UndoAction::Reset {
                    before_placed,
                    before_tray,
                    after_tray: _,
                } => {
                    self.board.clear();
                    for pb in before_placed {
                        self.board.try_place(pb.block_id, &pb.block, pb.origin);
                    }
                    self.tray_blocks = before_tray;
                    self.selected_block = None;
                    self.hint_highlight = None;
                    self.hint_level = 0;
                    self.status_message = None;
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
                    if self.selected_block == Some(block_id) {
                        self.selected_block = None;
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
                UndoAction::Reset {
                    before_placed: _,
                    before_tray: _,
                    after_tray,
                } => {
                    self.board.clear();
                    self.tray_blocks = after_tray;
                    self.selected_block = None;
                    self.hint_highlight = None;
                    self.hint_level = 0;
                    self.status_message = None;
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

fn hint_level_rank(level: HintLevel) -> u8 {
    match level {
        HintLevel::L1 => 1,
        HintLevel::L2 => 2,
        HintLevel::L3 => 3,
        HintLevel::L4 => 4,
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

    #[test]
    fn test_reset_is_undo_and_redo_recoverable() {
        let mut state = TilingState::new();
        state.start_game(GameMode::Ladder(LadderLevel::Level1));
        let initial_tray = state.tray_blocks.len();

        let (id, block) = state.tray_blocks.remove(0);
        let origin = BoardPos { row: 0, col: 0 };
        assert!(state.board.try_place(id, &block, origin));
        state.undo_stack.push(UndoAction::Place {
            block_id: id,
            block,
            origin,
            tray_index: 0,
        });

        state.reset();
        assert!(state.board.placed_blocks.is_empty());
        assert_eq!(state.tray_blocks.len(), initial_tray);
        assert!(!state.undo_stack.is_empty(), "Reset must push a recoverable snapshot");

        // 1-click Undo restores the pre-reset board and tray.
        state.undo();
        assert_eq!(state.board.placed_blocks.len(), 1);
        assert_eq!(state.board.placed_blocks[0].block_id, id);
        assert_eq!(state.tray_blocks.len(), initial_tray - 1);

        // Redo reapplies the reset cleanly.
        state.redo();
        assert!(state.board.placed_blocks.is_empty());
        assert_eq!(state.tray_blocks.len(), initial_tray);
    }

    #[test]
    fn test_reset_while_dragging_then_undo_preserves_all_blocks() {
        // Regression (monkey seed=1424031749): resetting mid-drag and undoing must
        // never drop the held piece from total piece area.
        let mut state = TilingState::new();
        state.start_stage(0);
        let playable = state.active_area();

        // Place one piece on the board so Reset captures a recoverable snapshot.
        let (placed_id, placed_blk) = state.tray_blocks.remove(0);
        assert!(state
            .board
            .try_place(placed_id, &placed_blk, BoardPos { row: 0, col: 0 }));

        // Hold a second piece in mid-air drag.
        let (drag_id, drag_blk) = state.tray_blocks.remove(0);
        state.dragging = Some(super::super::DragState {
            block_id: drag_id,
            block: drag_blk,
            cursor_pos: (100.0, 100.0),
            snap_pos: None,
            from_board: false,
            tray_index: Some(0),
        });

        state.reset();
        state.undo();
        let placed_area: usize = state.board.placed_blocks.iter().map(|pb| pb.block.cells.len()).sum();
        let tray_area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
        assert_eq!(
            placed_area + tray_area,
            playable,
            "Undo after mid-drag Reset must preserve 100% of block area"
        );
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

    #[test]
    fn test_record_hint_used_is_monotonic_and_resets_on_new_game() {
        let mut state = TilingState::new();
        state.start_game(GameMode::FullBoard);
        assert_eq!(state.max_hint_used, None);

        state.record_hint_used(HintLevel::L2);
        assert_eq!(state.max_hint_used, Some(HintLevel::L2));

        // Lower hint tier must not downgrade the recorded maximum.
        state.record_hint_used(HintLevel::L1);
        assert_eq!(state.max_hint_used, Some(HintLevel::L2));

        state.record_hint_used(HintLevel::L3);
        assert_eq!(state.max_hint_used, Some(HintLevel::L3));

        state.record_hint_used(HintLevel::L4);
        assert_eq!(state.max_hint_used, Some(HintLevel::L4));

        state.reset();
        assert_eq!(state.max_hint_used, None);
    }

    #[test]
    fn test_creative_reset_preserves_pattern() {
        let mut state = TilingState::new();
        state.start_creative(CreativePattern::Heart);
        assert_eq!(state.creative_pattern, Some(CreativePattern::Heart));

        let (id, block) = state.tray_blocks[0].clone();
        assert!(state.board.try_place(id, &block, BoardPos { row: 0, col: 0 }));
        state.tray_blocks.remove(0);
        state.record_hint_used(HintLevel::L1);

        state.reset();
        assert_eq!(state.creative_pattern, Some(CreativePattern::Heart));
        assert_eq!(state.mode, GameMode::FreePlay);
        assert_eq!(state.phase, GamePhase::Playing);
        assert!(state.board.placed_blocks.is_empty());
        assert_eq!(state.tray_blocks.len(), 19);
        assert_eq!(state.max_hint_used, None);
    }

    #[test]
    fn test_break_reminder_fires_across_games_and_rebases_stale_threshold() {
        let mut meta = MetaState::with_data_dir(None);
        let mut state = TilingState::new();

        // Game 1 plays for 31 minutes and triggers the first break reminder.
        state.start_game(GameMode::FullBoard);
        state.timer_offset_secs = 1860.0;
        state.tick_timer(&mut meta);
        assert!(meta.show_break_reminder, "first 30-min reminder should fire");
        meta.show_break_reminder = false;

        // Starting Game 2 archives Game 1's play time so the next 30-min
        // reminder fires after 30 minutes of Game 2 (not 61 minutes).
        state.start_game(GameMode::Ladder(LadderLevel::Level1));
        state.timer_offset_secs = 60.0;
        state.tick_timer(&mut meta);
        assert!(!meta.show_break_reminder, "reminder must not fire early in Game 2");

        state.timer_offset_secs = 1800.0;
        state.tick_timer(&mut meta);
        assert!(
            meta.show_break_reminder,
            "second reminder should fire after 30 minutes of Game 2"
        );

        // A freshly constructed TilingState paired with a stale high threshold
        // rebases instead of making future reminders unreachable.
        meta.show_break_reminder = false;
        meta.break_reminder_at = Some(9999.0);
        let mut fresh = TilingState::new();
        fresh.start_game(GameMode::FullBoard);
        fresh.timer_offset_secs = 10.0;
        fresh.tick_timer(&mut meta);
        assert!(!meta.show_break_reminder);
        assert_eq!(meta.break_reminder_at, Some(0.0));

        fresh.timer_offset_secs = 1800.0;
        fresh.tick_timer(&mut meta);
        assert!(meta.show_break_reminder, "rebased reminder should fire at 30 minutes");
    }

    #[test]
    fn test_rotate_selected_block_dragging_selected_and_fallback() {
        let mut state = TilingState::new();
        // Not playing -> no-op.
        assert!(!state.rotate_selected_block());

        state.start_game(GameMode::FullBoard);
        assert_eq!(state.selected_block, None);

        // 1. With selected_block == None, falls back to first unplaced tray block.
        let first_id = state.tray_blocks[0].0;
        let orig_rot = state.tray_blocks[0].1.rotation;
        assert!(state.rotate_selected_block());
        assert_eq!(state.selected_block, Some(first_id));
        assert_eq!(state.tray_blocks[0].1.rotation, (orig_rot + 1) % 4);

        // 2. Explicit selected_block rotates that specific tray block in place.
        let chosen_id = state.tray_blocks[3].0;
        let chosen_orig_cells = state.tray_blocks[3].1.sorted_cells();
        state.selected_block = Some(chosen_id);
        assert!(state.rotate_selected_block());
        assert_eq!(state.tray_blocks[3].1.rotation, 1);
        for _ in 0..3 {
            assert!(state.rotate_selected_block());
        }
        assert_eq!(state.tray_blocks[3].1.rotation, 0);
        assert_eq!(state.tray_blocks[3].1.sorted_cells(), chosen_orig_cells);

        // 3. While dragging, rotates the dragged block and tracks its id.
        let (drag_id, drag_block) = state.tray_blocks.remove(2);
        state.dragging = Some(DragState {
            block_id: drag_id,
            block: drag_block,
            cursor_pos: (100.0, 100.0),
            snap_pos: None,
            from_board: false,
            tray_index: Some(2),
        });
        assert!(state.rotate_selected_block());
        assert_eq!(state.selected_block, Some(drag_id));
        assert_eq!(state.dragging.as_ref().unwrap().block.rotation, 1);
        state.dragging = None;

        // 4. Stale selected_block (not in tray) falls back to first unplaced tray block.
        state.selected_block = Some(9999);
        let fallback_id = state.tray_blocks[0].0;
        let fallback_rot_before = state.tray_blocks[0].1.rotation;
        assert!(state.rotate_selected_block());
        assert_eq!(state.selected_block, Some(fallback_id));
        assert_eq!(state.tray_blocks[0].1.rotation, (fallback_rot_before + 1) % 4);

        // 5. Empty tray returns false and clears selected_block.
        state.tray_blocks.clear();
        assert!(!state.rotate_selected_block());
        assert_eq!(state.selected_block, None);

        // 6. reset and new_game clear selected_block.
        state.start_game(GameMode::Ladder(LadderLevel::Level1));
        state.selected_block = Some(state.tray_blocks[0].0);
        state.reset();
        assert_eq!(state.selected_block, None);
        state.selected_block = Some(state.tray_blocks[0].0);
        state.new_game();
        assert_eq!(state.selected_block, None);
    }

    #[test]
    fn test_flip_selected_block_dragging_selected_and_fallback() {
        let mut state = TilingState::new();
        assert!(!state.flip_selected_block());

        state.start_game(GameMode::FullBoard);
        // Pick an asymmetric block (e.g. BlockType::E) so flip changes shape visibly.
        let e_idx = state
            .tray_blocks
            .iter()
            .position(|(_, b)| b.block_type == BlockType::E)
            .expect("inventory contains BlockType::E");
        let e_id = state.tray_blocks[e_idx].0;
        let orig_cells = state.tray_blocks[e_idx].1.sorted_cells();
        state.selected_block = Some(e_id);

        assert!(state.flip_selected_block());
        assert!(state.tray_blocks[e_idx].1.flipped);
        assert_ne!(state.tray_blocks[e_idx].1.sorted_cells(), orig_cells);

        // Flipping twice restores original shape.
        assert!(state.flip_selected_block());
        assert!(!state.tray_blocks[e_idx].1.flipped);
        assert_eq!(state.tray_blocks[e_idx].1.sorted_cells(), orig_cells);

        // Fallback when selected_block is None picks first unplaced block.
        state.selected_block = None;
        let first_id = state.tray_blocks[0].0;
        assert!(state.flip_selected_block());
        assert_eq!(state.selected_block, Some(first_id));
        assert!(state.tray_blocks[0].1.flipped);

        // Dragging takes precedence over tray selection.
        let (drag_id, drag_block) = state.tray_blocks.remove(e_idx);
        state.dragging = Some(DragState {
            block_id: drag_id,
            block: drag_block,
            cursor_pos: (40.0, 40.0),
            snap_pos: None,
            from_board: false,
            tray_index: Some(e_idx),
        });
        assert!(state.flip_selected_block());
        assert_eq!(state.selected_block, Some(drag_id));
        assert!(state.dragging.as_ref().unwrap().block.flipped);

        // Empty tray with no drag returns false.
        state.dragging = None;
        state.tray_blocks.clear();
        assert!(!state.flip_selected_block());
        assert_eq!(state.selected_block, None);
    }

    #[test]
    fn test_starter_guide_cells_lv1_cached_and_clears_after_first_placement() {
        let mut state = TilingState::new();
        assert_eq!(state.starter_guide_cells(), None);

        // Ladder Level 1 (6x4) caches a valid first starter piece outline.
        state.start_game(GameMode::Ladder(LadderLevel::Level1));
        let guide = state
            .starter_guide_cells()
            .expect("Lv1 empty playing board must expose starter guide cells");
        assert!(!guide.is_empty());
        for &(r, c) in &guide {
            assert!(r < state.board.rows, "guide row {r} out of bounds");
            assert!(c < state.board.active_cols, "guide col {c} out of bounds");
        }
        // Repeated queries return identical cached cells.
        assert_eq!(state.starter_guide_cells(), Some(guide.clone()));

        // Placing any block hides the starter guide immediately.
        let (bid, blk) = state.tray_blocks.remove(0);
        assert!(state.board.try_place(bid, &blk, BoardPos { row: 0, col: 0 }));
        assert_eq!(state.starter_guide_cells(), None);

        // Removing the block back to an empty board restores the cached guide.
        let removed = state.board.remove_block(bid).expect("placed block exists");
        state.tray_blocks.insert(0, (removed.block_id, removed.block));
        assert_eq!(state.starter_guide_cells(), Some(guide.clone()));

        // Won phase suppresses the starter guide even if board is empty.
        state.phase = GamePhase::Won;
        assert_eq!(state.starter_guide_cells(), None);

        // Non-Level1 modes must not show the Lv1 starter guide.
        for mode in [
            GameMode::Ladder(LadderLevel::Level2),
            GameMode::FullBoard,
            GameMode::FreePlay,
        ] {
            state.start_game(mode);
            assert_eq!(
                state.starter_guide_cells(),
                None,
                "mode {mode:?} must not show Lv1 starter guide"
            );
        }

        // Creative mode and new_game also clear the starter guide.
        state.start_creative(CreativePattern::Heart);
        assert_eq!(state.starter_guide_cells(), None);
        state.new_game();
        assert_eq!(state.starter_guide_cells(), None);
    }

    #[test]
    fn test_start_stage_and_start_daily_mode_keys_obstacles_and_starter_guide() {
        let mut state = TilingState::new();

        // Stage 0 shares key with LadderLevel::Level1 and keeps the starter guide active.
        state.start_stage(0);
        assert_eq!(state.mode, GameMode::Stage(0));
        assert_eq!(TilingState::mode_key(&state.mode), "ladder_Level1");
        assert!(
            state.starter_guide_cells().is_some(),
            "Stage(0) must expose starter guide"
        );
        assert_eq!(state.active_area(), state.tray_total_area());

        // Every stage 0..24 initializes cleanly with exact area conservation.
        for idx in 0..STAGE_COUNT {
            state.start_stage(idx);
            assert_eq!(state.mode, GameMode::Stage(idx));
            assert_eq!(state.active_area(), state.tray_total_area());
            if idx > 0 {
                assert_eq!(state.starter_guide_cells(), None);
            }
        }
        assert_eq!(TilingState::mode_key(&GameMode::Stage(5)), "tiling_stage_06");
        assert_eq!(TilingState::mode_key(&GameMode::Stage(23)), "tiling_stage_24");

        // Reset preserves stage obstacle board.
        state.start_stage(6);
        let obs_before = state.board.blocked_cells();
        assert!(!obs_before.is_empty());
        state.reset();
        assert_eq!(state.board.blocked_cells(), obs_before);

        // Daily mode initializes deterministically with expected mode_key and area conservation.
        let date = NaiveDate::from_ymd_opt(2026, 7, 15).unwrap();
        state.start_daily(date);
        assert_eq!(state.mode, GameMode::Daily(date));
        assert_eq!(TilingState::mode_key(&state.mode), "tiling_daily_2026-07-15");
        assert_eq!(state.active_area(), state.tray_total_area());
        assert_eq!(state.starter_guide_cells(), None);

        // Reset preserves daily obstacle board.
        let daily_obs = state.board.blocked_cells();
        state.reset();
        assert_eq!(state.mode, GameMode::Daily(date));
        assert_eq!(state.board.blocked_cells(), daily_obs);
    }

    #[test]
    fn test_custom_blueprint_playback_completion_and_reset_preservation() {
        let bp = CustomBlueprint::new("Mini Bar", vec![(0, 0), (0, 1), (0, 2)]).expect("valid blueprint");
        let mut state = TilingState::new();
        assert_eq!(state.custom_blueprint, None);
        assert_eq!(state.active_target_cells(), None);
        assert!(!state.check_creative_complete());

        state.start_custom_blueprint(bp.clone());
        assert_eq!(state.mode, GameMode::FreePlay);
        assert_eq!(state.phase, GamePhase::Playing);
        assert_eq!(state.board.rows, 6);
        assert_eq!(state.board.active_cols, 11);
        assert_eq!(state.tray_blocks.len(), 19);
        assert_eq!(state.creative_pattern, None);
        assert_eq!(state.custom_blueprint, Some(bp.clone()));
        assert_eq!(state.active_target_cells(), Some(vec![(0, 0), (0, 1), (0, 2)]));
        assert!(!state.check_creative_complete());

        // Place an A (1x3 bar) at (0,0) covering all 3 custom blueprint target cells.
        let a_idx = state
            .tray_blocks
            .iter()
            .position(|(_, b)| b.block_type == BlockType::A)
            .expect("inventory includes A");
        let (a_id, a_block) = state.tray_blocks.remove(a_idx);
        assert!(state.board.try_place(a_id, &a_block, BoardPos { row: 0, col: 0 }));
        assert!(
            state.check_creative_complete(),
            "covering all custom blueprint cells must complete the blueprint"
        );

        // Reset preserves custom_blueprint while clearing placed pieces & restoring 19 blocks.
        state.record_hint_used(HintLevel::L2);
        state.reset();
        assert_eq!(state.custom_blueprint, Some(bp.clone()));
        assert_eq!(state.creative_pattern, None);
        assert_eq!(state.mode, GameMode::FreePlay);
        assert_eq!(state.phase, GamePhase::Playing);
        assert!(state.board.placed_blocks.is_empty());
        assert_eq!(state.tray_blocks.len(), 19);
        assert_eq!(state.max_hint_used, None);
        assert!(!state.check_creative_complete());

        // Switching modes or calling new_game clears custom_blueprint.
        state.start_creative(CreativePattern::Heart);
        assert_eq!(state.custom_blueprint, None);
        assert_eq!(state.active_target_cells(), Some(CreativePattern::Heart.target_cells()));

        state.start_custom_blueprint(bp.clone());
        state.start_stage(0);
        assert_eq!(state.custom_blueprint, None);

        state.start_custom_blueprint(bp.clone());
        state.start_daily(NaiveDate::from_ymd_opt(2026, 7, 15).unwrap());
        assert_eq!(state.custom_blueprint, None);

        state.start_custom_blueprint(bp);
        state.new_game();
        assert_eq!(state.custom_blueprint, None);
        assert_eq!(state.active_target_cells(), None);
    }
}
