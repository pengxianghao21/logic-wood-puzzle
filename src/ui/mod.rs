// UI module: iced View layer, Canvas drawing, event routing.
// Design: hand-carved wood material system — logo #wood gradient, grain strokes,
// bevel + drop-shadow (see src/ui/draw.rs for material params).
//
// PuzzleApp holds MetaState (game-agnostic) + TilingState (tiling-specific).
// Canvas events are routed through the Game::handle_event trait.

mod draw;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use iced::widget::{button, canvas, column, container, row, text, Canvas};
use iced::{keyboard, mouse, Color, Element, Length, Rectangle, Renderer, Subscription, Task, Theme};

use crate::core::{deadlock_threshold, CompletionReport, Game, GameKind, HintLevel, ProgressionSink, Tier};
use crate::games::memory::{MemoryDifficulty, MemoryI18n, MemoryI18nKey, MemoryPhase, MemoryState};
use crate::games::sokoban::i18n::I18n as SokoI18n;
use crate::games::sokoban::i18n::I18nKey as SokoI18nKey;
use crate::games::sokoban::level::Direction;
use crate::games::sokoban::state::{MoveOutcome, SokobanPhase};
use crate::games::sokoban::{self, SokobanCanvasState, SokobanState};
use crate::games::tiling::solver::{CancelFlag, SolveOutcome};
use crate::games::tiling::{snap_to_grid, TilingCanvasState, TilingState};
use crate::games::tiling::{
    Block, BoardPos, CreativePattern, DragState, GameMode, GamePhase, HintHighlight, I18n, I18nKey, LadderLevel,
    PlaceAnimation, SolutionAnimation, Solver, TilingHintProvider, TutorialStep, UndoAction,
};
use crate::games::tiling::{BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE, TRAY_COLUMNS, TRAY_COL_WIDTH, TRAY_OFFSET_X};
use crate::meta::MetaState;
use crate::sound::{self, SoundEffect};

// === Wood visual-system color palette (UI-specific) ===
// Derived from logo.svg #wood gradient: #B9783E -> #7B4B2A -> #3A2318
// Grain strokes: warm #F4C184@0.16, dark #2E1A12@0.18. Light source: top-left.
// Background: warm wood gradient (mid-walnut -> dark-walnut).
pub(super) const BG_TOP: Color = Color {
    r: 0.48, // #7B4B2A walnut (logo #wood mid stop)
    g: 0.29,
    b: 0.16,
    a: 1.0,
};
pub(super) const BG_BOTTOM: Color = Color {
    r: 0.23, // #3A2318 espresso (logo #wood bottom stop)
    g: 0.14,
    b: 0.09,
    a: 1.0,
};
// Board panel: light wood (honey/oak) so placed blocks read against it.
pub(super) const PANEL_BG: Color = Color {
    r: 0.90, // #E6C994 honey-oak
    g: 0.79,
    b: 0.58,
    a: 0.92,
};
pub(super) const PANEL_BORDER: Color = Color {
    r: 0.24, // #3A2318 espresso border
    g: 0.14,
    b: 0.09,
    a: 0.7,
};
// Empty board cell: recessed wood groove (darker honey).
pub(super) const CELL_EMPTY_COLOR: Color = Color {
    r: 0.72, // #B7945A
    g: 0.58,
    b: 0.35,
    a: 0.6,
};
// Grid lines: dark wood grain.
pub(super) const GRID_COLOR: Color = Color {
    r: 0.18, // #2E1A12 (logo grain-dark)
    g: 0.10,
    b: 0.07,
    a: 0.45,
};
// Drop shadow: warm dark (logo feDropShadow flood-color #2A160B@0.24).
pub(super) const SHADOW_COLOR: Color = Color {
    r: 0.16, // #2A160B
    g: 0.09,
    b: 0.04,
    a: 0.20,
};

pub(super) fn cjk_font(cjk_available: bool) -> iced::Font {
    if !cjk_available {
        return iced::Font::DEFAULT;
    }
    #[cfg(target_os = "macos")]
    {
        iced::Font {
            family: iced::font::Family::Name("PingFang SC"),
            ..iced::Font::DEFAULT
        }
    }
    #[cfg(target_os = "windows")]
    {
        iced::Font {
            family: iced::font::Family::Name("Microsoft YaHei"),
            ..iced::Font::DEFAULT
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        iced::Font {
            family: iced::font::Family::Name("Noto Sans CJK SC"),
            ..iced::Font::DEFAULT
        }
    }
}

/// Kind of background solver task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolverKind {
    Hint,
    Solve,
}

/// Sokoban shell phase — whether the player is picking a level or in-game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SokoShellPhase {
    LevelSelection,
    InGame,
}

/// Unified canvas state — each game's canvas interaction state lives here so
/// the single `canvas::Program` impl can route to the right game.
#[derive(Debug, Default)]
pub struct CanvasState {
    pub tiling: TilingCanvasState,
    pub sokoban: SokobanCanvasState,
}

/// Observable state of a background solver task, held on PuzzleApp while active.
///
/// `token` is a monotonically increasing id assigned once per spawn. The
/// `*Done` messages carry the token; the handler only consumes messages whose
/// token matches the current `solver_task.token`, so stale messages (e.g. a
/// `Cancelled` from an old task landing after a fresh Solve starts) can't
/// clobber the new task's state.
#[derive(Debug)]
pub struct SolverTaskState {
    pub token: u64,
    pub kind: SolverKind,
    pub cancel: CancelFlag,
    pub started_at: Instant,
    /// Drives the spinner animation.
    pub tick_count: u32,
}

/// iced message type.
#[derive(Debug, Clone)]
pub enum Message {
    SelectMode(GameMode),
    StartDrag(usize),
    DragMove(f32, f32),
    EndDrag,
    RotateBlock,
    FlipBlock,
    Reset,
    NewGame,
    RequestHint,
    RequestSolution,
    NextLevel,
    PickUpBlock(usize),
    ReturnBlockToTray(usize),
    RotateHovered(usize),
    FlipHovered(usize),
    InvalidFlashTick,
    SolutionAnimTick,
    Undo,
    Redo,
    ToggleLanguage,
    ToggleSound,
    ToggleHelp,
    SaveGame,
    LoadGame,
    Tick,
    SelectCreativePattern(CreativePattern),
    ShowPatternSelect,
    BackFromPatternSelect,
    ToggleSettings,
    DismissBreakReminder,
    TutorialNext,
    TutorialSkip,
    // --- Memory Match ---
    SelectGame(GameKind),
    MemorySelectDifficulty(MemoryDifficulty),
    MemoryFlipCard(usize),
    MemoryHint,
    MemoryAutoSolve,
    MemoryReset,
    MemoryBackToGames,
    // --- Sokoban ---
    SokoSelectLevel(String),
    SokoMove(Direction),
    SokoUndo,
    SokoRedo,
    SokoReset,
    SokoBackToLevels,
    // --- Collection shell ---
    BackToHome,
    /// Background solver spinner animation tick.
    SolverTick,
    /// User clicked "Cancel" to abort the current background solve.
    CancelSolver,
    /// Background solve finished (carries spawn token; mismatch = stale).
    SolveDone {
        token: u64,
        result: SolveResult,
    },
    /// Background hint finished (carries spawn token; mismatch = stale).
    HintDone {
        token: u64,
        result: SolveResult,
    },
    /// User dismissed the behavioral-deadlock nudge overlay.
    DismissDeadlockNudge,
}

/// Flat, Cloneable solver result for crossing the message boundary.
#[derive(Clone, Debug)]
pub enum SolveResult {
    Found(Vec<(usize, BoardPos, Block)>),
    NoSolution,
    Cancelled,
}

impl From<SolveOutcome> for SolveResult {
    fn from(value: SolveOutcome) -> Self {
        match value {
            SolveOutcome::Found(steps) => SolveResult::Found(steps),
            SolveOutcome::NoSolution => SolveResult::NoSolution,
            SolveOutcome::Cancelled => SolveResult::Cancelled,
        }
    }
}

#[derive(Debug)]
pub struct PuzzleApp {
    pub tiling: TilingState,
    pub memory: MemoryState,
    pub sokoban: SokobanState,
    pub soko_phase: SokoShellPhase,
    pub active_game: GameKind,
    pub on_home: bool,
    pub meta: MetaState,
    pub pattern_select: bool,
    pub show_settings: bool,
    pub solver_task: Option<SolverTaskState>,
    pub solver_token_seq: u64,
}

impl PuzzleApp {
    pub fn title(&self) -> String {
        String::from("益智木质拼图 - Logic Wood Puzzle")
    }

    /// Whether a board completion should trigger level-completion (coin/star
    /// award). FreePlay (creative sandbox) never awards — it's not a challenge.
    fn awards_completion(&self, is_win: bool) -> bool {
        is_win && self.tiling.mode != GameMode::FreePlay
    }

    /// Complete the current tiling level via the single meta entry point
    /// (`MetaState::complete_level`). `auto_solved` marks an L4 SolutionAnim
    /// completion (0★); otherwise the hint-max is derived from `hint_level`.
    fn complete_tiling_level(&mut self, auto_solved: bool) {
        let hint_max = if auto_solved {
            Some(HintLevel::L4)
        } else {
            match self.tiling.hint_level {
                0 => None,
                1 => Some(HintLevel::L1),
                2 => Some(HintLevel::L2),
                _ => Some(HintLevel::L3),
            }
        };
        let report = CompletionReport {
            level_key: TilingState::mode_key(&self.tiling.mode),
            elapsed_secs: self.tiling.elapsed_secs,
            hint_count: self.tiling.hint_count,
            hint_max,
            tier: self.meta.tier,
        };
        self.meta.complete_level(report);
        self.tiling.phase = GamePhase::Won;
        self.tiling.spawn_win_particles();
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Win);
        }
    }

    /// Escalating hint: L1 (nudge) → L2 (direction) → L3 (exact). L1/L2 are
    /// instant heuristics; L3 spawns the background solver. Each level is
    /// resolved via `resolve_hint` (pure) first: if a downgrade lands on the
    /// already-shown level, no charge / no re-compute — just a "downgraded"
    /// message so the user isn't silently re-charged for the same hint. L1/L2
    /// charged via `charge_hint` (tier cost/downgrade). FreePlay caps at L2.
    fn handle_request_hint(&mut self) -> Task<Message> {
        if self.solver_task.is_some() {
            return Task::none();
        }
        let freeplay = self.tiling.mode == GameMode::FreePlay;
        let cap = if freeplay { 2u8 } else { 3u8 };
        if self.tiling.hint_level >= cap {
            return Task::none();
        }
        let requested = match self.tiling.hint_level + 1 {
            1 => HintLevel::L1,
            2 => HintLevel::L2,
            _ => HintLevel::L3,
        };
        // Resolve (pure, no deduction) first so we can detect a downgrade to
        // the already-shown level and avoid silently re-charging for it.
        let Some(resolved) = crate::core::resolve_hint(requested, self.meta.tier, self.meta.profile.coins) else {
            self.tiling.status_message = Some(I18n::t(&self.meta.language, I18nKey::HintDisabled).to_string());
            return Task::none();
        };
        let resolved_ord = match resolved {
            HintLevel::L1 => 1u8,
            HintLevel::L2 => 2,
            HintLevel::L3 => 3,
            HintLevel::L4 => 4,
        };
        if resolved_ord <= self.tiling.hint_level {
            // Downgrade landed on (or below) the already-shown level: the user
            // gains nothing new. Don't charge, don't re-compute, just explain.
            self.tiling.status_message = Some(I18n::t(&self.meta.language, I18nKey::HintDowngraded).to_string());
            return Task::none();
        }
        // Actual escalation: charge the resolved level (deducts coins).
        let charged = self.meta.charge_hint(resolved, self.meta.tier);
        debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
        self.tiling.hint_count = self.tiling.hint_count.saturating_add(1);
        self.tiling.solution_anim = None;
        self.tiling.status_message = None;
        let lang = self.meta.language;
        match resolved {
            HintLevel::L1 => {
                let result = TilingHintProvider::l1_nudge(&self.tiling.board, &self.tiling.tray_blocks);
                match result {
                    crate::core::HintResult::Ok(cells) => {
                        self.tiling.hint_highlight = Some(HintHighlight::Nudge { cells });
                        self.tiling.hint_level = 1;
                        self.tiling.status_message = Some(I18n::t(&lang, I18nKey::HintL1).to_string());
                    }
                    crate::core::HintResult::DeadEnd => {
                        self.tiling.hint_highlight = None;
                        self.tiling.hint_level = 0;
                        self.tiling.status_message = Some(I18n::t(&lang, dead_end_key(self.meta.tier)).to_string());
                    }
                }
                Task::none()
            }
            HintLevel::L2 => {
                let result = TilingHintProvider::l2_direction(&self.tiling.board, &self.tiling.tray_blocks);
                match result {
                    crate::core::HintResult::Ok((block_id, block_type)) => {
                        self.tiling.hint_highlight = Some(HintHighlight::Direction { block_id, block_type });
                        self.tiling.hint_level = 2;
                        self.tiling.status_message = Some(I18n::t(&lang, I18nKey::HintL2).to_string());
                    }
                    crate::core::HintResult::DeadEnd => {
                        self.tiling.hint_highlight = None;
                        self.tiling.hint_level = 0;
                        self.tiling.status_message = Some(I18n::t(&lang, dead_end_key(self.meta.tier)).to_string());
                    }
                }
                Task::none()
            }
            // L4 is never requested here (cap ≤ 3); it goes through handle_request_solution.
            HintLevel::L3 => {
                self.tiling.hint_level = 3;
                self.spawn_solver_task(SolverKind::Hint)
            }
            HintLevel::L4 => self.spawn_solver_task(SolverKind::Hint),
        }
    }

    /// L4 auto-solve: full solution animation. Disabled in FreePlay (no solve
    /// target) and at Master tier. Charges via the meta seam.
    fn handle_request_solution(&mut self) -> Task<Message> {
        if self.solver_task.is_some() {
            return Task::none();
        }
        if self.tiling.mode == GameMode::FreePlay {
            self.tiling.status_message = Some(I18n::t(&self.meta.language, I18nKey::HintDisabled).to_string());
            return Task::none();
        }
        if self.meta.charge_hint(HintLevel::L4, self.meta.tier).is_none() {
            self.tiling.status_message = Some(I18n::t(&self.meta.language, I18nKey::HintDisabled).to_string());
            return Task::none();
        }
        self.tiling.hint_highlight = None;
        self.tiling.hint_level = 0;
        self.tiling.solution_anim = None;
        self.tiling.status_message = None;
        self.spawn_solver_task(SolverKind::Solve)
    }

    /// Behavioral-deadlock check (LOG-8 §3.2): if the player has been idle past
    /// the tier threshold, fire a one-shot L1 nudge + overlay. Master never
    /// nudges. No-op while a solver task runs, an L4 solution animation plays,
    /// or a hint is already shown.
    fn check_deadlock_nudge(&mut self) {
        if self.tiling.phase != GamePhase::Playing || self.solver_task.is_some() || self.tiling.solution_anim.is_some()
        {
            return;
        }
        let Some(threshold) = deadlock_threshold(self.meta.tier) else {
            return;
        };
        let Some(last) = self.tiling.last_input_time else {
            return;
        };
        if last.elapsed().as_secs_f64() < threshold || self.tiling.deadlock_nudge_shown {
            return;
        }
        self.tiling.deadlock_nudge_shown = true;
        let nudge = TilingHintProvider::l1_nudge(&self.tiling.board, &self.tiling.tray_blocks);
        if let crate::core::HintResult::Ok(cells) = nudge {
            if self.tiling.hint_highlight.is_none() {
                self.tiling.hint_highlight = Some(HintHighlight::Nudge { cells });
                self.tiling.hint_level = 1;
            }
            self.tiling.show_deadlock_nudge = true;
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        // SolveDone/HintDone apply against the board snapshot taken at spawn;
        // letting the user mutate the board mid-solve would diverge live state
        // from that snapshot and corrupt the animation (lost/duplicated blocks).
        if self.solver_task.is_some()
            && matches!(
                message,
                Message::StartDrag(_)
                    | Message::PickUpBlock(_)
                    | Message::ReturnBlockToTray(_)
                    | Message::DragMove(_, _)
                    | Message::EndDrag
                    | Message::RotateBlock
                    | Message::FlipBlock
                    | Message::RotateHovered(_)
                    | Message::FlipHovered(_)
                    | Message::Undo
                    | Message::Redo
            )
        {
            return Task::none();
        }
        // Any user-driven (non-timer) message resets the deadlock-idle timer
        // and dismisses a visible nudge overlay (LOG-8 §3.2).
        if !matches!(
            message,
            Message::Tick
                | Message::SolverTick
                | Message::SolutionAnimTick
                | Message::InvalidFlashTick
                | Message::SolveDone { .. }
                | Message::HintDone { .. }
        ) {
            self.tiling.note_input();
        }
        match message {
            Message::SelectMode(mode) => {
                self.cancel_active_solver();
                self.tiling.start_game(mode);
            }
            Message::Reset => {
                self.cancel_active_solver();
                self.tiling.reset();
            }
            Message::NewGame => {
                self.cancel_active_solver();
                self.tiling.save_game(&self.meta);
                self.tiling.new_game();
                self.on_home = true;
            }
            Message::Undo => {
                self.tiling.undo();
            }
            Message::Redo => {
                self.tiling.redo();
            }
            Message::ToggleLanguage => {
                self.meta.toggle_language();
            }
            Message::ToggleSound => {
                self.meta.sound_enabled = !self.meta.sound_enabled;
            }
            Message::ToggleHelp => {
                self.meta.show_help = !self.meta.show_help;
            }
            Message::SaveGame => {
                self.tiling.save_game(&self.meta);
            }
            Message::LoadGame => {
                if self.tiling.load_game(&mut self.meta) {
                    self.active_game = GameKind::Tiling;
                    self.on_home = false;
                }
            }
            Message::Tick => {
                self.tiling.tick_timer(&mut self.meta);
                if let Some(ref mut anim) = self.tiling.place_anim {
                    anim.frames_remaining = anim.frames_remaining.saturating_sub(1);
                    if anim.frames_remaining == 0 {
                        self.tiling.place_anim = None;
                    }
                }
                self.tiling.tick_win_anim();
                // Memory: advance preview countdown + mismatch auto-resolve.
                if self.active_game == GameKind::Memory {
                    self.memory.tick(1.0 / 60.0);
                }
                self.check_deadlock_nudge();
            }
            Message::ShowPatternSelect => {
                self.pattern_select = true;
            }
            Message::BackFromPatternSelect => {
                self.pattern_select = false;
            }
            Message::ToggleSettings => {
                self.show_settings = !self.show_settings;
            }
            Message::DismissBreakReminder => {
                self.meta.show_break_reminder = false;
            }
            Message::TutorialNext => {
                if let GamePhase::Tutorial(step) = &self.tiling.phase {
                    let next = match step {
                        TutorialStep::Welcome => Some(TutorialStep::Rotate),
                        TutorialStep::Rotate => Some(TutorialStep::Remove),
                        TutorialStep::Remove => Some(TutorialStep::Hint),
                        TutorialStep::Hint => Some(TutorialStep::Ready),
                        TutorialStep::Ready => None,
                    };
                    if let Some(next_step) = next {
                        self.tiling.phase = GamePhase::Tutorial(next_step);
                    } else {
                        Self::mark_tutorial_done();
                        self.on_home = true;
                    }
                }
            }
            Message::TutorialSkip => {
                Self::mark_tutorial_done();
                self.on_home = true;
            }
            Message::SelectCreativePattern(pattern) => {
                self.pattern_select = false;
                self.tiling.start_creative(pattern);
            }
            Message::NextLevel => {
                if let GameMode::Ladder(ref level) = self.tiling.mode {
                    let next = match level {
                        LadderLevel::Level1 => Some(LadderLevel::Level2),
                        LadderLevel::Level2 => Some(LadderLevel::Level3),
                        LadderLevel::Level3 => Some(LadderLevel::Level4),
                        LadderLevel::Level4 => Some(LadderLevel::Level5),
                        LadderLevel::Level5 => None,
                    };
                    if let Some(next_level) = next {
                        self.tiling.start_game(GameMode::Ladder(next_level));
                    }
                }
            }
            Message::StartDrag(block_id) => {
                self.tiling.hint_highlight = None;
                self.tiling.hint_level = 0;
                self.tiling.status_message = None;
                if let Some(idx) = self.tiling.tray_blocks.iter().position(|(id, _)| *id == block_id) {
                    let (id, block) = self.tiling.tray_blocks.remove(idx);
                    self.tiling.dragging = Some(DragState {
                        block_id: id,
                        block,
                        cursor_pos: (0.0, 0.0),
                        snap_pos: None,
                        from_board: false,
                        tray_index: Some(idx),
                    });
                }
            }
            Message::PickUpBlock(block_id) => {
                self.tiling.hint_highlight = None;
                self.tiling.hint_level = 0;
                self.tiling.status_message = None;
                if let Some(placed) = self.tiling.board.remove_block(block_id) {
                    self.tiling.undo_stack.push(UndoAction::Remove {
                        block_id: placed.block_id,
                        block: placed.block.clone(),
                        origin: placed.origin,
                    });
                    self.tiling.redo_stack.clear();
                    self.tiling.dragging = Some(DragState {
                        block_id: placed.block_id,
                        block: placed.block,
                        cursor_pos: (0.0, 0.0),
                        snap_pos: None,
                        from_board: true,
                        tray_index: None,
                    });
                }
            }
            Message::ReturnBlockToTray(block_id) => {
                if let Some(placed) = self.tiling.board.remove_block(block_id) {
                    self.tiling.undo_stack.push(UndoAction::Remove {
                        block_id: placed.block_id,
                        block: placed.block.clone(),
                        origin: placed.origin,
                    });
                    self.tiling.redo_stack.clear();
                    self.tiling.tray_blocks.push((placed.block_id, placed.block));
                }
            }
            Message::DragMove(x, y) => {
                if let Some(ref mut drag) = self.tiling.dragging {
                    drag.cursor_pos = (x, y);
                    let min_r = drag.block.cells.iter().map(|c| c.0).min().unwrap_or(0) as f32;
                    let max_r = drag.block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
                    let min_c = drag.block.cells.iter().map(|c| c.1).min().unwrap_or(0) as f32;
                    let max_c = drag.block.cells.iter().map(|c| c.1).max().unwrap_or(0) as f32;
                    let half_w = (max_c - min_c + 1.0) * CELL_SIZE / 2.0;
                    let half_h = (max_r - min_r + 1.0) * CELL_SIZE / 2.0;
                    let bx = x - BOARD_OFFSET_X - half_w + CELL_SIZE / 2.0;
                    let by = y - BOARD_OFFSET_Y - half_h + CELL_SIZE / 2.0;
                    let board_w = self.tiling.board.active_cols as f32 * CELL_SIZE;
                    let board_h = self.tiling.board.rows as f32 * CELL_SIZE;
                    if bx >= -CELL_SIZE && by >= -CELL_SIZE && bx < board_w && by < board_h {
                        let snap = snap_to_grid(
                            bx.max(0.0),
                            by.max(0.0),
                            CELL_SIZE,
                            self.tiling.board.rows,
                            self.tiling.board.active_cols,
                        );
                        drag.snap_pos = Some(snap);
                    } else {
                        drag.snap_pos = None;
                    }
                }
            }
            Message::EndDrag => {
                if let Some(drag) = self.tiling.dragging.take() {
                    if let Some(snap) = drag.snap_pos {
                        if self.tiling.board.try_place(drag.block_id, &drag.block, snap) {
                            self.tiling.undo_stack.push(UndoAction::Place {
                                block_id: drag.block_id,
                                block: drag.block.clone(),
                                origin: snap,
                                tray_index: drag.tray_index.unwrap_or(self.tiling.tray_blocks.len()),
                            });
                            self.tiling.redo_stack.clear();
                            self.tiling.attempt_count += 1;
                            self.tiling.place_anim = Some(PlaceAnimation {
                                block_id: drag.block_id,
                                frames_remaining: 8,
                            });
                            let is_win = if self.tiling.creative_pattern.is_some() {
                                self.tiling.check_creative_complete()
                            } else {
                                self.tiling.mode != GameMode::FreePlay && self.tiling.board.is_full()
                            };
                            if self.awards_completion(is_win) {
                                self.complete_tiling_level(false);
                            } else if self.meta.sound_enabled {
                                sound::play(SoundEffect::Place);
                            }
                        } else {
                            self.tiling.attempt_count += 1;
                            if self.meta.sound_enabled {
                                sound::play(SoundEffect::Error);
                            }
                            let idx = drag.tray_index.unwrap_or(self.tiling.tray_blocks.len());
                            let idx = idx.min(self.tiling.tray_blocks.len());
                            self.tiling.tray_blocks.insert(idx, (drag.block_id, drag.block));
                        }
                    } else {
                        let idx = drag.tray_index.unwrap_or(self.tiling.tray_blocks.len());
                        let idx = idx.min(self.tiling.tray_blocks.len());
                        self.tiling.tray_blocks.insert(idx, (drag.block_id, drag.block));
                    }
                }
            }
            Message::RotateBlock => {
                if let Some(ref mut drag) = self.tiling.dragging {
                    drag.block.rotate_cw();
                }
            }
            Message::FlipBlock => {
                if let Some(ref mut drag) = self.tiling.dragging {
                    drag.block.flip_horizontal();
                }
            }
            Message::RotateHovered(block_id) => {
                if let Some(placed) = self.tiling.board.remove_block(block_id) {
                    let mut block = placed.block;
                    block.rotate_cw();
                    let origin = placed.origin;
                    if self.tiling.board.is_valid_placement(&block, origin) {
                        self.tiling.board.try_place(placed.block_id, &block, origin);
                    } else {
                        block.rotate_cw();
                        block.rotate_cw();
                        block.rotate_cw();
                        self.tiling.board.try_place(placed.block_id, &block, origin);
                    }
                }
            }
            Message::FlipHovered(block_id) => {
                if let Some(placed) = self.tiling.board.remove_block(block_id) {
                    let mut block = placed.block;
                    block.flip_horizontal();
                    let origin = placed.origin;
                    if self.tiling.board.is_valid_placement(&block, origin) {
                        self.tiling.board.try_place(placed.block_id, &block, origin);
                    } else {
                        block.flip_horizontal();
                        self.tiling.board.try_place(placed.block_id, &block, origin);
                    }
                }
            }
            Message::InvalidFlashTick => {}
            Message::RequestHint => {
                return self.handle_request_hint();
            }
            Message::RequestSolution => {
                return self.handle_request_solution();
            }
            Message::CancelSolver => {
                if let Some(task) = &self.solver_task {
                    task.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            Message::SolverTick => {
                if let Some(task) = &mut self.solver_task {
                    task.tick_count = task.tick_count.wrapping_add(1);
                }
            }
            Message::HintDone { token, result } => {
                if !self.is_active_solver_token(token) {
                    return Task::none();
                }
                self.solver_task = None;
                match result {
                    SolveResult::Found(steps) => {
                        if let Some((block_id, pos, block)) = steps.into_iter().next() {
                            self.tiling.hint_highlight = Some(HintHighlight::Exact {
                                block_id,
                                block,
                                origin: pos,
                            });
                            // hint_level already 3 (set when L3 was requested).
                        } else {
                            self.tiling.status_message =
                                Some(I18n::t(&self.meta.language, I18nKey::BoardFull).to_string());
                        }
                    }
                    SolveResult::NoSolution => {
                        self.tiling.hint_highlight = None;
                        self.tiling.hint_level = 0;
                        self.tiling.status_message =
                            Some(I18n::t(&self.meta.language, dead_end_key(self.meta.tier)).to_string());
                    }
                    SolveResult::Cancelled => {
                        self.tiling.hint_highlight = None;
                        self.tiling.hint_level = 0;
                        self.tiling.status_message =
                            Some(I18n::t(&self.meta.language, I18nKey::SolveCancelled).to_string());
                    }
                }
            }
            Message::SolveDone { token, result } => {
                if !self.is_active_solver_token(token) {
                    return Task::none();
                }
                self.solver_task = None;
                match result {
                    SolveResult::Found(steps) => {
                        if steps.is_empty() {
                            self.tiling.status_message =
                                Some(I18n::t(&self.meta.language, I18nKey::BoardFull).to_string());
                        } else {
                            self.tiling.solution_anim = Some(SolutionAnimation { steps, current_step: 0 });
                            return Task::done(Message::SolutionAnimTick);
                        }
                    }
                    SolveResult::NoSolution => {
                        self.tiling.status_message =
                            Some(I18n::t(&self.meta.language, dead_end_key(self.meta.tier)).to_string());
                    }
                    SolveResult::Cancelled => {
                        self.tiling.status_message =
                            Some(I18n::t(&self.meta.language, I18nKey::SolveCancelled).to_string());
                    }
                }
            }
            Message::SolutionAnimTick => {
                if let Some(ref mut anim) = self.tiling.solution_anim {
                    if anim.current_step < anim.steps.len() {
                        let (block_id, pos, block) = anim.steps[anim.current_step].clone();
                        self.tiling.board.try_place(block_id, &block, pos);
                        if let Some(idx) = self.tiling.tray_blocks.iter().position(|(id, _)| *id == block_id) {
                            self.tiling.tray_blocks.remove(idx);
                        }
                        anim.current_step += 1;
                        if anim.current_step < anim.steps.len() {
                            return Task::done(Message::SolutionAnimTick);
                        } else {
                            self.tiling.solution_anim = None;
                            if self.tiling.mode != GameMode::FreePlay && self.tiling.board.is_full() {
                                self.complete_tiling_level(true);
                            }
                        }
                    }
                }
            }
            // --- Memory Match ---
            Message::SelectGame(kind) => {
                self.active_game = kind;
                self.on_home = false;
                match kind {
                    GameKind::Memory => self.memory.phase = MemoryPhase::DifficultySelection,
                    GameKind::Tiling => self.tiling.phase = GamePhase::ModeSelection,
                    GameKind::Sokoban => self.soko_phase = SokoShellPhase::LevelSelection,
                    GameKind::Sudoku => {}
                }
            }
            Message::MemorySelectDifficulty(d) => {
                self.memory.start_game(d);
            }
            Message::MemoryFlipCard(idx) => {
                let flipped_two = self.memory.flipped_this_turn.len() == 1;
                let accepted = self.memory.flip_card(idx);
                if accepted && flipped_two {
                    // Second card flipped — match or mismatch sound.
                    if !self.memory.input_locked {
                        if self.meta.sound_enabled {
                            sound::play(SoundEffect::Match);
                        }
                        if self.memory.is_won() {
                            self.complete_memory_level();
                        }
                    } else if self.meta.sound_enabled {
                        sound::play(SoundEffect::Mismatch);
                    }
                }
            }
            Message::MemoryHint => {
                // Single button cycles L1→L2→L3 (PRD §六 tier progression).
                match self.memory.hint_tier {
                    0 => {
                        self.memory.hint_l1();
                    }
                    1 => {
                        // L2: auto-pick the first face-down card as peek target.
                        if let Some(idx) = self
                            .memory
                            .cards
                            .iter()
                            .position(|c| c.state == crate::games::memory::CardState::FaceDown)
                        {
                            self.memory.hint_l2(idx);
                        }
                    }
                    _ => {
                        self.memory.hint_l3();
                        if self.memory.is_won() {
                            self.complete_memory_level();
                        }
                    }
                }
            }
            Message::MemoryAutoSolve => {
                self.memory.auto_solve();
                if self.memory.is_won() {
                    self.complete_memory_level();
                }
            }
            Message::MemoryReset => {
                self.memory.reset();
            }
            Message::MemoryBackToGames | Message::BackToHome => {
                self.cancel_active_solver();
                self.pattern_select = false;
                self.show_settings = false;
                self.on_home = true;
            }
            // --- Sokoban ---
            Message::SokoSelectLevel(key) => {
                if let Some(state) = SokobanState::from_key(&key) {
                    self.sokoban = state;
                    self.soko_phase = SokoShellPhase::InGame;
                }
            }
            Message::SokoMove(dir) => {
                let outcome = self.sokoban.move_player(dir);
                match outcome {
                    MoveOutcome::Pushed if self.meta.sound_enabled => sound::play(SoundEffect::Place),
                    MoveOutcome::Blocked if self.meta.sound_enabled => sound::play(SoundEffect::Error),
                    MoveOutcome::Won => {
                        self.meta.record_steps(self.sokoban.level_key(), self.sokoban.steps);
                        if self.meta.sound_enabled {
                            sound::play(SoundEffect::Win);
                        }
                    }
                    _ => {}
                }
            }
            Message::SokoUndo => {
                self.sokoban.undo();
            }
            Message::SokoRedo => {
                self.sokoban.redo();
            }
            Message::SokoReset => {
                self.sokoban.reset();
            }
            Message::SokoBackToLevels => {
                self.soko_phase = SokoShellPhase::LevelSelection;
            }
            Message::DismissDeadlockNudge => {
                self.tiling.show_deadlock_nudge = false;
            }
        }
        Task::none()
    }

    /// Record a Memory level completion via the single meta entry point. The
    /// hint-max is derived from `hint_tier` (0-3) and `auto_solved` (L4).
    fn complete_memory_level(&mut self) {
        let hint_max = if self.memory.auto_solved {
            Some(HintLevel::L4)
        } else {
            match self.memory.hint_tier {
                0 => None,
                1 => Some(HintLevel::L1),
                2 => Some(HintLevel::L2),
                _ => Some(HintLevel::L3),
            }
        };
        let report = CompletionReport {
            level_key: self.memory.mode_key(),
            elapsed_secs: self.memory.elapsed_secs,
            hint_count: self.memory.hint_count as u32,
            hint_max,
            tier: self.meta.tier,
        };
        self.meta.complete_level(report);
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Win);
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        if self.on_home {
            return self.view_collection_home();
        }
        if self.pattern_select {
            return self.view_pattern_select();
        }
        if self.active_game == GameKind::Memory {
            return match self.memory.phase {
                MemoryPhase::DifficultySelection => self.view_memory_difficulty_select(),
                MemoryPhase::Preview | MemoryPhase::Playing => self.view_memory_playing(),
                MemoryPhase::Won => self.view_memory_won(),
            };
        }
        if self.active_game == GameKind::Sokoban {
            return match self.soko_phase {
                SokoShellPhase::LevelSelection => self.view_sokoban_level_select(),
                SokoShellPhase::InGame => {
                    if self.sokoban.phase == SokobanPhase::Won {
                        self.view_sokoban_won()
                    } else {
                        self.view_sokoban_playing()
                    }
                }
            };
        }
        match self.tiling.phase {
            GamePhase::ModeSelection => self.view_mode_selection(),
            GamePhase::Tutorial(_) => self.view_tutorial(),
            GamePhase::Playing => self.view_playing(),
            GamePhase::Won => self.view_won(),
        }
    }

    pub fn should_show_tutorial() -> bool {
        dirs::data_dir()
            .map(|d| !d.join("logic-wood-puzzle").join("tutorial_done").exists())
            .unwrap_or(false)
    }

    fn mark_tutorial_done() {
        if let Some(dir) = dirs::data_dir().map(|d| d.join("logic-wood-puzzle")) {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("tutorial_done"), "1");
        }
    }

    fn view_tutorial(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let step_key = match self.tiling.phase {
            GamePhase::Tutorial(TutorialStep::Welcome) => I18nKey::TutorialWelcome,
            GamePhase::Tutorial(TutorialStep::Rotate) => I18nKey::TutorialRotate,
            GamePhase::Tutorial(TutorialStep::Remove) => I18nKey::TutorialRemove,
            GamePhase::Tutorial(TutorialStep::Hint) => I18nKey::TutorialHint,
            GamePhase::Tutorial(TutorialStep::Ready) => I18nKey::TutorialReady,
            _ => I18nKey::TutorialWelcome,
        };
        let step_num = match self.tiling.phase {
            GamePhase::Tutorial(TutorialStep::Welcome) => 1,
            GamePhase::Tutorial(TutorialStep::Rotate) => 2,
            GamePhase::Tutorial(TutorialStep::Remove) => 3,
            GamePhase::Tutorial(TutorialStep::Hint) => 4,
            GamePhase::Tutorial(TutorialStep::Ready) => 5,
            _ => 1,
        };
        let progress = format!("{step_num} / 5");
        let is_last = matches!(self.tiling.phase, GamePhase::Tutorial(TutorialStep::Ready));
        let next_label = if is_last {
            I18n::t(lang, I18nKey::TutorialReady)
        } else {
            I18n::t(lang, I18nKey::TutorialNext)
        };

        let content = column![
            text(I18n::t(lang, I18nKey::Title))
                .size(32)
                .color(Color::from_rgb(0.2, 0.22, 0.28)),
            text(progress).size(14).color(Color::from_rgb(0.5, 0.52, 0.56)),
            text(I18n::t(lang, step_key))
                .size(18)
                .color(Color::from_rgb(0.3, 0.32, 0.38)),
            button(text(next_label).size(16))
                .padding([10, 24])
                .on_press(Message::TutorialNext),
            button(text(I18n::t(lang, I18nKey::TutorialSkip)).size(13))
                .padding([6, 14])
                .on_press(Message::TutorialSkip),
        ]
        .spacing(16)
        .align_x(iced::Alignment::Center);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into()
    }

    fn view_collection_home(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mut content = column![
            text(I18n::t(lang, I18nKey::Title))
                .size(38)
                .color(Color::from_rgb(0.2, 0.22, 0.28)),
            text(I18n::t(lang, I18nKey::SelectGame))
                .size(18)
                .color(Color::from_rgb(0.45, 0.47, 0.52)),
        ]
        .spacing(14)
        .align_x(iced::Alignment::Center);

        let levels_label = I18n::t(lang, I18nKey::Levels);
        for plugin in self.meta.registry.all() {
            let name = plugin.display_name();
            let n = plugin.level_list().len();
            let detail = format!("{n} {levels_label}");
            let btn = button(
                column![
                    text(name).size(18),
                    text(detail).size(13).color(Color::from_rgb(0.5, 0.52, 0.56))
                ]
                .spacing(2)
                .align_x(iced::Alignment::Center),
            )
            .padding([14, 36])
            .on_press(Message::SelectGame(plugin.id()));
            content = content.push(btn);
        }

        let has_save = MetaState::data_dir_has_save();
        if has_save {
            content = content.push(
                button(text(I18n::t(lang, I18nKey::Continue)).size(16))
                    .padding([10, 24])
                    .on_press(Message::LoadGame),
            );
        }

        content = content.push(btn_lang_button(lang));

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into()
    }

    fn view_mode_selection(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let has_save = MetaState::data_dir_has_save();

        let game_label = self
            .meta
            .registry
            .get(GameKind::Tiling)
            .map(|plugin| plugin.display_name().to_string())
            .unwrap_or_default();

        let btn_full = button(text(I18n::t(lang, I18nKey::FullBoard)).size(16))
            .padding([10, 24])
            .on_press(Message::SelectMode(GameMode::FullBoard));
        let btn_ladder = button(text(I18n::t(lang, I18nKey::Ladder)).size(16))
            .padding([10, 24])
            .on_press(Message::SelectMode(GameMode::Ladder(LadderLevel::Level1)));
        let btn_free = button(text(I18n::t(lang, I18nKey::FreePlay)).size(16))
            .padding([10, 24])
            .on_press(Message::SelectMode(GameMode::FreePlay));
        let btn_creative = button(text(I18n::t(lang, I18nKey::Creative)).size(16))
            .padding([10, 24])
            .on_press(Message::ShowPatternSelect);
        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));
        let btn_back = button(text(back_label).size(13))
            .padding([6, 14])
            .on_press(Message::BackToHome);
        let btn_lang = button(text(I18n::t(lang, I18nKey::LangToggle)).size(13))
            .padding([6, 14])
            .on_press(Message::ToggleLanguage);

        let mut content = column![
            text(game_label).size(28).color(Color::from_rgb(0.2, 0.22, 0.28)),
            text(I18n::t(lang, I18nKey::SelectMode))
                .size(18)
                .color(Color::from_rgb(0.45, 0.47, 0.52)),
            btn_full,
            btn_ladder,
            btn_free,
            btn_creative,
        ]
        .spacing(18)
        .align_x(iced::Alignment::Center);

        if has_save {
            let btn_load = button(text(I18n::t(lang, I18nKey::Continue)).size(16))
                .padding([10, 24])
                .on_press(Message::LoadGame);
            content = content.push(btn_load);
        }
        content = content.push(btn_lang);
        content = content.push(btn_back);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into()
    }

    // === Memory Match views ===

    fn view_memory_difficulty_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let diffs = [
            MemoryDifficulty::Beginner,
            MemoryDifficulty::Easy,
            MemoryDifficulty::Medium,
            MemoryDifficulty::Hard,
        ];
        let buttons: Vec<Element<'_, Message>> = diffs
            .iter()
            .map(|&d| {
                let label = MemoryI18n::t(
                    lang,
                    match d {
                        MemoryDifficulty::Beginner => MemoryI18nKey::Beginner,
                        MemoryDifficulty::Easy => MemoryI18nKey::Easy,
                        MemoryDifficulty::Medium => MemoryI18nKey::Medium,
                        MemoryDifficulty::Hard => MemoryI18nKey::Hard,
                    },
                );
                button(text(label).size(16))
                    .padding([10, 24])
                    .on_press(Message::MemorySelectDifficulty(d))
                    .into()
            })
            .collect();
        let btn_back: Element<'_, Message> = button(text(I18n::t(lang, I18nKey::Back)).size(13))
            .padding([6, 14])
            .on_press(Message::MemoryBackToGames)
            .into();

        let mut content = column![
            text(MemoryI18n::t(lang, MemoryI18nKey::Title))
                .size(32)
                .color(Color::from_rgb(0.2, 0.22, 0.28)),
            text(MemoryI18n::t(lang, MemoryI18nKey::SelectDifficulty))
                .size(18)
                .color(Color::from_rgb(0.45, 0.47, 0.52)),
        ]
        .spacing(18)
        .align_x(iced::Alignment::Center);
        for b in buttons {
            content = content.push(b);
        }
        content = content.push(btn_back);
        content = content.push(btn_lang_button(lang));

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into()
    }

    fn view_memory_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let pairs = self.memory.difficulty.pairs();
        // Hide timer during Preview (PRD §5.3: timer not meaningful until play).
        let timer_str = if self.memory.phase == MemoryPhase::Preview {
            "Preview".to_string()
        } else {
            format!("{:.0}s", self.memory.elapsed_secs)
        };
        let stats = format!(
            "{}: {}/{}   {}: {}   {}: {}",
            MemoryI18n::t(lang, MemoryI18nKey::Pairs),
            self.memory.matched_pairs,
            pairs,
            MemoryI18n::t(lang, MemoryI18nKey::HintsUsed),
            self.memory.hint_count,
            MemoryI18n::t(lang, MemoryI18nKey::Time),
            timer_str,
        );
        let hint_label = format!("\u{2728} {}", MemoryI18n::t(lang, MemoryI18nKey::Hint));
        let reset_label = format!("\u{1F504} {}", MemoryI18n::t(lang, MemoryI18nKey::Reset));
        let back_label = format!("\u{2190} {}", MemoryI18n::t(lang, MemoryI18nKey::Back));

        let header = row![
            text(MemoryI18n::t(lang, MemoryI18nKey::Title))
                .size(18)
                .color(Color::from_rgb(0.25, 0.27, 0.32)),
            text(stats).size(14).color(Color::from_rgb(0.35, 0.37, 0.42)),
            button(text(hint_label).size(13))
                .padding([6, 14])
                .on_press(Message::MemoryHint),
            button(text(reset_label).size(13))
                .padding([6, 14])
                .on_press(Message::MemoryReset),
            button(text(back_label).size(13))
                .padding([6, 14])
                .on_press(Message::MemoryBackToGames),
            btn_lang_button(lang),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);

        let cw = self.memory_canvas_width();
        let ch = self.memory_canvas_height();
        let game_canvas: Canvas<&PuzzleApp, Message> = canvas(self as &PuzzleApp)
            .width(Length::Fixed(cw))
            .height(Length::Fixed(ch));

        let content = column![header, game_canvas].spacing(8).padding(20);

        container(content).width(Length::Fill).height(Length::Fill).into()
    }

    fn view_memory_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let stars = self.memory.compute_stars();
        let star_str = "\u{2605}".repeat(stars as usize);
        let time_str = format!(
            "{}: {:.0}s",
            MemoryI18n::t(lang, MemoryI18nKey::Time),
            self.memory.elapsed_secs
        );
        let play_again = format!("\u{1F504} {}", MemoryI18n::t(lang, MemoryI18nKey::Reset));
        let back_label = format!("\u{2190} {}", MemoryI18n::t(lang, MemoryI18nKey::Back));

        let content = column![
            text(MemoryI18n::t(lang, MemoryI18nKey::Congrats))
                .size(28)
                .color(Color::from_rgb(0.2, 0.22, 0.28)),
            text(star_str).size(40).color(Color::from_rgb(0.9, 0.75, 0.2)),
            text(time_str).size(16).color(Color::from_rgb(0.4, 0.42, 0.48)),
            button(text(play_again).size(16))
                .padding([10, 24])
                .on_press(Message::MemorySelectDifficulty(self.memory.difficulty)),
            button(text(back_label).size(13))
                .padding([6, 14])
                .on_press(Message::MemoryBackToGames),
        ]
        .spacing(16)
        .align_x(iced::Alignment::Center);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into()
    }

    fn memory_canvas_width(&self) -> f32 {
        let gap = 6.0;
        let grid_w = self.memory.cols as f32 * (draw::MEM_CARD_SIZE + gap);
        draw::MEM_GRID_OFFSET_X * 2.0 + grid_w
    }

    fn memory_canvas_height(&self) -> f32 {
        let gap = 6.0;
        let grid_h = self.memory.rows as f32 * (draw::MEM_CARD_SIZE + gap);
        draw::MEM_GRID_OFFSET_Y * 2.0 + grid_h
    }

    // === Sokoban views ===

    fn view_sokoban_level_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;

        let mut content = column![
            text(SokoI18n::t(lang, SokoI18nKey::Title))
                .size(32)
                .color(Color::from_rgb(0.2, 0.22, 0.28)),
            text(SokoI18n::t(lang, SokoI18nKey::SelectLevel))
                .size(18)
                .color(Color::from_rgb(0.45, 0.47, 0.52)),
        ]
        .spacing(14)
        .align_x(iced::Alignment::Center);

        for level in sokoban::level::library() {
            let label = format!("{}: {}", level.name, level.key);
            let btn = button(text(label).size(15))
                .padding([8, 20])
                .on_press(Message::SokoSelectLevel(level.key.clone()));
            content = content.push(btn);
        }

        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));
        content = content.push(
            button(text(back_label).size(13))
                .padding([6, 14])
                .on_press(Message::BackToHome),
        );
        content = content.push(btn_lang_button(lang));

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into()
    }

    fn view_sokoban_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;

        let stats = format!(
            "{}: {}   {}: {}",
            SokoI18n::t(lang, SokoI18nKey::Steps),
            self.sokoban.steps,
            SokoI18n::t(lang, SokoI18nKey::Par),
            self.sokoban.par().unwrap_or(0),
        );
        let undo_label = format!("\u{21A9} {}", SokoI18n::t(lang, SokoI18nKey::Undo));
        let redo_label = format!("\u{21AA} {}", SokoI18n::t(lang, SokoI18nKey::Redo));
        let reset_label = format!("\u{1F504} {}", SokoI18n::t(lang, SokoI18nKey::Reset));
        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));

        let header = row![
            text(SokoI18n::t(lang, SokoI18nKey::Title))
                .size(18)
                .color(Color::from_rgb(0.25, 0.27, 0.32)),
            text(stats).size(14).color(Color::from_rgb(0.35, 0.37, 0.42)),
            button(text(undo_label).size(13))
                .padding([6, 14])
                .on_press(Message::SokoUndo),
            button(text(redo_label).size(13))
                .padding([6, 14])
                .on_press(Message::SokoRedo),
            button(text(reset_label).size(13))
                .padding([6, 14])
                .on_press(Message::SokoReset),
            button(text(back_label).size(13))
                .padding([6, 14])
                .on_press(Message::BackToHome),
            btn_lang_button(lang),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);

        let cw = self.sokoban_canvas_width();
        let ch = self.sokoban_canvas_height();
        let game_canvas: Canvas<&PuzzleApp, Message> = canvas(self as &PuzzleApp)
            .width(Length::Fixed(cw))
            .height(Length::Fixed(ch));

        let controls = text(SokoI18n::t(lang, SokoI18nKey::Controls))
            .size(12)
            .color(Color::from_rgb(0.5, 0.52, 0.56));

        let content = column![header, controls, game_canvas].spacing(8).padding(20);

        container(content).width(Length::Fill).height(Length::Fill).into()
    }

    fn view_sokoban_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;

        let steps_str = format!(
            "{}: {}   {}: {}",
            SokoI18n::t(lang, SokoI18nKey::Steps),
            self.sokoban.steps,
            SokoI18n::t(lang, SokoI18nKey::Par),
            self.sokoban.par().unwrap_or(0),
        );
        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));

        let content = column![
            text(SokoI18n::t(lang, SokoI18nKey::Won))
                .size(28)
                .color(Color::from_rgb(0.18, 0.55, 0.34)),
            text(steps_str).size(16).color(Color::from_rgb(0.35, 0.37, 0.42)),
            button(text(SokoI18n::t(lang, SokoI18nKey::SelectLevel)).size(16))
                .padding([10, 24])
                .on_press(Message::SokoBackToLevels),
            button(text(back_label).size(13))
                .padding([6, 14])
                .on_press(Message::BackToHome),
        ]
        .spacing(16)
        .align_x(iced::Alignment::Center);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into()
    }

    fn sokoban_canvas_width(&self) -> f32 {
        sokoban::SOKO_BOARD_OFFSET_X * 2.0 + self.sokoban.level.width as f32 * sokoban::SOKO_CELL_SIZE
    }

    fn sokoban_canvas_height(&self) -> f32 {
        sokoban::SOKO_BOARD_OFFSET_Y * 2.0 + self.sokoban.level.height as f32 * sokoban::SOKO_CELL_SIZE
    }

    fn view_pattern_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mut content = column![
            text(I18n::t(lang, I18nKey::Creative))
                .size(32)
                .color(Color::from_rgb(0.2, 0.22, 0.28)),
            text(I18n::t(lang, I18nKey::SelectPattern))
                .size(16)
                .color(Color::from_rgb(0.45, 0.47, 0.52)),
        ]
        .spacing(14)
        .align_x(iced::Alignment::Center);

        for pattern in CreativePattern::all() {
            let name = pattern.name(lang);
            let btn = button(text(name).size(15))
                .padding([8, 20])
                .on_press(Message::SelectCreativePattern(pattern));
            content = content.push(btn);
        }

        let btn_back = button(text(I18n::t(lang, I18nKey::Back)).size(13))
            .padding([6, 14])
            .on_press(Message::BackFromPatternSelect);
        content = content.push(btn_back);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into()
    }

    fn view_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mode_label = match &self.tiling.mode {
            GameMode::FullBoard => I18n::t(lang, I18nKey::FullChallenge).to_string(),
            GameMode::Ladder(level) => {
                let lvl = I18n::level_name(lang, level);
                format!("{} - {lvl}", I18n::t(lang, I18nKey::Ladder))
            }
            GameMode::FreePlay => {
                if let Some(ref pattern) = self.tiling.creative_pattern {
                    format!("{} - {}", I18n::t(lang, I18nKey::Creative), pattern.name(lang))
                } else {
                    I18n::t(lang, I18nKey::Free).to_string()
                }
            }
        };
        let timer_str = self.tiling.format_elapsed();
        let best_str = self.tiling.best_time_for_current(&self.meta).map(|t| {
            let s = t as u64;
            format!("{} {:02}:{:02}", I18n::t(lang, I18nKey::BestTime), s / 60, s % 60)
        });
        let mut header = row![
            text(mode_label).size(18).color(Color::from_rgb(0.25, 0.27, 0.32)),
            text(timer_str).size(16).color(Color::from_rgb(0.35, 0.37, 0.42)),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        if let Some(best) = best_str {
            header = header.push(text(best).size(12).color(Color::from_rgb(0.5, 0.52, 0.56)));
        }
        let undo_label = format!("\u{21A9} {}", I18n::t(lang, I18nKey::Undo));
        let redo_label = format!("\u{21AA} {}", I18n::t(lang, I18nKey::Redo));
        let hint_label = format!("\u{2728} {}", I18n::t(lang, I18nKey::Hint));
        let settings_label = "\u{2699}";
        header =
            header
                .push(
                    button(text(undo_label).size(13))
                        .padding([6, 14])
                        .on_press(Message::Undo),
                )
                .push(
                    button(text(redo_label).size(13))
                        .padding([6, 14])
                        .on_press(Message::Redo),
                )
                .push(button(text(hint_label).size(13)).padding([6, 14]).on_press_maybe(
                    if self.solver_task.is_some() {
                        None
                    } else {
                        Some(Message::RequestHint)
                    },
                ))
                .push(
                    button(text(settings_label).size(13))
                        .padding([6, 14])
                        .on_press(Message::ToggleSettings),
                );

        let placed = self.tiling.board.placed_blocks.len();
        let remaining = self.tiling.tray_blocks.len();
        let placed_area: usize = self
            .tiling
            .board
            .placed_blocks
            .iter()
            .map(|pb| pb.block.cells.len())
            .sum();
        let total_area = self.tiling.active_area();
        let stats_str = format!(
            "{}: {placed} ({placed_area}/{total_area})  {}: {remaining}  {}: {}  {}: {}",
            I18n::t(lang, I18nKey::PlacedCount),
            I18n::t(lang, I18nKey::Remaining),
            I18n::t(lang, I18nKey::Attempts),
            self.tiling.attempt_count,
            I18n::t(lang, I18nKey::HintsUsed),
            self.tiling.hint_count,
        );
        let sound_label = if self.meta.sound_enabled {
            I18n::t(lang, I18nKey::SoundOn)
        } else {
            I18n::t(lang, I18nKey::SoundOff)
        };
        let info_row = row![text(stats_str).size(12).color(Color::from_rgb(0.45, 0.47, 0.52)),]
            .spacing(8)
            .align_y(iced::Alignment::Center);

        let settings_row: Element<'_, Message> = if self.show_settings {
            let reset_label = format!("\u{1F504} {}", I18n::t(lang, I18nKey::Reset));
            let new_game_label = format!("\u{1F195} {}", I18n::t(lang, I18nKey::NewGame));
            let solve_label = format!("\u{1F511} {}", I18n::t(lang, I18nKey::Solution));
            row![
                button(text(reset_label).size(12))
                    .padding([4, 10])
                    .on_press(Message::Reset),
                button(text(new_game_label).size(12))
                    .padding([4, 10])
                    .on_press(Message::NewGame),
                button(text(solve_label).size(12))
                    .padding([4, 10])
                    .on_press_maybe(if self.solver_task.is_some() {
                        None
                    } else {
                        Some(Message::RequestSolution)
                    }),
                button(text(sound_label).size(12))
                    .padding([4, 10])
                    .on_press(Message::ToggleSound),
                button(text(I18n::t(lang, I18nKey::LangToggle)).size(12))
                    .padding([4, 10])
                    .on_press(Message::ToggleLanguage),
                button(text("?").size(12))
                    .padding([4, 10])
                    .on_press(Message::ToggleHelp),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center)
            .into()
        } else {
            text("").size(1).into()
        };

        let hint_text = text(I18n::t(lang, I18nKey::Controls))
            .size(12)
            .color(Color::from_rgb(0.5, 0.52, 0.56));
        let status_row: Element<'_, Message> = if let Some(ref task) = self.solver_task {
            self.view_solver_indicator(lang, task)
        } else if let Some(ref msg) = self.tiling.status_message {
            text(msg.as_str())
                .size(13)
                .color(Color::from_rgb(0.85, 0.25, 0.25))
                .into()
        } else {
            text("").size(13).into()
        };
        let canvas_width = self.canvas_total_width();
        let canvas_height = self.canvas_total_height();
        let game_canvas: Canvas<&PuzzleApp, Message> = canvas(self as &PuzzleApp)
            .width(Length::Fixed(canvas_width))
            .height(Length::Fixed(canvas_height));

        let content = column![header, info_row, settings_row, hint_text, status_row, game_canvas]
            .spacing(6)
            .padding(20);

        if self.meta.show_help {
            let help_panel = container(
                container(
                    column![
                        text(I18n::t(lang, I18nKey::HelpTitle))
                            .size(15)
                            .color(Color::from_rgb(0.25, 0.27, 0.32)),
                        text(I18n::t(lang, I18nKey::HelpContent))
                            .size(13)
                            .color(Color::from_rgb(0.4, 0.42, 0.48)),
                    ]
                    .spacing(6),
                )
                .padding(12)
                .style(|_theme: &Theme| container::Style {
                    background: Some(iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.92))),
                    border: iced::Border {
                        color: Color::from_rgba(0.8, 0.8, 0.85, 0.8),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    shadow: iced::Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.1),
                        offset: iced::Vector::new(0.0, 2.0),
                        blur_radius: 8.0,
                    },
                    ..Default::default()
                }),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Right)
            .padding(iced::Padding {
                top: 80.0,
                right: 30.0,
                bottom: 0.0,
                left: 0.0,
            });

            let stack = iced::widget::stack![container(content).width(Length::Fill).height(Length::Fill), help_panel,];
            stack.into()
        } else if self.meta.show_break_reminder {
            let reminder_panel = container(
                container(
                    column![
                        text(I18n::t(lang, I18nKey::BreakReminder))
                            .size(16)
                            .color(Color::from_rgb(0.25, 0.27, 0.32)),
                        button(text(I18n::t(lang, I18nKey::BreakContinue)).size(14))
                            .padding([8, 20])
                            .on_press(Message::DismissBreakReminder),
                    ]
                    .spacing(12)
                    .align_x(iced::Alignment::Center),
                )
                .padding(20)
                .style(|_theme: &Theme| container::Style {
                    background: Some(iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.95))),
                    border: iced::Border {
                        color: Color::from_rgba(0.7, 0.8, 0.9, 0.8),
                        width: 1.5,
                        radius: 12.0.into(),
                    },
                    shadow: iced::Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.15),
                        offset: iced::Vector::new(0.0, 4.0),
                        blur_radius: 16.0,
                    },
                    ..Default::default()
                }),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center);

            let stack = iced::widget::stack![
                container(content).width(Length::Fill).height(Length::Fill),
                reminder_panel,
            ];
            stack.into()
        } else if self.tiling.show_deadlock_nudge {
            let nudge_text = nudge_key(self.meta.tier)
                .map(|k| I18n::t(lang, k).to_string())
                .unwrap_or_default();
            let nudge_panel = container(
                container(
                    column![
                        text(format!("\u{1F4A1} {nudge_text}"))
                            .size(15)
                            .color(Color::from_rgb(0.25, 0.27, 0.32)),
                        button(text(I18n::t(lang, I18nKey::NudgeDismiss)).size(13))
                            .padding([6, 16])
                            .on_press(Message::DismissDeadlockNudge),
                    ]
                    .spacing(10)
                    .align_x(iced::Alignment::Center),
                )
                .padding(16)
                .style(|_theme: &Theme| container::Style {
                    background: Some(iced::Background::Color(Color::from_rgba(1.0, 0.96, 0.82, 0.96))),
                    border: iced::Border {
                        color: Color::from_rgba(0.85, 0.70, 0.20, 0.8),
                        width: 1.5,
                        radius: 12.0.into(),
                    },
                    shadow: iced::Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.12),
                        offset: iced::Vector::new(0.0, 3.0),
                        blur_radius: 12.0,
                    },
                    ..Default::default()
                }),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .padding(iced::Padding {
                top: 72.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            });

            let stack = iced::widget::stack![container(content).width(Length::Fill).height(Length::Fill), nudge_panel,];
            stack.into()
        } else {
            container(content).width(Length::Fill).height(Length::Fill).into()
        }
    }

    fn view_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let canvas_width = self.canvas_total_width();
        let canvas_height = self.canvas_total_height();
        let game_canvas: Canvas<&PuzzleApp, Message> = canvas(self as &PuzzleApp)
            .width(Length::Fixed(canvas_width))
            .height(Length::Fixed(canvas_height));
        let congrats = text(I18n::t(lang, I18nKey::Congrats))
            .size(26)
            .color(Color::from_rgb(0.18, 0.55, 0.34));
        let time_str = self.tiling.format_elapsed();
        let time_text = text(time_str).size(18).color(Color::from_rgb(0.35, 0.37, 0.42));
        let mut btns = row![button(text(I18n::t(lang, I18nKey::NewGame)).size(15))
            .padding([8, 20])
            .on_press(Message::NewGame),]
        .spacing(12);
        if let GameMode::Ladder(ref level) = self.tiling.mode {
            if *level != LadderLevel::Level5 {
                btns = row![
                    button(text(I18n::t(lang, I18nKey::NextLevel)).size(15))
                        .padding([8, 20])
                        .on_press(Message::NextLevel),
                    button(text(I18n::t(lang, I18nKey::NewGame)).size(15))
                        .padding([8, 20])
                        .on_press(Message::NewGame),
                ]
                .spacing(12);
            }
        }
        let content = column![congrats, time_text, btns, game_canvas]
            .spacing(12)
            .padding(20)
            .align_x(iced::Alignment::Center);
        container(content).width(Length::Fill).height(Length::Fill).into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        use std::time::Duration;
        let need_anim = self.tiling.place_anim.is_some() || self.tiling.win_anim.is_some();
        let need_timer = self.tiling.phase == GamePhase::Playing;
        let need_solver_spinner = self.solver_task.is_some();

        let mut subs: Vec<Subscription<Message>> = Vec::new();
        if need_anim {
            subs.push(iced::time::every(Duration::from_millis(16)).map(|_| Message::Tick));
        } else if need_timer {
            subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
        }
        if need_solver_spinner {
            subs.push(iced::time::every(Duration::from_millis(120)).map(|_| Message::SolverTick));
        }
        if !self.on_home {
            subs.push(keyboard::on_key_press(|key, _mods| {
                if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                    Some(Message::BackToHome)
                } else {
                    None
                }
            }));
        }
        if subs.is_empty() {
            Subscription::none()
        } else {
            Subscription::batch(subs)
        }
    }

    /// Flip the cancel flag and drop the local task handle; any *Done message
    /// arriving afterwards is no-op'd because its token no longer matches.
    fn cancel_active_solver(&mut self) {
        if let Some(task) = self.solver_task.take() {
            task.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn is_active_solver_token(&self, token: u64) -> bool {
        self.solver_task.as_ref().is_some_and(|t| t.token == token)
    }

    /// Spawn a background solver task: clone board + remaining blocks, run via
    /// tokio::spawn_blocking, and deliver SolveDone/HintDone on completion.
    fn spawn_solver_task(&mut self, kind: SolverKind) -> Task<Message> {
        self.solver_token_seq = self.solver_token_seq.wrapping_add(1);
        let token = self.solver_token_seq;

        let cancel: CancelFlag = Arc::new(AtomicBool::new(false));
        self.solver_task = Some(SolverTaskState {
            token,
            kind,
            cancel: Arc::clone(&cancel),
            started_at: Instant::now(),
            tick_count: 0,
        });

        let board = self.tiling.board.clone();
        let remaining: Vec<(usize, Block)> = self.tiling.tray_blocks.clone();
        let cancel_for_task = Arc::clone(&cancel);

        let fut = async move {
            let join_result = tokio::task::spawn_blocking(move || {
                let outcome = match kind {
                    SolverKind::Hint => Solver::hint_cancellable(&board, &remaining, &cancel_for_task),
                    SolverKind::Solve => Solver::solve_cancellable(&board, &remaining, &cancel_for_task),
                };
                SolveResult::from(outcome)
            })
            .await;

            // spawn_blocking returns Err only on thread panic; treat as Cancelled
            // so the UI never crashes.
            join_result.unwrap_or(SolveResult::Cancelled)
        };

        match kind {
            SolverKind::Hint => Task::perform(fut, move |result| Message::HintDone { token, result }),
            SolverKind::Solve => Task::perform(fut, move |result| Message::SolveDone { token, result }),
        }
    }

    fn view_solver_indicator(&self, lang: &crate::core::Language, task: &SolverTaskState) -> Element<'_, Message> {
        let dots = match task.tick_count % 4 {
            0 => "",
            1 => ".",
            2 => "..",
            _ => "...",
        };
        let kind_label = match task.kind {
            SolverKind::Hint => I18n::t(lang, I18nKey::Hint),
            SolverKind::Solve => I18n::t(lang, I18nKey::Solution),
        };
        let elapsed_ms = task.started_at.elapsed().as_millis();
        let label = format!(
            "\u{23F3} {} ({}){}  {}ms",
            I18n::t(lang, I18nKey::Solving),
            kind_label,
            dots,
            elapsed_ms
        );
        let cancel_label = format!("\u{2715} {}", I18n::t(lang, I18nKey::Cancel));
        row![
            text(label).size(13).color(Color::from_rgb(0.25, 0.45, 0.75)),
            button(text(cancel_label).size(12))
                .padding([4, 12])
                .on_press(Message::CancelSolver),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center)
        .into()
    }

    fn canvas_total_width(&self) -> f32 {
        let board_w = self.tiling.board.active_cols as f32 * CELL_SIZE;
        BOARD_OFFSET_X + board_w + TRAY_OFFSET_X + TRAY_COLUMNS as f32 * TRAY_COL_WIDTH + 24.0
    }

    fn canvas_total_height(&self) -> f32 {
        let board_h = self.tiling.board.rows as f32 * CELL_SIZE;
        (BOARD_OFFSET_Y + board_h + 24.0).max(500.0)
    }

    /// Parse a canvas click into a Memory card-flip message. Converts cursor
    /// position to grid (row, col) → card index; ignores clicks outside the grid
    /// or when input is locked / not in Playing/Preview.
    fn memory_handle_event(
        &self,
        ev: canvas::Event,
        _bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = ev else {
            return (canvas::event::Status::Ignored, None);
        };
        let Some(pos) = cursor.position_in(_bounds) else {
            return (canvas::event::Status::Ignored, None);
        };
        if self.memory.input_locked {
            return (canvas::event::Status::Captured, None);
        }
        let gap = 6.0;
        let cs = draw::MEM_CARD_SIZE;
        let col = ((pos.x - draw::MEM_GRID_OFFSET_X) / (cs + gap)).floor() as i32;
        let row = ((pos.y - draw::MEM_GRID_OFFSET_Y) / (cs + gap)).floor() as i32;
        if col < 0 || row < 0 || col as usize >= self.memory.cols || row as usize >= self.memory.rows {
            return (canvas::event::Status::Ignored, None);
        }
        let idx = row as usize * self.memory.cols + col as usize;
        if idx >= self.memory.cards.len() {
            return (canvas::event::Status::Ignored, None);
        }
        (canvas::event::Status::Captured, Some(Message::MemoryFlipCard(idx)))
    }
}

/// Tier-differentiated dead-end message key (PM LOG-8 review point 1).
fn dead_end_key(tier: Tier) -> I18nKey {
    match tier {
        Tier::Sprout => I18nKey::DeadEndSprout,
        Tier::Artisan => I18nKey::DeadEndArtisan,
        Tier::Master => I18nKey::DeadEndMaster,
    }
}

/// Tier-differentiated deadlock-nudge message key. `None` for Master (never
/// nudged — `deadlock_threshold` returns `None` before the nudge fires).
fn nudge_key(tier: Tier) -> Option<I18nKey> {
    match tier {
        Tier::Sprout => Some(I18nKey::NudgeSprout),
        Tier::Artisan => Some(I18nKey::NudgeArtisan),
        Tier::Master => None,
    }
}

/// Shared language-toggle button used by both Tiling and Memory views.
fn btn_lang_button(lang: &crate::core::Language) -> Element<'static, Message> {
    button(text(I18n::t(lang, I18nKey::LangToggle)).size(13))
        .padding([6, 14])
        .on_press(Message::ToggleLanguage)
        .into()
}

impl canvas::Program<Message> for &PuzzleApp {
    type State = CanvasState;

    fn update(
        &self,
        state: &mut CanvasState,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        if self.active_game == GameKind::Memory {
            return self.memory_handle_event(ev, bounds, cursor);
        }
        if self.active_game == GameKind::Sokoban {
            let (status, soko_msg) = self.sokoban.handle_event(&mut state.sokoban, ev, bounds, cursor);
            return (status, soko_msg.map(sokoban_message_to_ui));
        }
        self.tiling.handle_event(&mut state.tiling, ev, bounds, cursor)
    }

    fn mouse_interaction(
        &self,
        _state: &CanvasState,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.active_game == GameKind::Memory || self.active_game == GameKind::Sokoban {
            return mouse::Interaction::Pointer;
        }
        if self.tiling.dragging.is_some() {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        state: &CanvasState,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        draw::draw_wood_background(&mut frame, bounds.width, bounds.height);

        if self.active_game == GameKind::Memory {
            draw::draw_memory_grid(&mut frame, &self.memory);
            return vec![frame.into_geometry()];
        }
        if self.active_game == GameKind::Sokoban {
            draw::draw_sokoban_board(&mut frame, &self.sokoban);
            return vec![frame.into_geometry()];
        }

        let board = &self.tiling.board;
        let board_w = board.active_cols as f32 * CELL_SIZE;
        let board_h = board.rows as f32 * CELL_SIZE;

        draw::draw_wood_panel(&mut frame, BOARD_OFFSET_X, BOARD_OFFSET_Y, board_w, board_h);
        draw::draw_board_cells(&mut frame, board);
        draw::draw_creative_pattern(&mut frame, &self.tiling);
        draw::draw_grid_lines(&mut frame, board);
        draw::draw_invalid_flash(&mut frame, &state.tiling, board);
        draw::draw_place_animation(&mut frame, &self.tiling);

        if let Some(ref hint) = self.tiling.hint_highlight {
            draw::draw_hint_highlight(&mut frame, hint);
        }

        draw::draw_drag_preview(&mut frame, &self.tiling);

        let tray_x = self.tiling.tray_start_x();
        draw::draw_tray(&mut frame, &self.tiling, &self.meta, tray_x);

        draw::draw_win_particles(&mut frame, &self.tiling);

        vec![frame.into_geometry()]
    }
}

fn sokoban_message_to_ui(msg: sokoban::SokobanMessage) -> Message {
    match msg {
        sokoban::SokobanMessage::Move(d) | sokoban::SokobanMessage::ClickMove(d) => Message::SokoMove(d),
        sokoban::SokobanMessage::Undo => Message::SokoUndo,
        sokoban::SokobanMessage::Redo => Message::SokoRedo,
        sokoban::SokobanMessage::Reset => Message::SokoReset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(200))]

        #[test]
        fn prop_pixel_to_grid_snapping(
            px in 0.0f32..600.0,
            py in 0.0f32..300.0,
            cell_size in 10.0f32..100.0,
            rows in 1usize..=6,
            active_cols in 1usize..=12,
        ) {
            let result = snap_to_grid(px, py, cell_size, rows, active_cols);
            let expected_col = (px / cell_size).floor().max(0.0).min((active_cols as f32) - 1.0) as usize;
            let expected_row = (py / cell_size).floor().max(0.0).min((rows as f32) - 1.0) as usize;
            prop_assert_eq!(result.row, expected_row);
            prop_assert_eq!(result.col, expected_col);
            prop_assert!(result.row < rows);
            prop_assert!(result.col < active_cols);
        }
    }

    fn fresh_app() -> PuzzleApp {
        let mut app = PuzzleApp {
            tiling: TilingState::new(),
            memory: crate::games::memory::MemoryState::new(),
            sokoban: SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists"),
            soko_phase: SokoShellPhase::LevelSelection,
            active_game: GameKind::Tiling,
            on_home: false,
            meta: MetaState::new(),
            pattern_select: false,
            show_settings: false,
            solver_task: None,
            solver_token_seq: 0,
        };
        app.tiling.start_game(GameMode::FullBoard);
        app
    }

    // Token guard: stale SolveDone(Cancelled) from task A must NOT clobber active task B's state.
    // Reproduces the MUST FIX scenario: Solve → Cancel → Solve again → A's stale Cancelled arrives.
    #[test]
    fn solve_done_with_stale_token_is_ignored() {
        let mut app = fresh_app();

        // Spawn task A — drop the returned Task without polling, we only care about state.
        let _ = app.spawn_solver_task(SolverKind::Solve);
        let token_a = app.solver_task.as_ref().unwrap().token;

        // User clicks Cancel: cancel flag flipped, solver_task cleared.
        app.cancel_active_solver();
        assert!(app.solver_task.is_none());

        // User immediately clicks Solve again: spawn task B with a fresh, larger token.
        let _ = app.spawn_solver_task(SolverKind::Solve);
        let token_b = app.solver_task.as_ref().unwrap().token;
        assert_ne!(token_a, token_b, "tokens must be unique across spawns");

        // Task A's late Cancelled message arrives now.
        let _ = app.update(Message::SolveDone {
            token: token_a,
            result: SolveResult::Cancelled,
        });

        // Task B is still active; its state was NOT clobbered by A's stale message.
        assert!(
            app.solver_task.is_some(),
            "stale SolveDone from token A clobbered active task B"
        );
        assert_eq!(app.solver_task.as_ref().unwrap().token, token_b);
        assert!(
            app.tiling.status_message.is_none(),
            "stale Cancelled wrote 'Cancelled' status into B's UI",
        );
    }

    #[test]
    fn hint_done_with_stale_token_is_ignored() {
        let mut app = fresh_app();

        let _ = app.spawn_solver_task(SolverKind::Hint);
        let token_a = app.solver_task.as_ref().unwrap().token;
        app.cancel_active_solver();

        let _ = app.spawn_solver_task(SolverKind::Hint);
        let token_b = app.solver_task.as_ref().unwrap().token;

        let _ = app.update(Message::HintDone {
            token: token_a,
            result: SolveResult::NoSolution,
        });

        assert!(app.solver_task.is_some(), "task B was clobbered by stale HintDone");
        assert_eq!(app.solver_task.as_ref().unwrap().token, token_b);
    }

    // The matching token IS consumed: a result tagged with the active token clears solver_task.
    #[test]
    fn solve_done_with_active_token_is_consumed() {
        let mut app = fresh_app();
        let _ = app.spawn_solver_task(SolverKind::Solve);
        let token = app.solver_task.as_ref().unwrap().token;

        let _ = app.update(Message::SolveDone {
            token,
            result: SolveResult::Cancelled,
        });

        assert!(app.solver_task.is_none(), "active token result was not consumed");
        assert!(app.tiling.status_message.is_some());
    }

    // Board interaction must be no-op'd while a solver task is running: the
    // SolveDone handler applies against the spawn-time snapshot, so any mid-solve
    // mutation would diverge live state and corrupt the animation.
    #[test]
    fn board_interaction_is_blocked_while_solver_active() {
        let mut app = fresh_app();
        let _ = app.spawn_solver_task(SolverKind::Solve);
        let token = app.solver_task.as_ref().unwrap().token;
        let tray_before = app.tiling.tray_blocks.len();
        let placed_before = app.tiling.board.placed_blocks.len();

        for msg in [
            Message::EndDrag,
            Message::RotateBlock,
            Message::FlipBlock,
            Message::Undo,
            Message::Redo,
        ] {
            let _ = app.update(msg);
        }

        assert!(
            app.solver_task.is_some(),
            "solver task was cleared by a blocked message"
        );
        assert_eq!(app.solver_task.as_ref().unwrap().token, token);
        assert_eq!(app.tiling.tray_blocks.len(), tray_before, "tray mutated mid-solve");
        assert_eq!(
            app.tiling.board.placed_blocks.len(),
            placed_before,
            "board mutated mid-solve"
        );
    }

    // Non-board messages still flow while a solver is active.
    #[test]
    fn non_board_messages_flow_while_solver_active() {
        let mut app = fresh_app();
        let _ = app.spawn_solver_task(SolverKind::Solve);

        let _ = app.update(Message::ToggleSettings);
        assert!(app.show_settings, "ToggleSettings was blocked by the solver guard");
    }

    // --- Phase B game-picker tests ---

    #[test]
    fn back_to_home_sets_on_home_true() {
        let mut app = fresh_app();
        app.on_home = false;
        let _ = app.update(Message::BackToHome);
        assert!(app.on_home, "BackToHome must set on_home=true");
    }

    #[test]
    fn memory_back_to_games_goes_home_not_tiling() {
        let mut app = fresh_app();
        app.on_home = false;
        app.active_game = GameKind::Memory;
        let _ = app.update(Message::MemoryBackToGames);
        assert!(app.on_home, "MemoryBackToGames must go to collection home");
    }

    #[test]
    fn tiling_new_game_goes_home() {
        let mut app = fresh_app();
        app.on_home = false;
        app.tiling.phase = GamePhase::Won;
        let _ = app.update(Message::NewGame);
        assert!(app.on_home, "NewGame must return to collection home");
    }

    #[test]
    fn select_game_tiling_enters_mode_selection() {
        let mut app = fresh_app();
        app.on_home = true;
        let _ = app.update(Message::SelectGame(GameKind::Tiling));
        assert!(!app.on_home, "SelectGame must leave home");
        assert_eq!(app.active_game, GameKind::Tiling);
        assert_eq!(app.tiling.phase, GamePhase::ModeSelection);
    }

    #[test]
    fn select_game_sokoban_enters_level_selection() {
        let mut app = fresh_app();
        app.on_home = true;
        let _ = app.update(Message::SelectGame(GameKind::Sokoban));
        assert!(!app.on_home);
        assert_eq!(app.active_game, GameKind::Sokoban);
        assert_eq!(app.soko_phase, SokoShellPhase::LevelSelection);
    }

    #[test]
    fn soko_select_level_loads_state_and_enters_game() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::LevelSelection;
        let _ = app.update(Message::SokoSelectLevel("sokoban_beginner_1".into()));
        assert_eq!(app.soko_phase, SokoShellPhase::InGame);
        assert_eq!(app.sokoban.level_key(), "sokoban_beginner_1");
    }

    #[test]
    fn soko_move_wins_records_steps() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        // Intro 1 solution: R, U, L(push) wins.
        let _ = app.update(Message::SokoMove(Direction::Right));
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.best_steps("sokoban_intro_1"), Some(3));
    }

    #[test]
    fn soko_back_to_levels_from_won() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.sokoban.phase = SokobanPhase::Won;
        let _ = app.update(Message::SokoBackToLevels);
        assert_eq!(app.soko_phase, SokoShellPhase::LevelSelection);
    }

    #[test]
    fn collection_home_shows_all_registered_games() {
        let mut app = fresh_app();
        app.meta.registry = crate::meta::registry::Registry::new();
        app.meta.registry.register(Box::new(crate::games::tiling::TilingPlugin));
        app.meta.registry.register(Box::new(crate::games::memory::MemoryPlugin));
        app.meta
            .registry
            .register(Box::new(crate::games::sokoban::SokobanPlugin));
        let count = app.meta.registry.all().count();
        assert_eq!(count, 3, "registry must list all three games");
    }

    #[test]
    fn newly_registered_game_auto_appears_in_registry() {
        let mut registry = crate::meta::registry::Registry::new();
        registry.register(Box::new(crate::games::tiling::TilingPlugin));
        assert_eq!(registry.all().count(), 1);
        registry.register(Box::new(crate::games::memory::MemoryPlugin));
        assert_eq!(registry.all().count(), 2);
    }

    // Regression (reviewer must-fix #1): LoadGame from collection home loaded
    // the save into TilingState but left on_home=true, so the user was stuck
    // on the home screen. On successful load, must leave home + route to Tiling.
    #[test]
    fn load_game_from_home_leaves_home_on_success() {
        let mut app = PuzzleApp {
            tiling: TilingState::new(),
            memory: crate::games::memory::MemoryState::new(),
            sokoban: SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists"),
            soko_phase: SokoShellPhase::LevelSelection,
            active_game: GameKind::Sokoban,
            on_home: true,
            meta: MetaState::new(),
            pattern_select: false,
            show_settings: false,
            solver_task: None,
            solver_token_seq: 0,
        };
        // TilingState::new() starts in ModeSelection, not Playing — so if
        // phase becomes Playing after LoadGame, the load genuinely succeeded.
        assert_ne!(app.tiling.phase, GamePhase::Playing);
        let _ = app.update(Message::LoadGame);
        if app.tiling.phase == GamePhase::Playing {
            assert!(!app.on_home, "LoadGame must leave home on successful load");
            assert_eq!(app.active_game, GameKind::Tiling);
        } else {
            assert!(app.on_home, "LoadGame must stay home when no save exists");
        }
    }

    // Reviewer should-fix #2: returning to collection home must clear stale
    // UI flags (pattern_select / show_settings) so they don't leak across games.
    #[test]
    fn back_to_home_clears_stale_ui_flags() {
        let mut app = fresh_app();
        app.pattern_select = true;
        app.show_settings = true;
        let _ = app.update(Message::BackToHome);
        assert!(app.on_home);
        assert!(!app.pattern_select, "pattern_select must clear on BackToHome");
        assert!(!app.show_settings, "show_settings must clear on BackToHome");
    }

    // Regression: FreePlay (creative sandbox) must not award coins/stars when
    // a creative pattern is completed. Before the fix, the EndDrag handler
    // called complete_tiling_level unconditionally on is_win.
    #[test]
    fn freeplay_does_not_award_completion() {
        let mut app = fresh_app();
        app.tiling.start_game(GameMode::FreePlay);
        assert!(!app.awards_completion(true), "FreePlay must not award coins");

        app.tiling.start_game(GameMode::FullBoard);
        assert!(app.awards_completion(true), "FullBoard should award on win");
        assert!(!app.awards_completion(false), "no win = no award");
    }

    // LOG-8: RequestHint escalates L1→L2→L3 and charges via the meta seam.
    // At Artisan tier L1 is free, L2 costs 1, L3 costs 3.
    #[test]
    fn request_hint_escalates_and_charges_artisan() {
        let mut app = fresh_app();
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 5;

        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 1, "first click → L1");
        assert!(matches!(app.tiling.hint_highlight, Some(HintHighlight::Nudge { .. })));
        assert_eq!(app.meta.profile.coins, 5, "L1 free at Artisan");

        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 2, "second click → L2");
        assert!(matches!(
            app.tiling.hint_highlight,
            Some(HintHighlight::Direction { .. })
        ));
        assert_eq!(app.meta.profile.coins, 4, "L2 costs 1 at Artisan");

        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 3, "third click → L3");
        assert_eq!(app.meta.profile.coins, 1, "L3 costs 3 at Artisan");
        assert!(app.solver_task.is_some(), "L3 spawns the background solver");
    }

    // LOG-8 §9.3: FreePlay caps hints at L2 (no solve target) and disables L4.
    #[test]
    fn freeplay_caps_hints_at_l2_and_disables_solution() {
        let mut app = fresh_app();
        app.tiling.start_game(GameMode::FreePlay);

        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 1);
        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 2);
        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 2, "FreePlay caps hint escalation at L2");

        let _ = app.update(Message::RequestSolution);
        assert!(app.tiling.status_message.is_some(), "FreePlay disables L4");
        assert!(app.solver_task.is_none(), "no solver spawned in FreePlay");
    }

    // LOG-8 §3.2: behavioral-deadlock nudge fires once after the tier idle
    // threshold (Sprout = 15s), then stays one-shot until the next input.
    #[test]
    fn deadlock_nudge_fires_after_sprout_threshold() {
        use std::time::Duration;
        let mut app = fresh_app();
        app.tiling.last_input_time = Instant::now().checked_sub(Duration::from_secs(20));
        app.tiling.deadlock_nudge_shown = false;

        app.check_deadlock_nudge();
        assert!(app.tiling.deadlock_nudge_shown, "nudge fires after threshold");
        assert!(app.tiling.show_deadlock_nudge, "overlay shown");
        assert!(matches!(app.tiling.hint_highlight, Some(HintHighlight::Nudge { .. })));

        app.tiling.show_deadlock_nudge = false;
        app.check_deadlock_nudge();
        assert!(!app.tiling.show_deadlock_nudge, "nudge is one-shot per idle period");
    }

    // LOG-8 §3.2: Master tier never triggers a deadlock nudge.
    #[test]
    fn deadlock_nudge_never_fires_for_master() {
        use std::time::Duration;
        let mut app = fresh_app();
        app.meta.tier = Tier::Master;
        app.tiling.last_input_time = Instant::now().checked_sub(Duration::from_secs(999));

        app.check_deadlock_nudge();
        assert!(!app.tiling.deadlock_nudge_shown, "Master never nudges");
        assert!(!app.tiling.show_deadlock_nudge);
    }

    // LOG-8 §4: Master tier disables L4 (RequestSolution) via charge_hint.
    #[test]
    fn master_tier_disables_solution() {
        let mut app = fresh_app();
        app.meta.tier = Tier::Master;
        app.meta.profile.coins = 100;

        let _ = app.update(Message::RequestSolution);
        assert!(app.tiling.status_message.is_some(), "Master L4 disabled message");
        assert!(app.solver_task.is_none(), "no solver spawned at Master L4");
        assert_eq!(app.meta.profile.coins, 100, "no deduction when disabled");
    }

    // LOG-8 review should-fix #2: deadlock nudge must NOT fire while an L4
    // solution animation is playing (the user is watching auto-solve — a
    // "need help?" popup would be contradictory).
    #[test]
    fn deadlock_nudge_suppressed_during_solution_animation() {
        use std::time::Duration;
        let mut app = fresh_app();
        // Simulate a long-idle + an active solution animation.
        app.tiling.last_input_time = Instant::now().checked_sub(Duration::from_secs(999));
        app.tiling.solution_anim = Some(SolutionAnimation {
            steps: vec![],
            current_step: 0,
        });
        app.check_deadlock_nudge();
        assert!(
            !app.tiling.deadlock_nudge_shown,
            "nudge must not fire during L4 animation"
        );
        assert!(!app.tiling.show_deadlock_nudge);
    }

    // LOG-8 review should-fix #3: when a hint request downgrades to the
    // already-shown level (insufficient coins for the next tier), the user
    // must NOT be silently re-charged for the same hint. No deduction, no
    // hint_count bump, just a downgrade message.
    #[test]
    fn hint_downgrade_to_shown_level_does_not_recharge() {
        let mut app = fresh_app();
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 1; // L2 (cost 1) affordable; L3 (cost 3) → downgrade to L2

        // First click: L1 (free) → hint_level 1, coins unchanged (1).
        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 1);
        assert_eq!(app.meta.profile.coins, 1);
        assert_eq!(app.tiling.hint_count, 1);

        // Second click: requests L2 (cost 1) → resolves L2, charges 1 → coins 0.
        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 2);
        assert_eq!(app.meta.profile.coins, 0);
        assert_eq!(app.tiling.hint_count, 2);

        // Third click: requests L3 (cost 3) but only 0 coins → resolve_hint
        // downgrades to L1 (free). L1 < current hint_level(2) → downgrade
        // short-circuit: no charge, no hint_count bump, downgrade message.
        let coins_before = app.meta.profile.coins;
        let count_before = app.tiling.hint_count;
        let _ = app.update(Message::RequestHint);
        assert_eq!(app.meta.profile.coins, coins_before, "no re-charge on downgrade");
        assert_eq!(app.tiling.hint_count, count_before, "no hint_count bump on downgrade");
        assert_eq!(app.tiling.hint_level, 2, "level unchanged on downgrade");
        assert!(app.tiling.status_message.is_some(), "downgrade message shown");
    }
}
