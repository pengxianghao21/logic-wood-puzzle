// Tiling Puzzle views, on-screen Rotate/Flip workbench, free progressive hints, solver lifecycle,
// and Victory Stamp Ceremony.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use iced::widget::{
    button, canvas, column, container, horizontal_space, row, scrollable, stack, text, text_input, Canvas, Space,
};
use iced::{Alignment, Background, Border, Element, Length, Task};

use crate::core::{
    deadlock_threshold, hint_cost, star_from_hint_max, CompletionReport, GameKind, HintLevel, Language,
    ProgressionSink, Tier,
};
use crate::games::tiling::blueprint_io::{BLUEPRINT_COLS, BLUEPRINT_ROWS};
use crate::games::tiling::solver::CancelFlag;
use crate::games::tiling::{
    all_stages, daily_puzzle_for_date, discover_blueprints_in_dir, export_blueprint_to_dir, import_blueprint_from_path,
    stage_by_index, stages_in_chapter, Block, BlueprintVerifyStatus, BoardPos, CreativeCategory, CreativePattern,
    CustomBlueprint, DragState, GameMode, GamePhase, HintHighlight, I18n, I18nKey, LadderLevel, PlaceAnimation,
    SolutionAnimation, Solver, StageChapter, TilingHintProvider, TilingInput, TilingState, TutorialStep, UndoAction,
    BOARD_OFFSET_X, BOARD_OFFSET_Y, CELL_SIZE, STAGE_COUNT,
};
use crate::sound::{self, SoundEffect};

use super::svg_assets::{themed_icon, UiIcon};
use super::{format_stars, theme, type_scale, Message, PuzzleApp, SolveResult, SolverKind, SolverTaskState};

/// Scan `<data_dir>/blueprints` for saved `.json` custom silhouettes.
/// Never touches disk when `data_dir` is `None` (keeps tests 100% isolated).
pub fn reload_saved_blueprints(data_dir: Option<&Path>) -> (Vec<(PathBuf, CustomBlueprint)>, Vec<String>) {
    let mut saved = Vec::new();
    let mut errors = Vec::new();
    if let Some(dir) = data_dir {
        let bp_dir = dir.join("blueprints");
        for (path, res) in discover_blueprints_in_dir(&bp_dir) {
            match res {
                Ok(bp) => saved.push((path, bp)),
                Err(err) => errors.push(format!(
                    "{}: {err}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )),
            }
        }
    }
    (saved, errors)
}

impl PuzzleApp {
    /// Compute the board snap position for a dragged block centered at canonical pixel `(x, y)`
    /// using local cavity magnetism and strict in-bounds clamping (P2 & P3).
    fn compute_drag_snap(&self, block: &Block, x: f32, y: f32) -> Option<BoardPos> {
        let min_r = block.cells.iter().map(|c| c.0).min().unwrap_or(0) as f32;
        let max_r = block.cells.iter().map(|c| c.0).max().unwrap_or(0) as f32;
        let min_c = block.cells.iter().map(|c| c.1).min().unwrap_or(0) as f32;
        let max_c = block.cells.iter().map(|c| c.1).max().unwrap_or(0) as f32;
        let block_w_cells = max_c - min_c + 1.0;
        let block_h_cells = max_r - min_r + 1.0;
        let fcol = (x - BOARD_OFFSET_X) / CELL_SIZE;
        let frow = (y - BOARD_OFFSET_Y) / CELL_SIZE;
        let board_cols = self.tiling.board.active_cols as f32;
        let board_rows = self.tiling.board.rows as f32;
        if fcol >= -1.0 && frow >= -1.0 && fcol < board_cols + 1.0 && frow < board_rows + 1.0 {
            let ideal_col = fcol - block_w_cells * 0.5;
            let ideal_row = frow - block_h_cells * 0.5;
            let cursor_col = fcol.floor().clamp(0.0, (board_cols - 1.0).max(0.0)) as usize;
            let cursor_row = frow.floor().clamp(0.0, (board_rows - 1.0).max(0.0)) as usize;
            let snap = self
                .tiling
                .board
                .resolve_drag_snap(block, ideal_row, ideal_col, cursor_row, cursor_col);
            Some(snap.origin)
        } else {
            None
        }
    }

    /// Whether a board completion should trigger level-completion (stamp/star award).
    /// FreePlay (creative sandbox) never awards — it is not a challenge.
    fn awards_completion(&self, is_win: bool) -> bool {
        is_win && self.tiling.mode != GameMode::FreePlay
    }

    /// Complete the current tiling level via `MetaState::complete_level` and capture
    /// `MetaDelta` for the Victory Stamp Ceremony.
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
        let delta = self.meta.complete_level(report);
        self.last_meta_delta = Some(delta);
        self.tiling.phase = GamePhase::Won;
        self.tiling.spawn_win_particles();
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Win);
        }
    }

    /// Celebrate completing a Creative Mode pattern without awarding stamps or stars.
    fn complete_creative_tiling(&mut self) {
        self.last_meta_delta = None;
        self.tiling.phase = GamePhase::Won;
        self.tiling.spawn_win_particles();
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Win);
        }
    }

    /// Free progressive hint: L1 (nudge) → L2 (direction) → L3 (exact).
    /// Zero coin cost across all tiers; `Tier::Master` disables L3 (no-spoiler mode);
    /// FreePlay caps at L2.
    pub(super) fn handle_request_hint(&mut self) -> Task<Message> {
        self.tiling.show_deadlock_nudge = false;
        self.tiling.note_input();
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
        let Some(resolved) = crate::core::resolve_hint(requested, self.meta.tier, self.meta.profile.coins) else {
            self.tiling.status_message = Some(I18n::t(&self.meta.language, I18nKey::HintDisabled).to_string());
            return Task::none();
        };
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
            HintLevel::L3 => {
                self.tiling.hint_level = 3;
                self.spawn_solver_task(SolverKind::Hint)
            }
            HintLevel::L4 => self.spawn_solver_task(SolverKind::Hint),
        }
    }

    /// L4 auto-solve: full solution animation (free escape hatch).
    /// Disabled in FreePlay (no solve target) and at Master tier.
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
        if self.tiling.phase != GamePhase::Playing
            || self.solver_task.is_some()
            || self.tiling.solution_anim.is_some()
            || self.tiling.hint_highlight.is_some()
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
            self.tiling.hint_highlight = Some(HintHighlight::Nudge { cells });
            self.tiling.hint_level = 1;
            self.tiling.show_deadlock_nudge = true;
        }
    }

    pub(super) fn handle_open_blueprint_editor(&mut self) {
        self.cancel_active_solver();
        self.tiling.solution_anim = None;
        self.last_meta_delta = None;
        self.active_game = GameKind::Tiling;
        self.on_home = false;
        self.on_collection = false;
        self.ladder_select = false;
        self.pattern_select = false;
        self.blueprint_editor_open = true;
        self.handle_blueprint_refresh_saved();
    }

    pub(super) fn handle_close_blueprint_editor(&mut self) {
        self.blueprint_editor_open = false;
    }

    pub(super) fn handle_blueprint_toggle_cell(&mut self, r: usize, c: usize) {
        self.blueprint_editor.toggle_cell(r, c);
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Rotate);
        }
    }

    pub(super) fn handle_blueprint_name_changed(&mut self, name: String) {
        self.blueprint_editor.name = name;
        self.blueprint_editor.status_message = None;
    }

    pub(super) fn handle_blueprint_import_path_changed(&mut self, path: String) {
        self.blueprint_import_path = path;
    }

    pub(super) fn handle_blueprint_clear(&mut self) {
        self.blueprint_editor.clear();
    }

    pub(super) fn handle_blueprint_verify(&mut self) {
        self.blueprint_editor.verify_now();
    }

    pub(super) fn handle_blueprint_play(&mut self) {
        let default_name = default_blueprint_name(&self.meta.language);
        match self.blueprint_editor.to_blueprint(default_name) {
            Ok(bp) => {
                self.cancel_active_solver();
                self.last_meta_delta = None;
                self.blueprint_editor_open = false;
                self.pattern_select = false;
                self.ladder_select = false;
                self.active_game = GameKind::Tiling;
                self.on_home = false;
                self.on_collection = false;
                self.tiling.start_custom_blueprint(bp);
            }
            Err(err) => {
                self.blueprint_editor.status_message = Some(err.to_string());
            }
        }
    }

    pub(super) fn handle_blueprint_export_json(&mut self) {
        let lang = self.meta.language;
        let default_name = default_blueprint_name(&lang);
        let bp = match self.blueprint_editor.to_blueprint(default_name) {
            Ok(bp) => bp,
            Err(err) => {
                self.blueprint_editor.status_message = Some(err.to_string());
                return;
            }
        };
        let Some(dir) = self.meta.data_dir.as_deref() else {
            self.blueprint_editor.status_message = Some(match lang {
                Language::Chinese => "未配置数据目录，无法写入文件".to_string(),
                Language::English => "No data directory configured for export".to_string(),
            });
            return;
        };
        let bp_dir = dir.join("blueprints");
        match export_blueprint_to_dir(&bp, &bp_dir) {
            Ok(path) => {
                self.handle_blueprint_refresh_saved();
                let fname = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.blueprint_editor.status_message =
                    Some(format!("{}: {fname}", I18n::t(&lang, I18nKey::BlueprintExported)));
                if self.meta.sound_enabled {
                    sound::play(SoundEffect::Place);
                }
            }
            Err(err) => {
                self.blueprint_editor.status_message = Some(err.to_string());
            }
        }
    }

    pub(super) fn handle_blueprint_import_json(&mut self) {
        let lang = self.meta.language;
        let trimmed = self.blueprint_import_path.trim();
        if trimmed.is_empty() {
            self.blueprint_editor.status_message = Some(match lang {
                Language::Chinese => "请输入要导入的 .json 文件路径".to_string(),
                Language::English => "Enter a .json blueprint path to import".to_string(),
            });
            return;
        }
        match import_blueprint_from_path(Path::new(trimmed)) {
            Ok(bp) => {
                let name = bp.name.clone();
                self.blueprint_editor.load_from_blueprint(&bp);
                self.blueprint_editor.status_message =
                    Some(format!("{}: {name}", I18n::t(&lang, I18nKey::BlueprintImported)));
                if self.meta.sound_enabled {
                    sound::play(SoundEffect::Place);
                }
            }
            Err(err) => {
                self.blueprint_editor.status_message = Some(err.to_string());
            }
        }
    }

    pub(super) fn handle_blueprint_refresh_saved(&mut self) {
        let (saved, errors) = reload_saved_blueprints(self.meta.data_dir.as_deref());
        self.saved_blueprints = saved;
        self.saved_blueprint_errors = errors;
    }

    pub(super) fn handle_blueprint_load_saved(&mut self, idx: usize) {
        let lang = self.meta.language;
        if let Some((_, bp)) = self.saved_blueprints.get(idx).cloned() {
            let name = bp.name.clone();
            self.blueprint_editor.load_from_blueprint(&bp);
            self.blueprint_editor.status_message =
                Some(format!("{}: {name}", I18n::t(&lang, I18nKey::BlueprintImported)));
        }
    }

    pub(super) fn handle_blueprint_play_saved(&mut self, idx: usize) {
        if let Some((_, bp)) = self.saved_blueprints.get(idx).cloned() {
            self.cancel_active_solver();
            self.last_meta_delta = None;
            self.blueprint_editor_open = false;
            self.pattern_select = false;
            self.ladder_select = false;
            self.active_game = GameKind::Tiling;
            self.on_home = false;
            self.on_collection = false;
            self.tiling.start_custom_blueprint(bp);
        }
    }

    pub(super) fn handle_tiling_select_mode(&mut self, mode: GameMode) {
        self.cancel_active_solver();
        self.last_meta_delta = None;
        self.ladder_select = false;
        self.pattern_select = false;
        if let GameMode::Stage(idx) = mode {
            if let Some(stage) = stage_by_index(idx) {
                self.tiling_stage_chapter = stage.chapter;
            }
        }
        self.tiling.start_game(mode);
    }

    pub(super) fn handle_start_daily_tiling(&mut self) {
        self.cancel_active_solver();
        self.last_meta_delta = None;
        self.ladder_select = false;
        self.pattern_select = false;
        let today = chrono::Local::now().date_naive();
        self.tiling.start_daily(today);
    }

    pub(super) fn handle_tiling_reset(&mut self) {
        self.cancel_active_solver();
        self.cancel_tiling_drag();
        self.last_meta_delta = None;
        self.tiling.reset();
    }

    pub(super) fn handle_tiling_new_game(&mut self) {
        self.cancel_active_solver();
        // Only save in-progress games; never overwrite save.json with an already-won board.
        if self.tiling.phase == GamePhase::Playing {
            self.tiling.save_game(&self.meta);
        }
        self.tiling.new_game();
        self.last_meta_delta = None;
        self.pattern_select = false;
        self.ladder_select = false;
        self.show_settings = false;
        self.on_home = true;
    }

    /// Return from Tiling Playing / Won back to Tiling Mode Selection (saving in-progress play).
    pub(super) fn handle_tiling_back_to_modes(&mut self) {
        self.cancel_active_solver();
        if self.tiling.phase == GamePhase::Playing {
            self.tiling.save_game(&self.meta);
        }
        self.tiling.new_game();
        self.last_meta_delta = None;
        self.pattern_select = false;
        self.ladder_select = false;
        self.show_settings = false;
        self.meta.show_help = false;
        self.on_home = false;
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
        self.last_meta_delta = None;
        self.pattern_select = false;
        self.ladder_select = false;
        self.tiling.start_creative(pattern);
    }

    pub(super) fn handle_tiling_next_level(&mut self) {
        if let Some(next_idx) = next_tiling_stage_index(&self.tiling.mode) {
            self.last_meta_delta = None;
            if let Some(stage) = stage_by_index(next_idx) {
                self.tiling_stage_chapter = stage.chapter;
            }
            self.tiling.start_stage(next_idx);
        }
    }

    pub(super) fn handle_start_drag(&mut self, block_id: usize, x: f32, y: f32) {
        // Regression (monkey seed=1424031749): never overwrite an active drag state.
        if self.tiling.dragging.is_some() {
            return;
        }
        self.tiling.hint_highlight = None;
        self.tiling.hint_level = 0;
        self.tiling.status_message = None;
        if let Some(idx) = self.tiling.tray_blocks.iter().position(|(id, _)| *id == block_id) {
            let (id, block) = self.tiling.tray_blocks.remove(idx);
            self.tiling.selected_block = Some(id);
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
        if self.tiling.dragging.is_some() {
            return;
        }
        self.tiling.hint_highlight = None;
        self.tiling.hint_level = 0;
        self.tiling.status_message = None;
        if let Some(placed) = self.tiling.board.remove_block(block_id) {
            self.tiling.selected_block = Some(placed.block_id);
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
            self.tiling.selected_block = Some(placed.block_id);
            self.tiling.undo_stack.push(UndoAction::Remove {
                block_id: placed.block_id,
                block: placed.block.clone(),
                origin: placed.origin,
            });
            self.tiling.redo_stack.clear();
            self.tiling.tray_blocks.push((placed.block_id, placed.block));
        }
    }

    /// Click-to-place the currently selected in-hand tray block onto the board using
    /// entity-cell magnetic snap (P2 dual drag + click manipulation).
    pub(super) fn handle_click_place(&mut self, x: f32, y: f32) {
        if self.tiling.phase != GamePhase::Playing || self.tiling.dragging.is_some() {
            return;
        }
        let Some(sel_id) = self.tiling.selected_block else {
            return;
        };
        let Some(tray_idx) = self.tiling.tray_blocks.iter().position(|(id, _)| *id == sel_id) else {
            return;
        };
        let bx = x - BOARD_OFFSET_X;
        let by = y - BOARD_OFFSET_Y;
        if bx < 0.0 || by < 0.0 {
            return;
        }
        let target_col = (bx / CELL_SIZE) as usize;
        let target_row = (by / CELL_SIZE) as usize;
        if target_row >= self.tiling.board.rows || target_col >= self.tiling.board.active_cols {
            return;
        }
        let block = self.tiling.tray_blocks[tray_idx].1.clone();
        let snap = self
            .tiling
            .board
            .resolve_magnetic_snap(&block, target_row, target_col, true);
        if snap.valid && self.tiling.board.try_place(sel_id, &block, snap.origin) {
            self.tiling.tray_blocks.remove(tray_idx);
            self.tiling.selected_block = self.tiling.tray_blocks.first().map(|(id, _)| *id);
            self.tiling.hint_highlight = None;
            self.tiling.hint_level = 0;
            self.tiling.status_message = None;
            self.tiling.undo_stack.push(UndoAction::Place {
                block_id: sel_id,
                block,
                origin: snap.origin,
                tray_index: tray_idx,
            });
            self.tiling.redo_stack.clear();
            self.tiling.attempt_count += 1;
            self.tiling.place_anim = Some(PlaceAnimation {
                block_id: sel_id,
                frames_remaining: 8,
            });
            let has_silhouette = self.tiling.active_target_cells().is_some();
            let is_creative_win = has_silhouette && self.tiling.check_creative_complete();
            let is_challenge_win =
                !has_silhouette && self.tiling.mode != GameMode::FreePlay && self.tiling.board.is_full();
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
                    self.tiling.selected_block = None;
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
                    let has_silhouette = self.tiling.active_target_cells().is_some();
                    let is_creative_win = has_silhouette && self.tiling.check_creative_complete();
                    let is_challenge_win =
                        !has_silhouette && self.tiling.mode != GameMode::FreePlay && self.tiling.board.is_full();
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
                    self.tiling.selected_block = Some(drag.block_id);
                    self.tiling.tray_blocks.insert(idx, (drag.block_id, drag.block));
                }
            } else {
                let idx = drag.tray_index.unwrap_or(self.tiling.tray_blocks.len());
                let idx = idx.min(self.tiling.tray_blocks.len());
                self.tiling.selected_block = Some(drag.block_id);
                self.tiling.tray_blocks.insert(idx, (drag.block_id, drag.block));
            }
        }
    }

    pub(super) fn handle_rotate_block(&mut self) {
        if self.tiling.rotate_selected_block() {
            if let Some((block, (x, y))) = self.tiling.dragging.as_ref().map(|d| (d.block.clone(), d.cursor_pos)) {
                let snap = self.compute_drag_snap(&block, x, y);
                if let Some(ref mut drag) = self.tiling.dragging {
                    drag.snap_pos = snap;
                }
            }
            if self.meta.sound_enabled {
                sound::play(SoundEffect::Rotate);
            }
        }
    }

    pub(super) fn handle_flip_block(&mut self) {
        if self.tiling.flip_selected_block() {
            if let Some((block, (x, y))) = self.tiling.dragging.as_ref().map(|d| (d.block.clone(), d.cursor_pos)) {
                let snap = self.compute_drag_snap(&block, x, y);
                if let Some(ref mut drag) = self.tiling.dragging {
                    drag.snap_pos = snap;
                }
            }
            if self.meta.sound_enabled {
                sound::play(SoundEffect::Rotate);
            }
        }
    }

    pub(super) fn handle_rotate_hovered(&mut self, block_id: usize) {
        if let Some(placed) = self.tiling.board.remove_block(block_id) {
            let mut block = placed.block;
            block.rotate_cw();
            let origin = placed.origin;
            if self.tiling.board.is_valid_placement(&block, origin) {
                self.tiling.board.try_place(placed.block_id, &block, origin);
                if self.meta.sound_enabled {
                    sound::play(SoundEffect::Rotate);
                }
                if self.tiling.active_target_cells().is_some() && self.tiling.check_creative_complete() {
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
                if self.meta.sound_enabled {
                    sound::play(SoundEffect::Rotate);
                }
                if self.tiling.active_target_cells().is_some() && self.tiling.check_creative_complete() {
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

    pub(super) fn cancel_active_solver(&mut self) {
        if let Some(task) = self.solver_task.take() {
            task.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn is_active_solver_token(&self, token: u64) -> bool {
        self.solver_task.as_ref().is_some_and(|t| t.token == token)
    }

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

    // === Tiling Views (Craft Material Workshop) ===

    pub(super) fn view_tutorial(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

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

        let modal = container(
            column![
                text(I18n::t(lang, I18nKey::Title)).size(ts.h1).color(p.ink_primary),
                text(progress).size(ts.caption).color(p.ink_secondary),
                text(I18n::t(lang, step_key)).size(ts.body).color(p.ink_primary),
                button(text(next_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 28])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::TutorialNext),
                button(text(I18n::t(lang, I18nKey::TutorialSkip)).size(ts.caption))
                    .padding([8, 16])
                    .style(theme::ghost_button_mat(mat))
                    .on_press(Message::TutorialSkip),
            ]
            .spacing(16)
            .align_x(Alignment::Center),
        )
        .padding(32)
        .style(theme::wooden_modal_style_mat(mat));

        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn view_mode_selection(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);
        let has_save = self.has_save_file();

        let game_label = super::home::localized_game_title(lang, GameKind::Tiling);

        let top_bar = container(
            row![
                button(
                    row![
                        themed_icon(UiIcon::Back, 18.0, p.ink_primary),
                        text(I18n::t(lang, I18nKey::BackToHome))
                            .size(ts.toolbar)
                            .color(p.ink_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::BackToHome),
                text(game_label).size(ts.h2).color(p.ink_primary),
                horizontal_space(),
                self.view_global_controls(false),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 16])
        .style(theme::toolbar_strip_style_mat(mat));

        // Featured Daily Craft Seed card (deterministic local seed, zero streak/penalty copy).
        let today = chrono::Local::now().date_naive();
        let daily = daily_puzzle_for_date(today);
        let daily_date_str = today.format("%Y-%m-%d").to_string();
        let daily_key = daily.mode_key();
        let daily_stamped = self.meta.profile.has_stamp(&daily_key);
        let daily_stars = self.meta.profile.stars_for(&daily_key);
        let daily_heading = match lang {
            Language::Chinese => format!("每日工坊挑战 \u{00B7} {daily_date_str}"),
            Language::English => format!("Daily Craft Seed \u{00B7} {daily_date_str}"),
        };
        let daily_detail = format!(
            "{} \u{00B7} {}",
            daily.title(lang),
            I18n::t(lang, I18nKey::DailySubtitle)
        );
        let daily_cta: Element<'_, Message> = if daily_stamped {
            let stamped_label = match lang {
                Language::Chinese => format!("今日已盖章 \u{00B7} {}", format_stars(daily_stars)),
                Language::English => format!("Stamped \u{00B7} {}", format_stars(daily_stars)),
            };
            container(
                row![
                    themed_icon(UiIcon::Stamp, 16.0, p.accent_gold),
                    text(stamped_label).size(ts.caption + 1.0).color(p.ink_primary),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 16])
            .style(theme::stamp_badge_style_mat(mat))
            .into()
        } else {
            let play_daily_label = match lang {
                Language::Chinese => "开始今日挑战",
                Language::English => "Play Daily",
            };
            container(text(play_daily_label).size(ts.body).color(p.ink_on_accent))
                .height(Length::Fixed(48.0))
                .padding([8, 20])
                .align_x(iced::alignment::Horizontal::Center)
                .align_y(iced::alignment::Vertical::Center)
                .style(move |_theme| container::Style {
                    background: Some(Background::Color(p.btn_primary_bg)),
                    text_color: Some(p.ink_on_accent),
                    border: Border {
                        color: theme::darken(p.btn_primary_bg, 0.14),
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    ..Default::default()
                })
                .into()
        };

        let daily_card = button(
            row![
                column![
                    row![
                        themed_icon(UiIcon::Stamp, 18.0, p.accent_gold),
                        text(daily_heading).size(ts.h2).color(p.ink_primary),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(daily_detail).size(ts.caption).color(p.ink_secondary),
                ]
                .spacing(4),
                horizontal_space(),
                daily_cta,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([12, 20])
        .style(theme::card_button_mat(mat))
        .on_press(Message::StartDailyTiling);

        let stage_stamps = all_stages()
            .iter()
            .filter(|s| self.meta.profile.has_stamp(s.key))
            .count();
        let full_stars = self
            .meta
            .profile
            .stars_for(&TilingState::mode_key(&GameMode::FullBoard));

        let ladder_title = match lang {
            Language::Chinese => "阶梯闯关 (24 关)",
            Language::English => "24-Stage Ladder",
        };
        let ladder_sub = match lang {
            Language::Chinese => format!("4 大章节异形木栓 · 已盖章 {stage_stamps}/{STAGE_COUNT}"),
            Language::English => format!("4 chapters & pegged boards · {stage_stamps}/{STAGE_COUNT} stamped"),
        };
        let creative_title = match lang {
            Language::Chinese => "创意剪影 (26 款)",
            Language::English => "26 Blueprints",
        };
        let creative_sub = match lang {
            Language::Chinese => "自然、动物、建筑等 5 大主题蓝图",
            Language::English => "Nature, Animals, Architecture & more",
        };
        let full_sub = match lang {
            Language::Chinese => {
                if full_stars > 0 {
                    format!("经典 19 块满盘 · {}", format_stars(full_stars))
                } else {
                    "经典 19 块实木满盘挑战".to_string()
                }
            }
            Language::English => {
                if full_stars > 0 {
                    format!("All 19 wooden pieces · {}", format_stars(full_stars))
                } else {
                    "All 19 wooden blocks challenge".to_string()
                }
            }
        };
        let free_sub = match lang {
            Language::Chinese => "无计时自由摆放，随心探索组合",
            Language::English => "Relaxed sandbox with no timer",
        };

        let mode_card = |title: &'static str, subtitle: String, msg: Message| -> Element<'_, Message> {
            button(
                column![
                    text(title).size(ts.h2).color(p.ink_primary),
                    text(subtitle).size(ts.caption).color(p.ink_secondary),
                ]
                .spacing(6)
                .align_x(Alignment::Center)
                .width(Length::Fill),
            )
            .width(Length::FillPortion(1))
            .height(Length::Fixed(82.0))
            .padding([12, 16])
            .style(theme::card_button_mat(mat))
            .on_press(msg)
            .into()
        };

        let row_top = row![
            mode_card(ladder_title, ladder_sub, Message::ShowLadderSelect),
            mode_card(creative_title, creative_sub.to_string(), Message::ShowPatternSelect),
        ]
        .spacing(12);

        let row_bot = row![
            mode_card(
                I18n::t(lang, I18nKey::FullBoard),
                full_sub,
                Message::SelectMode(GameMode::FullBoard),
            ),
            mode_card(
                I18n::t(lang, I18nKey::FreePlay),
                free_sub.to_string(),
                Message::SelectMode(GameMode::FreePlay),
            ),
        ]
        .spacing(12);

        let editor_cta_label = match lang {
            Language::Chinese => "打开编辑器",
            Language::English => "Open Editor",
        };
        let editor_cta = container(text(editor_cta_label).size(ts.body).color(p.ink_primary))
            .height(Length::Fixed(48.0))
            .padding([8, 18])
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::stamp_badge_style_mat(mat));

        let blueprint_editor_card = button(
            row![
                column![
                    text(I18n::t(lang, I18nKey::BlueprintEditor))
                        .size(ts.h2)
                        .color(p.ink_primary),
                    text(I18n::t(lang, I18nKey::BlueprintEditorSub))
                        .size(ts.caption)
                        .color(p.ink_secondary),
                ]
                .spacing(4),
                horizontal_space(),
                editor_cta,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 18])
        .style(theme::card_button_mat(mat))
        .on_press(Message::OpenBlueprintEditor);

        let grid = container(column![daily_card, row_top, row_bot, blueprint_editor_card].spacing(10))
            .max_width(760.0)
            .width(Length::Fill);

        let mut center = column![
            text(I18n::t(lang, I18nKey::SelectMode))
                .size(ts.h1)
                .color(p.ink_primary),
            grid,
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .width(Length::Fill);

        if has_save {
            let btn_load = button(text(I18n::t(lang, I18nKey::Continue)).size(ts.body))
                .height(Length::Fixed(48.0))
                .padding([10, 28])
                .style(theme::primary_button_mat(mat))
                .on_press(Message::LoadGame);
            center = center.push(btn_load);
        }

        let body = container(center)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center);

        let page = column![top_bar, body]
            .spacing(10)
            .padding([12, 16])
            .width(Length::Fill)
            .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn view_ladder_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let total_stamped = all_stages()
            .iter()
            .filter(|s| self.meta.profile.has_stamp(s.key))
            .count();
        let header_title = match lang {
            Language::Chinese => format!("{} ({total_stamped}/{STAGE_COUNT})", I18n::t(lang, I18nKey::Stages)),
            Language::English => format!("{} ({total_stamped}/{STAGE_COUNT})", I18n::t(lang, I18nKey::Stages)),
        };

        let top_bar = container(
            row![
                button(
                    row![
                        themed_icon(UiIcon::Back, 18.0, p.ink_primary),
                        text(I18n::t(lang, I18nKey::Back)).size(ts.toolbar).color(p.ink_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::BackFromLadderSelect),
                text(header_title).size(ts.h2).color(p.ink_primary),
                horizontal_space(),
                self.view_global_controls(false),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 16])
        .style(theme::toolbar_strip_style_mat(mat));

        // 4 Chapter tabs with per-chapter stamp counts (X/6).
        let mut chapter_tabs = row![].spacing(8).align_y(Alignment::Center);
        for chapter in StageChapter::all() {
            let ch_stages = stages_in_chapter(chapter);
            let ch_stamped = ch_stages.iter().filter(|s| self.meta.profile.has_stamp(s.key)).count();
            let active = self.tiling_stage_chapter == chapter;
            let tab_label = format!("{} ({ch_stamped}/{})", chapter.name(lang), ch_stages.len());
            let tab_btn = if active {
                button(text(tab_label).size(ts.caption + 1.0))
                    .padding([8, 12])
                    .style(theme::active_pill_button_mat(mat))
                    .on_press(Message::SelectTilingStageChapter(chapter))
            } else {
                button(text(tab_label).size(ts.caption + 1.0))
                    .padding([8, 12])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::SelectTilingStageChapter(chapter))
            };
            chapter_tabs = chapter_tabs.push(tab_btn);
        }

        // 3x2 grid of the 6 stages in the active chapter.
        let chapter_stages = stages_in_chapter(self.tiling_stage_chapter);
        let mut stage_grid = column![].spacing(14).align_x(Alignment::Center);
        for row_chunk in chapter_stages.chunks(3) {
            let mut row_w = row![].spacing(14).width(Length::Fill);
            for stage in row_chunk {
                let stamped = self.meta.profile.has_stamp(stage.key);
                let stars = self.meta.profile.stars.get(stage.key).copied();
                let best_time = self.meta.best_time(stage.key);
                let spec_str = format_stage_board_spec(lang, stage.active_cols, stage.blocked.len());

                let mut top_row = row![text(format!("#{:02}", stage.index + 1))
                    .size(ts.caption + 1.0)
                    .color(p.ink_secondary)]
                .spacing(6)
                .align_y(Alignment::Center);
                if stamped {
                    top_row = top_row.push(themed_icon(UiIcon::Stamp, 15.0, p.accent_gold));
                }
                top_row = top_row.push(horizontal_space());
                if let Some(s) = stars {
                    top_row = top_row.push(text(format_stars(s)).size(ts.caption + 2.0).color(p.accent_gold));
                }

                let mut card_col = column![
                    top_row,
                    text(stage.name(lang)).size(ts.body).color(p.ink_primary),
                    text(spec_str).size(ts.caption).color(p.ink_secondary),
                ]
                .spacing(6)
                .width(Length::Fill);

                if let Some(best_str) = format_ladder_best_time(lang, best_time) {
                    card_col = card_col.push(text(best_str).size(ts.caption).color(p.accent_sage));
                }

                let card = button(card_col)
                    .width(Length::FillPortion(1))
                    .height(Length::Fixed(128.0))
                    .padding([12, 16])
                    .style(theme::card_button_mat(mat))
                    .on_press(Message::SelectMode(GameMode::Stage(stage.index)));
                row_w = row_w.push(card);
            }
            for _ in row_chunk.len()..3 {
                row_w = row_w.push(Space::new(Length::FillPortion(1), Length::Shrink));
            }
            stage_grid = stage_grid.push(row_w);
        }

        let grid_well = container(stage_grid)
            .max_width(860.0)
            .width(Length::Fill)
            .padding(18)
            .style(theme::recessed_well_style_mat(mat));

        let center = column![chapter_tabs, grid_well]
            .spacing(16)
            .align_x(Alignment::Center)
            .width(Length::Fill);

        let body = container(scrollable(
            container(center)
                .width(Length::Fill)
                .padding([8, 12])
                .align_x(iced::alignment::Horizontal::Center),
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center);

        let page = column![top_bar, body]
            .spacing(10)
            .padding([12, 16])
            .width(Length::Fill)
            .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn view_pattern_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let all_patterns = CreativePattern::all();
        let total_blueprints = all_patterns.len();

        let top_bar = container(
            row![
                button(
                    row![
                        themed_icon(UiIcon::Back, 18.0, p.ink_primary),
                        text(I18n::t(lang, I18nKey::Back)).size(ts.toolbar).color(p.ink_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::BackFromPatternSelect),
                text(format!("{} ({total_blueprints})", I18n::t(lang, I18nKey::Creative)))
                    .size(ts.h2)
                    .color(p.ink_primary),
                horizontal_space(),
                button(text(I18n::t(lang, I18nKey::BlueprintEditor)).size(ts.toolbar))
                    .padding([8, 14])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::OpenBlueprintEditor),
                self.view_global_controls(false),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 16])
        .style(theme::toolbar_strip_style_mat(mat));

        // 6 Category filter pills: All (26) + 5 CreativeCategory tabs.
        let mut filter_row = row![].spacing(8).align_y(Alignment::Center);
        let all_label = format!("{} ({total_blueprints})", I18n::t(lang, I18nKey::CategoryAll));
        let all_btn = if self.tiling_creative_category.is_none() {
            button(text(all_label).size(ts.caption + 1.0))
                .padding([7, 14])
                .style(theme::active_pill_button_mat(mat))
                .on_press(Message::SelectCreativeCategory(None))
        } else {
            button(text(all_label).size(ts.caption + 1.0))
                .padding([7, 14])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::SelectCreativeCategory(None))
        };
        filter_row = filter_row.push(all_btn);

        for cat in CreativeCategory::all() {
            let count = CreativePattern::by_category(cat).len();
            let active = self.tiling_creative_category == Some(cat);
            let cat_label = format!("{} ({count})", cat.name(lang));
            let cat_btn = if active {
                button(text(cat_label).size(ts.caption + 1.0))
                    .padding([7, 14])
                    .style(theme::active_pill_button_mat(mat))
                    .on_press(Message::SelectCreativeCategory(Some(cat)))
            } else {
                button(text(cat_label).size(ts.caption + 1.0))
                    .padding([7, 14])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::SelectCreativeCategory(Some(cat)))
            };
            filter_row = filter_row.push(cat_btn);
        }

        let patterns = match self.tiling_creative_category {
            None => all_patterns,
            Some(cat) => CreativePattern::by_category(cat),
        };

        let mut grid = column![].spacing(12).align_x(Alignment::Center);
        for chunk in patterns.chunks(4) {
            let mut r = row![].spacing(12).width(Length::Fill);
            for pattern in chunk {
                let name = pattern.name(lang);
                let cell_count = pattern.target_cells().len();
                let meta_line = match lang {
                    Language::Chinese => format!("{} \u{00B7} {cell_count} 格", pattern.category().name(lang)),
                    Language::English => format!("{} \u{00B7} {cell_count} cells", pattern.category().name(lang)),
                };
                let btn = button(
                    column![
                        text(name).size(ts.body).color(p.ink_primary),
                        text(meta_line).size(ts.caption).color(p.ink_secondary),
                    ]
                    .spacing(5)
                    .align_x(Alignment::Center)
                    .width(Length::Fill),
                )
                .width(Length::FillPortion(1))
                .height(Length::Fixed(76.0))
                .padding([10, 12])
                .style(theme::card_button_mat(mat))
                .on_press(Message::SelectCreativePattern(pattern.clone()));
                r = r.push(btn);
            }
            for _ in chunk.len()..4 {
                r = r.push(Space::new(Length::FillPortion(1), Length::Shrink));
            }
            grid = grid.push(r);
        }

        let grid_well = container(grid)
            .max_width(880.0)
            .width(Length::Fill)
            .padding(16)
            .style(theme::recessed_well_style_mat(mat));

        let body = scrollable(
            container(
                column![filter_row, grid_well]
                    .spacing(14)
                    .align_x(Alignment::Center)
                    .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding([6, 12])
            .align_x(iced::alignment::Horizontal::Center),
        )
        .height(Length::Fill);

        let page = column![top_bar, body]
            .spacing(10)
            .padding([12, 16])
            .width(Length::Fill)
            .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    /// Dedicated interactive 6×11 Silhouette Blueprint Editor screen fitting 1000×640 cleanly.
    pub(super) fn view_blueprint_editor(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let top_bar = container(
            row![
                button(
                    row![
                        themed_icon(UiIcon::Back, 18.0, p.ink_primary),
                        text(I18n::t(lang, I18nKey::Back)).size(ts.toolbar).color(p.ink_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::CloseBlueprintEditor),
                text(I18n::t(lang, I18nKey::BlueprintEditor))
                    .size(ts.h2)
                    .color(p.ink_primary),
                horizontal_space(),
                self.view_global_controls(false),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::toolbar_strip_style_mat(mat));

        // Left/Center: Interactive 6×11 wooden grid (66 clickable wooden cell buttons).
        let mut grid_rows = column![].spacing(4).align_x(Alignment::Center);
        for (r, grid_row) in self.blueprint_editor.grid.iter().enumerate().take(BLUEPRINT_ROWS) {
            let mut cell_row = row![].spacing(4).align_y(Alignment::Center);
            for (c, &selected) in grid_row.iter().enumerate().take(BLUEPRINT_COLS) {
                let cell_btn = button(text(""))
                    .width(Length::Fixed(44.0))
                    .height(Length::Fixed(44.0))
                    .padding(0)
                    .style(theme::blueprint_cell_button_mat(mat, selected))
                    .on_press(Message::BlueprintToggleCell(r, c));
                cell_row = cell_row.push(cell_btn);
            }
            grid_rows = grid_rows.push(cell_row);
        }

        let grid_well = container(grid_rows)
            .padding(12)
            .style(theme::recessed_well_style_mat(mat));

        let selected_count = self.blueprint_editor.cell_count();
        let total_slots = BLUEPRINT_ROWS * BLUEPRINT_COLS;
        let area_label = format_blueprint_area_readout(lang, selected_count, total_slots);

        let grid_footer = row![
            container(text(area_label).size(ts.caption + 1.0).color(p.ink_primary))
                .padding([6, 12])
                .style(theme::stamp_badge_style_mat(mat)),
            horizontal_space(),
            button(text(I18n::t(lang, I18nKey::ClearGrid)).size(ts.caption + 1.0))
                .padding([7, 14])
                .style(theme::alert_button_mat(mat))
                .on_press_maybe(if selected_count > 0 {
                    Some(Message::BlueprintClear)
                } else {
                    None
                }),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fixed(548.0));

        let grid_tip = match lang {
            Language::Chinese => "点击木格雕刻或擦除轮廓，再校验可解性或直接拼摆",
            Language::English => "Click slots to carve or clear your 6x11 silhouette",
        };

        let left_pane = column![
            text(I18n::t(lang, I18nKey::BlueprintEditorSub))
                .size(ts.caption + 1.0)
                .color(p.ink_secondary),
            grid_well,
            grid_footer,
            text(grid_tip).size(ts.caption).color(p.ink_secondary),
        ]
        .spacing(10)
        .align_x(Alignment::Center);

        // Right Craft Panel: name input, verify status, Play / Export / Import, Saved Blueprints.
        let name_heading = match lang {
            Language::Chinese => "蓝图名称",
            Language::English => "Blueprint Name",
        };
        let name_input = text_input(
            I18n::t(lang, I18nKey::BlueprintNamePlaceholder),
            &self.blueprint_editor.name,
        )
        .on_input(Message::BlueprintNameChanged)
        .padding([8, 12])
        .size(ts.caption + 1.0)
        .style(theme::text_input_style_mat(mat));

        let verify_text = format_blueprint_verify_status(lang, &self.blueprint_editor.verify_status);
        let verify_pill: Element<'_, Message> = match self.blueprint_editor.verify_status {
            BlueprintVerifyStatus::Solvable { .. } | BlueprintVerifyStatus::CoverableByFreePlay => {
                container(text(verify_text).size(ts.caption).color(p.ink_primary))
                    .width(Length::Fill)
                    .padding([6, 10])
                    .style(theme::stamp_badge_style_mat(mat))
                    .into()
            }
            BlueprintVerifyStatus::TooSmall | BlueprintVerifyStatus::UnsolvableExact => {
                container(text(verify_text).size(ts.caption).color(p.ink_primary))
                    .width(Length::Fill)
                    .padding([6, 10])
                    .style(theme::alert_banner_style_mat(mat))
                    .into()
            }
            BlueprintVerifyStatus::Unchecked => text(verify_text).size(ts.caption).color(p.ink_secondary).into(),
        };

        let verify_row = row![
            button(text(I18n::t(lang, I18nKey::VerifySolvable)).size(ts.caption + 1.0))
                .padding([8, 14])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::BlueprintVerify),
            verify_pill,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let can_use_blueprint = selected_count > 0;
        let btn_play = button(
            container(text(I18n::t(lang, I18nKey::PlayBlueprint)).size(ts.body))
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(48.0))
        .padding([10, 16])
        .style(theme::primary_button_mat(mat))
        .on_press_maybe(if can_use_blueprint {
            Some(Message::BlueprintPlay)
        } else {
            None
        });

        let btn_export = button(
            container(text(I18n::t(lang, I18nKey::ExportJson)).size(ts.caption + 1.0))
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .padding([8, 14])
        .style(theme::secondary_button_mat(mat))
        .on_press_maybe(if can_use_blueprint {
            Some(Message::BlueprintExportJson)
        } else {
            None
        });

        let mut panel_col = column![
            text(name_heading).size(ts.caption + 1.0).color(p.ink_secondary),
            name_input,
            verify_row,
            btn_play,
            btn_export,
        ]
        .spacing(8)
        .width(Length::Fill);

        if let Some(ref status) = self.blueprint_editor.status_message {
            let banner = container(text(status.as_str()).size(ts.caption).color(p.ink_primary))
                .width(Length::Fill)
                .padding([6, 10])
                .style(theme::stamp_badge_style_mat(mat));
            panel_col = panel_col.push(banner);
        }

        // Import & Saved Blueprints section.
        let import_placeholder = match lang {
            Language::Chinese => "输入 .json 蓝图路径...",
            Language::English => "Enter .json blueprint path...",
        };
        let import_input = text_input(import_placeholder, &self.blueprint_import_path)
            .on_input(Message::BlueprintImportPathChanged)
            .padding([7, 10])
            .size(13)
            .style(theme::text_input_style_mat(mat));

        let refresh_label = match lang {
            Language::Chinese => "刷新",
            Language::English => "Refresh",
        };
        let saved_heading = format!(
            "{} ({})",
            I18n::t(lang, I18nKey::SavedBlueprints),
            self.saved_blueprints.len()
        );

        let import_row = row![
            import_input,
            button(text(I18n::t(lang, I18nKey::ImportJson)).size(13))
                .padding([7, 10])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::BlueprintImportJson),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let saved_header = row![
            text(saved_heading).size(ts.caption + 1.0).color(p.ink_primary),
            horizontal_space(),
            button(text(refresh_label).size(12))
                .padding([5, 10])
                .style(theme::ghost_button_mat(mat))
                .on_press(Message::BlueprintRefreshSaved),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        panel_col = panel_col.push(saved_header).push(import_row);

        for err in &self.saved_blueprint_errors {
            panel_col = panel_col.push(
                container(text(err.as_str()).size(12).color(p.ink_primary))
                    .width(Length::Fill)
                    .padding([5, 8])
                    .style(theme::alert_banner_style_mat(mat)),
            );
        }

        if self.saved_blueprints.is_empty() {
            let empty_hint = match lang {
                Language::Chinese => "尚未导出蓝图 · 导出后将自动出现在这里",
                Language::English => "No saved blueprints yet · Export to list here",
            };
            panel_col = panel_col.push(text(empty_hint).size(12).color(p.ink_secondary));
        } else {
            let edit_lbl = match lang {
                Language::Chinese => "载入",
                Language::English => "Load",
            };
            let play_lbl = match lang {
                Language::Chinese => "拼摆",
                Language::English => "Play",
            };
            for (idx, (_, bp)) in self.saved_blueprints.iter().enumerate() {
                let cells_tag = match lang {
                    Language::Chinese => format!("{} 格", bp.cells.len()),
                    Language::English => format!("{} cells", bp.cells.len()),
                };
                let item = container(
                    row![
                        column![
                            text(bp.name.as_str()).size(13).color(p.ink_primary),
                            text(cells_tag).size(11).color(p.ink_secondary),
                        ]
                        .spacing(2),
                        horizontal_space(),
                        button(text(edit_lbl).size(12))
                            .padding([5, 9])
                            .style(theme::secondary_button_mat(mat))
                            .on_press(Message::BlueprintLoadSaved(idx)),
                        button(text(play_lbl).size(12))
                            .padding([5, 9])
                            .style(theme::primary_button_mat(mat))
                            .on_press(Message::BlueprintPlaySaved(idx)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(theme::toolbar_strip_style_mat(mat));
                panel_col = panel_col.push(item);
            }
        }

        let right_panel = container(scrollable(panel_col.padding([2, 4])).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([12, 14])
            .style(theme::wooden_card_style_mat(mat));

        let main_row = row![left_pane, right_panel]
            .spacing(16)
            .align_y(Alignment::Start)
            .width(Length::Fill)
            .height(Length::Fill);

        let page = column![top_bar, main_row]
            .spacing(10)
            .padding([10, 14])
            .width(Length::Fill)
            .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn view_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);
        let busy = self.solver_task.is_some() || self.tiling.solution_anim.is_some();

        let mode_label = match &self.tiling.mode {
            GameMode::FullBoard => I18n::t(lang, I18nKey::FullChallenge).to_string(),
            GameMode::Ladder(level) => I18n::level_name(lang, level).to_string(),
            GameMode::Stage(idx) => stage_by_index(*idx)
                .map(|s| format!("#{:02} {}", s.index + 1, s.name(lang)))
                .unwrap_or_else(|| format!("Stage {}", idx + 1)),
            GameMode::Daily(date) => format!("{} {}", I18n::t(lang, I18nKey::DailyChallenge), date.format("%Y-%m-%d")),
            GameMode::FreePlay => {
                if let Some(ref pattern) = self.tiling.creative_pattern {
                    pattern.name(lang).to_string()
                } else if let Some(ref bp) = self.tiling.custom_blueprint {
                    bp.name.clone()
                } else {
                    I18n::t(lang, I18nKey::Free).to_string()
                }
            }
        };
        let timer_str = self.tiling.format_elapsed();
        let stage_summary = format!("{mode_label}  \u{00B7}  {timer_str}");

        let can_undo = !busy && !self.tiling.undo_stack.is_empty();
        let can_redo = !busy && !self.tiling.redo_stack.is_empty();
        let can_solve =
            !busy && self.tiling.mode != GameMode::FreePlay && hint_cost(HintLevel::L4, self.meta.tier).is_some();
        let can_transform = !busy && (self.tiling.dragging.is_some() || !self.tiling.tray_blocks.is_empty());

        let (undo_label, redo_label, hint_label, reset_label) = tiling_toolbar_labels(lang);
        let _ = (undo_label, redo_label, reset_label); // Verified crisp in tests; icons + labels below.

        let btn_back = button(
            row![
                themed_icon(UiIcon::Back, 16.0, p.ink_primary),
                text(I18n::t(lang, I18nKey::BackToModes))
                    .size(ts.toolbar)
                    .color(p.ink_primary),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([7, 12])
        .style(theme::secondary_button_mat(mat))
        .on_press(Message::TilingBackToModes);

        let btn_undo = button(themed_icon(
            UiIcon::Undo,
            18.0,
            if can_undo { p.ink_primary } else { p.btn_disabled_ink },
        ))
        .padding([7, 9])
        .style(theme::ghost_button_mat(mat))
        .on_press_maybe(if can_undo { Some(Message::Undo) } else { None });

        let btn_redo = button(themed_icon(
            UiIcon::Redo,
            18.0,
            if can_redo { p.ink_primary } else { p.btn_disabled_ink },
        ))
        .padding([7, 9])
        .style(theme::ghost_button_mat(mat))
        .on_press_maybe(if can_redo { Some(Message::Redo) } else { None });

        let btn_hint = button(
            row![
                themed_icon(UiIcon::Hint, 16.0, p.accent_gold),
                text(hint_label).size(ts.toolbar).color(p.ink_primary),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([7, 12])
        .style(theme::secondary_button_mat(mat))
        .on_press_maybe(if busy { None } else { Some(Message::RequestHint) });

        let btn_solve = button(text(I18n::t(lang, I18nKey::Solution)).size(ts.toolbar))
            .padding([7, 10])
            .style(theme::ghost_button_mat(mat))
            .on_press_maybe(if can_solve {
                Some(Message::RequestSolution)
            } else {
                None
            });

        let btn_reset = button(themed_icon(UiIcon::Reset, 18.0, p.accent_alert))
            .padding([7, 9])
            .style(theme::alert_button_mat(mat))
            .on_press(Message::Reset);

        let btn_help = button(text("?").size(ts.toolbar))
            .padding([7, 10])
            .style(theme::ghost_button_mat(mat))
            .on_press(Message::ToggleHelp);

        // Clean single-line top toolbar.
        let top_bar = container(
            row![
                btn_back,
                text(stage_summary).size(ts.toolbar + 2.0).color(p.ink_primary),
                horizontal_space(),
                btn_undo,
                btn_redo,
                btn_hint,
                btn_solve,
                btn_reset,
                btn_help,
                self.view_global_controls(false),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::toolbar_strip_style_mat(mat));

        // Centered responsive Tiling Canvas filling available workspace.
        let game_canvas: Canvas<&PuzzleApp, Message> =
            canvas(self as &PuzzleApp).width(Length::Fill).height(Length::Fill);

        let stage_area: Element<'_, Message> = if let Some(ref task) = self.solver_task {
            let toast = container(
                container(self.view_solver_indicator(lang, task))
                    .padding([8, 16])
                    .style(theme::wooden_card_style_mat(mat)),
            )
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 8.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .align_x(iced::alignment::Horizontal::Center);
            stack![game_canvas, toast].into()
        } else if let Some(ref msg) = self.tiling.status_message {
            let notice_box = if self.tiling.hint_level > 0 {
                container(text(msg.as_str()).size(ts.caption + 1.0).color(p.ink_primary))
                    .padding([6, 16])
                    .style(theme::stamp_badge_style_mat(mat))
            } else {
                container(text(msg.as_str()).size(ts.caption + 1.0).color(p.ink_primary))
                    .padding([6, 16])
                    .style(theme::alert_banner_style_mat(mat))
            };
            let toast = container(notice_box)
                .width(Length::Fill)
                .padding(iced::Padding {
                    top: 8.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .align_x(iced::alignment::Horizontal::Center);
            stack![game_canvas, toast].into()
        } else {
            game_canvas.into()
        };

        // Prominent bottom workbench bar with >= 48px on-screen Rotate & Flip buttons.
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
            "{}: {placed} ({placed_area}/{total_area})  \u{00B7}  {}: {remaining}",
            I18n::t(lang, I18nKey::PlacedCount),
            I18n::t(lang, I18nKey::Remaining),
        );

        let btn_rotate = button(
            row![
                themed_icon(UiIcon::Rotate, 20.0, p.ink_on_accent),
                text(format!("{} (R)", I18n::t(lang, I18nKey::Rotate)))
                    .size(ts.body)
                    .color(p.ink_on_accent),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(48.0))
        .padding([10, 22])
        .style(theme::primary_button_mat(mat))
        .on_press_maybe(if can_transform {
            Some(Message::RotateBlock)
        } else {
            None
        });

        let btn_flip = button(
            row![
                themed_icon(UiIcon::Flip, 20.0, p.ink_primary),
                text(format!("{} (F)", I18n::t(lang, I18nKey::Flip)))
                    .size(ts.body)
                    .color(p.ink_primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(48.0))
        .padding([10, 22])
        .style(theme::secondary_button_mat(mat))
        .on_press_maybe(if can_transform { Some(Message::FlipBlock) } else { None });

        let compact_cue = match lang {
            Language::Chinese => "点选落位 / 拖中右键·滚轮旋转 · H 快捷键",
            Language::English => "Click/Drag · Wheel/R-click: Rotate · H: Keys",
        };

        // Persistent In-Hand workbench preview beside Rotate/Flip (P1).
        let in_hand_block: Option<&Block> = self
            .tiling
            .dragging
            .as_ref()
            .map(|d| &d.block)
            .or_else(|| {
                self.tiling.selected_block.and_then(|sid| {
                    self.tiling
                        .tray_blocks
                        .iter()
                        .find(|(id, _)| *id == sid)
                        .map(|(_, b)| b)
                })
            })
            .or_else(|| self.tiling.tray_blocks.first().map(|(_, b)| b));

        let in_hand_pill: Element<'_, Message> = if let Some(blk) = in_hand_block {
            let max_r = blk.cells.iter().map(|c| c.0).max().unwrap_or(0).max(0) as usize;
            let max_c = blk.cells.iter().map(|c| c.1).max().unwrap_or(0).max(0) as usize;
            let cell_px = if (max_r + 1).max(max_c + 1) >= 4 { 7.0 } else { 9.0 };
            let blk_color = theme::morandi_block_color(blk.block_type);
            let blk_border = theme::darken(blk_color, 0.28);
            let mut grid_col = column![].spacing(1.5).align_x(Alignment::Center);
            for r in 0..=max_r {
                let mut r_row = row![].spacing(1.5).align_y(Alignment::Center);
                for c in 0..=max_c {
                    if blk.cells.contains(&(r as i8, c as i8)) {
                        r_row = r_row.push(
                            container(Space::new(Length::Fixed(cell_px), Length::Fixed(cell_px))).style(
                                move |_t: &iced::Theme| container::Style {
                                    background: Some(Background::Color(blk_color)),
                                    border: Border {
                                        color: blk_border,
                                        width: 0.8,
                                        radius: 2.0.into(),
                                    },
                                    ..Default::default()
                                },
                            ),
                        );
                    } else {
                        r_row = r_row.push(Space::new(Length::Fixed(cell_px), Length::Fixed(cell_px)));
                    }
                }
                grid_col = grid_col.push(r_row);
            }
            let in_hand_label = match lang {
                Language::Chinese => "手中",
                Language::English => "In hand",
            };
            container(
                row![
                    text(in_hand_label).size(ts.caption).color(p.ink_secondary),
                    container(grid_col)
                        .width(Length::Fixed(40.0))
                        .height(Length::Fixed(34.0))
                        .align_x(iced::alignment::Horizontal::Center)
                        .align_y(iced::alignment::Vertical::Center),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(48.0))
            .padding([4, 12])
            .align_y(iced::alignment::Vertical::Center)
            .style(move |_t: &iced::Theme| container::Style {
                background: Some(Background::Color(p.cell_slot)),
                border: Border {
                    color: p.board_frame_edge,
                    width: 1.2,
                    radius: 10.0.into(),
                },
                ..Default::default()
            })
            .into()
        } else {
            Space::with_width(Length::Fixed(0.0)).into()
        };

        let bottom_bar = container(
            row![
                text(stats_str).size(ts.caption).color(p.ink_secondary),
                horizontal_space(),
                in_hand_pill,
                btn_rotate,
                btn_flip,
                horizontal_space(),
                text(compact_cue).size(ts.caption).color(p.ink_secondary),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([8, 14])
        .style(theme::toolbar_strip_style_mat(mat));

        let content = column![top_bar, stage_area, bottom_bar]
            .spacing(8)
            .padding(12)
            .width(Length::Fill)
            .height(Length::Fill);

        let base_page = container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat));

        if self.meta.show_help {
            let close_label = match lang {
                Language::Chinese => "知道了",
                Language::English => "Got it",
            };
            let help_modal = container(
                container(
                    column![
                        text(I18n::t(lang, I18nKey::HelpTitle)).size(ts.h2).color(p.accent_gold),
                        text(I18n::t(lang, I18nKey::HelpContent))
                            .size(ts.body)
                            .color(p.ink_primary),
                        button(text(close_label).size(ts.body))
                            .height(Length::Fixed(48.0))
                            .padding([10, 26])
                            .style(theme::primary_button_mat(mat))
                            .on_press(Message::ToggleHelp),
                    ]
                    .spacing(14)
                    .align_x(Alignment::Center),
                )
                .padding(24)
                .style(theme::wooden_modal_style_mat(mat)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::scrim_overlay_style_mat(mat));

            stack![base_page, help_modal].into()
        } else if self.meta.show_break_reminder {
            let reminder_panel = container(
                container(
                    column![
                        text(I18n::t(lang, I18nKey::BreakReminder))
                            .size(ts.body)
                            .color(p.ink_primary),
                        button(text(I18n::t(lang, I18nKey::BreakContinue)).size(ts.body))
                            .height(Length::Fixed(48.0))
                            .padding([10, 24])
                            .style(theme::primary_button_mat(mat))
                            .on_press(Message::DismissBreakReminder),
                    ]
                    .spacing(16)
                    .align_x(Alignment::Center),
                )
                .padding(26)
                .style(theme::wooden_modal_style_mat(mat)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::scrim_overlay_style_mat(mat));

            stack![base_page, reminder_panel].into()
        } else if self.tiling.show_deadlock_nudge {
            let nudge_text = format_deadlock_nudge_label(lang, self.meta.tier);
            let nudge_panel = container(
                container(
                    column![
                        text(nudge_text).size(ts.body).color(p.ink_primary),
                        row![
                            button(text(I18n::t(lang, I18nKey::Hint)).size(ts.body))
                                .height(Length::Fixed(48.0))
                                .padding([10, 20])
                                .style(theme::primary_button_mat(mat))
                                .on_press(Message::RequestHint),
                            button(text(I18n::t(lang, I18nKey::NudgeDismiss)).size(ts.body))
                                .height(Length::Fixed(48.0))
                                .padding([10, 20])
                                .style(theme::secondary_button_mat(mat))
                                .on_press(Message::DismissDeadlockNudge),
                        ]
                        .spacing(12),
                    ]
                    .spacing(14)
                    .align_x(Alignment::Center),
                )
                .padding(22)
                .style(theme::wooden_modal_style_mat(mat)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::scrim_overlay_style_mat(mat));

            stack![base_page, nudge_panel].into()
        } else {
            base_page.into()
        }
    }

    pub(super) fn view_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let game_canvas: Canvas<&PuzzleApp, Message> =
            canvas(self as &PuzzleApp).width(Length::Fill).height(Length::Fill);

        let heading = if let Some(ref pattern) = self.tiling.creative_pattern {
            format!("{} ({})", I18n::t(lang, I18nKey::CreativeComplete), pattern.name(lang))
        } else if let Some(ref bp) = self.tiling.custom_blueprint {
            format!("{} ({})", I18n::t(lang, I18nKey::CreativeComplete), bp.name)
        } else if matches!(self.tiling.mode, GameMode::Daily(_)) {
            I18n::t(lang, I18nKey::DailyComplete).to_string()
        } else {
            I18n::t(lang, I18nKey::Congrats).to_string()
        };
        let time_str = self.tiling.format_elapsed();

        let mut modal_col = column![text(heading).size(ts.h1).color(p.accent_sage)]
            .spacing(14)
            .align_x(Alignment::Center);

        if self.tiling.creative_pattern.is_some() || self.tiling.custom_blueprint.is_some() {
            modal_col = modal_col.push(text(time_str).size(ts.body).color(p.ink_primary));
        } else {
            let stars = star_from_hint_max(self.tiling.max_hint_used);
            modal_col = modal_col.push(text(format_stars(stars)).size(36).color(p.accent_gold));
            modal_col = modal_col.push(text(time_str).size(ts.body).color(p.ink_secondary));
        }

        if let Some(ceremony) = self.view_victory_ceremony_badges() {
            modal_col = modal_col.push(ceremony);
        }

        let has_next_stage = next_tiling_stage_index(&self.tiling.mode).is_some();
        let replay_label = match lang {
            Language::Chinese => "再玩一次",
            Language::English => "Play Again",
        };
        let modes_label = match lang {
            Language::Chinese => "选择模式",
            Language::English => "Modes",
        };

        let mut primary_row = row![].spacing(12).align_y(Alignment::Center);
        if has_next_stage {
            primary_row = primary_row.push(
                button(text(I18n::t(lang, I18nKey::NextStage)).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 26])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::NextLevel),
            );
            primary_row = primary_row.push(
                button(text(replay_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 22])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::Reset),
            );
        } else {
            primary_row = primary_row.push(
                button(text(replay_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 26])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::Reset),
            );
        }

        let secondary_row = row![
            button(text(modes_label).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::TilingBackToModes),
            button(text(I18n::t(lang, I18nKey::BackToHome)).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::ghost_button_mat(mat))
                .on_press(tiling_won_back_to_home_message()),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        modal_col = modal_col.push(primary_row).push(secondary_row);

        let modal = container(modal_col)
            .padding([26, 36])
            .style(theme::wooden_modal_style_mat(mat));

        let overlay = container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::scrim_overlay_style_mat(mat));

        let base = container(game_canvas)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat));

        stack![base, overlay].into()
    }

    fn view_solver_indicator(&self, lang: &Language, task: &SolverTaskState) -> Element<'_, Message> {
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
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
            text(label).size(13).color(p.accent_gold),
            button(text(cancel_label).size(12))
                .padding([5, 12])
                .style(theme::alert_button_mat(mat))
                .on_press(Message::CancelSolver),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    }
}

/// Default fallback blueprint name when the user leaves the name field empty.
pub(super) fn default_blueprint_name(lang: &Language) -> &'static str {
    match lang {
        Language::Chinese => "我的木刻蓝图",
        Language::English => "Custom Silhouette",
    }
}

/// Live selected-cell readout for the Blueprint Editor grid footer (zero tofu glyphs).
pub(super) fn format_blueprint_area_readout(lang: &Language, selected: usize, total: usize) -> String {
    match lang {
        Language::Chinese => format!("已选 {selected} / {total} 格"),
        Language::English => format!("Selected {selected} / {total} cells"),
    }
}

/// Localized verification status pill text for the Blueprint Editor (zero tofu glyphs).
pub(super) fn format_blueprint_verify_status(lang: &Language, status: &BlueprintVerifyStatus) -> String {
    match (lang, status) {
        (Language::Chinese, BlueprintVerifyStatus::Unchecked) => "尚未校验".to_string(),
        (Language::English, BlueprintVerifyStatus::Unchecked) => "Not verified yet".to_string(),
        (Language::Chinese, BlueprintVerifyStatus::TooSmall) => "请至少绘制 3 格".to_string(),
        (Language::English, BlueprintVerifyStatus::TooSmall) => "Select at least 3 cells".to_string(),
        (Language::Chinese, BlueprintVerifyStatus::Solvable { piece_count }) => {
            format!("可精确拼满 (需 {piece_count} 块)")
        }
        (Language::English, BlueprintVerifyStatus::Solvable { piece_count }) => {
            format!("Exact cover ({piece_count} pieces)")
        }
        (Language::Chinese, BlueprintVerifyStatus::CoverableByFreePlay) => "支持创意模式拼摆".to_string(),
        (Language::English, BlueprintVerifyStatus::CoverableByFreePlay) => "Playable in Creative Mode".to_string(),
        (Language::Chinese, BlueprintVerifyStatus::UnsolvableExact) => "精确无解 \u{00B7} 可作创意底图".to_string(),
        (Language::English, BlueprintVerifyStatus::UnsolvableExact) => {
            "No exact cover \u{00B7} Creative OK".to_string()
        }
    }
}

/// Return the next 0-based stage index (`1..STAGE_COUNT`) for a playable stage or legacy ladder mode.
pub(super) fn next_tiling_stage_index(mode: &GameMode) -> Option<usize> {
    match mode {
        GameMode::Stage(idx) if *idx + 1 < STAGE_COUNT => Some(*idx + 1),
        GameMode::Ladder(LadderLevel::Level1) => Some(1),
        GameMode::Ladder(LadderLevel::Level2) => Some(2),
        GameMode::Ladder(LadderLevel::Level3) => Some(3),
        GameMode::Ladder(LadderLevel::Level4) => Some(4),
        GameMode::Ladder(LadderLevel::Level5) => Some(5),
        _ => None,
    }
}

/// Concise board size + obstacle peg label for a stage card (zero tofu glyphs).
pub(super) fn format_stage_board_spec(lang: &Language, active_cols: usize, obstacle_count: usize) -> String {
    if obstacle_count == 0 {
        format!("6\u{00D7}{active_cols}")
    } else {
        match lang {
            Language::Chinese => format!("6\u{00D7}{active_cols} \u{00B7} {obstacle_count} 木栓"),
            Language::English => format!("6\u{00D7}{active_cols} \u{00B7} {obstacle_count} pegs"),
        }
    }
}

/// Message emitted by the `Back to Collection` button on the Tiling Victory modal.
pub(super) fn tiling_won_back_to_home_message() -> Message {
    Message::BackToHome
}

/// Localized Tiling toolbar button labels `(undo, redo, hint, reset)` with no tofu icons.
pub(super) fn tiling_toolbar_labels(lang: &Language) -> (&'static str, &'static str, &'static str, &'static str) {
    (
        I18n::t(lang, I18nKey::Undo),
        I18n::t(lang, I18nKey::Redo),
        I18n::t(lang, I18nKey::Hint),
        I18n::t(lang, I18nKey::Reset),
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
        TilingInput::ClickPlace(x, y) => Message::ClickPlace(x, y),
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

fn dead_end_key(tier: Tier) -> I18nKey {
    match tier {
        Tier::Sprout => I18nKey::DeadEndSprout,
        Tier::Artisan => I18nKey::DeadEndArtisan,
        Tier::Master => I18nKey::DeadEndMaster,
    }
}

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
    use crate::games::tiling::snap_to_grid;
    use crate::meta::ThemeMode;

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

    #[test]
    fn solve_done_with_stale_token_is_ignored() {
        let mut app = fresh_app();

        let _ = app.spawn_solver_task(SolverKind::Solve);
        let token_a = app.solver_task.as_ref().unwrap().token;

        app.cancel_active_solver();
        assert!(app.solver_task.is_none());

        let _ = app.spawn_solver_task(SolverKind::Solve);
        let token_b = app.solver_task.as_ref().unwrap().token;
        assert_ne!(token_a, token_b, "tokens must be unique across spawns");

        let _ = app.update(Message::SolveDone {
            token: token_a,
            result: SolveResult::Cancelled,
        });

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

    #[test]
    fn non_board_messages_flow_while_solver_active() {
        let mut app = fresh_app();
        let _ = app.spawn_solver_task(SolverKind::Solve);

        let _ = app.update(Message::ToggleSettings);
        assert!(app.show_settings, "ToggleSettings was blocked by the solver guard");
    }

    #[test]
    fn tiling_new_game_goes_home_and_back_to_modes_stays_in_tiling() {
        let mut app = fresh_app();
        app.on_home = false;
        app.tiling.phase = GamePhase::Playing;
        let _ = app.update(Message::TilingBackToModes);
        assert!(!app.on_home, "TilingBackToModes stays in Tiling Mode Selection");
        assert_eq!(app.tiling.phase, GamePhase::ModeSelection);

        app.tiling.phase = GamePhase::Won;
        let _ = app.update(Message::NewGame);
        assert!(app.on_home, "NewGame must return to collection home");
    }

    #[test]
    fn tiling_onscreen_rotate_and_flip_buttons_transform_tray_block() {
        let mut app = fresh_app();
        app.tiling.start_game(GameMode::Ladder(LadderLevel::Level1));
        // Find an asymmetric block (D: small L-shape) and select it.
        let (target_id, before_cells) = app
            .tiling
            .tray_blocks
            .iter()
            .find(|(_, b)| b.block_type == crate::games::tiling::block::BlockType::D)
            .map(|(id, b)| (*id, b.cells.clone()))
            .expect("Level1 includes L-shaped D blocks");
        app.tiling.selected_block = Some(target_id);

        let _ = app.update(Message::RotateBlock);
        let after_rot = app
            .tiling
            .tray_blocks
            .iter()
            .find(|(id, _)| *id == target_id)
            .unwrap()
            .1
            .cells
            .clone();
        assert_ne!(after_rot, before_cells, "on-screen Rotate must rotate selected block");

        let _ = app.update(Message::FlipBlock);
        let after_flip = app
            .tiling
            .tray_blocks
            .iter()
            .find(|(id, _)| *id == target_id)
            .unwrap()
            .1
            .cells
            .clone();
        assert_ne!(after_flip, after_rot, "on-screen Flip must flip selected block");
    }

    #[test]
    fn freeplay_does_not_award_completion() {
        let mut app = fresh_app();
        app.tiling.start_game(GameMode::FreePlay);
        assert!(!app.awards_completion(true), "FreePlay must not award completion");

        app.tiling.start_game(GameMode::FullBoard);
        assert!(app.awards_completion(true), "FullBoard should award on win");
        assert!(!app.awards_completion(false), "no win = no award");
    }

    // Craft Meta (v0.3): RequestHint escalates freely L1→L2→L3 with zero coin deduction.
    #[test]
    fn request_hint_escalates_freely_at_artisan() {
        let mut app = fresh_app();
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 5;

        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 1, "first click → L1");
        assert!(matches!(app.tiling.hint_highlight, Some(HintHighlight::Nudge { .. })));
        assert_eq!(app.meta.profile.coins, 5, "L1 is free");

        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 2, "second click → L2");
        assert!(matches!(
            app.tiling.hint_highlight,
            Some(HintHighlight::Direction { .. })
        ));
        assert_eq!(app.meta.profile.coins, 5, "L2 is free (zero coin gating)");

        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 3, "third click → L3");
        assert_eq!(app.meta.profile.coins, 5, "L3 is free (zero coin gating)");
        assert!(app.solver_task.is_some(), "L3 spawns the background solver");
    }

    // Craft Meta (v0.3): zero coins never blocks or downgrades Artisan hints;
    // Master tier cleanly disables L3 with HintDisabled.
    #[test]
    fn zero_coins_allows_free_hints_and_master_blocks_l3() {
        let mut app = fresh_app();
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 0;

        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 1);
        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 2);
        let _ = app.update(Message::RequestHint);
        assert_eq!(app.tiling.hint_level, 3, "Artisan L3 works even at 0 coins");
        assert!(app.solver_task.is_some());
        app.cancel_active_solver();

        // Master tier: L1 & L2 free, L3 disabled without spawning solver.
        let mut master = fresh_app();
        master.meta.tier = Tier::Master;
        let _ = master.update(Message::RequestHint);
        assert_eq!(master.tiling.hint_level, 1);
        let _ = master.update(Message::RequestHint);
        assert_eq!(master.tiling.hint_level, 2);
        let _ = master.update(Message::RequestHint);
        assert_eq!(master.tiling.hint_level, 2, "Master blocks L3");
        assert!(master.solver_task.is_none());
        assert_eq!(
            master.tiling.status_message.as_deref(),
            Some(I18n::t(&master.meta.language, I18nKey::HintDisabled))
        );
    }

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

    #[test]
    fn deadlock_nudge_suppressed_during_solution_animation() {
        use std::time::Duration;
        let mut app = fresh_app();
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

    #[test]
    fn tutorial_skip_writes_marker_only_to_configured_data_dir() {
        let mut mem_app = fresh_app();
        mem_app.tiling.phase = GamePhase::Tutorial(TutorialStep::Welcome);
        mem_app.on_home = false;
        let _ = mem_app.update(Message::TutorialSkip);
        assert!(mem_app.on_home);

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
    fn tiling_hints_persist_across_drag_into_star_scoring_and_ceremony() {
        use std::time::Duration;

        // 1. Passive deadlock nudge alone must NOT penalize 3★; ceremony records new stamp.
        let mut app = fresh_app();
        app.tiling.start_game(GameMode::Ladder(LadderLevel::Level1));
        app.tiling.last_input_time = Instant::now().checked_sub(Duration::from_secs(20));
        app.check_deadlock_nudge();
        assert!(app.tiling.show_deadlock_nudge);
        assert_eq!(app.tiling.max_hint_used, None);
        app.complete_tiling_level(false);
        assert_eq!(app.meta.profile.stars.get("ladder_Level1"), Some(&3));
        let delta = app.last_meta_delta.as_ref().expect("victory captures MetaDelta");
        assert!(delta.is_new_stamp);
        assert!(delta.best_stars_improved);
        assert_eq!(delta.new_stars, 3);
        // Smoke-render Victory Stamp Ceremony in both themes & languages.
        for theme_mode in [ThemeMode::Sunlit, ThemeMode::Walnut] {
            app.meta.theme = theme_mode;
            for lang in [Language::Chinese, Language::English] {
                app.meta.language = lang;
                drop(app.view());
            }
        }

        // 2. Active L1 hint + drag -> 2★.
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
        let _ = app.update(Message::RequestHint);
        let _ = app.update(Message::RequestHint);
        let _ = app.update(Message::RequestHint);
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
        let _ = app.update(Message::StartDrag(bid, BOARD_OFFSET_X + 10.0, BOARD_OFFSET_Y + 10.0));
        assert!(app.tiling.dragging.is_some());
        if let Some(ref mut drag) = app.tiling.dragging {
            drag.snap_pos = Some(BoardPos { row: 0, col: 0 });
        }
        let _ = app.update(Message::EndDrag);
        assert_eq!(app.tiling.board.placed_blocks.len(), 1);

        let _ = app.update(Message::PickUpBlock(bid, BOARD_OFFSET_X + 10.0, BOARD_OFFSET_Y + 10.0));
        assert!(app.tiling.dragging.is_some());
        assert_eq!(app.tiling.board.placed_blocks.len(), 0);
        let undo_len = app.tiling.undo_stack.len();

        let _ = app.update(Message::Undo);
        let _ = app.update(Message::Redo);
        assert_eq!(app.tiling.board.placed_blocks.len(), 0);
        assert_eq!(app.tiling.undo_stack.len(), undo_len);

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

        if let Some(ref mut d) = app.tiling.dragging {
            d.snap_pos = Some(BoardPos { row: 0, col: 0 });
        }
        let _ = app.update(Message::EndDrag);
        let _ = app.update(Message::PickUpBlock(bid, 42.0, 38.0));
        let drag = app.tiling.dragging.as_ref().expect("block picked up");
        assert_eq!(drag.cursor_pos, (42.0, 38.0));
    }

    #[test]
    fn tiling_creative_completion_enters_won_without_awarding_stamps() {
        let mut app = fresh_app();
        app.tiling.start_creative(CreativePattern::Flower);
        let targets = CreativePattern::Flower.target_cells();

        for &(r, c) in &targets[..targets.len() - 1] {
            app.tiling.board.grid[r][c] = Some(999);
        }
        let (last_r, last_c) = *targets.last().unwrap();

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
        assert!(
            app.meta.profile.cleared.is_empty(),
            "Creative Mode does not stamp cleared"
        );
        assert!(app.last_meta_delta.is_none());
    }

    #[test]
    fn tiling_new_game_does_not_save_won_board() {
        let dir = TempTestDir::new("new-game-won");
        let mut app = fresh_app_with_dir(Some(dir.path()));
        app.tiling.phase = GamePhase::Won;
        let _ = app.update(Message::NewGame);
        assert!(app.on_home);
        assert!(!app.has_save_file(), "NewGame from Won must not write save.json");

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
            let _ = app.update(Message::ShowLadderSelect);
            assert!(app.ladder_select, "ShowLadderSelect must activate ladder picker");
            assert!(!app.pattern_select, "pattern_select must remain inactive");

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

        let mut app = fresh_app();
        app.meta.profile.stars.insert("ladder_Level1".into(), 3);
        app.meta.profile.stars.insert("ladder_Level3".into(), 2);
        app.meta.best_times.insert("ladder_Level1".into(), 42.0);
        app.meta.best_times.insert("ladder_Level5".into(), 185.0);
        let _ = app.update(Message::ShowLadderSelect);
        drop(app.view());
    }

    #[test]
    fn request_hint_dismisses_deadlock_nudge_and_active_hint_suppresses_repop() {
        use std::time::Duration;

        // 1. Triggering Message::RequestHint while show_deadlock_nudge == true clears it immediately.
        let mut app = fresh_app();
        app.meta.tier = Tier::Sprout;
        app.tiling.start_game(GameMode::Ladder(LadderLevel::Level2));
        app.tiling.last_input_time = Instant::now().checked_sub(Duration::from_secs(20));
        app.check_deadlock_nudge();
        assert!(app.tiling.show_deadlock_nudge, "idle deadlock nudge should open");
        assert_eq!(app.tiling.hint_level, 1);

        let _ = app.update(Message::RequestHint);
        assert!(
            !app.tiling.show_deadlock_nudge,
            "RequestHint must dismiss the deadlock nudge modal immediately"
        );
        assert_eq!(app.tiling.hint_level, 2, "modal Hint CTA escalates L1 -> L2");
        assert!(matches!(
            app.tiling.hint_highlight,
            Some(HintHighlight::Direction { .. })
        ));

        // 2. While the L2 hint is displayed, further idle ticks must NOT re-open the modal on top of it.
        app.tiling.last_input_time = Instant::now().checked_sub(Duration::from_secs(30));
        app.check_deadlock_nudge();
        assert!(
            !app.tiling.show_deadlock_nudge,
            "active hint must suppress deadlock nudge re-appearance"
        );

        // 3. Direct handle_request_hint() call also clears show_deadlock_nudge even at hint cap.
        app.tiling.show_deadlock_nudge = true;
        app.tiling.hint_level = 3;
        let _ = app.handle_request_hint();
        assert!(
            !app.tiling.show_deadlock_nudge,
            "direct handle_request_hint must clear show_deadlock_nudge even when hint cap is reached"
        );
    }

    #[test]
    fn tiling_victory_back_to_home_emits_back_to_home_without_saving() {
        let dir = TempTestDir::new("tiling-won-home");
        let mut app = fresh_app_with_dir(Some(dir.path()));
        app.on_home = false;
        app.tiling.start_game(GameMode::Ladder(LadderLevel::Level1));
        app.complete_tiling_level(false);
        assert_eq!(app.tiling.phase, GamePhase::Won);
        assert!(app.last_meta_delta.is_some());

        let msg = tiling_won_back_to_home_message();
        assert!(
            matches!(msg, Message::BackToHome),
            "Tiling Victory Back to Collection button must emit Message::BackToHome"
        );
        let _ = app.update(msg);
        assert!(app.on_home, "BackToHome from Tiling Victory must return to Home");
        assert!(app.last_meta_delta.is_none());
        assert!(!app.has_save_file(), "BackToHome from Won must not write save.json");
    }

    #[test]
    fn v04_24_stage_picker_daily_seed_and_26_blueprint_filter_flow() {
        use crate::meta::DesktopMaterial;

        let mut app = fresh_app();
        app.active_game = GameKind::Tiling;
        app.on_home = false;
        app.tiling.phase = GamePhase::ModeSelection;

        // 1. 24-Stage chapter picker: switch chapters, select pegged stage, advance via NextLevel.
        let _ = app.update(Message::ShowLadderSelect);
        assert!(app.ladder_select);
        for chapter in StageChapter::all() {
            let _ = app.update(Message::SelectTilingStageChapter(chapter));
            assert_eq!(app.tiling_stage_chapter, chapter);
            assert_eq!(stages_in_chapter(chapter).len(), 6);
            drop(app.view());
        }

        // Select a pegged stage (stage index 12 in PeggedBoards) and verify obstacles + NextLevel.
        let _ = app.update(Message::SelectMode(GameMode::Stage(12)));
        assert!(!app.ladder_select);
        assert_eq!(app.tiling.phase, GamePhase::Playing);
        assert_eq!(app.tiling_stage_chapter, StageChapter::PeggedBoards);
        assert!(
            !app.tiling.board.blocked_cells().is_empty(),
            "PeggedBoards stage must populate obstacles on board"
        );
        assert_eq!(next_tiling_stage_index(&app.tiling.mode), Some(13));
        let _ = app.update(Message::NextLevel);
        assert_eq!(app.tiling.mode, GameMode::Stage(13));

        // Final stage (index 23) has no next stage.
        let _ = app.update(Message::SelectMode(GameMode::Stage(STAGE_COUNT - 1)));
        assert_eq!(next_tiling_stage_index(&app.tiling.mode), None);

        // 2. Daily Craft Seed start & completion awards daily stamp key.
        let _ = app.update(Message::StartDailyTiling);
        assert_eq!(app.tiling.phase, GamePhase::Playing);
        let daily_date = match app.tiling.mode {
            GameMode::Daily(d) => d,
            other => panic!("expected GameMode::Daily, got {other:?}"),
        };
        let expected_key = format!("tiling_daily_{}", daily_date.format("%Y-%m-%d"));
        assert!(app.awards_completion(true), "Daily puzzle must award stamps");
        app.complete_tiling_level(false);
        assert_eq!(app.tiling.phase, GamePhase::Won);
        assert!(app.meta.profile.has_stamp(&expected_key));
        assert!(app.last_meta_delta.as_ref().is_some_and(|d| d.is_new_stamp));
        drop(app.view());

        // 3. 26-Blueprint Creative Gallery category filters & all 4 materials smoke render.
        let _ = app.update(Message::TilingBackToModes);
        let _ = app.update(Message::ShowPatternSelect);
        assert!(app.pattern_select);
        assert_eq!(app.tiling_creative_category, None);
        assert_eq!(CreativePattern::all().len(), 26);

        let mut filtered_total = 0usize;
        for cat in CreativeCategory::all() {
            let _ = app.update(Message::SelectCreativeCategory(Some(cat)));
            assert_eq!(app.tiling_creative_category, Some(cat));
            filtered_total += CreativePattern::by_category(cat).len();
            drop(app.view());
        }
        assert_eq!(filtered_total, 26);
        let _ = app.update(Message::SelectCreativeCategory(None));

        for mat in DesktopMaterial::all() {
            app.meta.material = mat;
            app.meta.theme = mat.theme_mode();
            for lang in [Language::Chinese, Language::English] {
                app.meta.language = lang;
                drop(app.view());
            }
        }
    }

    #[test]
    fn blueprint_editor_toggle_verify_play_and_json_export_import_roundtrip() {
        use crate::meta::DesktopMaterial;

        let dir = TempTestDir::new("blueprint-editor-ui");
        let mut app = fresh_app_with_dir(Some(dir.path()));
        app.active_game = GameKind::Tiling;
        app.on_home = false;
        app.tiling.phase = GamePhase::ModeSelection;

        // Open Blueprint Editor -> starts clean.
        let _ = app.update(Message::OpenBlueprintEditor);
        assert!(app.blueprint_editor_open);
        assert_eq!(app.blueprint_editor.cell_count(), 0);
        assert!(app.saved_blueprints.is_empty());

        // Draw an exact solvable 2×3 rectangle (6 cells, easily covered by wooden pieces).
        for r in 0..2 {
            for c in 0..3 {
                let _ = app.update(Message::BlueprintToggleCell(r, c));
            }
        }
        assert_eq!(app.blueprint_editor.cell_count(), 6);
        let _ = app.update(Message::BlueprintNameChanged("木盒小框".into()));
        let _ = app.update(Message::BlueprintVerify);
        assert!(
            matches!(
                app.blueprint_editor.verify_status,
                BlueprintVerifyStatus::Solvable { .. }
            ),
            "2x3 rectangle must verify as Solvable, got {:?}",
            app.blueprint_editor.verify_status
        );

        // Export JSON to isolated <TempDir>/blueprints/ and verify saved_blueprints refreshes.
        let _ = app.update(Message::BlueprintExportJson);
        assert_eq!(app.saved_blueprints.len(), 1);
        let exported_path = app.saved_blueprints[0].0.clone();
        assert!(exported_path.exists());
        assert_eq!(app.saved_blueprints[0].1.name, "木盒小框");

        // Smoke-render Blueprint Editor across all 4 materials & 2 languages.
        for mat in DesktopMaterial::all() {
            app.meta.material = mat;
            app.meta.theme = mat.theme_mode();
            for lang in [Language::Chinese, Language::English] {
                app.meta.language = lang;
                drop(app.view());
            }
        }

        // Clear grid and import back from exported path.
        let _ = app.update(Message::BlueprintClear);
        assert_eq!(app.blueprint_editor.cell_count(), 0);
        let _ = app.update(Message::BlueprintImportPathChanged(
            exported_path.to_string_lossy().into_owned(),
        ));
        let _ = app.update(Message::BlueprintImportJson);
        assert_eq!(app.blueprint_editor.cell_count(), 6);
        assert_eq!(app.blueprint_editor.name, "木盒小框");

        // Launch Play Blueprint -> enters FreePlay with custom_blueprint active.
        let _ = app.update(Message::BlueprintPlay);
        assert!(!app.blueprint_editor_open);
        assert_eq!(app.tiling.phase, GamePhase::Playing);
        assert_eq!(app.tiling.mode, GameMode::FreePlay);
        assert_eq!(
            app.tiling.custom_blueprint.as_ref().map(|b| b.name.as_str()),
            Some("木盒小框")
        );
        drop(app.view());

        // Completing the custom blueprint enters Won without awarding stamps.
        let targets = app.tiling.active_target_cells().expect("custom blueprint targets");
        for &(r, c) in &targets[..targets.len() - 1] {
            app.tiling.board.grid[r][c] = Some(999);
        }
        let (last_r, last_c) = *targets.last().unwrap();
        let filler_id = app
            .tiling
            .tray_blocks
            .iter()
            .find(|(_, b)| b.block_type == crate::games::tiling::block::BlockType::Filler)
            .expect("1x1 Filler exists")
            .0;
        let _ = app.update(Message::StartDrag(filler_id, 100.0, 100.0));
        if let Some(ref mut drag) = app.tiling.dragging {
            drag.snap_pos = Some(BoardPos {
                row: last_r,
                col: last_c,
            });
        }
        let _ = app.update(Message::EndDrag);
        assert_eq!(app.tiling.phase, GamePhase::Won);
        assert!(app.meta.profile.cleared.is_empty());
        drop(app.view());
    }
}
