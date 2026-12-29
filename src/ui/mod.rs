// UI module: iced application shell, message routing, subscriptions, and shared workshop helpers.
//
// Screen-specific views, update handlers, and tests live in sibling submodules:
//   theme.rs      — Craft Material semantic tokens & custom widget styles (buttons + text_input)
//   svg_assets.rs — Embedded SVG emblems, toolbar icons, and Memory Match carved totems
//   home.rs       — Four-card Wooden Box Collection Home & top-level navigation
//   meta_hud.rs   — Global Workshop top bar, Stamp Album badge, Material Switcher, and Craft Tier
//   collection.rs — Full-screen Workshop Collection Book (Stamp Map, Materials, 15 Wood Totems)
//   tiling.rs     — Tiling Puzzle views, Silhouette Blueprint Editor, hints, solver, and ceremony
//   memory.rs     — Memory Match centered SVG totem grid, Solo & 2P Co-Play, and ceremony
//   sokoban.rs    — Sokoban full-viewport diorama, movement/undo/redo, par badge, and ceremony
//   sudoku.rs     — Wood Sudoku 4×4/6×6/9×9 level selector, canvas + tactile numpad, hints, ceremony
//   draw.rs       — Procedural 2D wood canvas renderer

pub mod svg_assets;
pub mod theme;

mod collection;
#[allow(dead_code)] // Wave 2A kept legacy Sunlit-default draw_* wrappers in draw.rs (unowned by Wave 2B).
mod draw;
mod home;
mod memory;
mod meta_hud;
mod sokoban;
mod sudoku;
mod tiling;

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;

use iced::widget::{button, canvas, column, container, row, stack, text};
use iced::{keyboard, mouse, Element, Rectangle, Renderer, Size, Subscription, Task, Theme};

use crate::core::{Game, GameKind, Language, MetaDelta, Tier};
use crate::games::memory::{MemoryDifficulty, MemoryPhase, MemoryPlayMode, MemoryState};
use crate::games::sokoban::level::Direction;
use crate::games::sokoban::state::SokobanPhase;
use crate::games::sokoban::{LevelPack, SokobanCanvasState, SokobanState};
use crate::games::sudoku::{SudokuCanvasState, SudokuPhase, SudokuSize, SudokuState};
use crate::games::tiling::solver::{CancelFlag, SolveOutcome};
use crate::games::tiling::{
    Block, BlueprintEditorState, BoardPos, CreativeCategory, CreativePattern, CustomBlueprint, GameMode, GamePhase,
    I18n, I18nKey, StageChapter, TilingCanvasState, TilingState,
};
use crate::meta::{DesktopMaterial, MetaState};

pub use collection::CollectionTab;
pub use sokoban::{reload_soko_packs, SokoSelectTab};
pub use tiling::reload_saved_blueprints;

use svg_assets::{themed_icon, UiIcon};

/// Responsive typography scale honoring `Tier::Sprout` accessibility (`>= 18px` body/CTA floor).
#[derive(Clone, Copy, Debug)]
pub(super) struct TypeScale {
    pub display: f32,
    pub h1: f32,
    pub h2: f32,
    pub body: f32,
    pub caption: f32,
    pub toolbar: f32,
}

pub(super) const fn type_scale(tier: Tier) -> TypeScale {
    match tier {
        Tier::Sprout => TypeScale {
            display: 36.0,
            h1: 28.0,
            h2: 22.0,
            body: 18.0,
            caption: 14.0,
            toolbar: 14.0,
        },
        Tier::Artisan | Tier::Master => TypeScale {
            display: 34.0,
            h1: 26.0,
            h2: 20.0,
            body: 16.0,
            caption: 13.0,
            toolbar: 13.0,
        },
    }
}

/// Format a 0..=3 star rating using verified crisp glyphs (no tofu-prone `\u{2606}`).
pub(super) fn format_stars(stars: u8) -> String {
    let filled = usize::from(stars.min(3));
    if filled == 0 {
        return "0/3 \u{2605}".to_string();
    }
    let empty = 3 - filled;
    format!("{}{}", "\u{2605}".repeat(filled), "\u{00B7}".repeat(empty))
}

/// Localized display name for a tabletop craft material ID (zero tofu glyphs).
pub(super) fn localized_material_name(lang: &Language, id: &str) -> String {
    DesktopMaterial::from_id(id)
        .map(|m| m.display_name(lang).to_string())
        .unwrap_or_else(|| id.to_string())
}

/// Shared themed language-toggle button disabled when no CJK font is available.
pub(super) fn btn_lang_button(lang: &Language, cjk_available: bool, mat: DesktopMaterial) -> Element<'static, Message> {
    button(text(I18n::t(lang, I18nKey::LangToggle)).size(13))
        .padding([7, 12])
        .style(theme::secondary_button_mat(mat))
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
    pub sudoku: SudokuCanvasState,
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
    TilingBackToModes,
    RequestHint,
    RequestSolution,
    NextLevel,
    PickUpBlock(usize, f32, f32),
    ClickPlace(f32, f32),
    ReturnBlockToTray(usize),
    RotateHovered(usize),
    FlipHovered(usize),
    InvalidFlashTick,
    SolutionAnimTick,
    Undo,
    Redo,
    ToggleLanguage,
    ToggleSound,
    ToggleTheme,
    ToggleMaterialPicker,
    SelectMaterial(DesktopMaterial),
    EscapeKey,
    ToggleHelp,
    SaveGame,
    LoadGame,
    Tick,
    WindowResized(Size),
    SelectCreativePattern(CreativePattern),
    SelectCreativeCategory(Option<CreativeCategory>),
    ShowPatternSelect,
    BackFromPatternSelect,
    ShowLadderSelect,
    BackFromLadderSelect,
    SelectTilingStageChapter(StageChapter),
    StartDailyTiling,
    ToggleSettings,
    DismissBreakReminder,
    TutorialNext,
    TutorialSkip,
    // --- Memory Match ---
    SelectGame(GameKind),
    MemorySetPlayMode(MemoryPlayMode),
    MemorySelectDifficulty(MemoryDifficulty),
    MemoryFlipCard(usize),
    MemorySkipPreview,
    MemoryUndoReset,
    MemoryHint,
    MemoryAutoSolve,
    MemoryReset,
    MemoryBackToDifficulty,
    MemoryBackToGames,
    // --- Sokoban ---
    SokoSelectTab(SokoSelectTab),
    SokoSelectLevel(String),
    SokoSelectPackLevel(usize, usize),
    SokoRefreshPacks,
    SokoNextLevel,
    SokoMove(Direction),
    SokoLineMove(Direction, usize),
    SokoUndo,
    SokoRedo,
    SokoReset,
    SokoHint,
    SokoAutoStep,
    SokoBackToLevels,
    // --- Tiling Silhouette Blueprint Editor ---
    OpenBlueprintEditor,
    CloseBlueprintEditor,
    BlueprintToggleCell(usize, usize),
    BlueprintNameChanged(String),
    BlueprintImportPathChanged(String),
    BlueprintClear,
    BlueprintVerify,
    BlueprintPlay,
    BlueprintExportJson,
    BlueprintImportJson,
    BlueprintRefreshSaved,
    BlueprintLoadSaved(usize),
    BlueprintPlaySaved(usize),
    // --- Wood Sudoku ---
    SudokuSelectSizeTab(SudokuSize),
    SudokuSelectLevel(String),
    SudokuSelectCell(usize, usize),
    SudokuInputDigit(u8),
    SudokuClearCell,
    SudokuMoveSelection(i32, i32),
    SudokuToggleNoteMode,
    SudokuUndo,
    SudokuRedo,
    SudokuReset,
    SudokuHint,
    SudokuAutoStep,
    SudokuNextLevel,
    SudokuBackToLevels,
    // --- Workshop Collection Book ---
    OpenCollectionBook,
    CloseCollectionBook,
    CollectionSelectTab(CollectionTab),
    CollectionLaunchLevel(GameKind, String),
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
    /// Transient status message shown in Memory Match (e.g. hint disabled/limit reached).
    pub memory_status: Option<String>,
    pub sokoban: SokobanState,
    pub soko_phase: SokoShellPhase,
    /// Level start timestamp for Sokoban completion elapsed reporting.
    pub soko_start_time: Option<Instant>,
    /// Active chapter / custom-packs tab on the Sokoban level selector.
    pub soko_select_tab: SokoSelectTab,
    /// Loaded Sokoban level packs (index 0 is always the bundled Workshop Bonus pack).
    pub soko_packs: Vec<LevelPack>,
    /// Validation error banners collected while scanning `<data_dir>/packs`.
    pub soko_pack_errors: Vec<String>,
    /// Currently playing `(pack_idx, level_idx)` when launched from a custom/bonus pack.
    pub soko_active_pack: Option<(usize, usize)>,
    pub sudoku: SudokuState,
    pub sudoku_phase: SudokuPhase,
    pub sudoku_size_tab: SudokuSize,
    pub sudoku_start_time: Option<Instant>,
    pub active_game: GameKind,
    pub on_home: bool,
    pub on_collection: bool,
    pub collection_tab: CollectionTab,
    pub meta: MetaState,
    /// Most recent completion delta rendered in Victory Stamp Ceremony plaques.
    pub last_meta_delta: Option<MetaDelta>,
    /// Current live window dimensions (drives responsive Memory Match SVG grid sizing).
    pub window_size: Size,
    pub pattern_select: bool,
    pub ladder_select: bool,
    pub blueprint_editor_open: bool,
    pub blueprint_editor: BlueprintEditorState,
    pub blueprint_import_path: String,
    pub saved_blueprints: Vec<(PathBuf, CustomBlueprint)>,
    pub saved_blueprint_errors: Vec<String>,
    pub show_settings: bool,
    /// Whether the Craft Desktop Material switcher modal overlay is currently visible.
    pub show_material_picker: bool,
    /// Active chapter tab on the 24-stage Tiling stage selector.
    pub tiling_stage_chapter: StageChapter,
    /// Active blueprint category filter (`None` = All 26 blueprints).
    pub tiling_creative_category: Option<CreativeCategory>,
    pub solver_task: Option<SolverTaskState>,
    pub solver_token_seq: u64,
}

impl PuzzleApp {
    /// Window title displayed by iced.
    pub fn title(&self) -> String {
        match self.meta.language {
            Language::Chinese => String::from("逻辑木拼 · Logic Wood Puzzle"),
            Language::English => String::from("Logic Wood Puzzle"),
        }
    }

    /// Check whether a tiling save file exists in `self.meta.data_dir`.
    fn has_save_file(&self) -> bool {
        self.meta
            .data_dir
            .as_deref()
            .map(|dir| dir.join("save.json").exists())
            .unwrap_or(false)
    }

    /// Render the shared Victory Stamp Ceremony ribbons driven by `self.last_meta_delta`.
    pub(super) fn view_victory_ceremony_badges(&self) -> Option<Element<'_, Message>> {
        let delta = self.last_meta_delta.as_ref()?;
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let mut badges = column![].spacing(8).align_x(iced::Alignment::Center);

        if delta.is_new_stamp {
            let ribbon = container(
                row![
                    themed_icon(UiIcon::Stamp, 18.0, p.accent_gold),
                    text(I18n::t(lang, I18nKey::NewStamp))
                        .size(ts.caption + 1.0)
                        .color(p.ink_primary),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
            .padding([6, 16])
            .style(theme::stamp_badge_style_mat(mat));
            badges = badges.push(ribbon);
        }

        if delta.best_stars_improved {
            let detail = format!(
                "\u{2605} {} ({} \u{2192} {})",
                I18n::t(lang, I18nKey::StampImproved),
                delta.prev_stars,
                delta.new_stars,
            );
            let ribbon = container(text(detail).size(ts.caption + 1.0).color(p.ink_primary))
                .padding([5, 14])
                .style(theme::stamp_badge_style_mat(mat));
            badges = badges.push(ribbon);
        }

        if let Some(ref material_id) = delta.unlocked_material {
            let mat_name = localized_material_name(lang, material_id);
            let banner = format!("{}: {mat_name}", I18n::t(lang, I18nKey::MaterialUnlocked));
            let ribbon = container(
                row![
                    themed_icon(UiIcon::Stamp, 18.0, p.accent_sage),
                    text(banner).size(ts.caption + 1.0).color(p.ink_primary),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
            .padding([7, 16])
            .style(theme::stamp_badge_style_mat(mat));
            badges = badges.push(ribbon);
        }

        let summary = meta_hud::format_workshop_summary(lang, delta.total_stamps, self.meta.profile.total_stars());
        badges = badges.push(
            row![
                themed_icon(UiIcon::Stamp, 15.0, p.accent_gold),
                text(summary).size(ts.caption).color(p.ink_secondary),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );

        Some(badges.into())
    }

    /// Safely cancel an in-progress Tiling drag, returning the piece to its original
    /// tray slot so no wooden piece can ever be lost on Escape or navigation (P5).
    pub(super) fn cancel_tiling_drag(&mut self) {
        if let Some(drag) = self.tiling.dragging.take() {
            let idx = drag
                .tray_index
                .unwrap_or(self.tiling.tray_blocks.len())
                .min(self.tiling.tray_blocks.len());
            self.tiling.tray_blocks.insert(idx, (drag.block_id, drag.block));
            self.tiling.selected_block = Some(drag.block_id);
        }
    }

    /// True while a modal or blocking overlay sits above the active game canvas (P5).
    pub(super) fn has_blocking_overlay(&self) -> bool {
        self.show_material_picker
            || self.meta.show_help
            || self.meta.show_break_reminder
            || self.tiling.show_deadlock_nudge
    }

    /// Transform live centered Tiling canvas pointer coordinates into canonical Tiling
    /// coordinate space before delegating to `TilingState::handle_event`.
    pub(super) fn tiling_canvas_update(
        &self,
        tiling_state: &mut TilingCanvasState,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let layout = draw::compute_tiling_scene_layout(&self.tiling.board, &self.tiling.tray_blocks, bounds.size());
        if let Some(local_pos) = cursor.position_in(bounds) {
            let canonical = layout.canvas_to_tiling(local_pos);
            if matches!(ev, canvas::Event::Mouse(mouse::Event::CursorMoved { .. })) && self.tiling.dragging.is_some() {
                if tiling_state.invalid_flash_remaining > 0 {
                    tiling_state.invalid_flash_remaining = tiling_state.invalid_flash_remaining.saturating_sub(1);
                    if tiling_state.invalid_flash_remaining == 0 {
                        tiling_state.invalid_cells.clear();
                    }
                }
                tiling_state.hover_pos = Some((canonical.x, canonical.y));
                return (
                    canvas::event::Status::Captured,
                    Some(Message::DragMove(canonical.x, canonical.y)),
                );
            }
            if canonical.x >= 0.0 && canonical.y >= 0.0 {
                let mapped_bounds = Rectangle {
                    x: 0.0,
                    y: 0.0,
                    width: (canonical.x + 1024.0).max(4096.0),
                    height: (canonical.y + 1024.0).max(4096.0),
                };
                let (status, tiling_input) =
                    self.tiling
                        .handle_event(tiling_state, ev, mapped_bounds, mouse::Cursor::Available(canonical));
                return (status, tiling_input.map(tiling::tiling_input_to_ui));
            }
        }
        let (status, tiling_input) = self
            .tiling
            .handle_event(tiling_state, ev, bounds, mouse::Cursor::Unavailable);
        (status, tiling_input.map(tiling::tiling_input_to_ui))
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
                    | Message::ClickPlace(_, _)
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
        // Exclude EscapeKey so pressing Escape cleanly pops the nudge layer
        // instead of dismissing the nudge AND jumping Home in one press (P5).
        if !matches!(
            message,
            Message::Tick
                | Message::SolverTick
                | Message::SolutionAnimTick
                | Message::InvalidFlashTick
                | Message::WindowResized(_)
                | Message::SolveDone { .. }
                | Message::HintDone { .. }
                | Message::EscapeKey
        ) {
            self.tiling.note_input();
        }
        match message {
            // --- Tiling ---
            Message::SelectMode(mode) => self.handle_tiling_select_mode(mode),
            Message::Reset => self.handle_tiling_reset(),
            Message::NewGame => self.handle_tiling_new_game(),
            Message::TilingBackToModes => self.handle_tiling_back_to_modes(),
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
            Message::SelectTilingStageChapter(chapter) => self.tiling_stage_chapter = chapter,
            Message::SelectCreativeCategory(cat) => self.tiling_creative_category = cat,
            Message::StartDailyTiling => self.handle_start_daily_tiling(),
            Message::ToggleSettings => self.show_settings = !self.show_settings,
            Message::TutorialNext => self.handle_tutorial_next(),
            Message::TutorialSkip => self.handle_tutorial_skip(),
            Message::SelectCreativePattern(pattern) => self.handle_select_creative_pattern(pattern),
            Message::NextLevel => self.handle_tiling_next_level(),
            Message::StartDrag(block_id, x, y) => self.handle_start_drag(block_id, x, y),
            Message::PickUpBlock(block_id, x, y) => self.handle_pick_up_block(block_id, x, y),
            Message::ClickPlace(x, y) => self.handle_click_place(x, y),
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
            Message::ToggleTheme => self.handle_toggle_theme(),
            Message::ToggleMaterialPicker => self.handle_toggle_material_picker(),
            Message::SelectMaterial(mat) => self.handle_select_material(mat),
            Message::EscapeKey => {
                // Uniform P5 Escape state stack:
                // Modal -> Popover -> Active Drag / Selection -> Home.
                if self.meta.show_help {
                    self.meta.show_help = false;
                } else if self.meta.show_break_reminder {
                    self.meta.show_break_reminder = false;
                } else if self.tiling.show_deadlock_nudge {
                    self.tiling.show_deadlock_nudge = false;
                } else if self.show_material_picker {
                    self.show_material_picker = false;
                } else if self.blueprint_editor_open {
                    self.blueprint_editor_open = false;
                } else if self.on_collection {
                    self.handle_close_collection_book();
                } else if !self.on_home && self.active_game == GameKind::Tiling && self.tiling.dragging.is_some() {
                    self.cancel_tiling_drag();
                } else if !self.on_home && self.active_game == GameKind::Tiling && self.tiling.selected_block.is_some()
                {
                    self.tiling.selected_block = None;
                } else if !self.on_home
                    && self.active_game == GameKind::Sudoku
                    && self.sudoku_phase == SudokuPhase::Playing
                    && self.sudoku.selected.is_some()
                {
                    self.sudoku.select_cell(None);
                } else if !self.on_home {
                    self.handle_back_to_home();
                }
            }
            Message::ToggleHelp => self.handle_toggle_help(),
            Message::DismissBreakReminder => self.handle_dismiss_break_reminder(),
            Message::WindowResized(size) => {
                if size.width.is_finite() && size.height.is_finite() && size.width > 0.0 && size.height > 0.0 {
                    self.window_size = size;
                }
            }
            // --- Collection home & save load ---
            Message::LoadGame => self.handle_load_game(),
            Message::SelectGame(kind) => self.handle_select_game(kind),
            Message::MemoryBackToGames | Message::BackToHome => self.handle_back_to_home(),
            // --- Shared periodic tick ---
            Message::Tick => {
                self.tick_tiling();
                self.tick_memory();
                self.tick_sokoban();
                self.tick_sudoku();
            }
            // --- Workshop Collection Book ---
            Message::OpenCollectionBook => self.handle_open_collection_book(),
            Message::CloseCollectionBook => self.handle_close_collection_book(),
            Message::CollectionSelectTab(tab) => self.handle_collection_select_tab(tab),
            Message::CollectionLaunchLevel(game, key) => self.handle_collection_launch_level(game, key),
            // --- Tiling Silhouette Blueprint Editor ---
            Message::OpenBlueprintEditor => self.handle_open_blueprint_editor(),
            Message::CloseBlueprintEditor => self.handle_close_blueprint_editor(),
            Message::BlueprintToggleCell(r, c) => self.handle_blueprint_toggle_cell(r, c),
            Message::BlueprintNameChanged(name) => self.handle_blueprint_name_changed(name),
            Message::BlueprintImportPathChanged(path) => self.handle_blueprint_import_path_changed(path),
            Message::BlueprintClear => self.handle_blueprint_clear(),
            Message::BlueprintVerify => self.handle_blueprint_verify(),
            Message::BlueprintPlay => self.handle_blueprint_play(),
            Message::BlueprintExportJson => self.handle_blueprint_export_json(),
            Message::BlueprintImportJson => self.handle_blueprint_import_json(),
            Message::BlueprintRefreshSaved => self.handle_blueprint_refresh_saved(),
            Message::BlueprintLoadSaved(idx) => self.handle_blueprint_load_saved(idx),
            Message::BlueprintPlaySaved(idx) => self.handle_blueprint_play_saved(idx),
            // --- Wood Sudoku ---
            Message::SudokuSelectSizeTab(size) => self.handle_sudoku_select_size_tab(size),
            Message::SudokuSelectLevel(key) => self.handle_sudoku_select_level(key),
            Message::SudokuSelectCell(r, c) => self.handle_sudoku_select_cell(r, c),
            Message::SudokuInputDigit(d) => self.handle_sudoku_input_digit(d),
            Message::SudokuClearCell => self.handle_sudoku_clear_cell(),
            Message::SudokuMoveSelection(dr, dc) => self.handle_sudoku_move_selection(dr, dc),
            Message::SudokuToggleNoteMode => self.handle_sudoku_toggle_note_mode(),
            Message::SudokuUndo => self.handle_sudoku_undo(),
            Message::SudokuRedo => self.handle_sudoku_redo(),
            Message::SudokuReset => self.handle_sudoku_reset(),
            Message::SudokuHint => self.handle_sudoku_hint(),
            Message::SudokuAutoStep => self.handle_sudoku_auto_step(),
            Message::SudokuNextLevel => self.handle_sudoku_next_level(),
            Message::SudokuBackToLevels => self.handle_sudoku_back_to_levels(),
            // --- Memory Match ---
            Message::MemorySetPlayMode(mode) => self.handle_memory_set_play_mode(mode),
            Message::MemorySelectDifficulty(d) => self.handle_memory_select_difficulty(d),
            Message::MemoryFlipCard(idx) => self.handle_memory_flip_card(idx),
            Message::MemorySkipPreview => self.handle_memory_skip_preview(),
            Message::MemoryUndoReset => self.handle_memory_undo_reset(),
            Message::MemoryHint => self.handle_memory_hint(),
            Message::MemoryAutoSolve => self.handle_memory_auto_solve(),
            Message::MemoryReset => self.handle_memory_reset(),
            Message::MemoryBackToDifficulty => self.handle_memory_back_to_difficulty(),
            // --- Sokoban ---
            Message::SokoSelectTab(tab) => self.handle_soko_select_tab(tab),
            Message::SokoSelectLevel(key) => self.handle_soko_select_level(key),
            Message::SokoSelectPackLevel(pack_idx, lvl_idx) => self.handle_soko_select_pack_level(pack_idx, lvl_idx),
            Message::SokoRefreshPacks => self.handle_soko_refresh_packs(),
            Message::SokoNextLevel => self.handle_soko_next_level(),
            Message::SokoMove(dir) => self.handle_soko_move(dir),
            Message::SokoLineMove(dir, steps) => self.handle_soko_line_move(dir, steps),
            Message::SokoUndo => self.handle_soko_undo(),
            Message::SokoRedo => self.handle_soko_redo(),
            Message::SokoReset => self.handle_soko_reset(),
            Message::SokoHint => self.handle_soko_hint(),
            Message::SokoAutoStep => self.handle_soko_auto_step(),
            Message::SokoBackToLevels => self.handle_soko_back_to_levels(),
        }
        Task::none()
    }

    /// Elm view dispatch across screens, optionally overlaid with the Craft Material picker modal.
    pub fn view(&self) -> Element<'_, Message> {
        let base = self.view_active_screen();
        if self.show_material_picker {
            stack![base, self.view_material_picker_modal()].into()
        } else {
            base
        }
    }

    fn view_active_screen(&self) -> Element<'_, Message> {
        if self.on_collection {
            return self.view_collection_book();
        }
        if self.on_home {
            return self.view_collection_home();
        }
        if self.blueprint_editor_open {
            return self.view_blueprint_editor();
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
            return match self.sudoku_phase {
                SudokuPhase::LevelSelection => self.view_sudoku_level_select(),
                SudokuPhase::Playing => self.view_sudoku_playing(),
                SudokuPhase::Won => self.view_sudoku_won(),
            };
        }
        match self.tiling.phase {
            GamePhase::ModeSelection => self.view_mode_selection(),
            GamePhase::Tutorial(_) => self.view_tutorial(),
            GamePhase::Playing => self.view_playing(),
            GamePhase::Won => self.view_won(),
        }
    }

    /// Periodic animation/timer subscriptions, window resize tracking, and Escape shortcut
    /// (dismisses open Material Switcher modal before navigating back to Home).
    pub fn subscription(&self) -> Subscription<Message> {
        use std::time::Duration;
        let need_anim = self.tiling.place_anim.is_some()
            || self.tiling.win_anim.is_some()
            || self.tiling.starter_guide_cells().is_some();
        let need_soko_anim = !self.on_home
            && !self.on_collection
            && self.active_game == GameKind::Sokoban
            && self.soko_phase == SokoShellPhase::InGame
            && self.sokoban.slide_anim.is_some();
        let need_memory_tick = !self.on_home
            && !self.on_collection
            && self.active_game == GameKind::Memory
            && matches!(self.memory.phase, MemoryPhase::Preview | MemoryPhase::Playing);
        let need_tiling_timer = !self.on_home
            && !self.on_collection
            && !self.blueprint_editor_open
            && self.active_game == GameKind::Tiling
            && self.tiling.phase == GamePhase::Playing;
        let need_sudoku_timer = !self.on_home
            && !self.on_collection
            && self.active_game == GameKind::Sudoku
            && self.sudoku_phase == SudokuPhase::Playing;
        let need_timer = need_tiling_timer || need_sudoku_timer;
        let need_solver_spinner = self.solver_task.is_some();

        let mut subs: Vec<Subscription<Message>> =
            vec![iced::window::resize_events().map(|(_id, size)| Message::WindowResized(size))];

        if need_anim || need_soko_anim || need_memory_tick {
            subs.push(iced::time::every(Duration::from_millis(16)).map(|_| Message::Tick));
        } else if need_timer {
            subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
        }
        if need_solver_spinner {
            subs.push(iced::time::every(Duration::from_millis(120)).map(|_| Message::SolverTick));
        }
        if self.show_material_picker || !self.on_home || self.on_collection || self.blueprint_editor_open {
            subs.push(keyboard::on_key_press(|key, _mods| {
                if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                    Some(Message::EscapeKey)
                } else {
                    None
                }
            }));
        }
        Subscription::batch(subs)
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
        // Prevent keyboard/pointer bleed-through behind active modals & popovers (P5).
        if self.has_blocking_overlay() {
            return (canvas::event::Status::Ignored, None);
        }
        if self.active_game == GameKind::Memory {
            return self.memory_handle_event(ev, bounds, cursor);
        }
        if self.active_game == GameKind::Sokoban {
            if self.soko_phase != SokoShellPhase::InGame || self.sokoban.phase == SokobanPhase::Won {
                return (canvas::event::Status::Ignored, None);
            }
            let (status, soko_msg) = self.sokoban.handle_event(&mut state.sokoban, ev, bounds, cursor);
            return (status, soko_msg.map(sokoban::sokoban_message_to_ui));
        }
        if self.active_game == GameKind::Sudoku {
            if self.sudoku_phase != SudokuPhase::Playing {
                return (canvas::event::Status::Ignored, None);
            }
            let (status, sudoku_msg) = self.sudoku.handle_event(&mut state.sudoku, ev, bounds, cursor);
            return (status, sudoku_msg.map(sudoku::sudoku_input_to_ui));
        }
        if self.tiling.phase != GamePhase::Playing {
            return (canvas::event::Status::Ignored, None);
        }
        self.tiling_canvas_update(&mut state.tiling, ev, bounds, cursor)
    }

    fn mouse_interaction(&self, state: &CanvasState, _bounds: Rectangle, _cursor: mouse::Cursor) -> mouse::Interaction {
        if self.has_blocking_overlay() {
            return mouse::Interaction::default();
        }
        if self.active_game == GameKind::Sokoban {
            let actionable = state
                .sokoban
                .hover_cell
                .is_some_and(|cell| self.sokoban.straight_line_walk_steps(cell).is_some());
            return if actionable {
                mouse::Interaction::Pointer
            } else {
                mouse::Interaction::default()
            };
        }
        if matches!(self.active_game, GameKind::Memory | GameKind::Sudoku) {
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
        let mat = self.meta.material;
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        draw::draw_wood_background_material(&mut frame, bounds.width, bounds.height, mat);

        if self.active_game == GameKind::Memory {
            draw::draw_memory_grid_material(&mut frame, &self.memory, mat);
            return vec![frame.into_geometry()];
        }
        if self.active_game == GameKind::Sokoban {
            draw::draw_sokoban_board_material(
                &mut frame,
                &self.sokoban,
                state.sokoban.hover_cell,
                Some(self.sokoban.last_dir),
                mat,
            );
            return vec![frame.into_geometry()];
        }
        if self.active_game == GameKind::Sudoku {
            let _ = draw::draw_sudoku_board_material(&mut frame, &self.sudoku, state.sudoku.hover_cell, mat);
            return vec![frame.into_geometry()];
        }

        let starter_guide = self.tiling.starter_guide_cells();
        draw::draw_tiling_scene_for_material(
            &mut frame,
            &self.tiling,
            &state.tiling,
            &self.meta,
            mat,
            starter_guide.as_deref(),
            self.tiling.selected_block,
        );

        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn fresh_app_with_dir(dir: Option<std::path::PathBuf>) -> PuzzleApp {
        let meta = MetaState::with_data_dir(dir);
        let (soko_packs, soko_pack_errors) = reload_soko_packs(meta.data_dir.as_deref());
        let (saved_blueprints, saved_blueprint_errors) = reload_saved_blueprints(meta.data_dir.as_deref());
        let mut sudoku = SudokuState::from_key("sudoku_4x4_1").expect("sudoku 4x4 1 exists");
        sudoku.phase = SudokuPhase::LevelSelection;
        let mut app = PuzzleApp {
            tiling: TilingState::new(),
            memory: MemoryState::new(),
            memory_last_tick: None,
            memory_status: None,
            sokoban: SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists"),
            soko_phase: SokoShellPhase::LevelSelection,
            soko_start_time: None,
            soko_select_tab: SokoSelectTab::Chapter(crate::games::sokoban::level::Difficulty::Intro),
            soko_packs,
            soko_pack_errors,
            soko_active_pack: None,
            sudoku,
            sudoku_phase: SudokuPhase::LevelSelection,
            sudoku_size_tab: SudokuSize::Mini4x4,
            sudoku_start_time: None,
            active_game: GameKind::Tiling,
            on_home: false,
            on_collection: false,
            collection_tab: CollectionTab::StampMap,
            meta,
            last_meta_delta: None,
            window_size: Size::new(1000.0, 640.0),
            pattern_select: false,
            ladder_select: false,
            blueprint_editor_open: false,
            blueprint_editor: BlueprintEditorState::new(),
            blueprint_import_path: String::new(),
            saved_blueprints,
            saved_blueprint_errors,
            show_settings: false,
            show_material_picker: false,
            tiling_stage_chapter: StageChapter::WorkshopBasics,
            tiling_creative_category: None,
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

    /// Returns true iff `ch` is verified to render crisply without tofu boxes
    /// under macOS PingFang SC + iced (ASCII, arrows, filled star, middle dot,
    /// multiplication sign, em-dash, and CJK characters/punctuation).
    fn is_verified_crisp_glyph(ch: char) -> bool {
        if ch.is_ascii() {
            return true;
        }
        if matches!(
            ch,
            '\u{2190}' // ←
            | '\u{2192}' // →
            | '\u{2191}' // ↑
            | '\u{2193}' // ↓
            | '\u{2605}' // ★
            | '\u{00B7}' // ·
            | '\u{00D7}' // ×
            | '\u{2014}' // —
        ) {
            return true;
        }
        matches!(
            ch as u32,
            0x3000..=0x303F // CJK Symbols and Punctuation
            | 0x4E00..=0x9FFF // CJK Unified Ideographs
            | 0xFF00..=0xFFEF // Halfwidth and Fullwidth Forms (e.g. ！ ？ ， 。)
        )
    }

    fn assert_no_tofu_glyphs(context: &str, s: &str) {
        for ch in s.chars() {
            assert!(
                (ch as u32) < 0x1F000,
                "{context}: found emoji codepoint U+{:04X} ({ch}) in {s:?}",
                ch as u32
            );
            assert!(
                !matches!(
                    ch,
                    '\u{21A9}'
                        | '\u{21AA}'
                        | '\u{2699}'
                        | '\u{2713}'
                        | '\u{2715}'
                        | '\u{2728}'
                        | '\u{26A0}'
                        | '\u{2705}'
                        | '\u{274C}'
                        | '\u{23F0}'
                        | '\u{23F3}'
                        | '\u{2606}'
                ),
                "{context}: found tofu-prone symbol U+{:04X} ({ch}) in {s:?}",
                ch as u32
            );
            assert!(
                is_verified_crisp_glyph(ch),
                "{context}: unverified non-ASCII glyph U+{:04X} ({ch}) in {s:?}",
                ch as u32
            );
        }
    }

    #[test]
    fn format_stars_uses_only_verified_crisp_glyphs() {
        assert_eq!(format_stars(0), "0/3 \u{2605}");
        assert_eq!(format_stars(1), "\u{2605}\u{00B7}\u{00B7}");
        assert_eq!(format_stars(2), "\u{2605}\u{2605}\u{00B7}");
        assert_eq!(format_stars(3), "\u{2605}\u{2605}\u{2605}");
        assert_eq!(format_stars(5), "\u{2605}\u{2605}\u{2605}");
        for s in 0..=5 {
            assert_no_tofu_glyphs(&format!("format_stars({s})"), &format_stars(s));
        }
    }

    #[test]
    fn sprout_tier_typography_floor_is_at_least_18px() {
        let sprout = type_scale(Tier::Sprout);
        assert!(sprout.body >= 18.0, "Tier::Sprout body/CTA floor must be >= 18px");
        assert!(sprout.h2 >= sprout.body);
        assert!(sprout.h1 >= sprout.h2);
        assert!(sprout.display >= sprout.h1);

        let artisan = type_scale(Tier::Artisan);
        assert!(artisan.body >= 15.0);
    }

    #[test]
    fn tiling_canvas_update_transforms_centered_coordinates_accurately() {
        use crate::games::tiling::{compute_tray_layout, BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE};

        let mut app = fresh_app();
        app.tiling
            .start_game(GameMode::Ladder(crate::games::tiling::LadderLevel::Level1));
        let mut cs = TilingCanvasState::default();

        for (w, h) in [(1000.0, 520.0), (900.0, 480.0), (1400.0, 820.0)] {
            let bounds = Rectangle {
                x: 20.0,
                y: 64.0,
                width: w,
                height: h,
            };
            let layout = draw::compute_tiling_scene_layout(&app.tiling.board, &app.tiling.tray_blocks, bounds.size());

            // 1. Click center of first tray piece in canvas pixel coordinates -> hits exact tray piece!
            let tray_x = app.tiling.tray_start_x();
            let tray_layout = compute_tray_layout(&app.tiling.tray_blocks, tray_x);
            let (first_id, bx, by) = tray_layout[0];
            let canonical_pt = iced::Point::new(bx + 6.0, by + 6.0);
            let screen_pt = layout.tiling_to_canvas(canonical_pt);
            let global_cursor =
                mouse::Cursor::Available(iced::Point::new(bounds.x + screen_pt.x, bounds.y + screen_pt.y));

            let ev = canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
            let (status, msg) = app.tiling_canvas_update(&mut cs, ev, bounds, global_cursor);
            assert_eq!(status, canvas::event::Status::Captured);
            match msg {
                Some(Message::StartDrag(id, cx, cy)) => {
                    assert_eq!(id, first_id, "centered click must hit exact tray block at {w}x{h}");
                    assert!((cx - canonical_pt.x).abs() < 1e-2);
                    assert!((cy - canonical_pt.y).abs() < 1e-2);
                }
                other => panic!("expected StartDrag({first_id}, ...), got {other:?}"),
            }

            // 2. Place block 0 at board (0,0) and click its centered canvas coordinate -> PickUpBlock!
            let (bid, blk) = app.tiling.tray_blocks.remove(0);
            assert!(app.tiling.board.try_place(bid, &blk, BoardPos { row: 0, col: 0 }));
            let layout2 = draw::compute_tiling_scene_layout(&app.tiling.board, &app.tiling.tray_blocks, bounds.size());
            let board_canonical = iced::Point::new(BOARD_OFFSET_X + CELL_SIZE * 0.5, BOARD_OFFSET_Y + CELL_SIZE * 0.5);
            let board_screen = layout2.tiling_to_canvas(board_canonical);
            let board_cursor =
                mouse::Cursor::Available(iced::Point::new(bounds.x + board_screen.x, bounds.y + board_screen.y));
            let (status, msg) = app.tiling_canvas_update(
                &mut cs,
                canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                bounds,
                board_cursor,
            );
            assert_eq!(status, canvas::event::Status::Captured);
            assert!(matches!(msg, Some(Message::PickUpBlock(id, _, _)) if id == bid));

            // Reset board back for next viewport size.
            app.tiling
                .start_game(GameMode::Ladder(crate::games::tiling::LadderLevel::Level1));
        }
    }

    #[test]
    fn all_ui_and_i18n_strings_avoid_tofu_glyphs() {
        use crate::games::memory::{MemoryI18n, MemoryI18nKey};
        use crate::games::sokoban::i18n::{I18n as SokoI18n, I18nKey as SokoI18nKey};
        use crate::games::tiling::LadderLevel;

        // Sanity-check that known tofu glyphs are rejected by our predicate.
        for bad in [
            '\u{21A9}',
            '\u{21AA}',
            '\u{2699}',
            '\u{2713}',
            '\u{2715}',
            '\u{2728}',
            '\u{26A0}',
            '\u{23F3}',
            '\u{2606}',
            '\u{1F381}',
            '\u{1F4A1}',
            '\u{1F504}',
            '\u{1F511}',
            '\u{1F195}',
        ] {
            assert!(
                !is_verified_crisp_glyph(bad),
                "predicate must reject tofu-prone glyph U+{:04X}",
                bad as u32
            );
        }

        let app = fresh_app();
        assert_no_tofu_glyphs("window title", &app.title());

        let langs = [Language::Chinese, Language::English];

        let tiling_keys = [
            I18nKey::Title,
            I18nKey::SelectMode,
            I18nKey::FullBoard,
            I18nKey::Ladder,
            I18nKey::FreePlay,
            I18nKey::Reset,
            I18nKey::NewGame,
            I18nKey::Hint,
            I18nKey::Solution,
            I18nKey::Undo,
            I18nKey::Redo,
            I18nKey::NextLevel,
            I18nKey::Congrats,
            I18nKey::Tray,
            I18nKey::NoSolution,
            I18nKey::BoardFull,
            I18nKey::Controls,
            I18nKey::FullChallenge,
            I18nKey::Free,
            I18nKey::BestTime,
            I18nKey::LangToggle,
            I18nKey::Continue,
            I18nKey::SoundOn,
            I18nKey::SoundOff,
            I18nKey::PlacedCount,
            I18nKey::Remaining,
            I18nKey::Attempts,
            I18nKey::HintsUsed,
            I18nKey::HelpTitle,
            I18nKey::HelpContent,
            I18nKey::Creative,
            I18nKey::SelectPattern,
            I18nKey::CreativeComplete,
            I18nKey::Back,
            I18nKey::BreakReminder,
            I18nKey::BreakContinue,
            I18nKey::TutorialWelcome,
            I18nKey::TutorialRotate,
            I18nKey::TutorialRemove,
            I18nKey::TutorialHint,
            I18nKey::TutorialReady,
            I18nKey::TutorialNext,
            I18nKey::TutorialSkip,
            I18nKey::SaveCorrupted,
            I18nKey::SaveVersionUnsupported,
            I18nKey::Solving,
            I18nKey::Cancel,
            I18nKey::SolveCancelled,
            I18nKey::DeadEndSprout,
            I18nKey::DeadEndArtisan,
            I18nKey::DeadEndMaster,
            I18nKey::NudgeSprout,
            I18nKey::NudgeArtisan,
            I18nKey::HintL1,
            I18nKey::HintL2,
            I18nKey::HintDisabled,
            I18nKey::HintDowngraded,
            I18nKey::NudgeDismiss,
            I18nKey::SelectGame,
            I18nKey::Levels,
            I18nKey::BackToHome,
            I18nKey::Settings,
            I18nKey::Rotate,
            I18nKey::Flip,
            I18nKey::BackToModes,
            I18nKey::NextStage,
            I18nKey::ThemeSunlit,
            I18nKey::ThemeWalnut,
            I18nKey::NewStamp,
            I18nKey::StampImproved,
            I18nKey::MaterialUnlocked,
            I18nKey::DailyChallenge,
            I18nKey::DailySubtitle,
            I18nKey::DailyComplete,
            I18nKey::Stages,
            I18nKey::StageProgress,
            I18nKey::Obstacles,
            I18nKey::ChapterBasics,
            I18nKey::ChapterChamfered,
            I18nKey::ChapterPegged,
            I18nKey::ChapterMaster,
            I18nKey::CategoryAll,
            I18nKey::CategoryNature,
            I18nKey::CategoryAnimals,
            I18nKey::CategoryArchitecture,
            I18nKey::CategoryVehicles,
            I18nKey::CategoryWorkshop,
            I18nKey::BlueprintEditor,
            I18nKey::BlueprintEditorSub,
            I18nKey::BlueprintNamePlaceholder,
            I18nKey::VerifySolvable,
            I18nKey::BlueprintSolvable,
            I18nKey::BlueprintPlayableOnly,
            I18nKey::BlueprintTooSmall,
            I18nKey::PlayBlueprint,
            I18nKey::ExportJson,
            I18nKey::ImportJson,
            I18nKey::SavedBlueprints,
            I18nKey::ClearGrid,
            I18nKey::BlueprintExported,
            I18nKey::BlueprintImported,
        ];

        let memory_keys = [
            MemoryI18nKey::Title,
            MemoryI18nKey::SelectDifficulty,
            MemoryI18nKey::Beginner,
            MemoryI18nKey::Easy,
            MemoryI18nKey::Medium,
            MemoryI18nKey::Hard,
            MemoryI18nKey::HintsUsed,
            MemoryI18nKey::Time,
            MemoryI18nKey::Pairs,
            MemoryI18nKey::Congrats,
            MemoryI18nKey::Hint,
            MemoryI18nKey::Reset,
            MemoryI18nKey::Back,
            MemoryI18nKey::SoloMode,
            MemoryI18nKey::CoPlayMode,
            MemoryI18nKey::Player1,
            MemoryI18nKey::Player2,
            MemoryI18nKey::TurnPrompt,
            MemoryI18nKey::BonusTurn,
            MemoryI18nKey::CoPlayWinP1,
            MemoryI18nKey::CoPlayWinP2,
            MemoryI18nKey::CoPlayDraw,
            MemoryI18nKey::PlayAgain,
        ];

        let soko_keys = [
            SokoI18nKey::Title,
            SokoI18nKey::SelectLevel,
            SokoI18nKey::Reset,
            SokoI18nKey::Undo,
            SokoI18nKey::Redo,
            SokoI18nKey::Steps,
            SokoI18nKey::Par,
            SokoI18nKey::Best,
            SokoI18nKey::Won,
            SokoI18nKey::DeadlockWarn,
            SokoI18nKey::Controls,
            SokoI18nKey::Back,
            SokoI18nKey::LevelLabel,
            SokoI18nKey::Intro,
            SokoI18nKey::Beginner,
            SokoI18nKey::Intermediate,
            SokoI18nKey::Advanced,
            SokoI18nKey::CustomPacks,
            SokoI18nKey::LoadPack,
            SokoI18nKey::BonusPack,
            SokoI18nKey::PackEmpty,
            SokoI18nKey::PackError,
            SokoI18nKey::BuiltInLevels,
            SokoI18nKey::PackLevels,
            SokoI18nKey::RefreshPacks,
            SokoI18nKey::PackLoaded,
            SokoI18nKey::Hint,
            SokoI18nKey::SolveStep,
            SokoI18nKey::HintL1,
            SokoI18nKey::HintL2,
            SokoI18nKey::HintL3,
            SokoI18nKey::HintDeadEnd,
            SokoI18nKey::DirUp,
            SokoI18nKey::DirDown,
            SokoI18nKey::DirLeft,
            SokoI18nKey::DirRight,
            SokoI18nKey::NextLevel,
            SokoI18nKey::BackToLevels,
            SokoI18nKey::ParMasterStamp,
            SokoI18nKey::NewStamp,
        ];

        let ladder_levels = [
            LadderLevel::Level1,
            LadderLevel::Level2,
            LadderLevel::Level3,
            LadderLevel::Level4,
            LadderLevel::Level5,
        ];

        for lang in &langs {
            for key in tiling_keys {
                assert_no_tofu_glyphs(&format!("I18n({lang:?}, {key:?})"), I18n::t(lang, key));
            }
            for lvl in &ladder_levels {
                assert_no_tofu_glyphs(&format!("level_name({lang:?}, {lvl:?})"), I18n::level_name(lang, lvl));
            }
            for pattern in CreativePattern::all() {
                assert_no_tofu_glyphs(&format!("pattern({lang:?}, {pattern:?})"), pattern.name(lang));
            }
            for cat in CreativeCategory::all() {
                assert_no_tofu_glyphs(&format!("creative_category({lang:?}, {cat:?})"), cat.name(lang));
            }
            for ch in StageChapter::all() {
                assert_no_tofu_glyphs(&format!("stage_chapter({lang:?}, {ch:?})"), ch.name(lang));
            }
            for stage in crate::games::tiling::all_stages() {
                assert_no_tofu_glyphs(&format!("stage({lang:?}, {})", stage.key), stage.name(lang));
                assert_no_tofu_glyphs(
                    &format!("stage_spec({lang:?}, {})", stage.key),
                    &tiling::format_stage_board_spec(lang, stage.active_cols, stage.blocked.len()),
                );
            }
            for key in memory_keys {
                assert_no_tofu_glyphs(&format!("MemoryI18n({lang:?}, {key:?})"), MemoryI18n::t(lang, key));
            }
            for key in soko_keys {
                assert_no_tofu_glyphs(&format!("SokoI18n({lang:?}, {key:?})"), SokoI18n::t(lang, key));
            }

            // Desktop materials & Material Switcher HUD strings
            for mat in DesktopMaterial::all() {
                assert_no_tofu_glyphs(&format!("DesktopMaterial({lang:?}, {mat:?})"), mat.display_name(lang));
                assert_no_tofu_glyphs(
                    &format!("localized_material({lang:?}, {})", mat.id()),
                    &localized_material_name(lang, mat.id()),
                );
            }
            assert_no_tofu_glyphs(
                &format!("meta_hud::material_btn({lang:?})"),
                meta_hud::material_picker_button_label(lang),
            );
            for (active, unlocked) in [(true, true), (false, true), (false, false)] {
                assert_no_tofu_glyphs(
                    &format!("meta_hud::material_status({lang:?}, {active}, {unlocked})"),
                    &meta_hud::format_material_status(lang, active, unlocked, 3, 6),
                );
            }

            // Home game titles & subtitles
            for kind in [GameKind::Tiling, GameKind::Memory, GameKind::Sokoban, GameKind::Sudoku] {
                assert_no_tofu_glyphs(
                    &format!("home::localized_game_title({lang:?}, {kind:?})"),
                    home::localized_game_title(lang, kind),
                );
                assert_no_tofu_glyphs(
                    &format!("home::localized_game_subtitle({lang:?}, {kind:?})"),
                    home::localized_game_subtitle(lang, kind),
                );
            }

            // Workshop HUD strings (zero F2P chrome!)
            assert_no_tofu_glyphs(
                &format!("meta_hud::summary({lang:?})"),
                &meta_hud::format_workshop_summary(lang, 6, 18),
            );
            for tier in [Tier::Sprout, Tier::Artisan, Tier::Master] {
                for active in [false, true] {
                    assert_no_tofu_glyphs(
                        &format!("meta_hud::tier({lang:?}, {tier:?}, {active})"),
                        &meta_hud::format_tier_button_label(lang, tier, active),
                    );
                }
            }

            // Tiling toolbar, nudge, solver indicator
            let (u, r, h, s) = tiling::tiling_toolbar_labels(lang);
            for (name, val) in [("undo", u), ("redo", r), ("hint", h), ("reset", s)] {
                assert_no_tofu_glyphs(&format!("tiling::toolbar::{name}({lang:?})"), val);
            }
            for tier in [Tier::Sprout, Tier::Artisan, Tier::Master] {
                assert_no_tofu_glyphs(
                    &format!("tiling::nudge({lang:?}, {tier:?})"),
                    &tiling::format_deadlock_nudge_label(lang, tier),
                );
            }
            for kind in [SolverKind::Hint, SolverKind::Solve] {
                assert_no_tofu_glyphs(
                    &format!("tiling::solver_status({lang:?}, {kind:?})"),
                    &tiling::format_solver_status_label(lang, kind, "...", 42),
                );
            }
            assert_no_tofu_glyphs(
                &format!("tiling::solver_cancel({lang:?})"),
                tiling::format_solver_cancel_label(lang),
            );

            // Memory toolbar & victory buttons
            let (mh, ms, mr, mb) = memory::memory_toolbar_labels(lang);
            for (name, val) in [("hint", mh), ("solve", ms), ("reset", mr), ("back", mb.as_str())] {
                assert_no_tofu_glyphs(&format!("memory::toolbar::{name}({lang:?})"), val);
            }
            let (mpa, mwb) = memory::memory_won_button_labels(lang);
            assert_no_tofu_glyphs(&format!("memory::won::play_again({lang:?})"), mpa);
            assert_no_tofu_glyphs(&format!("memory::won::back({lang:?})"), mwb);

            // Sokoban toolbar, level title, deadlock banner
            let (sh, ss, su, sr, srst, sb) = sokoban::soko_toolbar_labels(lang);
            for (name, val) in [
                ("hint", sh),
                ("solve", ss),
                ("undo", su),
                ("redo", sr),
                ("reset", srst),
                ("back", sb),
            ] {
                assert_no_tofu_glyphs(&format!("sokoban::toolbar::{name}({lang:?})"), val);
            }
            assert_no_tofu_glyphs(
                &format!("sokoban::level_title({lang:?})"),
                &sokoban::format_soko_level_title(lang, "sokoban_intro_1"),
            );
            assert_no_tofu_glyphs(
                &format!("sokoban::deadlock({lang:?})"),
                sokoban::format_soko_deadlock_banner(lang),
            );
            let (pf, pfmt) = sokoban::format_soko_pack_hint_lines(lang, None);
            assert_no_tofu_glyphs(&format!("sokoban::pack_folder({lang:?})"), &pf);
            assert_no_tofu_glyphs(&format!("sokoban::pack_format({lang:?})"), &pfmt);

            // v0.5 Wood Sudoku i18n, levels, and HUD formatters
            use crate::games::sudoku::{SudokuI18n, SudokuI18nKey};
            let sudoku_keys = [
                SudokuI18nKey::Title,
                SudokuI18nKey::SelectLevel,
                SudokuI18nKey::Size4x4,
                SudokuI18nKey::Size6x6,
                SudokuI18nKey::Size9x9,
                SudokuI18nKey::Notes,
                SudokuI18nKey::NotesOn,
                SudokuI18nKey::NotesOff,
                SudokuI18nKey::Erase,
                SudokuI18nKey::Hint,
                SudokuI18nKey::SolveStep,
                SudokuI18nKey::Undo,
                SudokuI18nKey::Redo,
                SudokuI18nKey::Reset,
                SudokuI18nKey::Back,
                SudokuI18nKey::BackToLevels,
                SudokuI18nKey::NextLevel,
                SudokuI18nKey::Moves,
                SudokuI18nKey::Time,
                SudokuI18nKey::Filled,
                SudokuI18nKey::ConflictWarn,
                SudokuI18nKey::HintL1,
                SudokuI18nKey::HintL2,
                SudokuI18nKey::HintL3,
                SudokuI18nKey::HintDeadEnd,
                SudokuI18nKey::Won,
                SudokuI18nKey::WonSub,
                SudokuI18nKey::NewStamp,
                SudokuI18nKey::Controls,
            ];
            for skey in sudoku_keys {
                assert_no_tofu_glyphs(&format!("SudokuI18n({lang:?}, {skey:?})"), SudokuI18n::t(lang, skey));
            }
            for size in SudokuSize::all() {
                assert_no_tofu_glyphs(
                    &format!("SudokuI18n::size({lang:?}, {size:?})"),
                    SudokuI18n::size_label(lang, size),
                );
            }
            for lvl in crate::games::sudoku::level::library() {
                assert_no_tofu_glyphs(
                    &format!("sudoku_level({lang:?}, {})", lvl.key),
                    lvl.localized_name(lang),
                );
                assert_no_tofu_glyphs(
                    &format!("sudoku_toolbar({lang:?}, {})", lvl.key),
                    &sudoku::format_sudoku_toolbar_title(lang, &lvl),
                );
                assert_no_tofu_glyphs(
                    &format!("sudoku_clues({lang:?}, {})", lvl.key),
                    &sudoku::format_sudoku_clues(lang, lvl.clue_count()),
                );
            }

            // v0.5 Workshop Collection Book, WorldMap::workshop_v05, and 15 TotemMeta entries
            assert_no_tofu_glyphs(
                &format!("meta_hud::album_pill({lang:?})"),
                &meta_hud::format_workshop_album_pill(lang, 6, 18),
            );
            assert_no_tofu_glyphs(
                &format!("collection::title({lang:?})"),
                collection::collection_book_title(lang),
            );
            for tab in [CollectionTab::StampMap, CollectionTab::Materials, CollectionTab::Totems] {
                assert_no_tofu_glyphs(
                    &format!("collection::tab({lang:?}, {tab:?})"),
                    collection::collection_tab_label(lang, tab),
                );
            }
            for kind in [GameKind::Tiling, GameKind::Memory, GameKind::Sokoban, GameKind::Sudoku] {
                assert_no_tofu_glyphs(
                    &format!("collection::tag({lang:?}, {kind:?})"),
                    collection::short_game_tag(lang, kind),
                );
            }
            for mat in DesktopMaterial::all() {
                assert_no_tofu_glyphs(
                    &format!("collection::mat_desc({lang:?}, {mat:?})"),
                    collection::material_craft_description(lang, mat),
                );
            }
            let empty_stars = std::collections::HashMap::new();
            for region in &app.meta.map.regions {
                assert_no_tofu_glyphs(
                    &format!("world_map::region_name({lang:?}, {})", region.id),
                    region.localized_name(lang),
                );
                assert_no_tofu_glyphs(
                    &format!("world_map::region_sub({lang:?}, {})", region.id),
                    region.localized_subtitle(lang),
                );
                if let Some(unlock_str) = app.meta.map.region_unlock_summary(region.id, lang, &empty_stars) {
                    assert_no_tofu_glyphs(&format!("world_map::unlock({lang:?}, {})", region.id), &unlock_str);
                }
                for entry in &region.levels {
                    assert_no_tofu_glyphs(
                        &format!("world_map::entry({lang:?}, {})", entry.key),
                        entry.localized_name(lang),
                    );
                }
            }
            for meta in svg_assets::all_totem_meta() {
                assert_no_tofu_glyphs(
                    &format!("totem::name({lang:?}, {})", meta.id),
                    meta.localized_name(lang),
                );
                assert_no_tofu_glyphs(
                    &format!("totem::note({lang:?}, {})", meta.id),
                    meta.localized_note(lang),
                );
            }

            // v0.5 Tiling Blueprint Editor status & readout strings
            assert_no_tofu_glyphs(
                &format!("blueprint::default_name({lang:?})"),
                tiling::default_blueprint_name(lang),
            );
            assert_no_tofu_glyphs(
                &format!("blueprint::area({lang:?})"),
                &tiling::format_blueprint_area_readout(lang, 12, 66),
            );
            use crate::games::tiling::BlueprintVerifyStatus;
            for st in [
                BlueprintVerifyStatus::Unchecked,
                BlueprintVerifyStatus::TooSmall,
                BlueprintVerifyStatus::Solvable { piece_count: 4 },
                BlueprintVerifyStatus::CoverableByFreePlay,
                BlueprintVerifyStatus::UnsolvableExact,
            ] {
                assert_no_tofu_glyphs(
                    &format!("blueprint::verify({lang:?}, {st:?})"),
                    &tiling::format_blueprint_verify_status(lang, &st),
                );
            }
        }
    }

    #[test]
    fn zero_unstyled_buttons_in_ui_sources() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let files = [
            "mod.rs",
            "home.rs",
            "meta_hud.rs",
            "collection.rs",
            "sudoku.rs",
            "tiling.rs",
            "memory.rs",
            "sokoban.rs",
        ];

        for filename in files {
            let path = root.join(filename);
            let raw =
                std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
            // Inspect only production code above `#[cfg(test)]`.
            let prod = raw.split("#[cfg(test)]").next().unwrap_or(&raw);
            let bytes = prod.as_bytes();
            let mut idx = 0usize;
            while let Some(rel) = prod[idx..].find("button(") {
                let start = idx + rel;
                // Ensure `button(` is a standalone identifier (not `primary_button(`, etc.).
                let preceded_by_ident = start > 0
                    && (bytes[start - 1].is_ascii_alphanumeric()
                        || bytes[start - 1] == b'_'
                        || bytes[start - 1] == b':');
                idx = start + "button(".len();
                if preceded_by_ident {
                    continue;
                }
                // Walk forward tracking delimiter depth to capture the full method chain on `button(...)`.
                let mut depth = 0i32;
                let mut end = start;
                let mut saw_open = false;
                let mut in_str = false;
                let mut escape = false;
                for (off, ch) in prod[start..].char_indices() {
                    if in_str {
                        if escape {
                            escape = false;
                        } else if ch == '\\' {
                            escape = true;
                        } else if ch == '"' {
                            in_str = false;
                        }
                        continue;
                    }
                    match ch {
                        '"' => in_str = true,
                        '(' | '[' | '{' => {
                            depth += 1;
                            saw_open = true;
                        }
                        ')' | ']' | '}' => {
                            depth -= 1;
                            if depth < 0 {
                                end = start + off;
                                break;
                            }
                        }
                        ';' | ',' if saw_open && depth == 0 => {
                            end = start + off;
                            break;
                        }
                        _ => {}
                    }
                    end = start + off + ch.len_utf8();
                }
                let snippet = &prod[start..end];
                let line = prod[..start].lines().count();
                assert!(
                    snippet.contains(".style("),
                    "{filename}:{line}: found unstyled iced button(...) without explicit .style(theme::*):\n{snippet}"
                );
            }
        }
    }

    #[test]
    fn no_f2p_chrome_in_home_or_hud_sources() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let forbidden = ["Lv.", "EXP", "木币", "Coins", "连签", "Streak", "Daily Check-in"];
        for filename in ["home.rs", "meta_hud.rs", "collection.rs"] {
            let path = root.join(filename);
            let raw = std::fs::read_to_string(&path).expect("read ui file");
            let prod = raw.split("#[cfg(test)]").next().unwrap_or(&raw);
            for term in forbidden {
                assert!(
                    !prod.contains(term),
                    "{filename} production code must not contain F2P term {term:?}"
                );
            }
        }
    }

    #[test]
    fn zero_unstyled_text_inputs_in_ui_sources() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let files = [
            "mod.rs",
            "home.rs",
            "meta_hud.rs",
            "collection.rs",
            "sudoku.rs",
            "tiling.rs",
            "memory.rs",
            "sokoban.rs",
        ];
        for filename in files {
            let path = root.join(filename);
            let raw = std::fs::read_to_string(&path).expect("read ui file");
            let prod = raw.split("#[cfg(test)]").next().unwrap_or(&raw);
            let bytes = prod.as_bytes();
            let mut idx = 0usize;
            while let Some(rel) = prod[idx..].find("text_input(") {
                let start = idx + rel;
                let preceded_by_ident = start > 0
                    && (bytes[start - 1].is_ascii_alphanumeric()
                        || bytes[start - 1] == b'_'
                        || bytes[start - 1] == b':');
                idx = start + "text_input(".len();
                if preceded_by_ident {
                    continue;
                }
                let end = prod[start..].find(';').map(|off| start + off).unwrap_or(prod.len());
                let snippet = &prod[start..end];
                let line = prod[..start].lines().count();
                assert!(
                    snippet.contains(".style("),
                    "{filename}:{line}: found unstyled text_input(...) without explicit .style(theme::*):\n{snippet}"
                );
            }
        }
    }

    #[test]
    fn escape_state_stack_and_modal_bleed_through_guard_preserve_p5() {
        let mut app = fresh_app();
        app.on_home = false;
        app.active_game = GameKind::Tiling;
        app.tiling
            .start_game(GameMode::Ladder(crate::games::tiling::LadderLevel::Level1));
        let initial_tray_len = app.tiling.tray_blocks.len();

        // Start a drag + open every modal layer on top.
        let drag_id = app.tiling.tray_blocks[0].0;
        let _ = app.update(Message::StartDrag(drag_id, 100.0, 100.0));
        assert!(app.tiling.dragging.is_some());
        assert_eq!(app.tiling.tray_blocks.len(), initial_tray_len - 1);

        app.meta.show_help = true;
        app.meta.show_break_reminder = true;
        app.tiling.show_deadlock_nudge = true;
        app.show_material_picker = true;

        // While any modal overlay is open, canvas::Program::update MUST block keyboard bleed-through.
        let mut cs = CanvasState::default();
        let bounds = Rectangle {
            x: 0.0,
            y: 0.0,
            width: 960.0,
            height: 540.0,
        };
        let key_r = canvas::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Character("r".into()),
            modified_key: keyboard::Key::Character("r".into()),
            physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
            text: None,
        });
        let (st, msg) = canvas::Program::update(
            &(&app as &PuzzleApp),
            &mut cs,
            key_r,
            bounds,
            mouse::Cursor::Unavailable,
        );
        assert_eq!(
            st,
            canvas::event::Status::Ignored,
            "modal must block canvas key bleed-through"
        );
        assert!(msg.is_none());

        // Strict Escape stack unwind: Help -> BreakReminder -> DeadlockNudge -> MaterialPicker
        // -> Cancel Drag (returning piece safely!) -> Clear Selection -> Home.
        let _ = app.update(Message::EscapeKey);
        assert!(!app.meta.show_help && app.meta.show_break_reminder && !app.on_home);

        let _ = app.update(Message::EscapeKey);
        assert!(!app.meta.show_break_reminder && app.tiling.show_deadlock_nudge && !app.on_home);

        let _ = app.update(Message::EscapeKey);
        assert!(!app.tiling.show_deadlock_nudge && app.show_material_picker && !app.on_home);

        let _ = app.update(Message::EscapeKey);
        assert!(!app.show_material_picker && app.tiling.dragging.is_some() && !app.on_home);

        // Escape cancels drag WITHOUT losing the piece!
        let _ = app.update(Message::EscapeKey);
        assert!(app.tiling.dragging.is_none());
        assert_eq!(
            app.tiling.tray_blocks.len(),
            initial_tray_len,
            "cancelling drag via Escape must return piece to tray"
        );
        assert!(app.tiling.selected_block.is_some() && !app.on_home);

        // Next Escape clears selection.
        let _ = app.update(Message::EscapeKey);
        assert!(app.tiling.selected_block.is_none() && !app.on_home);

        // Final Escape navigates Home cleanly.
        let _ = app.update(Message::EscapeKey);
        assert!(app.on_home);
    }

    #[test]
    fn tiling_click_place_magnetically_fits_l_cavity_when_origin_occupied() {
        use crate::games::tiling::block::BlockType;
        use crate::games::tiling::{BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE};

        let mut app = fresh_app();
        app.on_home = false;
        app.active_game = GameKind::Tiling;
        app.tiling
            .start_game(GameMode::Ladder(crate::games::tiling::LadderLevel::Level1));
        let filler = Block::new(BlockType::Filler);
        for r in 0..6 {
            for c in 0..4 {
                if !matches!((r, c), (3, 3) | (4, 2) | (4, 3)) {
                    assert!(app
                        .tiling
                        .board
                        .try_place(100 + r * 10 + c, &filler, BoardPos { row: r, col: c }));
                }
            }
        }
        // Put a single `_|`-shaped D block in the tray and select it.
        let mut l_blk = Block::new(BlockType::D);
        l_blk.rotate_cw();
        l_blk.rotate_cw();
        app.tiling.tray_blocks = vec![(77, l_blk)];
        app.tiling.selected_block = Some(77);

        // Click on open cavity cell (3, 3) -> magnetically places at origin (3, 2) even though (3, 2) is occupied!
        let px = BOARD_OFFSET_X + 3.5 * CELL_SIZE;
        let py = BOARD_OFFSET_Y + 3.5 * CELL_SIZE;
        let _ = app.update(Message::ClickPlace(px, py));
        assert!(
            app.tiling.tray_blocks.is_empty(),
            "L piece must be placed into _| cavity"
        );
        assert_eq!(app.tiling.board.grid[3][3], Some(77));
        assert_eq!(app.tiling.board.grid[4][2], Some(77));
        assert_eq!(app.tiling.board.grid[4][3], Some(77));
        assert!(app.tiling.board.is_full());
    }

    #[test]
    fn monkey_shell_ui_messages_preserve_zero_panic_and_block_conservation() {
        let seed: u64 = std::env::var("LWP_MONKEY_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0x54E1_0005);
        let steps: usize = std::env::var("LWP_MONKEY_STEPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .filter(|&n| n > 0)
            .unwrap_or(1_500);

        let mut rng = seed | 1;
        let mut next = |bound: usize| -> usize {
            rng ^= rng >> 12;
            rng ^= rng << 25;
            rng ^= rng >> 27;
            let v = rng.wrapping_mul(0x2545_F491_4F6C_DD1D);
            if bound <= 1 {
                0
            } else {
                (v as usize) % bound
            }
        };

        let mut app = fresh_app(); // Uses MetaState::with_data_dir(None): zero disk pollution.
        app.on_home = false;
        app.active_game = GameKind::Tiling;
        app.tiling.start_stage(0);

        let dirs = [Direction::Up, Direction::Down, Direction::Left, Direction::Right];
        let games = [GameKind::Tiling, GameKind::Memory, GameKind::Sokoban, GameKind::Sudoku];

        for step in 0..steps {
            let msg = match next(20) {
                0 => {
                    if let Some(&(id, _)) = app.tiling.tray_blocks.first() {
                        Message::StartDrag(id, 120.0 + next(200) as f32, 80.0 + next(200) as f32)
                    } else {
                        Message::RotateBlock
                    }
                }
                1 => Message::DragMove(30.0 + next(250) as f32, 30.0 + next(250) as f32),
                2 => Message::EndDrag,
                3 => Message::ClickPlace(30.0 + next(200) as f32, 20.0 + next(240) as f32),
                4 => Message::RotateBlock,
                5 => Message::FlipBlock,
                6 => Message::Undo,
                7 => Message::Redo,
                8 => Message::Reset,
                9 => Message::EscapeKey,
                10 => Message::ToggleHelp,
                11 => Message::ToggleMaterialPicker,
                12 => Message::OpenCollectionBook,
                13 => Message::CloseCollectionBook,
                14 => Message::SelectGame(games[next(games.len())]),
                15 => Message::MemorySelectDifficulty(MemoryDifficulty::Beginner),
                16 => Message::MemoryFlipCard(next(12)),
                17 => Message::SokoMove(dirs[next(dirs.len())]),
                18 => {
                    let _ = app.update(Message::SudokuSelectCell(next(4), next(4)));
                    Message::SudokuInputDigit((next(4) + 1) as u8)
                }
                _ => Message::Tick,
            };
            let _ = app.update(msg);

            // Invariant: in Tiling Playing phase, pieces are never lost or duplicated across board/tray/drag.
            if app.active_game == GameKind::Tiling && app.tiling.phase == GamePhase::Playing {
                let placed_area: usize = app
                    .tiling
                    .board
                    .placed_blocks
                    .iter()
                    .map(|pb| pb.block.cells.len())
                    .sum();
                let tray_area: usize = app.tiling.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
                let drag_area: usize = app.tiling.dragging.as_ref().map_or(0, |d| d.block.cells.len());
                assert_eq!(
                    placed_area + tray_area + drag_area,
                    app.tiling.active_area(),
                    "seed={seed} step={step}: UI monkey lost/duplicated a tiling block"
                );
            }

            // Periodically smoke-render view() to verify zero widget/layout panics.
            if step % 150 == 0 {
                drop(app.view());
            }
        }
    }

    // Regression: switching desktop language to English previously left Chinese text in the window title bar.
    #[test]
    fn window_title_localizes_cleanly_without_cjk_leak_in_english() {
        let mut app = fresh_app();
        app.meta.language = Language::English;
        let en_title = app.title();
        assert_eq!(en_title, "Logic Wood Puzzle");
        assert!(
            en_title.is_ascii(),
            "English window title must not leak CJK characters: {en_title}"
        );

        app.meta.language = Language::Chinese;
        let zh_title = app.title();
        assert_eq!(zh_title, "逻辑木拼 · Logic Wood Puzzle");
    }
}
