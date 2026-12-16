// Tiling Puzzle views, tutorial, pattern selection, update handlers, and solver lifecycle.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use iced::widget::{button, canvas, column, container, horizontal_space, row, scrollable, text, Canvas};
use iced::{Element, Length, Task};

use crate::core::{
    deadlock_threshold, star_from_hint_max, CompletionReport, GameKind, HintLevel, Language, ProgressionSink, Tier,
};
use crate::games::tiling::solver::CancelFlag;
use crate::games::tiling::{
    snap_to_grid, Block, BoardPos, CreativePattern, DragState, GameMode, GamePhase, HintHighlight, I18n, I18nKey,
    LadderLevel, PlaceAnimation, SolutionAnimation, Solver, TilingHintProvider, TilingInput, TilingState, TutorialStep,
    UndoAction, BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE, TRAY_COLUMNS, TRAY_COL_WIDTH, TRAY_OFFSET_X,
};
use crate::sound::{self, SoundEffect};

use super::{
    btn_lang_button, dark_wood_page_style, dark_wood_panel_style, format_stars, Message, PuzzleApp, SolveResult,
    SolverKind, SolverTaskState, ACCENT_GOLD, MODAL_BORDER, TEXT_CREAM, TEXT_ERROR, TEXT_MUTED, TEXT_SUCCESS,
};

/// Ordered list of all 5 Tiling Ladder challenge levels.
const ALL_LADDER_LEVELS: [LadderLevel; 5] = [
    LadderLevel::Level1,
    LadderLevel::Level2,
    LadderLevel::Level3,
    LadderLevel::Level4,
    LadderLevel::Level5,
];

impl PuzzleApp {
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
    pub(super) fn handle_request_hint(&mut self) -> Task<Message> {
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
    pub(super) fn handle_request_solution(&mut self) -> Task<Message> {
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
    pub(super) fn check_deadlock_nudge(&mut self) {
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

    pub(super) fn handle_tiling_select_mode(&mut self, mode: GameMode) {
        self.cancel_active_solver();
        self.ladder_select = false;
        self.pattern_select = false;
        self.tiling.start_game(mode);
    }

    pub(super) fn handle_tiling_reset(&mut self) {
        self.cancel_active_solver();
        self.tiling.reset();
    }

    pub(super) fn handle_tiling_new_game(&mut self) {
        self.cancel_active_solver();
        // Only save in-progress games; never overwrite save.json with an already-won board.
        if self.tiling.phase == GamePhase::Playing {
            self.tiling.save_game(&self.meta);
        }
        self.tiling.new_game();
        self.pattern_select = false;
        self.ladder_select = false;
        self.on_home = true;
    }

    pub(super) fn handle_tiling_undo(&mut self) {
        if self.tiling.dragging.is_none() {
            self.tiling.undo();
        }
    }

    pub(super) fn handle_tiling_redo(&mut self) {
        if self.tiling.dragging.is_none() {
            self.tiling.redo();
        }
    }

    pub(super) fn handle_tiling_save_game(&self) {
        if self.tiling.phase == GamePhase::Playing {
            self.tiling.save_game(&self.meta);
        }
    }

    pub(super) fn tick_tiling(&mut self) {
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
    }

    pub(super) fn handle_tutorial_next(&mut self) {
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

    pub(super) fn handle_tutorial_skip(&mut self) {
        self.mark_tutorial_done();
        self.on_home = true;
    }

    pub(super) fn handle_select_creative_pattern(&mut self, pattern: CreativePattern) {
        self.pattern_select = false;
        self.ladder_select = false;
        self.tiling.start_creative(pattern);
    }

    pub(super) fn handle_tiling_next_level(&mut self) {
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

    pub(super) fn handle_start_drag(&mut self, block_id: usize, x: f32, y: f32) {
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

    pub(super) fn handle_pick_up_block(&mut self, block_id: usize, x: f32, y: f32) {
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

    pub(super) fn handle_return_block_to_tray(&mut self, block_id: usize) {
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

    pub(super) fn handle_drag_move(&mut self, x: f32, y: f32) {
        if let Some(drag_block) = self.tiling.dragging.as_ref().map(|d| d.block.clone()) {
            let snap = self.compute_drag_snap(&drag_block, x, y);
            if let Some(ref mut drag) = self.tiling.dragging {
                drag.cursor_pos = (x, y);
                drag.snap_pos = snap;
            }
        }
    }

    pub(super) fn handle_end_drag(&mut self) {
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

    pub(super) fn handle_rotate_block(&mut self) {
        if let Some(ref mut drag) = self.tiling.dragging {
            drag.block.rotate_cw();
        }
    }

    pub(super) fn handle_flip_block(&mut self) {
        if let Some(ref mut drag) = self.tiling.dragging {
            drag.block.flip_horizontal();
        }
    }

    pub(super) fn handle_rotate_hovered(&mut self, block_id: usize) {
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

    pub(super) fn handle_flip_hovered(&mut self, block_id: usize) {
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

    pub(super) fn handle_cancel_solver(&mut self) {
        if let Some(task) = &self.solver_task {
            task.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub(super) fn handle_solver_tick(&mut self) {
        if let Some(task) = &mut self.solver_task {
            task.tick_count = task.tick_count.wrapping_add(1);
        }
    }

    pub(super) fn handle_hint_done(&mut self, token: u64, result: SolveResult) {
        if !self.is_active_solver_token(token) {
            return;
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
                    self.tiling.status_message = Some(I18n::t(&self.meta.language, I18nKey::BoardFull).to_string());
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
                self.tiling.status_message = Some(I18n::t(&self.meta.language, I18nKey::SolveCancelled).to_string());
            }
        }
    }

    pub(super) fn handle_solve_done(&mut self, token: u64, result: SolveResult) -> Task<Message> {
        if !self.is_active_solver_token(token) {
            return Task::none();
        }
        self.solver_task = None;
        match result {
            SolveResult::Found(steps) => {
                if steps.is_empty() {
                    self.tiling.status_message = Some(I18n::t(&self.meta.language, I18nKey::BoardFull).to_string());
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
                self.tiling.status_message = Some(I18n::t(&self.meta.language, I18nKey::SolveCancelled).to_string());
            }
        }
        Task::none()
    }

    pub(super) fn handle_solution_anim_tick(&mut self) -> Task<Message> {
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
        Task::none()
    }

    pub(super) fn handle_dismiss_deadlock_nudge(&mut self) {
        self.tiling.show_deadlock_nudge = false;
    }

    /// Flip the cancel flag and drop the local task handle; any *Done message
    /// arriving afterwards is no-op'd because its token no longer matches.
    pub(super) fn cancel_active_solver(&mut self) {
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

    fn mark_tutorial_done(&self) {
        if let Some(dir) = self.meta.data_dir.as_deref() {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(dir.join("tutorial_done"), "1");
        }
    }

    // === Tiling views ===

    pub(super) fn view_tutorial(&self) -> Element<'_, Message> {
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

    pub(super) fn view_mode_selection(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let has_save = self.has_save_file();

        let game_label = super::home::localized_game_title(lang, GameKind::Tiling);

        let btn_full = button(text(I18n::t(lang, I18nKey::FullBoard)).size(16))
            .padding([10, 24])
            .on_press(Message::SelectMode(GameMode::FullBoard));
        let btn_ladder = button(text(I18n::t(lang, I18nKey::Ladder)).size(16))
            .padding([10, 24])
            .on_press(Message::ShowLadderSelect);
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

    pub(super) fn view_ladder_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let subtitle = match lang {
            Language::Chinese => "选择阶梯关卡",
            Language::English => "Select Ladder Level",
        };

        let mut list = column![].spacing(10).align_x(iced::Alignment::Center);
        for level in ALL_LADDER_LEVELS {
            let key = TilingState::mode_key(&GameMode::Ladder(level));
            let stars = self.meta.profile.stars.get(&key).copied();
            let best_time = self.meta.best_time(&key);

            let mut label_row = row![text(I18n::level_name(lang, &level)).size(16).color(TEXT_CREAM)]
                .spacing(12)
                .align_y(iced::Alignment::Center)
                .push(horizontal_space());

            if let Some(best_str) = format_ladder_best_time(lang, best_time) {
                label_row = label_row.push(text(best_str).size(13).color(TEXT_MUTED));
            }
            if let Some(s) = stars {
                label_row = label_row.push(text(format_stars(s)).size(15).color(ACCENT_GOLD));
            }

            let btn = button(label_row)
                .width(Length::Fixed(360.0))
                .padding([10, 20])
                .on_press(Message::SelectMode(GameMode::Ladder(level)));
            list = list.push(btn);
        }

        let card = container(list).padding(18).style(dark_wood_panel_style(MODAL_BORDER));

        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::Back));
        let footer = row![
            button(text(back_label).size(13))
                .padding([6, 14])
                .on_press(Message::BackFromLadderSelect),
            btn_lang_button(lang, self.meta.cjk_available),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center);

        let content = column![
            text(I18n::t(lang, I18nKey::Ladder)).size(30).color(TEXT_CREAM),
            text(subtitle).size(16).color(TEXT_MUTED),
            card,
            footer,
        ]
        .spacing(14)
        .align_x(iced::Alignment::Center);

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

    pub(super) fn view_pattern_select(&self) -> Element<'_, Message> {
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

    pub(super) fn view_playing(&self) -> Element<'_, Message> {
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
        let (undo_label, redo_label, hint_label, settings_label) = tiling_toolbar_labels(lang);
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
            let (reset_label, new_game_label, solve_label) = tiling_settings_labels(lang);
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
            let nudge_text = format_deadlock_nudge_label(lang, self.meta.tier);
            let nudge_panel = container(
                container(
                    column![
                        text(nudge_text).size(15).color(TEXT_CREAM),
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

    pub(super) fn view_won(&self) -> Element<'_, Message> {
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

    fn view_solver_indicator(&self, lang: &Language, task: &SolverTaskState) -> Element<'_, Message> {
        let dots = match task.tick_count % 4 {
            0 => "",
            1 => ".",
            2 => "..",
            _ => "...",
        };
        let elapsed_ms = task.started_at.elapsed().as_millis();
        let label = format_solver_status_label(lang, task.kind, dots, elapsed_ms);
        let cancel_label = format_solver_cancel_label(lang);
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
}

/// Localized Tiling toolbar button labels `(undo, redo, hint, settings)` with no tofu icons.
pub(super) fn tiling_toolbar_labels(lang: &Language) -> (&'static str, &'static str, &'static str, &'static str) {
    (
        I18n::t(lang, I18nKey::Undo),
        I18n::t(lang, I18nKey::Redo),
        I18n::t(lang, I18nKey::Hint),
        I18n::t(lang, I18nKey::Settings),
    )
}

/// Localized Tiling settings-row labels `(reset, new_game, solve)` with no tofu icons.
pub(super) fn tiling_settings_labels(lang: &Language) -> (&'static str, &'static str, &'static str) {
    (
        I18n::t(lang, I18nKey::Reset),
        I18n::t(lang, I18nKey::NewGame),
        I18n::t(lang, I18nKey::Solution),
    )
}

/// Localized idle deadlock-nudge prompt text (plain localized text, no emoji tofu).
pub(super) fn format_deadlock_nudge_label(lang: &Language, tier: Tier) -> String {
    nudge_key(tier)
        .map(|k| I18n::t(lang, k).to_string())
        .unwrap_or_default()
}

/// Localized background solver status indicator (plain text + ASCII spinner dots, no hourglass tofu).
pub(super) fn format_solver_status_label(lang: &Language, kind: SolverKind, dots: &str, elapsed_ms: u128) -> String {
    let kind_label = match kind {
        SolverKind::Hint => I18n::t(lang, I18nKey::Hint),
        SolverKind::Solve => I18n::t(lang, I18nKey::Solution),
    };
    format!(
        "{} ({}){}  {}ms",
        I18n::t(lang, I18nKey::Solving),
        kind_label,
        dots,
        elapsed_ms
    )
}

/// Localized background solver cancel button label (plain text, no `\u{2715}` tofu).
pub(super) fn format_solver_cancel_label(lang: &Language) -> &'static str {
    I18n::t(lang, I18nKey::Cancel)
}

/// Format an optional best completion time for a ladder level button (returns `None` when absent or invalid).
fn format_ladder_best_time(lang: &Language, best_time: Option<f64>) -> Option<String> {
    let t = best_time.filter(|v| v.is_finite() && *v >= 0.0)?;
    let secs = t as u64;
    Some(format!(
        "{} {:02}:{:02}",
        I18n::t(lang, I18nKey::BestTime),
        secs / 60,
        secs % 60
    ))
}

/// Map a game-local `TilingInput` intent into a UI `Message`.
pub(super) fn tiling_input_to_ui(input: TilingInput) -> Message {
    match input {
        TilingInput::StartDrag(id, x, y) => Message::StartDrag(id, x, y),
        TilingInput::PickUpBlock(id, x, y) => Message::PickUpBlock(id, x, y),
        TilingInput::ReturnBlockToTray(id) => Message::ReturnBlockToTray(id),
        TilingInput::DragMove(x, y) => Message::DragMove(x, y),
        TilingInput::EndDrag => Message::EndDrag,
        TilingInput::RotateBlock => Message::RotateBlock,
        TilingInput::FlipBlock => Message::FlipBlock,
        TilingInput::RotateHovered(id) => Message::RotateHovered(id),
        TilingInput::FlipHovered(id) => Message::FlipHovered(id),
        TilingInput::Undo => Message::Undo,
        TilingInput::Redo => Message::Redo,
        TilingInput::ToggleHelp => Message::ToggleHelp,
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

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::super::tests::{fresh_app, fresh_app_with_dir, TempTestDir};
    use super::*;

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

    #[test]
    fn tiling_new_game_goes_home() {
        let mut app = fresh_app();
        app.on_home = false;
        app.tiling.phase = GamePhase::Won;
        let _ = app.update(Message::NewGame);
        assert!(app.on_home, "NewGame must return to collection home");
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

    #[test]
    fn tiling_input_maps_all_variants_to_ui_messages() {
        assert!(matches!(
            tiling_input_to_ui(TilingInput::StartDrag(2, 10.0, 20.0)),
            Message::StartDrag(2, x, y) if (x - 10.0).abs() < 1e-6 && (y - 20.0).abs() < 1e-6
        ));
        assert!(matches!(
            tiling_input_to_ui(TilingInput::PickUpBlock(3, 5.0, 6.0)),
            Message::PickUpBlock(3, x, y) if (x - 5.0).abs() < 1e-6 && (y - 6.0).abs() < 1e-6
        ));
        assert!(matches!(
            tiling_input_to_ui(TilingInput::ReturnBlockToTray(4)),
            Message::ReturnBlockToTray(4)
        ));
        assert!(matches!(
            tiling_input_to_ui(TilingInput::DragMove(1.5, 2.5)),
            Message::DragMove(x, y) if (x - 1.5).abs() < 1e-6 && (y - 2.5).abs() < 1e-6
        ));
        assert!(matches!(tiling_input_to_ui(TilingInput::EndDrag), Message::EndDrag));
        assert!(matches!(
            tiling_input_to_ui(TilingInput::RotateBlock),
            Message::RotateBlock
        ));
        assert!(matches!(tiling_input_to_ui(TilingInput::FlipBlock), Message::FlipBlock));
        assert!(matches!(
            tiling_input_to_ui(TilingInput::RotateHovered(7)),
            Message::RotateHovered(7)
        ));
        assert!(matches!(
            tiling_input_to_ui(TilingInput::FlipHovered(8)),
            Message::FlipHovered(8)
        ));
        assert!(matches!(tiling_input_to_ui(TilingInput::Undo), Message::Undo));
        assert!(matches!(tiling_input_to_ui(TilingInput::Redo), Message::Redo));
        assert!(matches!(
            tiling_input_to_ui(TilingInput::ToggleHelp),
            Message::ToggleHelp
        ));
    }

    #[test]
    fn ladder_picker_navigates_and_starts_right_board_size_for_all_five_levels() {
        let expected: [(LadderLevel, usize, usize); 5] = [
            (LadderLevel::Level1, 6, 4),
            (LadderLevel::Level2, 6, 6),
            (LadderLevel::Level3, 6, 9),
            (LadderLevel::Level4, 6, 10),
            (LadderLevel::Level5, 6, 11),
        ];

        let mut app = fresh_app();
        app.tiling.phase = GamePhase::ModeSelection;

        for (level, rows, cols) in expected {
            // Open the ladder picker from mode selection.
            let _ = app.update(Message::ShowLadderSelect);
            assert!(app.ladder_select, "ShowLadderSelect must activate ladder picker");
            assert!(!app.pattern_select, "pattern_select must remain inactive");

            // Select the ladder level and verify board dimensions + tray area conservation.
            let _ = app.update(Message::SelectMode(GameMode::Ladder(level)));
            assert!(!app.ladder_select, "selecting a level must close the ladder picker");
            assert_eq!(app.tiling.phase, GamePhase::Playing);
            assert_eq!(app.tiling.mode, GameMode::Ladder(level));
            assert_eq!(app.tiling.board.rows, rows, "{level:?} row count mismatch");
            assert_eq!(app.tiling.board.active_cols, cols, "{level:?} active_cols mismatch");
            assert_eq!(
                app.tiling.tray_total_area(),
                rows * cols,
                "{level:?} tray area must match board area"
            );
        }

        // Back button exits ladder picker back to mode selection without mutating phase.
        app.tiling.phase = GamePhase::ModeSelection;
        let _ = app.update(Message::ShowLadderSelect);
        assert!(app.ladder_select);
        let _ = app.update(Message::BackFromLadderSelect);
        assert!(!app.ladder_select);
        assert_eq!(app.tiling.phase, GamePhase::ModeSelection);
    }

    #[test]
    fn ladder_best_time_formatting_and_view_rendering() {
        assert_eq!(format_ladder_best_time(&Language::English, None), None);
        assert_eq!(format_ladder_best_time(&Language::English, Some(-1.0)), None);
        assert_eq!(format_ladder_best_time(&Language::English, Some(f64::NAN)), None);
        assert_eq!(
            format_ladder_best_time(&Language::English, Some(75.4)),
            Some("Best 01:15".to_string())
        );
        assert_eq!(
            format_ladder_best_time(&Language::Chinese, Some(9.0)),
            Some("最佳 00:09".to_string())
        );

        // Smoke-render the ladder picker with recorded stars and best times for multiple levels.
        let mut app = fresh_app();
        app.meta.profile.stars.insert("ladder_Level1".into(), 3);
        app.meta.profile.stars.insert("ladder_Level3".into(), 2);
        app.meta.best_times.insert("ladder_Level1".into(), 42.0);
        app.meta.best_times.insert("ladder_Level5".into(), 185.0);
        let _ = app.update(Message::ShowLadderSelect);
        let _elem = app.view();
    }
}
