// UI module: iced View 层，Canvas 绘制、事件处理
// 设计风格：macOS Liquid Glass — 半透明毛玻璃、柔和渐变、圆角、微妙光影

mod draw;
mod event;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use iced::widget::{button, canvas, column, container, row, text, Canvas};
use iced::{mouse, Color, Element, Length, Rectangle, Renderer, Subscription, Task, Theme};

use crate::block::Block;
use crate::board::BoardPos;
use crate::game::{
    CreativePattern, DragState, GameMode, GamePhase, GameState, HintHighlight, I18n, I18nKey, LadderLevel,
    PlaceAnimation, SolutionAnimation, UndoAction,
};
use crate::solver::{CancelFlag, SolveOutcome, Solver};
use crate::sound::{self, SoundEffect};

/// 单元格像素大小
pub(super) const CELL_SIZE: f32 = 45.0;
/// 网格线宽度
pub(super) const GRID_LINE_WIDTH: f32 = 0.5;
/// 底盘左上角偏移（在 canvas 内部坐标中）
pub(super) const BOARD_OFFSET_X: f32 = 24.0;
pub(super) const BOARD_OFFSET_Y: f32 = 14.0;
/// 托盘区域偏移（底盘右侧）
const TRAY_OFFSET_X: f32 = 36.0;
/// 托盘中积木间距
const TRAY_BLOCK_SPACING: f32 = 8.0;
/// 托盘中积木单元格大小
pub(super) const TRAY_CELL_SIZE: f32 = 22.0;
/// 无效放置闪烁持续帧数
pub(super) const INVALID_FLASH_FRAMES: u32 = 20;
/// 托盘列数
const TRAY_COLUMNS: usize = 3;
/// 托盘每列宽度
const TRAY_COL_WIDTH: f32 = 120.0;

// === Liquid Glass 配色 ===
/// 背景渐变起始色（浅灰蓝）
pub(super) const BG_TOP: Color = Color {
    r: 0.92,
    g: 0.93,
    b: 0.96,
    a: 1.0,
};
/// 背景渐变结束色（暖灰）
pub(super) const BG_BOTTOM: Color = Color {
    r: 0.85,
    g: 0.86,
    b: 0.90,
    a: 1.0,
};
/// 底盘面板背景（半透明白）
pub(super) const PANEL_BG: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.55,
};
/// 底盘面板边框
pub(super) const PANEL_BORDER: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.7,
};
/// 空格子颜色（极浅灰，带透明）
pub(super) const CELL_EMPTY_COLOR: Color = Color {
    r: 0.96,
    g: 0.96,
    b: 0.97,
    a: 0.6,
};
/// 网格线颜色
pub(super) const GRID_COLOR: Color = Color {
    r: 0.82,
    g: 0.83,
    b: 0.86,
    a: 0.5,
};
/// 面板阴影色
pub(super) const SHADOW_COLOR: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.08,
};

/// CJK 字体（用于 canvas 文本）— 当 CJK 不可用时回退到默认字体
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

/// 后台求解任务的种类
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolverKind {
    Hint,
    Solve,
}

/// 后台求解任务的可观察状态（活动期间挂在 PuzzleApp 上）
///
/// `token` 是单调递增的标识，每个 spawn 一次性分配。`*Done` 消息携带 token，
/// handler 只 consume 当前 `solver_task.token` 匹配的消息，避免被 stale 消息（如
/// Cancel 后立即重新 Solve 时旧任务收尾的 `Cancelled`）clobber 新任务的状态。
#[derive(Debug)]
pub struct SolverTaskState {
    pub token: u64,
    pub kind: SolverKind,
    pub cancel: CancelFlag,
    pub started_at: Instant,
    pub tick_count: u32,
}

/// iced 消息类型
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
    SelectCreativePattern(crate::game::CreativePattern),
    ShowPatternSelect,
    BackFromPatternSelect,
    ToggleSettings,
    DismissBreakReminder,
    TutorialNext,
    TutorialSkip,
    SolverTick,
    CancelSolver,
    /// 后台 solve 完成（携带 spawn token，匹配失败则视为 stale）
    SolveDone {
        token: u64,
        result: SolveResult,
    },
    /// 后台 hint 完成（携带 spawn token，匹配失败则视为 stale）
    HintDone {
        token: u64,
        result: SolveResult,
    },
}

/// 后台求解的扁平结果（Cloneable, 跨 message 传递）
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

/// Canvas 交互状态
#[derive(Debug, Default)]
pub struct CanvasState {
    pub(super) invalid_flash_remaining: u32,
    pub(super) invalid_cells: Vec<(usize, usize)>,
    hover_pos: Option<(f32, f32)>,
}

/// 应用状态
#[derive(Debug)]
pub struct PuzzleApp {
    pub game: GameState,
    pub pattern_select: bool,
    pub show_settings: bool,
    pub solver_task: Option<SolverTaskState>,
    pub solver_token_seq: u64,
}

impl PuzzleApp {
    pub fn new() -> (Self, Task<Message>) {
        (
            PuzzleApp {
                game: GameState::new(),
                pattern_select: false,
                show_settings: false,
                solver_task: None,
                solver_token_seq: 0,
            },
            Task::none(),
        )
    }

    pub fn title(&self) -> String {
        String::from("益智木质拼图 - Logic Wood Puzzle")
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectMode(mode) => {
                self.cancel_active_solver();
                self.game.start_game(mode);
            }
            Message::Reset => {
                self.cancel_active_solver();
                self.game.reset();
            }
            Message::NewGame => {
                self.cancel_active_solver();
                self.game.save_game();
                self.game.new_game();
            }
            Message::Undo => {
                self.game.undo();
            }
            Message::Redo => {
                self.game.redo();
            }
            Message::ToggleLanguage => {
                self.game.toggle_language();
            }
            Message::ToggleSound => {
                self.game.sound_enabled = !self.game.sound_enabled;
            }
            Message::ToggleHelp => {
                self.game.show_help = !self.game.show_help;
            }
            Message::SaveGame => {
                self.game.save_game();
            }
            Message::LoadGame => {
                self.game.load_game();
            }
            Message::Tick => {
                // 计时器更新（每次 tick 都更新，无论是 16ms 还是 1s 间隔）
                self.game.tick_timer();
                // 放置微弹动画
                if let Some(ref mut anim) = self.game.place_anim {
                    anim.frames_remaining = anim.frames_remaining.saturating_sub(1);
                    if anim.frames_remaining == 0 {
                        self.game.place_anim = None;
                    }
                }
                // 胜利粒子动画
                self.game.tick_win_anim();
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
                self.game.show_break_reminder = false;
            }
            Message::TutorialNext => {
                use crate::game::TutorialStep;
                if let GamePhase::Tutorial(step) = &self.game.phase {
                    let next = match step {
                        TutorialStep::Welcome => Some(TutorialStep::Rotate),
                        TutorialStep::Rotate => Some(TutorialStep::Remove),
                        TutorialStep::Remove => Some(TutorialStep::Hint),
                        TutorialStep::Hint => Some(TutorialStep::Ready),
                        TutorialStep::Ready => None,
                    };
                    if let Some(next_step) = next {
                        self.game.phase = GamePhase::Tutorial(next_step);
                    } else {
                        self.game.phase = GamePhase::ModeSelection;
                        Self::mark_tutorial_done();
                    }
                }
            }
            Message::TutorialSkip => {
                self.game.phase = GamePhase::ModeSelection;
                Self::mark_tutorial_done();
            }
            Message::SelectCreativePattern(pattern) => {
                self.pattern_select = false;
                self.game.start_creative(pattern);
            }
            Message::NextLevel => {
                if let GameMode::Ladder(ref level) = self.game.mode {
                    let next = match level {
                        LadderLevel::Level1 => Some(LadderLevel::Level2),
                        LadderLevel::Level2 => Some(LadderLevel::Level3),
                        LadderLevel::Level3 => Some(LadderLevel::Level4),
                        LadderLevel::Level4 => Some(LadderLevel::Level5),
                        LadderLevel::Level5 => None,
                    };
                    if let Some(next_level) = next {
                        self.game.start_game(GameMode::Ladder(next_level));
                    }
                }
            }
            Message::StartDrag(block_id) => {
                self.game.hint_highlight = None;
                self.game.hint_level = 0;
                self.game.status_message = None;
                if let Some(idx) = self.game.tray_blocks.iter().position(|(id, _)| *id == block_id) {
                    let (id, block) = self.game.tray_blocks.remove(idx);
                    self.game.dragging = Some(DragState {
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
                self.game.hint_highlight = None;
                self.game.hint_level = 0;
                self.game.status_message = None;
                if let Some(placed) = self.game.board.remove_block(block_id) {
                    // 记录移除操作到撤销栈
                    self.game.undo_stack.push(UndoAction::Remove {
                        block_id: placed.block_id,
                        block: placed.block.clone(),
                        origin: placed.origin,
                    });
                    self.game.redo_stack.clear();
                    self.game.dragging = Some(DragState {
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
                if let Some(placed) = self.game.board.remove_block(block_id) {
                    // 记录移除操作到撤销栈
                    self.game.undo_stack.push(UndoAction::Remove {
                        block_id: placed.block_id,
                        block: placed.block.clone(),
                        origin: placed.origin,
                    });
                    self.game.redo_stack.clear();
                    self.game.tray_blocks.push((placed.block_id, placed.block));
                }
            }
            Message::DragMove(x, y) => {
                if let Some(ref mut drag) = self.game.dragging {
                    drag.cursor_pos = (x, y);
                    let min_r = drag.block.cells.iter().map(|c| c.0).min().unwrap_or(0) as f32;
                    let max_r = drag.block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
                    let min_c = drag.block.cells.iter().map(|c| c.1).min().unwrap_or(0) as f32;
                    let max_c = drag.block.cells.iter().map(|c| c.1).max().unwrap_or(0) as f32;
                    let half_w = (max_c - min_c + 1.0) * CELL_SIZE / 2.0;
                    let half_h = (max_r - min_r + 1.0) * CELL_SIZE / 2.0;
                    let bx = x - BOARD_OFFSET_X - half_w + CELL_SIZE / 2.0;
                    let by = y - BOARD_OFFSET_Y - half_h + CELL_SIZE / 2.0;
                    let board_w = self.game.board.active_cols as f32 * CELL_SIZE;
                    let board_h = self.game.board.rows as f32 * CELL_SIZE;
                    if bx >= -CELL_SIZE && by >= -CELL_SIZE && bx < board_w && by < board_h {
                        let snap = snap_to_grid(
                            bx.max(0.0),
                            by.max(0.0),
                            CELL_SIZE,
                            self.game.board.rows,
                            self.game.board.active_cols,
                        );
                        drag.snap_pos = Some(snap);
                    } else {
                        drag.snap_pos = None;
                    }
                }
            }
            Message::EndDrag => {
                if let Some(drag) = self.game.dragging.take() {
                    if let Some(snap) = drag.snap_pos {
                        if self.game.board.try_place(drag.block_id, &drag.block, snap) {
                            // 记录放置操作到撤销栈
                            self.game.undo_stack.push(UndoAction::Place {
                                block_id: drag.block_id,
                                block: drag.block.clone(),
                                origin: snap,
                                tray_index: drag.tray_index.unwrap_or(self.game.tray_blocks.len()),
                            });
                            self.game.redo_stack.clear();
                            self.game.attempt_count += 1;
                            // 放置成功微弹动画
                            self.game.place_anim = Some(PlaceAnimation {
                                block_id: drag.block_id,
                                frames_remaining: 8,
                            });
                            let is_win = if self.game.creative_pattern.is_some() {
                                self.game.check_creative_complete()
                            } else {
                                self.game.mode != GameMode::FreePlay && self.game.board.is_full()
                            };
                            if is_win {
                                self.game.record_completion();
                                self.game.phase = GamePhase::Won;
                                self.game.spawn_win_particles();
                                if self.game.sound_enabled {
                                    sound::play(SoundEffect::Win);
                                }
                            } else if self.game.sound_enabled {
                                sound::play(SoundEffect::Place);
                            }
                        } else {
                            self.game.attempt_count += 1;
                            if self.game.sound_enabled {
                                sound::play(SoundEffect::Error);
                            }
                            let idx = drag.tray_index.unwrap_or(self.game.tray_blocks.len());
                            let idx = idx.min(self.game.tray_blocks.len());
                            self.game.tray_blocks.insert(idx, (drag.block_id, drag.block));
                        }
                    } else {
                        let idx = drag.tray_index.unwrap_or(self.game.tray_blocks.len());
                        let idx = idx.min(self.game.tray_blocks.len());
                        self.game.tray_blocks.insert(idx, (drag.block_id, drag.block));
                    }
                }
            }
            Message::RotateBlock => {
                if let Some(ref mut drag) = self.game.dragging {
                    drag.block.rotate_cw();
                }
            }
            Message::FlipBlock => {
                if let Some(ref mut drag) = self.game.dragging {
                    drag.block.flip_horizontal();
                }
            }
            Message::RotateHovered(block_id) => {
                if let Some(placed) = self.game.board.remove_block(block_id) {
                    let mut block = placed.block;
                    block.rotate_cw();
                    let origin = placed.origin;
                    if self.game.board.is_valid_placement(&block, origin) {
                        self.game.board.try_place(placed.block_id, &block, origin);
                    } else {
                        block.rotate_cw();
                        block.rotate_cw();
                        block.rotate_cw();
                        self.game.board.try_place(placed.block_id, &block, origin);
                    }
                }
            }
            Message::FlipHovered(block_id) => {
                if let Some(placed) = self.game.board.remove_block(block_id) {
                    let mut block = placed.block;
                    block.flip_horizontal();
                    let origin = placed.origin;
                    if self.game.board.is_valid_placement(&block, origin) {
                        self.game.board.try_place(placed.block_id, &block, origin);
                    } else {
                        block.flip_horizontal();
                        self.game.board.try_place(placed.block_id, &block, origin);
                    }
                }
            }
            Message::InvalidFlashTick => {}
            Message::RequestHint => {
                // 后台已经在跑求解任务时不允许并发再起一个
                if self.solver_task.is_some() {
                    return Task::none();
                }
                // 分层提示：连续点击逐级提升 1→2→3（无需重新求解）
                if self.game.hint_highlight.is_some() && self.game.hint_level < 3 {
                    self.game.hint_level += 1;
                    return Task::none();
                }
                self.game.solution_anim = None;
                self.game.status_message = None;
                self.game.hint_count += 1;
                return self.spawn_solver_task(SolverKind::Hint);
            }
            Message::RequestSolution => {
                if self.solver_task.is_some() {
                    return Task::none();
                }
                self.game.hint_highlight = None;
                self.game.hint_level = 0;
                self.game.solution_anim = None;
                self.game.status_message = None;
                return self.spawn_solver_task(SolverKind::Solve);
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
                            self.game.hint_highlight = Some(HintHighlight {
                                block_id,
                                block,
                                origin: pos,
                            });
                            self.game.hint_level = 1;
                        } else {
                            self.game.status_message =
                                Some(I18n::t(&self.game.language, I18nKey::BoardFull).to_string());
                        }
                    }
                    SolveResult::NoSolution => {
                        self.game.hint_highlight = None;
                        self.game.hint_level = 0;
                        self.game.status_message = Some(I18n::t(&self.game.language, I18nKey::NoSolution).to_string());
                    }
                    SolveResult::Cancelled => {
                        self.game.hint_highlight = None;
                        self.game.hint_level = 0;
                        self.game.status_message =
                            Some(I18n::t(&self.game.language, I18nKey::SolveCancelled).to_string());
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
                            self.game.status_message =
                                Some(I18n::t(&self.game.language, I18nKey::BoardFull).to_string());
                        } else {
                            self.game.solution_anim = Some(SolutionAnimation { steps, current_step: 0 });
                            return Task::done(Message::SolutionAnimTick);
                        }
                    }
                    SolveResult::NoSolution => {
                        self.game.status_message = Some(I18n::t(&self.game.language, I18nKey::NoSolution).to_string());
                    }
                    SolveResult::Cancelled => {
                        self.game.status_message =
                            Some(I18n::t(&self.game.language, I18nKey::SolveCancelled).to_string());
                    }
                }
            }
            Message::SolutionAnimTick => {
                if let Some(ref mut anim) = self.game.solution_anim {
                    if anim.current_step < anim.steps.len() {
                        let (block_id, pos, block) = anim.steps[anim.current_step].clone();
                        self.game.board.try_place(block_id, &block, pos);
                        if let Some(idx) = self.game.tray_blocks.iter().position(|(id, _)| *id == block_id) {
                            self.game.tray_blocks.remove(idx);
                        }
                        anim.current_step += 1;
                        if anim.current_step < anim.steps.len() {
                            return Task::done(Message::SolutionAnimTick);
                        } else {
                            self.game.solution_anim = None;
                            if self.game.mode != GameMode::FreePlay && self.game.board.is_full() {
                                self.game.record_completion();
                                self.game.phase = GamePhase::Won;
                                self.game.spawn_win_particles();
                                if self.game.sound_enabled {
                                    sound::play(SoundEffect::Win);
                                }
                                // subscription 会驱动 AnimTick 来更新粒子
                            }
                        }
                    }
                }
            }
        }
        Task::none()
    }

    pub fn view(&self) -> Element<Message> {
        if self.pattern_select {
            return self.view_pattern_select();
        }
        match self.game.phase {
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

    fn view_tutorial(&self) -> Element<Message> {
        use crate::game::TutorialStep;
        let lang = &self.game.language;
        let step_key = match self.game.phase {
            GamePhase::Tutorial(TutorialStep::Welcome) => I18nKey::TutorialWelcome,
            GamePhase::Tutorial(TutorialStep::Rotate) => I18nKey::TutorialRotate,
            GamePhase::Tutorial(TutorialStep::Remove) => I18nKey::TutorialRemove,
            GamePhase::Tutorial(TutorialStep::Hint) => I18nKey::TutorialHint,
            GamePhase::Tutorial(TutorialStep::Ready) => I18nKey::TutorialReady,
            _ => I18nKey::TutorialWelcome,
        };
        let step_num = match self.game.phase {
            GamePhase::Tutorial(TutorialStep::Welcome) => 1,
            GamePhase::Tutorial(TutorialStep::Rotate) => 2,
            GamePhase::Tutorial(TutorialStep::Remove) => 3,
            GamePhase::Tutorial(TutorialStep::Hint) => 4,
            GamePhase::Tutorial(TutorialStep::Ready) => 5,
            _ => 1,
        };
        let progress = format!("{step_num} / 5");
        let is_last = matches!(self.game.phase, GamePhase::Tutorial(TutorialStep::Ready));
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

    fn view_mode_selection(&self) -> Element<Message> {
        let lang = &self.game.language;
        let has_save = crate::game::GameState::data_dir_has_save();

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
        let btn_lang = button(text(I18n::t(lang, I18nKey::LangToggle)).size(13))
            .padding([6, 14])
            .on_press(Message::ToggleLanguage);

        let mut content = column![
            text(I18n::t(lang, I18nKey::Title))
                .size(38)
                .color(Color::from_rgb(0.2, 0.22, 0.28)),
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

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into()
    }

    fn view_pattern_select(&self) -> Element<Message> {
        let lang = &self.game.language;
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

    fn view_playing(&self) -> Element<Message> {
        let lang = &self.game.language;
        let mode_label = match &self.game.mode {
            GameMode::FullBoard => I18n::t(lang, I18nKey::FullChallenge).to_string(),
            GameMode::Ladder(level) => {
                let lvl = I18n::level_name(lang, level);
                format!("{} - {lvl}", I18n::t(lang, I18nKey::Ladder))
            }
            GameMode::FreePlay => {
                if let Some(ref pattern) = self.game.creative_pattern {
                    format!("{} - {}", I18n::t(lang, I18nKey::Creative), pattern.name(lang))
                } else {
                    I18n::t(lang, I18nKey::Free).to_string()
                }
            }
        };
        let timer_str = self.game.format_elapsed();
        let best_str = self.game.best_time_for_current().map(|t| {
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
        // 主工具栏：只保留核心按钮 + 图标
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

        // 积木计数器和统计信息
        let placed = self.game.board.placed_blocks.len();
        let remaining = self.game.tray_blocks.len();
        let placed_area: usize = self
            .game
            .board
            .placed_blocks
            .iter()
            .map(|pb| pb.block.cells.len())
            .sum();
        let total_area = self.game.active_area();
        let stats_str = format!(
            "{}: {placed} ({placed_area}/{total_area})  {}: {remaining}  {}: {}  {}: {}",
            I18n::t(lang, I18nKey::PlacedCount),
            I18n::t(lang, I18nKey::Remaining),
            I18n::t(lang, I18nKey::Attempts),
            self.game.attempt_count,
            I18n::t(lang, I18nKey::HintsUsed),
            self.game.hint_count,
        );
        let sound_label = if self.game.sound_enabled {
            I18n::t(lang, I18nKey::SoundOn)
        } else {
            I18n::t(lang, I18nKey::SoundOff)
        };
        let info_row = row![text(stats_str).size(12).color(Color::from_rgb(0.45, 0.47, 0.52)),]
            .spacing(8)
            .align_y(iced::Alignment::Center);

        // 设置面板（展开/收起）
        let settings_row: Element<Message> = if self.show_settings {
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
        let status_row: Element<Message> = if let Some(ref task) = self.solver_task {
            self.view_solver_indicator(lang, task)
        } else if let Some(ref msg) = self.game.status_message {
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

        if self.game.show_help {
            // 用 Stack 叠加帮助面板，避免推挤 canvas 布局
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
        } else if self.game.show_break_reminder {
            // 休息提醒弹窗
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
        } else {
            container(content).width(Length::Fill).height(Length::Fill).into()
        }
    }

    fn view_won(&self) -> Element<Message> {
        let lang = &self.game.language;
        let canvas_width = self.canvas_total_width();
        let canvas_height = self.canvas_total_height();
        let game_canvas: Canvas<&PuzzleApp, Message> = canvas(self as &PuzzleApp)
            .width(Length::Fixed(canvas_width))
            .height(Length::Fixed(canvas_height));
        let congrats = text(I18n::t(lang, I18nKey::Congrats))
            .size(26)
            .color(Color::from_rgb(0.18, 0.55, 0.34));
        let time_str = self.game.format_elapsed();
        let time_text = text(time_str).size(18).color(Color::from_rgb(0.35, 0.37, 0.42));
        let mut btns = row![button(text(I18n::t(lang, I18nKey::NewGame)).size(15))
            .padding([8, 20])
            .on_press(Message::NewGame),]
        .spacing(12);
        if let GameMode::Ladder(ref level) = self.game.mode {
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
        let need_anim = self.game.place_anim.is_some() || self.game.win_anim.is_some();
        let need_timer = self.game.phase == GamePhase::Playing;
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
        if subs.is_empty() {
            Subscription::none()
        } else {
            Subscription::batch(subs)
        }
    }

    /// 翻转 cancel 标志并丢弃本地 task 句柄；token 失效后到达的 *Done 自动被 noop。
    fn cancel_active_solver(&mut self) {
        if let Some(task) = self.solver_task.take() {
            task.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn is_active_solver_token(&self, token: u64) -> bool {
        self.solver_task.as_ref().is_some_and(|t| t.token == token)
    }

    /// 启动一个后台求解任务：克隆 board 与剩余积木 → tokio::spawn_blocking → SolveDone/HintDone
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

        let board = self.game.board.clone();
        let remaining: Vec<(usize, Block)> = self.game.tray_blocks.clone();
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

            // spawn_blocking 只在线程 panic 时返回 Err；当作 Cancelled 处理（不要崩溃 UI）
            join_result.unwrap_or(SolveResult::Cancelled)
        };

        match kind {
            SolverKind::Hint => Task::perform(fut, move |result| Message::HintDone { token, result }),
            SolverKind::Solve => Task::perform(fut, move |result| Message::SolveDone { token, result }),
        }
    }

    fn view_solver_indicator(&self, lang: &crate::game::Language, task: &SolverTaskState) -> Element<Message> {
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
        let board_w = self.game.board.active_cols as f32 * CELL_SIZE;
        BOARD_OFFSET_X + board_w + TRAY_OFFSET_X + TRAY_COLUMNS as f32 * TRAY_COL_WIDTH + 24.0
    }

    fn canvas_total_height(&self) -> f32 {
        let board_h = self.game.board.rows as f32 * CELL_SIZE;
        (BOARD_OFFSET_Y + board_h + 24.0).max(500.0)
    }

    fn tray_start_x(&self) -> f32 {
        BOARD_OFFSET_X + self.game.board.active_cols as f32 * CELL_SIZE + TRAY_OFFSET_X
    }
}

fn tray_block_height(block: &Block) -> f32 {
    let max_row = block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
    (max_row + 1.0) * TRAY_CELL_SIZE + GRID_LINE_WIDTH
}

pub(super) fn compute_tray_layout(blocks: &[(usize, Block)], tray_start_x: f32) -> Vec<(usize, f32, f32)> {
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

/// Canvas Program 实现
impl canvas::Program<Message> for &PuzzleApp {
    type State = CanvasState;

    fn update(
        &self,
        state: &mut CanvasState,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        event::handle_event(self, state, ev, bounds, cursor)
    }

    fn mouse_interaction(
        &self,
        _state: &CanvasState,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.game.dragging.is_some() {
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
        let board = &self.game.board;

        // === Liquid Glass 背景 ===
        draw::draw_glass_background(&mut frame, bounds.width, bounds.height);

        let board_w = board.active_cols as f32 * CELL_SIZE;
        let board_h = board.rows as f32 * CELL_SIZE;

        // === 毛玻璃面板 ===
        draw::draw_glass_panel(&mut frame, BOARD_OFFSET_X, BOARD_OFFSET_Y, board_w, board_h);

        // === 绘制底盘格子 ===
        draw::draw_board_cells(&mut frame, board);

        // === 创意模式图案轮廓 ===
        draw::draw_creative_pattern(&mut frame, &self.game);

        // === 网格线 ===
        draw::draw_grid_lines(&mut frame, board);

        // === 无效放置闪烁 ===
        draw::draw_invalid_flash(&mut frame, state, board);

        // === 放置成功微弹动画 ===
        draw::draw_place_animation(&mut frame, &self.game);

        // === 提示高亮 ===
        if let Some(ref hint) = self.game.hint_highlight {
            draw::draw_hint_highlight(&mut frame, hint, self.game.hint_level);
        }

        // === 拖拽预览 ===
        draw::draw_drag_preview(&mut frame, &self.game);

        // === 托盘 ===
        let tray_x = self.tray_start_x();
        draw::draw_tray(&mut frame, &self.game, tray_x);

        // === 胜利粒子 ===
        draw::draw_win_particles(&mut frame, &self.game);

        vec![frame.into_geometry()]
    }
}

/// 像素坐标到网格位置的吸附函数
pub fn snap_to_grid(px: f32, py: f32, cell_size: f32, rows: usize, active_cols: usize) -> BoardPos {
    let col = (px / cell_size).floor().max(0.0).min((active_cols as f32) - 1.0) as usize;
    let row = (py / cell_size).floor().max(0.0).min((rows as f32) - 1.0) as usize;
    BoardPos { row, col }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // Property 3: Pixel-to-Grid Snapping
    // **Validates: Requirements 3.2**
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
            game: GameState::new(),
            pattern_select: false,
            show_settings: false,
            solver_task: None,
            solver_token_seq: 0,
        };
        app.game.start_game(GameMode::FullBoard);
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
            app.game.status_message.is_none(),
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
        assert!(app.game.status_message.is_some());
    }
}
