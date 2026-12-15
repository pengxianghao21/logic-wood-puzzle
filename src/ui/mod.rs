// UI module: iced View layer, Canvas drawing, event routing.
// Design: hand-carved wood material system — logo #wood gradient, grain strokes,
// bevel + drop-shadow (see src/ui/draw.rs for material params).
//
// PuzzleApp holds MetaState (game-agnostic) + TilingState (tiling-specific).
// Canvas events are routed through the Game::handle_event trait.

mod draw;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use iced::widget::{button, canvas, column, container, row, scrollable, text, Canvas};
use iced::{keyboard, mouse, Color, Element, Length, Rectangle, Renderer, Subscription, Task, Theme};

use crate::core::{
    deadlock_threshold, hint_cost, resolve_hint, star_from_hint_max, CompletionReport, Game, GameKind, HintLevel,
    Language, ProgressionSink, Tier,
};
use crate::games::memory::{MemoryDifficulty, MemoryI18n, MemoryI18nKey, MemoryPhase, MemoryState};
use crate::games::sokoban::i18n::I18n as SokoI18n;
use crate::games::sokoban::i18n::I18nKey as SokoI18nKey;
use crate::games::sokoban::level::{Difficulty as SokoDifficulty, Direction};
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

// === Wood visual-system color palette (per docs/visual-tiling-reskin.md §1) ===
pub(super) const BG_TOP: Color = Color {
    r: 0.227, // #3A2318
    g: 0.137,
    b: 0.094,
    a: 1.0,
};
pub(super) const BG_BOTTOM: Color = Color {
    r: 0.165, // #2A160B
    g: 0.086,
    b: 0.043,
    a: 1.0,
};
pub(super) const WOOD_FRAME: Color = Color {
    r: 0.482, // #7B4B2A
    g: 0.294,
    b: 0.165,
    a: 1.0,
};
pub(super) const WOOD_RECESS: Color = Color {
    r: 0.361, // #5C3A22
    g: 0.227,
    b: 0.133,
    a: 1.0,
};
pub(super) const CELL_EMPTY_COLOR: Color = Color {
    r: 0.290, // #4A2F1E
    g: 0.184,
    b: 0.118,
    a: 0.85,
};
pub(super) const GRID_COLOR: Color = Color {
    r: 0.180, // #2E1A12
    g: 0.102,
    b: 0.071,
    a: 0.45,
};
pub(super) const SHADOW_COLOR: Color = Color {
    r: 0.165, // #2A160B
    g: 0.086,
    b: 0.043,
    a: 0.24,
};
pub(super) const TRAY_BG: Color = Color {
    r: 0.420, // #6B4429
    g: 0.267,
    b: 0.161,
    a: 1.0,
};
// Text colors for dark wood backgrounds (spec §14).
pub(super) const TEXT_CREAM: Color = Color {
    r: 0.957, // #F4E8D5
    g: 0.910,
    b: 0.835,
    a: 1.0,
};
pub(super) const TEXT_ERROR: Color = Color {
    r: 0.878, // #E08A6A
    g: 0.541,
    b: 0.416,
    a: 1.0,
};
pub(super) const TEXT_SUCCESS: Color = Color {
    r: 0.561, // #8FC97A
    g: 0.788,
    b: 0.478,
    a: 1.0,
};
/// Warm walnut page background so `TEXT_CREAM` has high contrast on every screen.
const DARK_WOOD_BG: Color = Color {
    r: 0.122, // #1F1812
    g: 0.094,
    b: 0.071,
    a: 1.0,
};
/// Dark wood modal surface for overlays, victory cards, and the home Meta HUD.
const MODAL_PANEL_BG: Color = Color {
    r: 0.227, // #3A2318
    g: 0.137,
    b: 0.094,
    a: 0.96,
};
/// Warm carved-wood accent border for modals and HUD cards.
const MODAL_BORDER: Color = Color {
    r: 0.722, // #B9783E
    g: 0.471,
    b: 0.243,
    a: 0.85,
};
/// Warm honey accent for deadlock nudges, stars, and active solver status.
const ACCENT_GOLD: Color = Color {
    r: 0.910, // #E8C44A
    g: 0.769,
    b: 0.290,
    a: 1.0,
};
/// Muted warm cream for secondary labels and planned/disabled badges.
const TEXT_MUTED: Color = Color {
    r: 0.760,
    g: 0.690,
    b: 0.600,
    a: 1.0,
};

/// Dark-wood page container style ensuring `TEXT_CREAM` stays readable across all views.
fn dark_wood_page_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(DARK_WOOD_BG)),
        text_color: Some(TEXT_CREAM),
        ..Default::default()
    }
}

/// Dark-wood modal/panel container style with warm wood border and drop shadow.
fn dark_wood_panel_style(border_color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(iced::Background::Color(MODAL_PANEL_BG)),
        text_color: Some(TEXT_CREAM),
        border: iced::Border {
            color: border_color,
            width: 1.5,
            radius: 10.0.into(),
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
    }
}

/// Family name of the CJK font actually loaded at startup (populated by `main.rs`).
static LOADED_CJK_FONT: OnceLock<&'static str> = OnceLock::new();

/// Record the actual CJK font family discovered and registered by `main.rs`.
pub fn set_cjk_font_family(name: &'static str) {
    let _ = LOADED_CJK_FONT.set(name);
}

pub(super) fn cjk_font(cjk_available: bool) -> iced::Font {
    if !cjk_available {
        return iced::Font::DEFAULT;
    }
    if let Some(&family_name) = LOADED_CJK_FONT.get() {
        return iced::Font {
            family: iced::font::Family::Name(family_name),
            ..iced::Font::DEFAULT
        };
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
    StartDrag(usize, f32, f32),
    DragMove(f32, f32),
    EndDrag,
    RotateBlock,
    FlipBlock,
    Reset,
    NewGame,
    RequestHint,
    RequestSolution,
    NextLevel,
    PickUpBlock(usize, f32, f32),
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
    SelectTier(Tier),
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
    /// Wall-clock timestamp of the previous Memory Match tick (drives real-time `dt`).
    pub memory_last_tick: Option<Instant>,
    /// Transient status message shown in Memory Match (e.g. hint disabled/downgraded).
    pub memory_status: Option<String>,
    pub sokoban: SokobanState,
    pub soko_phase: SokoShellPhase,
    /// Level start timestamp for Sokoban completion elapsed reporting.
    pub soko_start_time: Option<Instant>,
    pub active_game: GameKind,
    pub on_home: bool,
    pub meta: MetaState,
    /// Coins awarded by today's startup check-in (0 if already checked in today).
    pub checkin_bonus: u32,
    pub pattern_select: bool,
    pub show_settings: bool,
    pub solver_task: Option<SolverTaskState>,
    pub solver_token_seq: u64,
}

impl PuzzleApp {
    pub fn title(&self) -> String {
        String::from("益智木质拼图 - Logic Wood Puzzle")
    }

    /// Run the daily check-in at application startup and record today's bonus for the home HUD.
    pub fn run_startup_checkin(&mut self) -> u32 {
        let award = self.meta.checkin_now();
        self.checkin_bonus = award;
        award
    }

    /// Check whether a tiling save file exists in `self.meta.data_dir`.
    fn has_save_file(&self) -> bool {
        self.meta
            .data_dir
            .as_deref()
            .map(|dir| dir.join("save.json").exists())
            .unwrap_or(false)
    }

    /// Compute the board snap position for a dragged block centered at canvas pixel `(x, y)`.
    fn compute_drag_snap(&self, block: &Block, x: f32, y: f32) -> Option<BoardPos> {
        let min_r = block.cells.iter().map(|c| c.0).min().unwrap_or(0) as f32;
        let max_r = block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
        let min_c = block.cells.iter().map(|c| c.1).min().unwrap_or(0) as f32;
        let max_c = block.cells.iter().map(|c| c.1).max().unwrap_or(0) as f32;
        let half_w = (max_c - min_c + 1.0) * CELL_SIZE / 2.0;
        let half_h = (max_r - min_r + 1.0) * CELL_SIZE / 2.0;
        let bx = x - BOARD_OFFSET_X - half_w + CELL_SIZE / 2.0;
        let by = y - BOARD_OFFSET_Y - half_h + CELL_SIZE / 2.0;
        let board_w = self.tiling.board.active_cols as f32 * CELL_SIZE;
        let board_h = self.tiling.board.rows as f32 * CELL_SIZE;
        if bx >= -CELL_SIZE && by >= -CELL_SIZE && bx < board_w && by < board_h {
            Some(snap_to_grid(
                bx.max(0.0),
                by.max(0.0),
                CELL_SIZE,
                self.tiling.board.rows,
                self.tiling.board.active_cols,
            ))
        } else {
            None
        }
    }

    /// Whether a board completion should trigger level-completion (coin/star
    /// award). FreePlay (creative sandbox) never awards — it's not a challenge.
    fn awards_completion(&self, is_win: bool) -> bool {
        is_win && self.tiling.mode != GameMode::FreePlay
    }

    /// Complete the current tiling level via the single meta entry point
    /// (`MetaState::complete_level`). `auto_solved` marks an L4 SolutionAnim
    /// completion (0★); otherwise `hint_max` is read from the monotonic
    /// `self.tiling.max_hint_used` (never reset on drag, unaffected by passive nudges).
    fn complete_tiling_level(&mut self, auto_solved: bool) {
        if auto_solved {
            self.tiling.record_hint_used(HintLevel::L4);
        }
        let hint_max = if auto_solved {
            Some(HintLevel::L4)
        } else {
            self.tiling.max_hint_used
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

    /// Celebrate completing a Creative Mode pattern without awarding coins or stars.
    fn complete_creative_tiling(&mut self) {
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
                        self.tiling.record_hint_used(HintLevel::L1);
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
                        self.tiling.record_hint_used(HintLevel::L2);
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
        // SolveDone/HintDone and SolutionAnimTick apply against a fixed snapshot;
        // letting the user mutate the board mid-solve or mid-auto-solve would
        // diverge live state and corrupt placements (lost/duplicated blocks).
        if (self.solver_task.is_some() || self.tiling.solution_anim.is_some())
            && matches!(
                message,
                Message::StartDrag(_, _, _)
                    | Message::PickUpBlock(_, _, _)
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
                // Only save in-progress games; never overwrite save.json with an already-won board.
                if self.tiling.phase == GamePhase::Playing {
                    self.tiling.save_game(&self.meta);
                }
                self.tiling.new_game();
                self.on_home = true;
            }
            Message::Undo => {
                if self.tiling.dragging.is_none() {
                    self.tiling.undo();
                }
            }
            Message::Redo => {
                if self.tiling.dragging.is_none() {
                    self.tiling.redo();
                }
            }
            Message::ToggleLanguage => {
                if self.meta.cjk_available {
                    self.meta.toggle_language();
                }
            }
            Message::SelectTier(tier) => {
                self.meta.tier = tier;
            }
            Message::ToggleSound => {
                self.meta.sound_enabled = !self.meta.sound_enabled;
            }
            Message::ToggleHelp => {
                self.meta.show_help = !self.meta.show_help;
            }
            Message::SaveGame => {
                if self.tiling.phase == GamePhase::Playing {
                    self.tiling.save_game(&self.meta);
                }
            }
            Message::LoadGame => {
                if self.tiling.load_game(&mut self.meta) {
                    self.active_game = GameKind::Tiling;
                    self.on_home = false;
                }
            }
            Message::Tick => {
                if !self.on_home && self.active_game == GameKind::Tiling {
                    self.tiling.tick_timer(&mut self.meta);
                    self.check_deadlock_nudge();
                }
                if let Some(ref mut anim) = self.tiling.place_anim {
                    anim.frames_remaining = anim.frames_remaining.saturating_sub(1);
                    if anim.frames_remaining == 0 {
                        self.tiling.place_anim = None;
                    }
                }
                self.tiling.tick_win_anim();
                // Memory: advance preview countdown, timed hint visuals, and mismatch auto-resolve
                // using real wall-clock delta (clamped to avoid large jumps after OS sleep).
                if !self.on_home
                    && self.active_game == GameKind::Memory
                    && matches!(self.memory.phase, MemoryPhase::Preview | MemoryPhase::Playing)
                {
                    let now = Instant::now();
                    let dt = self
                        .memory_last_tick
                        .map(|prev| now.saturating_duration_since(prev).as_secs_f64().clamp(0.0, 0.1))
                        .unwrap_or(1.0 / 60.0);
                    self.memory_last_tick = Some(now);
                    self.memory.tick(dt);
                } else {
                    self.memory_last_tick = None;
                }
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
                        self.mark_tutorial_done();
                        self.on_home = true;
                    }
                }
            }
            Message::TutorialSkip => {
                self.mark_tutorial_done();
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
            Message::StartDrag(block_id, x, y) => {
                self.tiling.hint_highlight = None;
                self.tiling.hint_level = 0;
                self.tiling.status_message = None;
                if let Some(idx) = self.tiling.tray_blocks.iter().position(|(id, _)| *id == block_id) {
                    let (id, block) = self.tiling.tray_blocks.remove(idx);
                    let snap_pos = self.compute_drag_snap(&block, x, y);
                    self.tiling.dragging = Some(DragState {
                        block_id: id,
                        block,
                        cursor_pos: (x, y),
                        snap_pos,
                        from_board: false,
                        tray_index: Some(idx),
                    });
                }
            }
            Message::PickUpBlock(block_id, x, y) => {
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
                    let snap_pos = self.compute_drag_snap(&placed.block, x, y);
                    self.tiling.dragging = Some(DragState {
                        block_id: placed.block_id,
                        block: placed.block,
                        cursor_pos: (x, y),
                        snap_pos,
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
                if let Some(drag_block) = self.tiling.dragging.as_ref().map(|d| d.block.clone()) {
                    let snap = self.compute_drag_snap(&drag_block, x, y);
                    if let Some(ref mut drag) = self.tiling.dragging {
                        drag.cursor_pos = (x, y);
                        drag.snap_pos = snap;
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
                            let is_creative_win =
                                self.tiling.creative_pattern.is_some() && self.tiling.check_creative_complete();
                            let is_challenge_win = self.tiling.creative_pattern.is_none()
                                && self.tiling.mode != GameMode::FreePlay
                                && self.tiling.board.is_full();
                            if self.awards_completion(is_challenge_win) {
                                self.complete_tiling_level(false);
                            } else if is_creative_win {
                                self.complete_creative_tiling();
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
                        if self.tiling.creative_pattern.is_some() && self.tiling.check_creative_complete() {
                            self.complete_creative_tiling();
                        }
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
                        if self.tiling.creative_pattern.is_some() && self.tiling.check_creative_complete() {
                            self.complete_creative_tiling();
                        }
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
                            self.tiling.record_hint_used(HintLevel::L3);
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
                self.cancel_active_solver();
                self.tiling.solution_anim = None;
                self.memory_last_tick = None;
                self.memory_status = None;
                if kind == GameKind::Sudoku {
                    // Sudoku is planned (not yet implemented); stay on home instead of falling through.
                    self.on_home = true;
                    return Task::none();
                }
                self.active_game = kind;
                self.on_home = false;
                match kind {
                    GameKind::Memory => self.memory.phase = MemoryPhase::DifficultySelection,
                    GameKind::Tiling => self.tiling.phase = GamePhase::ModeSelection,
                    GameKind::Sokoban => self.soko_phase = SokoShellPhase::LevelSelection,
                    GameKind::Sudoku => unreachable!(),
                }
            }
            Message::MemorySelectDifficulty(d) => {
                self.memory.start_game(d);
                self.memory_last_tick = Some(Instant::now());
                self.memory_status = None;
            }
            Message::MemoryFlipCard(idx) => {
                self.memory_status = None;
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
                self.handle_memory_hint();
            }
            Message::MemoryAutoSolve => {
                self.handle_memory_auto_solve();
            }
            Message::MemoryReset => {
                self.memory.reset();
                self.memory_last_tick = None;
                self.memory_status = None;
            }
            Message::MemoryBackToGames | Message::BackToHome => {
                self.cancel_active_solver();
                self.tiling.solution_anim = None;
                self.memory_last_tick = None;
                self.memory_status = None;
                self.pattern_select = false;
                self.show_settings = false;
                self.on_home = true;
            }
            // --- Sokoban ---
            Message::SokoSelectLevel(key) => {
                if let Some(state) = SokobanState::from_key(&key) {
                    self.sokoban = state;
                    self.soko_phase = SokoShellPhase::InGame;
                    self.soko_start_time = Some(Instant::now());
                }
            }
            Message::SokoMove(dir) => {
                let outcome = self.sokoban.move_player(dir);
                match outcome {
                    MoveOutcome::Pushed if self.meta.sound_enabled => sound::play(SoundEffect::Place),
                    MoveOutcome::Blocked if self.meta.sound_enabled => sound::play(SoundEffect::Error),
                    MoveOutcome::Won => {
                        self.complete_sokoban_level();
                    }
                    _ => {}
                }
            }
            Message::SokoUndo => {
                self.sokoban.undo();
            }
            Message::SokoRedo => {
                let was_won = self.sokoban.phase == SokobanPhase::Won;
                self.sokoban.redo();
                if !was_won && self.sokoban.phase == SokobanPhase::Won {
                    self.complete_sokoban_level();
                }
            }
            Message::SokoReset => {
                self.sokoban.reset();
                self.soko_start_time = Some(Instant::now());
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

    /// Execute a progressive Memory Match hint (L1 → L2 → L3) gated by the shared
    /// meta hint economy (`resolve_hint` / `charge_hint`). Never charges coins when
    /// disabled, downgraded to an already-used tier, or when no valid target exists.
    fn handle_memory_hint(&mut self) {
        if self.memory.phase != MemoryPhase::Playing || self.memory.matched_pairs >= self.memory.difficulty.pairs() {
            return;
        }
        let lang = self.meta.language;
        if self.memory.hint_count >= self.memory.difficulty.hint_limit() {
            let msg = match lang {
                Language::Chinese => "本局提示次数已用完",
                Language::English => "Hint limit reached for this round.",
            };
            self.memory_status = Some(msg.to_string());
            return;
        }
        let requested = match self.memory.hint_tier {
            0 => HintLevel::L1,
            1 => HintLevel::L2,
            _ => HintLevel::L3,
        };
        let Some(resolved) = resolve_hint(requested, self.meta.tier, self.meta.profile.coins) else {
            self.memory_status = Some(I18n::t(&lang, I18nKey::HintDisabled).to_string());
            return;
        };
        let can_execute = match resolved {
            HintLevel::L1 => self.memory.hint_tier == 0,
            HintLevel::L2 => self.memory.hint_tier == 1,
            HintLevel::L3 => self.memory.hint_tier >= 2,
            HintLevel::L4 => false,
        };
        if !can_execute {
            let key = if hint_cost(requested, self.meta.tier).is_none() {
                I18nKey::HintDisabled
            } else {
                I18nKey::HintDowngraded
            };
            self.memory_status = Some(I18n::t(&lang, key).to_string());
            return;
        }
        // Pre-validate target availability for L2 before charging coins.
        let l2_target = if resolved == HintLevel::L2 {
            let candidate = self.memory.cards.iter().enumerate().find_map(|(idx, card)| {
                if card.state == crate::games::memory::CardState::FaceDown
                    && !self.memory.flipped_this_turn.contains(&idx)
                {
                    Some(idx)
                } else {
                    None
                }
            });
            if candidate.is_none() {
                return;
            }
            candidate
        } else {
            None
        };

        let charged = self.meta.charge_hint(resolved, self.meta.tier);
        debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
        self.memory_status = None;
        match resolved {
            HintLevel::L1 => {
                self.memory.hint_l1();
            }
            HintLevel::L2 => {
                if let Some(idx) = l2_target {
                    self.memory.hint_l2(idx);
                }
            }
            HintLevel::L3 => {
                self.memory.hint_l3();
                if self.memory.is_won() {
                    self.complete_memory_level();
                }
            }
            HintLevel::L4 => {}
        }
    }

    /// Execute Memory Match L4 auto-solve, gated by `meta.charge_hint(L4, tier)`.
    fn handle_memory_auto_solve(&mut self) {
        if self.memory.phase != MemoryPhase::Playing {
            return;
        }
        if self.meta.charge_hint(HintLevel::L4, self.meta.tier).is_none() {
            self.memory_status = Some(I18n::t(&self.meta.language, I18nKey::HintDisabled).to_string());
            return;
        }
        self.memory_status = None;
        self.memory.auto_solve();
        if self.memory.is_won() {
            self.complete_memory_level();
        }
    }

    /// Record a Memory level completion via the single meta entry point, using
    /// `MemoryState::max_hint_used()` so displayed stars and profile stars match.
    fn complete_memory_level(&mut self) {
        self.memory_last_tick = None;
        let report = CompletionReport {
            level_key: self.memory.mode_key(),
            elapsed_secs: self.memory.elapsed_secs,
            hint_count: self.memory.hint_count as u32,
            hint_max: self.memory.max_hint_used(),
            tier: self.meta.tier,
        };
        self.meta.complete_level(report);
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Win);
        }
    }

    /// Record a Sokoban completion into both `best_steps` and `ProgressionSink::complete_level`.
    fn complete_sokoban_level(&mut self) {
        let elapsed_secs = self
            .soko_start_time
            .map(|start| start.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        let key = self.sokoban.level_key().to_string();
        self.meta.record_steps(&key, self.sokoban.steps);
        let report = CompletionReport {
            level_key: key,
            elapsed_secs,
            hint_count: self.sokoban.hint_count,
            hint_max: None,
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
        if self.active_game == GameKind::Sudoku {
            return self.view_collection_home();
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

    fn mark_tutorial_done(&self) {
        if let Some(dir) = self.meta.data_dir.as_deref() {
            let _ = std::fs::create_dir_all(dir);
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
            text(I18n::t(lang, I18nKey::Title)).size(32).color(TEXT_CREAM),
            text(progress).size(14).color(TEXT_CREAM),
            text(I18n::t(lang, step_key)).size(18).color(TEXT_CREAM),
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
            .style(dark_wood_page_style)
            .into()
    }

    fn view_collection_home(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let total_stars: u32 = self.meta.profile.stars.values().map(|&s| u32::from(s)).sum();
        let meta_stats = match lang {
            Language::Chinese => format!(
                "木币: {}   总星数: {}★   等级: Lv.{} ({} EXP)   连签: {}天",
                self.meta.profile.coins,
                total_stars,
                self.meta.profile.level,
                self.meta.profile.exp,
                self.meta.profile.checkin_streak,
            ),
            Language::English => format!(
                "Coins: {}   Stars: {}★   Lv.{} ({} EXP)   Streak: {}d",
                self.meta.profile.coins,
                total_stars,
                self.meta.profile.level,
                self.meta.profile.exp,
                self.meta.profile.checkin_streak,
            ),
        };
        let tier_title = match lang {
            Language::Chinese => "难度档位:",
            Language::English => "Tier:",
        };
        let mut tier_row = row![text(tier_title).size(13).color(TEXT_MUTED)]
            .spacing(8)
            .align_y(iced::Alignment::Center);
        for tier in [Tier::Sprout, Tier::Artisan, Tier::Master] {
            let name = tier_label(lang, tier);
            let label = if self.meta.tier == tier {
                format!("\u{2713} {name}")
            } else {
                name.to_string()
            };
            tier_row = tier_row.push(
                button(text(label).size(12))
                    .padding([4, 12])
                    .on_press(Message::SelectTier(tier)),
            );
        }

        let mut meta_col = column![text(meta_stats).size(13).color(TEXT_CREAM), tier_row]
            .spacing(8)
            .align_x(iced::Alignment::Center);
        if self.checkin_bonus > 0 {
            let bonus_text = match lang {
                Language::Chinese => format!("\u{1F381} 今日签到奖励: +{} 木币", self.checkin_bonus),
                Language::English => format!("\u{1F381} Daily Check-in: +{} Coins", self.checkin_bonus),
            };
            meta_col = meta_col.push(text(bonus_text).size(13).color(ACCENT_GOLD));
        }
        let meta_bar = container(meta_col)
            .padding([10, 18])
            .style(dark_wood_panel_style(MODAL_BORDER));

        let mut content = column![
            text(I18n::t(lang, I18nKey::Title)).size(36).color(TEXT_CREAM),
            meta_bar,
            text(I18n::t(lang, I18nKey::SelectGame)).size(17).color(TEXT_CREAM),
        ]
        .spacing(12)
        .align_x(iced::Alignment::Center);

        let levels_label = I18n::t(lang, I18nKey::Levels);
        for plugin in self.meta.registry.all() {
            let name = plugin.display_name();
            let n = plugin.level_list().len();
            let detail = format!("{n} {levels_label}");
            let btn = button(
                column![text(name).size(18), text(detail).size(13).color(TEXT_CREAM)]
                    .spacing(2)
                    .align_x(iced::Alignment::Center),
            )
            .padding([12, 36])
            .on_press(Message::SelectGame(plugin.id()));
            content = content.push(btn);
        }

        // Sudoku is forward-declared in GameKind; display as planned/disabled instead of falling through.
        let sudoku_label = match lang {
            Language::Chinese => "数独 · 敬请期待",
            Language::English => "Sudoku · Coming Soon",
        };
        content = content.push(button(text(sudoku_label).size(14).color(TEXT_MUTED)).padding([8, 28]));

        if self.has_save_file() {
            content = content.push(
                button(text(I18n::t(lang, I18nKey::Continue)).size(15))
                    .padding([8, 24])
                    .on_press(Message::LoadGame),
            );
        }

        content = content.push(btn_lang_button(lang, self.meta.cjk_available));

        container(scrollable(
            container(content)
                .width(Length::Fill)
                .padding(20)
                .align_x(iced::alignment::Horizontal::Center),
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(dark_wood_page_style)
        .into()
    }

    fn view_mode_selection(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let has_save = self.has_save_file();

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
        let btn_lang = btn_lang_button(lang, self.meta.cjk_available);

        let mut content = column![
            text(game_label).size(28).color(TEXT_CREAM),
            text(I18n::t(lang, I18nKey::SelectMode)).size(18).color(TEXT_CREAM),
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
            .style(dark_wood_page_style)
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
                .color(TEXT_CREAM),
            text(MemoryI18n::t(lang, MemoryI18nKey::SelectDifficulty))
                .size(18)
                .color(TEXT_CREAM),
        ]
        .spacing(18)
        .align_x(iced::Alignment::Center);
        for b in buttons {
            content = content.push(b);
        }
        content = content.push(btn_back);
        content = content.push(btn_lang_button(lang, self.meta.cjk_available));

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(dark_wood_page_style)
            .into()
    }

    fn view_memory_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let pairs = self.memory.difficulty.pairs();
        // Hide timer during Preview (PRD §5.3: timer not meaningful until play).
        let timer_str = if self.memory.phase == MemoryPhase::Preview {
            match lang {
                Language::Chinese => "预览中...".to_string(),
                Language::English => "Preview".to_string(),
            }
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
        let solve_label = format!("\u{1F511} {}", I18n::t(lang, I18nKey::Solution));
        let reset_label = format!("\u{1F504} {}", MemoryI18n::t(lang, MemoryI18nKey::Reset));
        let back_label = format!("\u{2190} {}", MemoryI18n::t(lang, MemoryI18nKey::Back));
        let can_hint =
            self.memory.phase == MemoryPhase::Playing && self.memory.hint_count < self.memory.difficulty.hint_limit();
        let can_auto_solve =
            self.memory.phase == MemoryPhase::Playing && hint_cost(HintLevel::L4, self.meta.tier).is_some();

        let header = row![
            text(MemoryI18n::t(lang, MemoryI18nKey::Title))
                .size(18)
                .color(TEXT_CREAM),
            text(stats).size(14).color(TEXT_CREAM),
            button(text(hint_label).size(13))
                .padding([6, 12])
                .on_press_maybe(if can_hint { Some(Message::MemoryHint) } else { None }),
            button(text(solve_label).size(13))
                .padding([6, 12])
                .on_press_maybe(if can_auto_solve {
                    Some(Message::MemoryAutoSolve)
                } else {
                    None
                }),
            button(text(reset_label).size(13))
                .padding([6, 12])
                .on_press(Message::MemoryReset),
            button(text(back_label).size(13))
                .padding([6, 12])
                .on_press(Message::MemoryBackToGames),
            btn_lang_button(lang, self.meta.cjk_available),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        let status_row: Element<'_, Message> = if let Some(ref msg) = self.memory_status {
            text(msg.as_str()).size(13).color(TEXT_ERROR).into()
        } else {
            text("").size(12).into()
        };

        let game_canvas: Canvas<&PuzzleApp, Message> =
            canvas(self as &PuzzleApp).width(Length::Fill).height(Length::Fill);

        let content = column![header, status_row, game_canvas].spacing(8).padding(16);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(dark_wood_page_style)
            .into()
    }

    fn view_memory_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let stars = if self.memory.is_won() {
            star_from_hint_max(self.memory.max_hint_used())
        } else {
            0
        };
        let star_str = format_stars(stars);
        let time_str = format!(
            "{}: {:.0}s",
            MemoryI18n::t(lang, MemoryI18nKey::Time),
            self.memory.elapsed_secs
        );
        let play_again = format!("\u{1F504} {}", MemoryI18n::t(lang, MemoryI18nKey::Reset));
        let back_label = format!("\u{2190} {}", MemoryI18n::t(lang, MemoryI18nKey::Back));

        let card = container(
            column![
                text(MemoryI18n::t(lang, MemoryI18nKey::Congrats))
                    .size(28)
                    .color(TEXT_SUCCESS),
                text(star_str).size(36).color(ACCENT_GOLD),
                text(time_str).size(16).color(TEXT_CREAM),
                button(text(play_again).size(16))
                    .padding([10, 24])
                    .on_press(Message::MemorySelectDifficulty(self.memory.difficulty)),
                button(text(back_label).size(13))
                    .padding([6, 14])
                    .on_press(Message::MemoryBackToGames),
            ]
            .spacing(16)
            .align_x(iced::Alignment::Center),
        )
        .padding(28)
        .style(dark_wood_panel_style(MODAL_BORDER));

        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(dark_wood_page_style)
            .into()
    }

    // === Sokoban views ===

    fn view_sokoban_level_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;

        let mut list = column![].spacing(10).align_x(iced::Alignment::Center);

        for level in sokoban::level::library() {
            let tier_name = match level.difficulty {
                SokoDifficulty::Intro => SokoI18n::t(lang, SokoI18nKey::Intro),
                SokoDifficulty::Beginner => SokoI18n::t(lang, SokoI18nKey::Beginner),
                SokoDifficulty::Intermediate => match lang {
                    Language::Chinese => "中级",
                    Language::English => "Intermediate",
                },
                SokoDifficulty::Advanced => match lang {
                    Language::Chinese => "高级",
                    Language::English => "Advanced",
                },
            };
            let number = level.key.rsplit('_').next().unwrap_or("1");
            let par_str = level
                .par()
                .map(|p| format!("{}: {p}", SokoI18n::t(lang, SokoI18nKey::Par)))
                .unwrap_or_default();
            let best_str = self
                .meta
                .best_steps(&level.key)
                .map(|b| format!("  ·  {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
                .unwrap_or_default();
            let star_str = self
                .meta
                .profile
                .stars
                .get(&level.key)
                .copied()
                .map(|s| format!("  {}", format_stars(s)))
                .unwrap_or_default();
            let label = format!("{tier_name} {number}  ·  {par_str}{best_str}{star_str}");
            let btn = button(text(label).size(15))
                .padding([8, 22])
                .on_press(Message::SokoSelectLevel(level.key.clone()));
            list = list.push(btn);
        }

        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));
        let footer = row![
            button(text(back_label).size(13))
                .padding([6, 14])
                .on_press(Message::BackToHome),
            btn_lang_button(lang, self.meta.cjk_available),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center);

        let content = column![
            text(SokoI18n::t(lang, SokoI18nKey::Title)).size(30).color(TEXT_CREAM),
            text(SokoI18n::t(lang, SokoI18nKey::SelectLevel))
                .size(16)
                .color(TEXT_MUTED),
            scrollable(
                container(list)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .height(Length::Fill),
            footer,
        ]
        .spacing(12)
        .padding(20)
        .align_x(iced::Alignment::Center);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .style(dark_wood_page_style)
            .into()
    }

    fn view_sokoban_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;

        let best_part = self
            .meta
            .best_steps(self.sokoban.level_key())
            .map(|b| format!("   {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
            .unwrap_or_default();
        let stats = format!(
            "{}: {}   {}: {}{}",
            SokoI18n::t(lang, SokoI18nKey::Steps),
            self.sokoban.steps,
            SokoI18n::t(lang, SokoI18nKey::Par),
            self.sokoban.par().unwrap_or(0),
            best_part,
        );
        let undo_label = format!("\u{21A9} {}", SokoI18n::t(lang, SokoI18nKey::Undo));
        let redo_label = format!("\u{21AA} {}", SokoI18n::t(lang, SokoI18nKey::Redo));
        let reset_label = format!("\u{1F504} {}", SokoI18n::t(lang, SokoI18nKey::Reset));
        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));

        let header = row![
            text(SokoI18n::t(lang, SokoI18nKey::Title)).size(18).color(TEXT_CREAM),
            text(stats).size(14).color(TEXT_CREAM),
            button(text(undo_label).size(13))
                .padding([6, 12])
                .on_press(Message::SokoUndo),
            button(text(redo_label).size(13))
                .padding([6, 12])
                .on_press(Message::SokoRedo),
            button(text(reset_label).size(13))
                .padding([6, 12])
                .on_press(Message::SokoReset),
            button(text(back_label).size(13))
                .padding([6, 12])
                .on_press(Message::BackToHome),
            btn_lang_button(lang, self.meta.cjk_available),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        let cw = self.sokoban_canvas_width();
        let ch = self.sokoban_canvas_height();
        let game_canvas: Canvas<&PuzzleApp, Message> = canvas(self as &PuzzleApp)
            .width(Length::Fixed(cw))
            .height(Length::Fixed(ch));

        let controls = text(SokoI18n::t(lang, SokoI18nKey::Controls))
            .size(12)
            .color(TEXT_MUTED);

        let deadlock_banner: Element<'_, Message> = if !self.sokoban.deadlocked_boxes().is_empty() {
            text(format!("\u{26A0} {}", SokoI18n::t(lang, SokoI18nKey::DeadlockWarn)))
                .size(14)
                .color(TEXT_ERROR)
                .into()
        } else {
            text("").size(12).into()
        };

        let content = column![header, controls, deadlock_banner, game_canvas]
            .spacing(8)
            .padding(20);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(dark_wood_page_style)
            .into()
    }

    fn view_sokoban_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;

        let best_part = self
            .meta
            .best_steps(self.sokoban.level_key())
            .map(|b| format!("   {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
            .unwrap_or_default();
        let steps_str = format!(
            "{}: {}   {}: {}{}",
            SokoI18n::t(lang, SokoI18nKey::Steps),
            self.sokoban.steps,
            SokoI18n::t(lang, SokoI18nKey::Par),
            self.sokoban.par().unwrap_or(0),
            best_part,
        );
        let stars = self
            .meta
            .profile
            .stars
            .get(self.sokoban.level_key())
            .copied()
            .unwrap_or(3);
        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));

        let card = container(
            column![
                text(SokoI18n::t(lang, SokoI18nKey::Won)).size(28).color(TEXT_SUCCESS),
                text(format_stars(stars)).size(34).color(ACCENT_GOLD),
                text(steps_str).size(16).color(TEXT_CREAM),
                button(text(SokoI18n::t(lang, SokoI18nKey::SelectLevel)).size(16))
                    .padding([10, 24])
                    .on_press(Message::SokoBackToLevels),
                button(text(back_label).size(13))
                    .padding([6, 14])
                    .on_press(Message::BackToHome),
            ]
            .spacing(16)
            .align_x(iced::Alignment::Center),
        )
        .padding(28)
        .style(dark_wood_panel_style(MODAL_BORDER));

        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(dark_wood_page_style)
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
            text(I18n::t(lang, I18nKey::Creative)).size(32).color(TEXT_CREAM),
            text(I18n::t(lang, I18nKey::SelectPattern)).size(16).color(TEXT_CREAM),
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
            .style(dark_wood_page_style)
            .into()
    }

    fn view_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let busy = self.solver_task.is_some() || self.tiling.solution_anim.is_some();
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
            text(mode_label).size(18).color(TEXT_CREAM),
            text(timer_str).size(16).color(TEXT_CREAM),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        if let Some(best) = best_str {
            header = header.push(text(best).size(12).color(TEXT_CREAM));
        }
        let undo_label = format!("\u{21A9} {}", I18n::t(lang, I18nKey::Undo));
        let redo_label = format!("\u{21AA} {}", I18n::t(lang, I18nKey::Redo));
        let hint_label = format!("\u{2728} {}", I18n::t(lang, I18nKey::Hint));
        let settings_label = "\u{2699}";
        header = header
            .push(
                button(text(undo_label).size(13))
                    .padding([6, 14])
                    .on_press_maybe(if busy { None } else { Some(Message::Undo) }),
            )
            .push(
                button(text(redo_label).size(13))
                    .padding([6, 14])
                    .on_press_maybe(if busy { None } else { Some(Message::Redo) }),
            )
            .push(
                button(text(hint_label).size(13))
                    .padding([6, 14])
                    .on_press_maybe(if busy { None } else { Some(Message::RequestHint) }),
            )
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
        let info_row = row![text(stats_str).size(12).color(TEXT_CREAM),]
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
                    .on_press_maybe(if busy { None } else { Some(Message::RequestSolution) },),
                button(text(sound_label).size(12))
                    .padding([4, 10])
                    .on_press(Message::ToggleSound),
                button(text(I18n::t(lang, I18nKey::LangToggle)).size(12))
                    .padding([4, 10])
                    .on_press_maybe(if self.meta.cjk_available {
                        Some(Message::ToggleLanguage)
                    } else {
                        None
                    }),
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

        let hint_text = text(I18n::t(lang, I18nKey::Controls)).size(12).color(TEXT_CREAM);
        let status_row: Element<'_, Message> = if let Some(ref task) = self.solver_task {
            self.view_solver_indicator(lang, task)
        } else if let Some(ref msg) = self.tiling.status_message {
            text(msg.as_str()).size(13).color(TEXT_ERROR).into()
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
        let base_page = container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(dark_wood_page_style);

        if self.meta.show_help {
            let help_panel = container(
                container(
                    column![
                        text(I18n::t(lang, I18nKey::HelpTitle)).size(15).color(ACCENT_GOLD),
                        text(I18n::t(lang, I18nKey::HelpContent)).size(13).color(TEXT_CREAM),
                    ]
                    .spacing(6),
                )
                .padding(14)
                .style(dark_wood_panel_style(MODAL_BORDER)),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Right)
            .padding(iced::Padding {
                top: 80.0,
                right: 30.0,
                bottom: 0.0,
                left: 0.0,
            });

            iced::widget::stack![base_page, help_panel].into()
        } else if self.meta.show_break_reminder {
            let reminder_panel = container(
                container(
                    column![
                        text(I18n::t(lang, I18nKey::BreakReminder)).size(16).color(TEXT_CREAM),
                        button(text(I18n::t(lang, I18nKey::BreakContinue)).size(14))
                            .padding([8, 20])
                            .on_press(Message::DismissBreakReminder),
                    ]
                    .spacing(12)
                    .align_x(iced::Alignment::Center),
                )
                .padding(22)
                .style(dark_wood_panel_style(MODAL_BORDER)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center);

            iced::widget::stack![base_page, reminder_panel].into()
        } else if self.tiling.show_deadlock_nudge {
            let nudge_text = nudge_key(self.meta.tier)
                .map(|k| I18n::t(lang, k).to_string())
                .unwrap_or_default();
            let nudge_panel = container(
                container(
                    column![
                        text(format!("\u{1F4A1} {nudge_text}")).size(15).color(TEXT_CREAM),
                        button(text(I18n::t(lang, I18nKey::NudgeDismiss)).size(13))
                            .padding([6, 16])
                            .on_press(Message::DismissDeadlockNudge),
                    ]
                    .spacing(10)
                    .align_x(iced::Alignment::Center),
                )
                .padding(16)
                .style(dark_wood_panel_style(ACCENT_GOLD)),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .padding(iced::Padding {
                top: 72.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            });

            iced::widget::stack![base_page, nudge_panel].into()
        } else {
            base_page.into()
        }
    }

    fn view_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let canvas_width = self.canvas_total_width();
        let canvas_height = self.canvas_total_height();
        let game_canvas: Canvas<&PuzzleApp, Message> = canvas(self as &PuzzleApp)
            .width(Length::Fixed(canvas_width))
            .height(Length::Fixed(canvas_height));
        let heading = if let Some(ref pattern) = self.tiling.creative_pattern {
            format!("{} ({})", I18n::t(lang, I18nKey::CreativeComplete), pattern.name(lang))
        } else {
            I18n::t(lang, I18nKey::Congrats).to_string()
        };
        let congrats = text(heading).size(24).color(TEXT_SUCCESS);
        let time_str = self.tiling.format_elapsed();
        let summary_row: Element<'_, Message> = if self.tiling.creative_pattern.is_some() {
            text(time_str).size(16).color(TEXT_CREAM).into()
        } else {
            let stars = star_from_hint_max(self.tiling.max_hint_used);
            row![
                text(format_stars(stars)).size(22).color(ACCENT_GOLD),
                text(time_str).size(16).color(TEXT_CREAM),
            ]
            .spacing(14)
            .align_y(iced::Alignment::Center)
            .into()
        };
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
        let banner = container(
            column![congrats, summary_row, btns]
                .spacing(10)
                .align_x(iced::Alignment::Center),
        )
        .padding([12, 24])
        .style(dark_wood_panel_style(MODAL_BORDER));
        let content = column![banner, game_canvas]
            .spacing(12)
            .padding(16)
            .align_x(iced::Alignment::Center);
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(dark_wood_page_style)
            .into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        use std::time::Duration;
        let need_anim = self.tiling.place_anim.is_some() || self.tiling.win_anim.is_some();
        let need_memory_tick = !self.on_home
            && self.active_game == GameKind::Memory
            && matches!(self.memory.phase, MemoryPhase::Preview | MemoryPhase::Playing);
        let need_timer =
            !self.on_home && self.active_game == GameKind::Tiling && self.tiling.phase == GamePhase::Playing;
        let need_solver_spinner = self.solver_task.is_some();

        let mut subs: Vec<Subscription<Message>> = Vec::new();
        if need_anim || need_memory_tick {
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
            text(label).size(13).color(ACCENT_GOLD),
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

    /// Parse a canvas click into a Memory card-flip message using `draw::compute_memory_grid_layout`
    /// so click hit-testing stays aligned with responsive grid rendering at every window size.
    fn memory_handle_event(
        &self,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = ev else {
            return (canvas::event::Status::Ignored, None);
        };
        let Some(pos) = cursor.position_in(bounds) else {
            return (canvas::event::Status::Ignored, None);
        };
        if self.memory.input_locked {
            return (canvas::event::Status::Captured, None);
        }
        let Some(layout) = draw::compute_memory_grid_layout(self.memory.rows, self.memory.cols, bounds.size()) else {
            return (canvas::event::Status::Ignored, None);
        };
        let rx = pos.x - layout.offset_x;
        let ry = pos.y - layout.offset_y;
        if rx < 0.0 || ry < 0.0 {
            return (canvas::event::Status::Ignored, None);
        }
        let step = layout.card_size + layout.gap;
        let col = (rx / step).floor() as usize;
        let row = (ry / step).floor() as usize;
        if col >= self.memory.cols || row >= self.memory.rows {
            return (canvas::event::Status::Ignored, None);
        }
        if (rx - col as f32 * step) > layout.card_size || (ry - row as f32 * step) > layout.card_size {
            return (canvas::event::Status::Ignored, None);
        }
        let idx = row * self.memory.cols + col;
        if idx >= self.memory.cards.len() {
            return (canvas::event::Status::Ignored, None);
        }
        (canvas::event::Status::Captured, Some(Message::MemoryFlipCard(idx)))
    }
}

/// Format a 0..=3 star rating as filled/empty star glyphs (e.g. `★★☆`).
fn format_stars(stars: u8) -> String {
    let filled = usize::from(stars.min(3));
    let empty = 3 - filled;
    format!("{}{}", "\u{2605}".repeat(filled), "\u{2606}".repeat(empty))
}

/// Localized display label for a progression difficulty tier.
fn tier_label(lang: &Language, tier: Tier) -> &'static str {
    match (lang, tier) {
        (Language::Chinese, Tier::Sprout) => "萌新",
        (Language::English, Tier::Sprout) => "Sprout",
        (Language::Chinese, Tier::Artisan) => "匠人",
        (Language::English, Tier::Artisan) => "Artisan",
        (Language::Chinese, Tier::Master) => "大师",
        (Language::English, Tier::Master) => "Master",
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

/// Shared language-toggle button disabled when no CJK font is available.
fn btn_lang_button(lang: &crate::core::Language, cjk_available: bool) -> Element<'static, Message> {
    button(text(I18n::t(lang, I18nKey::LangToggle)).size(13))
        .padding([6, 14])
        .on_press_maybe(if cjk_available {
            Some(Message::ToggleLanguage)
        } else {
            None
        })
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
            if let Some(hover) = state.sokoban.hover_cell {
                draw::draw_sokoban_board_with_hover(&mut frame, &self.sokoban, Some(hover));
            } else {
                draw::draw_sokoban_board(&mut frame, &self.sokoban);
            }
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

        draw::draw_win_feedback(&mut frame, &self.tiling);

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

    fn fresh_app_with_dir(dir: Option<std::path::PathBuf>) -> PuzzleApp {
        let mut app = PuzzleApp {
            tiling: TilingState::new(),
            memory: crate::games::memory::MemoryState::new(),
            memory_last_tick: None,
            memory_status: None,
            sokoban: SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists"),
            soko_phase: SokoShellPhase::LevelSelection,
            soko_start_time: None,
            active_game: GameKind::Tiling,
            on_home: false,
            meta: MetaState::with_data_dir(dir),
            checkin_bonus: 0,
            pattern_select: false,
            show_settings: false,
            solver_task: None,
            solver_token_seq: 0,
        };
        app.meta.sound_enabled = false;
        app.tiling.start_game(GameMode::FullBoard);
        app
    }

    fn fresh_app() -> PuzzleApp {
        fresh_app_with_dir(None)
    }

    struct TempTestDir(std::path::PathBuf);

    impl TempTestDir {
        fn new(tag: &str) -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let n = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("lwp-ui-{tag}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp test dir");
            Self(path)
        }

        fn path(&self) -> std::path::PathBuf {
            self.0.clone()
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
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
    // on the home screen. Uses an isolated temp dir so tests never touch real user saves.
    #[test]
    fn load_game_from_home_leaves_home_on_success() {
        let dir = TempTestDir::new("load-home");

        // Case 1: no save exists -> LoadGame keeps user on home.
        let mut empty_app = fresh_app_with_dir(Some(dir.path()));
        empty_app.tiling = TilingState::new();
        empty_app.active_game = GameKind::Sokoban;
        empty_app.on_home = true;
        let _ = empty_app.update(Message::LoadGame);
        assert!(empty_app.on_home, "LoadGame must stay home when no save exists");
        assert_ne!(empty_app.tiling.phase, GamePhase::Playing);

        // Case 2: save exists in temp dir -> LoadGame leaves home and routes to Tiling.
        let mut writer = fresh_app_with_dir(Some(dir.path()));
        writer.tiling.start_game(GameMode::FullBoard);
        writer.tiling.save_game(&writer.meta);
        assert!(writer.has_save_file(), "save.json should exist in temp dir");

        let mut app = fresh_app_with_dir(Some(dir.path()));
        app.tiling = TilingState::new();
        app.active_game = GameKind::Sokoban;
        app.on_home = true;
        let _ = app.update(Message::LoadGame);
        assert!(!app.on_home, "LoadGame must leave home on successful load");
        assert_eq!(app.active_game, GameKind::Tiling);
        assert_eq!(app.tiling.phase, GamePhase::Playing);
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

    // --- Wave 2 UI regression tests ---

    #[test]
    fn memory_tick_drives_preview_mismatch_and_win() {
        use std::time::Duration;
        let mut app = fresh_app();
        app.tiling.phase = GamePhase::ModeSelection; // Typical state when entering from Home
        let _ = app.update(Message::SelectGame(GameKind::Memory));
        app.memory.start_game_seeded(MemoryDifficulty::Beginner, 42);
        app.memory_last_tick = Some(Instant::now());
        assert_eq!(app.memory.phase, MemoryPhase::Preview);

        // Advance Preview (2.0s) in 50ms real-dt ticks.
        for _ in 0..45 {
            app.memory_last_tick = Instant::now().checked_sub(Duration::from_millis(50));
            let _ = app.update(Message::Tick);
            if app.memory.phase == MemoryPhase::Playing {
                break;
            }
        }
        assert_eq!(
            app.memory.phase,
            MemoryPhase::Playing,
            "Preview must transition to Playing"
        );

        // Trigger a mismatch and verify Tick unlocks input after mismatch_show_secs (1.5s).
        let mismatch_pair = (0..app.memory.cards.len())
            .find_map(|i| {
                ((i + 1)..app.memory.cards.len())
                    .find(|&j| app.memory.cards[i].pattern_id != app.memory.cards[j].pattern_id)
                    .map(|j| (i, j))
            })
            .expect("mismatch pair exists");
        let _ = app.update(Message::MemoryFlipCard(mismatch_pair.0));
        let _ = app.update(Message::MemoryFlipCard(mismatch_pair.1));
        assert!(app.memory.input_locked, "mismatch must lock input");

        for _ in 0..40 {
            app.memory_last_tick = Instant::now().checked_sub(Duration::from_millis(50));
            let _ = app.update(Message::Tick);
            if !app.memory.input_locked {
                break;
            }
        }
        assert!(
            !app.memory.input_locked,
            "Tick must unlock mismatch after show duration"
        );

        // Match every pair through Message::MemoryFlipCard and verify Won + profile stars.
        let total_pairs = app.memory.difficulty.pairs();
        for _ in 0..total_pairs {
            let (a, b) = (0..app.memory.cards.len())
                .find_map(|i| {
                    if app.memory.cards[i].state != crate::games::memory::CardState::FaceDown {
                        return None;
                    }
                    ((i + 1)..app.memory.cards.len())
                        .find(|&j| {
                            app.memory.cards[j].state == crate::games::memory::CardState::FaceDown
                                && app.memory.cards[i].pattern_id == app.memory.cards[j].pattern_id
                        })
                        .map(|j| (i, j))
                })
                .expect("unmatched pair exists");
            let _ = app.update(Message::MemoryFlipCard(a));
            let _ = app.update(Message::MemoryFlipCard(b));
        }
        assert_eq!(app.memory.phase, MemoryPhase::Won);
        assert_eq!(
            app.meta.profile.stars.get("memory_beginner").copied(),
            Some(star_from_hint_max(app.memory.max_hint_used())),
            "profile stars must match unified star_from_hint_max"
        );
        assert_eq!(app.meta.profile.stars.get("memory_beginner"), Some(&3));
    }

    #[test]
    fn memory_handle_event_matches_responsive_grid_layout() {
        let mut app = fresh_app();
        app.active_game = GameKind::Memory;
        app.memory.start_game_seeded(MemoryDifficulty::Hard, 7);
        // Tight bounds forcing scaled-down card size from compute_memory_grid_layout.
        let bounds = Rectangle {
            x: 0.0,
            y: 0.0,
            width: 420.0,
            height: 360.0,
        };
        let layout =
            draw::compute_memory_grid_layout(app.memory.rows, app.memory.cols, bounds.size()).expect("valid layout");
        let target_row = 2;
        let target_col = 3;
        let cx = layout.offset_x + target_col as f32 * (layout.card_size + layout.gap) + layout.card_size * 0.5;
        let cy = layout.offset_y + target_row as f32 * (layout.card_size + layout.gap) + layout.card_size * 0.5;
        let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let (status, msg) =
            app.memory_handle_event(ev.clone(), bounds, mouse::Cursor::Available(iced::Point::new(cx, cy)));
        assert_eq!(status, canvas::event::Status::Captured);
        assert!(matches!(msg, Some(Message::MemoryFlipCard(idx)) if idx == target_row * app.memory.cols + target_col));

        // Clicking inside the inter-card gap must be ignored.
        let gap_x = layout.offset_x + layout.card_size + layout.gap * 0.5;
        let (status, msg) = app.memory_handle_event(ev, bounds, mouse::Cursor::Available(iced::Point::new(gap_x, cy)));
        assert_eq!(status, canvas::event::Status::Ignored);
        assert!(msg.is_none());
    }

    #[test]
    fn memory_hints_and_auto_solve_respect_meta_economy_and_master_tier() {
        let mut app = fresh_app();
        app.active_game = GameKind::Memory;
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 5;
        // Easy has 8 pairs and hint_limit == 5, allowing us to exercise both
        // insufficient-coin downgrade (before hitting limit) and the hint_limit cap.
        app.memory.start_game_seeded(MemoryDifficulty::Easy, 11);
        app.memory.tick(app.memory.difficulty.preview_secs() + 0.01);
        assert_eq!(app.memory.phase, MemoryPhase::Playing);

        // L1 free.
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_tier, 1);
        assert_eq!(app.memory.hint_count, 1);
        assert_eq!(app.meta.profile.coins, 5);

        // L2 costs 1 coin at Artisan.
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_tier, 2);
        assert_eq!(app.memory.hint_count, 2);
        assert_eq!(app.meta.profile.coins, 4);

        // L3 costs 3 coins at Artisan.
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_tier, 3);
        assert_eq!(app.memory.hint_count, 3);
        assert_eq!(app.meta.profile.coins, 1);

        // Insufficient coins (1 < 3) while still under hint_limit (3 < 5):
        // downgrade lands on already-used L2 -> blocked without charging, status = HintDowngraded.
        let matched_before = app.memory.matched_pairs;
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.meta.profile.coins, 1, "downgrade must not deduct coins");
        assert_eq!(app.memory.hint_count, 3, "downgrade must not burn hint_limit");
        assert_eq!(app.memory.matched_pairs, matched_before);
        assert_eq!(
            app.memory_status.as_deref(),
            Some(I18n::t(&app.meta.language, I18nKey::HintDowngraded))
        );

        // Top up coins and consume remaining 2 hints to hit Easy's hint_limit (5).
        app.meta.profile.coins = 10;
        let _ = app.update(Message::MemoryHint); // hint #4 (-3 -> 7)
        let _ = app.update(Message::MemoryHint); // hint #5 (-3 -> 4)
        assert_eq!(app.memory.hint_count, 5);
        assert_eq!(app.meta.profile.coins, 4);
        assert!(app.memory_status.is_none());

        // Hint #6 hits hint_limit cap: no coin deduction, clear limit status shown.
        let matched_at_cap = app.memory.matched_pairs;
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.meta.profile.coins, 4, "hint_limit cap must not deduct coins");
        assert_eq!(app.memory.hint_count, 5);
        assert_eq!(app.memory.matched_pairs, matched_at_cap);
        assert!(
            app.memory_status.is_some(),
            "hint_limit cap must surface status message"
        );
        assert_ne!(
            app.memory_status.as_deref(),
            Some(I18n::t(&app.meta.language, I18nKey::HintDowngraded))
        );

        // Master tier disables L4 auto-solve cleanly.
        app.meta.tier = Tier::Master;
        let _ = app.update(Message::MemoryAutoSolve);
        assert_eq!(
            app.memory.phase,
            MemoryPhase::Playing,
            "Master must block L4 auto-solve"
        );
        assert!(app.memory_status.is_some());

        // Artisan tier allows L4 auto-solve (free, 0★).
        app.meta.tier = Tier::Artisan;
        let _ = app.update(Message::MemoryAutoSolve);
        assert_eq!(app.memory.phase, MemoryPhase::Won);
        assert_eq!(star_from_hint_max(app.memory.max_hint_used()), 0);
        assert!(app.meta.profile.cleared.contains("memory_easy"));
        assert!(!app.meta.profile.stars.contains_key("memory_easy"));
    }

    #[test]
    fn tutorial_skip_writes_marker_only_to_configured_data_dir() {
        // In-memory MetaState (data_dir = None): TutorialSkip completes without disk I/O.
        let mut mem_app = fresh_app();
        mem_app.tiling.phase = GamePhase::Tutorial(TutorialStep::Welcome);
        mem_app.on_home = false;
        let _ = mem_app.update(Message::TutorialSkip);
        assert!(mem_app.on_home);

        // Configured temp dir: TutorialSkip writes tutorial_done inside that dir only.
        let dir = TempTestDir::new("tutorial-done");
        let mut dir_app = fresh_app_with_dir(Some(dir.path()));
        dir_app.tiling.phase = GamePhase::Tutorial(TutorialStep::Welcome);
        dir_app.on_home = false;
        assert!(!dir.path().join("tutorial_done").exists());
        let _ = dir_app.update(Message::TutorialSkip);
        assert!(dir_app.on_home);
        assert!(dir.path().join("tutorial_done").exists());
    }

    #[test]
    fn tiling_hints_persist_across_drag_into_star_scoring() {
        use std::time::Duration;

        // 1. Passive deadlock nudge alone must NOT penalize 3★.
        let mut app = fresh_app();
        app.tiling.start_game(GameMode::Ladder(LadderLevel::Level1));
        app.tiling.last_input_time = Instant::now().checked_sub(Duration::from_secs(20));
        app.check_deadlock_nudge();
        assert!(app.tiling.show_deadlock_nudge);
        assert_eq!(
            app.tiling.max_hint_used, None,
            "passive nudge must not record hint usage"
        );
        app.complete_tiling_level(false);
        assert_eq!(app.meta.profile.stars.get("ladder_Level1"), Some(&3));

        // 2. Active L1 hint + dragging a block resets hint_level to 0, yet awards 2★ (not 3★).
        let mut app = fresh_app();
        app.tiling.start_game(GameMode::Ladder(LadderLevel::Level1));
        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.max_hint_used, Some(HintLevel::L1));
        let block_id = app.tiling.tray_blocks[0].0;
        let _ = app.update(Message::StartDrag(block_id, 50.0, 50.0));
        assert_eq!(app.tiling.hint_level, 0, "hint_level resets on drag");
        assert_eq!(app.tiling.max_hint_used, Some(HintLevel::L1), "max_hint_used persists");
        app.complete_tiling_level(false);
        assert_eq!(app.meta.profile.stars.get("ladder_Level1"), Some(&2));

        // 3. Active L2 hint + drag -> 2★.
        let mut app = fresh_app();
        app.tiling.start_game(GameMode::Ladder(LadderLevel::Level2));
        let _ = app.update(Message::RequestHint);
        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.max_hint_used, Some(HintLevel::L2));
        let block_id = app.tiling.tray_blocks[0].0;
        let _ = app.update(Message::StartDrag(block_id, 50.0, 50.0));
        app.complete_tiling_level(false);
        assert_eq!(app.meta.profile.stars.get("ladder_Level2"), Some(&2));

        // 4. Active L3 HintDone + drag -> 1★.
        let mut app = fresh_app();
        app.tiling.start_game(GameMode::Ladder(LadderLevel::Level3));
        let _ = app.update(Message::RequestHint); // L1
        let _ = app.update(Message::RequestHint); // L2
        let _ = app.update(Message::RequestHint); // L3 -> spawns solver
        let token = app.solver_task.as_ref().unwrap().token;
        let (bid, blk) = app.tiling.tray_blocks[0].clone();
        let _ = app.update(Message::HintDone {
            token,
            result: SolveResult::Found(vec![(bid, BoardPos { row: 0, col: 0 }, blk)]),
        });
        assert_eq!(app.tiling.max_hint_used, Some(HintLevel::L3));
        let _ = app.update(Message::StartDrag(bid, 50.0, 50.0));
        app.complete_tiling_level(false);
        assert_eq!(app.meta.profile.stars.get("ladder_Level3"), Some(&1));
    }

    #[test]
    fn tiling_undo_and_redo_blocked_while_dragging() {
        let mut app = fresh_app();
        let (bid, blk) = app.tiling.tray_blocks[0].clone();
        // Place block 0 on board at (0,0) via drag lifecycle.
        let _ = app.update(Message::StartDrag(bid, BOARD_OFFSET_X + 10.0, BOARD_OFFSET_Y + 10.0));
        assert!(app.tiling.dragging.is_some());
        if let Some(ref mut drag) = app.tiling.dragging {
            drag.snap_pos = Some(BoardPos { row: 0, col: 0 });
        }
        let _ = app.update(Message::EndDrag);
        assert_eq!(app.tiling.board.placed_blocks.len(), 1);

        // Pick up the placed block (which pushes UndoAction::Remove onto undo_stack).
        let _ = app.update(Message::PickUpBlock(bid, BOARD_OFFSET_X + 10.0, BOARD_OFFSET_Y + 10.0));
        assert!(app.tiling.dragging.is_some());
        assert_eq!(app.tiling.board.placed_blocks.len(), 0);
        let undo_len = app.tiling.undo_stack.len();

        // Undo and Redo while dragging must be ignored (preventing duplicate block_ids).
        let _ = app.update(Message::Undo);
        let _ = app.update(Message::Redo);
        assert_eq!(app.tiling.board.placed_blocks.len(), 0);
        assert_eq!(app.tiling.undo_stack.len(), undo_len);

        // Dropping off-board returns block cleanly to tray once (no duplicate).
        if let Some(ref mut drag) = app.tiling.dragging {
            drag.snap_pos = None;
        }
        let _ = app.update(Message::EndDrag);
        let count_in_tray = app.tiling.tray_blocks.iter().filter(|(id, _)| *id == bid).count();
        let count_on_board = app
            .tiling
            .board
            .placed_blocks
            .iter()
            .filter(|pb| pb.block_id == bid)
            .count();
        assert_eq!(count_in_tray + count_on_board, 1, "block {blk:?} must never duplicate");
    }

    #[test]
    fn tiling_start_drag_and_pickup_preserve_cursor_coords() {
        let mut app = fresh_app();
        let bid = app.tiling.tray_blocks[0].0;
        let _ = app.update(Message::StartDrag(bid, 312.5, 198.0));
        let drag = app.tiling.dragging.as_ref().expect("dragging started");
        assert_eq!(drag.cursor_pos, (312.5, 198.0));

        // Place at (0,0) and pick up with explicit coordinates.
        if let Some(ref mut d) = app.tiling.dragging {
            d.snap_pos = Some(BoardPos { row: 0, col: 0 });
        }
        let _ = app.update(Message::EndDrag);
        let _ = app.update(Message::PickUpBlock(bid, 42.0, 38.0));
        let drag = app.tiling.dragging.as_ref().expect("block picked up");
        assert_eq!(drag.cursor_pos, (42.0, 38.0));
    }

    #[test]
    fn tiling_creative_completion_enters_won_without_awarding_coins() {
        let mut app = fresh_app();
        app.tiling.start_creative(CreativePattern::Flower);
        let coins_before = app.meta.profile.coins;
        let targets = CreativePattern::Flower.target_cells();

        // Pre-fill all target cells except the last one.
        for &(r, c) in &targets[..targets.len() - 1] {
            app.tiling.board.grid[r][c] = Some(999);
        }
        let (last_r, last_c) = *targets.last().unwrap();

        // Find the 1x1 Filler block in the tray and drop it onto the final target cell.
        let filler_id = app
            .tiling
            .tray_blocks
            .iter()
            .find(|(_, b)| b.block_type == crate::games::tiling::block::BlockType::Filler)
            .expect("inventory includes 1x1 Filler")
            .0;
        let _ = app.update(Message::StartDrag(filler_id, 100.0, 100.0));
        if let Some(ref mut drag) = app.tiling.dragging {
            drag.snap_pos = Some(BoardPos {
                row: last_r,
                col: last_c,
            });
        }
        let _ = app.update(Message::EndDrag);

        assert_eq!(app.tiling.phase, GamePhase::Won, "Creative completion must enter Won");
        assert!(app.tiling.win_anim.is_some(), "Creative completion must spawn win anim");
        assert_eq!(app.meta.profile.coins, coins_before, "Creative Mode awards no coins");
        assert!(
            app.meta.profile.cleared.is_empty(),
            "Creative Mode does not mark cleared"
        );
    }

    #[test]
    fn tiling_new_game_does_not_save_won_board() {
        let dir = TempTestDir::new("new-game-won");
        let mut app = fresh_app_with_dir(Some(dir.path()));
        app.tiling.phase = GamePhase::Won;
        let _ = app.update(Message::NewGame);
        assert!(app.on_home);
        assert!(!app.has_save_file(), "NewGame from Won must not write save.json");

        // In Playing phase, NewGame DOES save progress.
        app.tiling.start_game(GameMode::FullBoard);
        app.on_home = false;
        let _ = app.update(Message::NewGame);
        assert!(app.has_save_file(), "NewGame from Playing must write save.json");
    }

    #[test]
    fn sokoban_win_and_redo_record_progression_without_double_award() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        let coins_before = app.meta.profile.coins;

        // Solve intro 1: R, U, L(push).
        let _ = app.update(Message::SokoMove(Direction::Right));
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));

        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.best_steps("sokoban_intro_1"), Some(3));
        assert!(app.meta.profile.cleared.contains("sokoban_intro_1"));
        assert_eq!(app.meta.profile.stars.get("sokoban_intro_1"), Some(&3));
        let coins_after_win = app.meta.profile.coins;
        assert!(coins_after_win > coins_before, "Sokoban first clear must award coins");

        // Undo then Redo back into Won: anti-grind ensures no double coin award.
        let _ = app.update(Message::SokoUndo);
        assert_eq!(app.sokoban.phase, SokobanPhase::Playing);
        let _ = app.update(Message::SokoRedo);
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(
            app.meta.profile.coins, coins_after_win,
            "Redo win must not double-award"
        );
    }

    #[test]
    fn select_tier_startup_checkin_language_guard_and_sudoku_guard() {
        let mut app = fresh_app();

        // Tier switcher updates meta.tier.
        let _ = app.update(Message::SelectTier(Tier::Master));
        assert_eq!(app.meta.tier, Tier::Master);
        let _ = app.update(Message::SelectTier(Tier::Artisan));
        assert_eq!(app.meta.tier, Tier::Artisan);

        // Startup check-in awards coins once per day and stores checkin_bonus.
        let coins_before = app.meta.profile.coins;
        let bonus = app.run_startup_checkin();
        assert_eq!(bonus, 5);
        assert_eq!(app.checkin_bonus, 5);
        assert_eq!(app.meta.profile.coins, coins_before + 5);
        assert_eq!(app.run_startup_checkin(), 0, "same-day check-in awards 0");

        // Language toggle is blocked when no CJK font is available.
        app.meta.cjk_available = false;
        app.meta.language = Language::English;
        let _ = app.update(Message::ToggleLanguage);
        assert_eq!(
            app.meta.language,
            Language::English,
            "ToggleLanguage must not switch to Chinese without a CJK font"
        );
        app.meta.cjk_available = true;
        let _ = app.update(Message::ToggleLanguage);
        assert_eq!(app.meta.language, Language::Chinese);

        // Selecting planned Sudoku stays on collection home instead of falling through to Tiling.
        app.on_home = true;
        app.active_game = GameKind::Tiling;
        let _ = app.update(Message::SelectGame(GameKind::Sudoku));
        assert!(app.on_home, "Sudoku must stay on home while planned");
        assert_ne!(app.active_game, GameKind::Sudoku);
    }

    #[test]
    fn board_interaction_is_blocked_while_solution_anim_active() {
        let mut app = fresh_app();
        app.tiling.solution_anim = Some(SolutionAnimation {
            steps: vec![],
            current_step: 0,
        });
        let bid = app.tiling.tray_blocks[0].0;
        let tray_before = app.tiling.tray_blocks.len();
        let _ = app.update(Message::StartDrag(bid, 50.0, 50.0));
        assert!(app.tiling.dragging.is_none());
        assert_eq!(app.tiling.tray_blocks.len(), tray_before);
    }
}
