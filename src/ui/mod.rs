// UI module: iced application shell, message routing, subscriptions, and shared wood styles.
// Design: hand-carved wood material system — logo #wood gradient, grain strokes,
// bevel + drop-shadow (see src/ui/draw.rs for material params).
//
// Screen-specific views, update handlers, and tests live in sibling submodules:
//   home.rs     — Collection Home & top-level navigation
//   meta_hud.rs — Meta HUD, Tier switcher, global settings/meta toggles
//   tiling.rs   — Tiling Puzzle views, tutorial, pattern picker, drag/hint/solver lifecycle
//   memory.rs   — Memory Match views, hints, tick, and responsive click hit-testing
//   sokoban.rs  — Sokoban views, movement/undo/redo, and input message mapping
//   draw.rs     — Procedural 2D wood canvas renderer

mod draw;
mod home;
mod memory;
mod meta_hud;
mod sokoban;
mod tiling;

use std::sync::OnceLock;
use std::time::Instant;

use iced::widget::{button, canvas, container, text};
use iced::{keyboard, mouse, Color, Element, Rectangle, Renderer, Subscription, Task, Theme};

use crate::core::{Game, GameKind, Language, Tier};
use crate::games::memory::{MemoryDifficulty, MemoryPhase, MemoryState};
use crate::games::sokoban::level::Direction;
use crate::games::sokoban::state::SokobanPhase;
use crate::games::sokoban::{SokobanCanvasState, SokobanState};
use crate::games::tiling::solver::{CancelFlag, SolveOutcome};
use crate::games::tiling::{
    Block, BoardPos, CreativePattern, GameMode, GamePhase, I18n, I18nKey, TilingCanvasState, TilingState,
    BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE,
};
use crate::meta::MetaState;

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

/// Format a 0..=3 star rating as filled/empty star glyphs (e.g. `★★☆`).
fn format_stars(stars: u8) -> String {
    let filled = usize::from(stars.min(3));
    let empty = 3 - filled;
    format!("{}{}", "\u{2605}".repeat(filled), "\u{2606}".repeat(empty))
}

/// Shared language-toggle button disabled when no CJK font is available.
fn btn_lang_button(lang: &Language, cjk_available: bool) -> Element<'static, Message> {
    button(text(I18n::t(lang, I18nKey::LangToggle)).size(13))
        .padding([6, 14])
        .on_press_maybe(if cjk_available {
            Some(Message::ToggleLanguage)
        } else {
            None
        })
        .into()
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
    ShowLadderSelect,
    BackFromLadderSelect,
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
    SokoHint,
    SokoAutoStep,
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

/// Root iced application model hosting MetaState and all playable game states.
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
    pub ladder_select: bool,
    pub show_settings: bool,
    pub solver_task: Option<SolverTaskState>,
    pub solver_token_seq: u64,
}

impl PuzzleApp {
    /// Window title displayed by iced.
    pub fn title(&self) -> String {
        String::from("益智木质拼图 - Logic Wood Puzzle")
    }

    /// Check whether a tiling save file exists in `self.meta.data_dir`.
    fn has_save_file(&self) -> bool {
        self.meta
            .data_dir
            .as_deref()
            .map(|dir| dir.join("save.json").exists())
            .unwrap_or(false)
    }

    /// Check whether the first-run onboarding tutorial should be displayed.
    pub fn should_show_tutorial() -> bool {
        dirs::data_dir()
            .map(|d| !d.join("logic-wood-puzzle").join("tutorial_done").exists())
            .unwrap_or(false)
    }

    /// Elm update dispatch across Collection Home, Meta HUD, Tiling, Memory Match, and Sokoban.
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
            // --- Tiling ---
            Message::SelectMode(mode) => self.handle_tiling_select_mode(mode),
            Message::Reset => self.handle_tiling_reset(),
            Message::NewGame => self.handle_tiling_new_game(),
            Message::Undo => self.handle_tiling_undo(),
            Message::Redo => self.handle_tiling_redo(),
            Message::SaveGame => self.handle_tiling_save_game(),
            Message::ShowPatternSelect => {
                self.pattern_select = true;
                self.ladder_select = false;
            }
            Message::BackFromPatternSelect => self.pattern_select = false,
            Message::ShowLadderSelect => {
                self.ladder_select = true;
                self.pattern_select = false;
            }
            Message::BackFromLadderSelect => self.ladder_select = false,
            Message::ToggleSettings => self.show_settings = !self.show_settings,
            Message::TutorialNext => self.handle_tutorial_next(),
            Message::TutorialSkip => self.handle_tutorial_skip(),
            Message::SelectCreativePattern(pattern) => self.handle_select_creative_pattern(pattern),
            Message::NextLevel => self.handle_tiling_next_level(),
            Message::StartDrag(block_id, x, y) => self.handle_start_drag(block_id, x, y),
            Message::PickUpBlock(block_id, x, y) => self.handle_pick_up_block(block_id, x, y),
            Message::ReturnBlockToTray(block_id) => self.handle_return_block_to_tray(block_id),
            Message::DragMove(x, y) => self.handle_drag_move(x, y),
            Message::EndDrag => self.handle_end_drag(),
            Message::RotateBlock => self.handle_rotate_block(),
            Message::FlipBlock => self.handle_flip_block(),
            Message::RotateHovered(block_id) => self.handle_rotate_hovered(block_id),
            Message::FlipHovered(block_id) => self.handle_flip_hovered(block_id),
            Message::InvalidFlashTick => {}
            Message::RequestHint => return self.handle_request_hint(),
            Message::RequestSolution => return self.handle_request_solution(),
            Message::CancelSolver => self.handle_cancel_solver(),
            Message::SolverTick => self.handle_solver_tick(),
            Message::HintDone { token, result } => self.handle_hint_done(token, result),
            Message::SolveDone { token, result } => return self.handle_solve_done(token, result),
            Message::SolutionAnimTick => return self.handle_solution_anim_tick(),
            Message::DismissDeadlockNudge => self.handle_dismiss_deadlock_nudge(),
            // --- Meta / global settings ---
            Message::ToggleLanguage => self.handle_toggle_language(),
            Message::SelectTier(tier) => self.handle_select_tier(tier),
            Message::ToggleSound => self.handle_toggle_sound(),
            Message::ToggleHelp => self.handle_toggle_help(),
            Message::DismissBreakReminder => self.handle_dismiss_break_reminder(),
            // --- Collection home & save load ---
            Message::LoadGame => self.handle_load_game(),
            Message::SelectGame(kind) => self.handle_select_game(kind),
            Message::MemoryBackToGames | Message::BackToHome => self.handle_back_to_home(),
            // --- Shared periodic tick ---
            Message::Tick => {
                self.tick_tiling();
                self.tick_memory();
            }
            // --- Memory Match ---
            Message::MemorySelectDifficulty(d) => self.handle_memory_select_difficulty(d),
            Message::MemoryFlipCard(idx) => self.handle_memory_flip_card(idx),
            Message::MemoryHint => self.handle_memory_hint(),
            Message::MemoryAutoSolve => self.handle_memory_auto_solve(),
            Message::MemoryReset => self.handle_memory_reset(),
            // --- Sokoban ---
            Message::SokoSelectLevel(key) => self.handle_soko_select_level(key),
            Message::SokoMove(dir) => self.handle_soko_move(dir),
            Message::SokoUndo => self.handle_soko_undo(),
            Message::SokoRedo => self.handle_soko_redo(),
            Message::SokoReset => self.handle_soko_reset(),
            Message::SokoHint => self.handle_soko_hint(),
            Message::SokoAutoStep => self.handle_soko_auto_step(),
            Message::SokoBackToLevels => self.handle_soko_back_to_levels(),
        }
        Task::none()
    }

    /// Elm view dispatch across screens.
    pub fn view(&self) -> Element<'_, Message> {
        if self.on_home {
            return self.view_collection_home();
        }
        if self.pattern_select {
            return self.view_pattern_select();
        }
        if self.ladder_select {
            return self.view_ladder_select();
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

    /// Periodic animation/timer subscriptions and global Escape-to-home shortcut.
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
            return (status, soko_msg.map(sokoban::sokoban_message_to_ui));
        }
        let (status, tiling_input) = self.tiling.handle_event(&mut state.tiling, ev, bounds, cursor);
        (status, tiling_input.map(tiling::tiling_input_to_ui))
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

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn fresh_app_with_dir(dir: Option<std::path::PathBuf>) -> PuzzleApp {
        let mut app = PuzzleApp {
            tiling: TilingState::new(),
            memory: MemoryState::new(),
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
            ladder_select: false,
            show_settings: false,
            solver_task: None,
            solver_token_seq: 0,
        };
        app.meta.sound_enabled = false;
        app.tiling.start_game(GameMode::FullBoard);
        app
    }

    pub(super) fn fresh_app() -> PuzzleApp {
        fresh_app_with_dir(None)
    }

    pub(super) struct TempTestDir(std::path::PathBuf);

    impl TempTestDir {
        pub(super) fn new(tag: &str) -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let n = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("lwp-ui-{tag}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp test dir");
            Self(path)
        }

        pub(super) fn path(&self) -> std::path::PathBuf {
            self.0.clone()
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
