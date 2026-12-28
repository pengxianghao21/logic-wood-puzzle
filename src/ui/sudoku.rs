// Wood Sudoku views (3-size 18-level selector, centered canvas + tactile wooden numpad,
// free L1-L4 progressive hints, conflict banner, and Victory Stamp Ceremony).

use std::time::Instant;

use iced::widget::{button, canvas, column, container, horizontal_space, row, scrollable, stack, text, Canvas, Space};
use iced::{Alignment, Element, Length};

use crate::core::{
    hint_cost, resolve_hint, star_from_hint_max, CompletionReport, GameKind, HintLevel, HintProvider, HintResult,
    Language, ProgressionSink,
};
use crate::games::sudoku::{
    self, SudokuHintProvider, SudokuI18n, SudokuI18nKey, SudokuInput, SudokuLevel, SudokuPhase, SudokuSize, SudokuState,
};
use crate::games::tiling::{I18n, I18nKey};
use crate::sound::{self, SoundEffect};

use super::svg_assets::{themed_icon, UiIcon};
use super::{format_stars, theme, type_scale, Message, PuzzleApp};

impl PuzzleApp {
    pub(super) fn handle_sudoku_select_size_tab(&mut self, size: SudokuSize) {
        self.sudoku_size_tab = size;
    }

    pub(super) fn handle_sudoku_select_level(&mut self, key: String) {
        if let Some(state) = SudokuState::from_key(&key) {
            self.sudoku_size_tab = state.size();
            self.sudoku = state;
            self.sudoku.phase = SudokuPhase::Playing;
            self.sudoku_phase = SudokuPhase::Playing;
            self.sudoku_start_time = Some(Instant::now());
            self.last_meta_delta = None;
        }
    }

    pub(super) fn handle_sudoku_select_cell(&mut self, r: usize, c: usize) {
        if self.sudoku_phase != SudokuPhase::Playing {
            return;
        }
        self.sudoku.select_cell(Some((r, c)));
    }

    pub(super) fn handle_sudoku_input_digit(&mut self, digit: u8) {
        if self.sudoku_phase != SudokuPhase::Playing {
            return;
        }
        let was_note = self.sudoku.note_mode;
        let has_selection = self.sudoku.selected.is_some();
        let accepted = self.sudoku.input_digit(digit);
        if !accepted {
            if has_selection && self.meta.sound_enabled {
                sound::play(SoundEffect::Error);
            }
            return;
        }
        if self.sudoku.phase == SudokuPhase::Won {
            self.complete_sudoku_level();
        } else if !self.sudoku.conflicts().is_empty() {
            if self.meta.sound_enabled {
                sound::play(SoundEffect::Error);
            }
        } else if self.meta.sound_enabled {
            sound::play(if was_note {
                SoundEffect::Rotate
            } else {
                SoundEffect::Place
            });
        }
    }

    pub(super) fn handle_sudoku_clear_cell(&mut self) {
        if self.sudoku_phase != SudokuPhase::Playing {
            return;
        }
        if self.sudoku.clear_cell() && self.meta.sound_enabled {
            sound::play(SoundEffect::Rotate);
        }
    }

    pub(super) fn handle_sudoku_move_selection(&mut self, dr: i32, dc: i32) {
        if self.sudoku_phase != SudokuPhase::Playing {
            return;
        }
        self.sudoku.move_selection(dr, dc);
    }

    pub(super) fn handle_sudoku_toggle_note_mode(&mut self) {
        if self.sudoku_phase != SudokuPhase::Playing {
            return;
        }
        self.sudoku.toggle_note_mode();
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Rotate);
        }
    }

    pub(super) fn handle_sudoku_undo(&mut self) {
        if self.sudoku.undo() {
            self.sudoku_phase = self.sudoku.phase;
            if self.meta.sound_enabled {
                sound::play(SoundEffect::Rotate);
            }
        }
    }

    pub(super) fn handle_sudoku_redo(&mut self) {
        let was_won = self.sudoku.phase == SudokuPhase::Won;
        if self.sudoku.redo() {
            if !was_won && self.sudoku.phase == SudokuPhase::Won {
                self.complete_sudoku_level();
            } else {
                self.sudoku_phase = self.sudoku.phase;
                if self.meta.sound_enabled {
                    sound::play(SoundEffect::Rotate);
                }
            }
        }
    }

    pub(super) fn handle_sudoku_reset(&mut self) {
        self.sudoku.reset();
        self.sudoku.phase = SudokuPhase::Playing;
        self.sudoku_phase = SudokuPhase::Playing;
        self.sudoku_start_time = Some(Instant::now());
        self.last_meta_delta = None;
    }

    /// Execute a free progressive Wood Sudoku hint (L1 -> L2 -> L3).
    /// Zero coin deduction; `Tier::Master` disables L3 (no-spoiler challenge mode).
    pub(super) fn handle_sudoku_hint(&mut self) {
        if self.sudoku_phase != SudokuPhase::Playing || self.sudoku.hint_level >= 3 {
            return;
        }
        let lang = self.meta.language;
        let requested = match self.sudoku.hint_level + 1 {
            1 => HintLevel::L1,
            2 => HintLevel::L2,
            _ => HintLevel::L3,
        };
        let Some(resolved) = resolve_hint(requested, self.meta.tier, self.meta.profile.coins) else {
            self.sudoku.status_message = Some(I18n::t(&lang, I18nKey::HintDisabled).to_string());
            return;
        };

        let provider = SudokuHintProvider::new();
        match resolved {
            HintLevel::L1 => match provider.key_decision_points(&self.sudoku) {
                HintResult::Ok(cells) => {
                    let Some(&target) = cells.first() else {
                        self.sudoku.clear_active_hint();
                        self.sudoku.status_message = Some(SudokuI18n::t(&lang, SudokuI18nKey::HintDeadEnd).to_string());
                        return;
                    };
                    let charged = self.meta.charge_hint(resolved, self.meta.tier);
                    debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
                    self.sudoku.hint_count = self.sudoku.hint_count.saturating_add(1);
                    self.sudoku.record_hint_used(HintLevel::L1);
                    self.sudoku.selected = Some(target);
                    self.sudoku.hint_cell = Some(target);
                    self.sudoku.hint_candidates.clear();
                    self.sudoku.hint_exact = None;
                    self.sudoku.hint_level = 1;
                    self.sudoku.status_message = Some(SudokuI18n::t(&lang, SudokuI18nKey::HintL1).to_string());
                }
                HintResult::DeadEnd => {
                    self.sudoku.clear_active_hint();
                    self.sudoku.status_message = Some(SudokuI18n::t(&lang, SudokuI18nKey::HintDeadEnd).to_string());
                    if self.meta.sound_enabled {
                        sound::play(SoundEffect::Error);
                    }
                }
            },
            HintLevel::L2 => match provider.direction_hint(&self.sudoku) {
                HintResult::Ok(dir) => {
                    let charged = self.meta.charge_hint(resolved, self.meta.tier);
                    debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
                    let target = (dir.row, dir.col);
                    let cand_list: String = dir
                        .candidates
                        .iter()
                        .map(|d| d.to_string())
                        .collect::<Vec<_>>()
                        .join(", ");
                    self.sudoku.hint_count = self.sudoku.hint_count.saturating_add(1);
                    self.sudoku.record_hint_used(HintLevel::L2);
                    self.sudoku.selected = Some(target);
                    self.sudoku.hint_cell = Some(target);
                    self.sudoku.hint_candidates = dir.candidates;
                    self.sudoku.hint_exact = None;
                    self.sudoku.hint_level = 2;
                    self.sudoku.status_message = Some(format!(
                        "{}: {}",
                        SudokuI18n::t(&lang, SudokuI18nKey::HintL2),
                        cand_list
                    ));
                }
                HintResult::DeadEnd => {
                    self.sudoku.clear_active_hint();
                    self.sudoku.status_message = Some(SudokuI18n::t(&lang, SudokuI18nKey::HintDeadEnd).to_string());
                    if self.meta.sound_enabled {
                        sound::play(SoundEffect::Error);
                    }
                }
            },
            HintLevel::L3 => match provider.exact_hint(&self.sudoku) {
                HintResult::Ok(mv) => {
                    let charged = self.meta.charge_hint(resolved, self.meta.tier);
                    debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
                    let target = (mv.row, mv.col);
                    self.sudoku.hint_count = self.sudoku.hint_count.saturating_add(1);
                    self.sudoku.record_hint_used(HintLevel::L3);
                    self.sudoku.selected = Some(target);
                    self.sudoku.hint_cell = Some(target);
                    self.sudoku.hint_candidates = vec![mv.digit];
                    self.sudoku.hint_exact = Some((mv.row, mv.col, mv.digit));
                    self.sudoku.hint_level = 3;
                    self.sudoku.status_message =
                        Some(format!("{}: {}", SudokuI18n::t(&lang, SudokuI18nKey::HintL3), mv.digit));
                }
                HintResult::DeadEnd => {
                    self.sudoku.clear_active_hint();
                    self.sudoku.status_message = Some(SudokuI18n::t(&lang, SudokuI18nKey::HintDeadEnd).to_string());
                    if self.meta.sound_enabled {
                        sound::play(SoundEffect::Error);
                    }
                }
            },
            HintLevel::L4 => {}
        }
    }

    /// Execute one free L4 single-step solve along the verified solution path
    /// (disabled on `Tier::Master`).
    pub(super) fn handle_sudoku_auto_step(&mut self) {
        if self.sudoku_phase != SudokuPhase::Playing {
            return;
        }
        let lang = self.meta.language;
        if resolve_hint(HintLevel::L4, self.meta.tier, self.meta.profile.coins).is_none() {
            self.sudoku.status_message = Some(I18n::t(&lang, I18nKey::HintDisabled).to_string());
            return;
        }
        let provider = SudokuHintProvider::new();
        match provider.full_solution(&self.sudoku) {
            HintResult::Ok(moves) => {
                let Some(&mv) = moves.first() else {
                    return;
                };
                let charged = self.meta.charge_hint(HintLevel::L4, self.meta.tier);
                debug_assert_eq!(charged, Some(HintLevel::L4), "resolve_hint and charge_hint disagreed");
                self.sudoku.record_hint_used(HintLevel::L4);
                if self.sudoku.apply_hint_move(mv.row, mv.col, mv.digit) {
                    if self.sudoku.phase == SudokuPhase::Won {
                        self.complete_sudoku_level();
                    } else if self.meta.sound_enabled {
                        sound::play(SoundEffect::Place);
                    }
                }
            }
            HintResult::DeadEnd => {
                self.sudoku.clear_active_hint();
                self.sudoku.status_message = Some(SudokuI18n::t(&lang, SudokuI18nKey::HintDeadEnd).to_string());
                if self.meta.sound_enabled {
                    sound::play(SoundEffect::Error);
                }
            }
        }
    }

    pub(super) fn handle_sudoku_next_level(&mut self) {
        if let Some(next_key) = next_sudoku_level_key(self.sudoku.level_key()) {
            self.handle_sudoku_select_level(next_key);
        }
    }

    pub(super) fn handle_sudoku_back_to_levels(&mut self) {
        self.sudoku.phase = SudokuPhase::LevelSelection;
        self.sudoku_phase = SudokuPhase::LevelSelection;
        self.sudoku_start_time = None;
        self.last_meta_delta = None;
    }

    /// Update live Wood Sudoku elapsed clock from wall time while actively playing.
    pub(super) fn tick_sudoku(&mut self) {
        if !self.on_home
            && !self.on_collection
            && self.active_game == GameKind::Sudoku
            && self.sudoku_phase == SudokuPhase::Playing
        {
            if let Some(start) = self.sudoku_start_time {
                self.sudoku.elapsed_secs = start.elapsed().as_secs_f64();
            }
        }
    }

    fn complete_sudoku_level(&mut self) {
        let elapsed_secs = self
            .sudoku_start_time
            .map(|start| start.elapsed().as_secs_f64())
            .unwrap_or(self.sudoku.elapsed_secs);
        self.sudoku.elapsed_secs = elapsed_secs;
        self.sudoku.phase = SudokuPhase::Won;
        self.sudoku_phase = SudokuPhase::Won;
        let report = CompletionReport {
            level_key: self.sudoku.level_key().to_string(),
            elapsed_secs,
            hint_count: self.sudoku.hint_count,
            hint_max: self.sudoku.max_hint_used,
            tier: self.meta.tier,
        };
        let delta = self.meta.complete_level(report);
        self.last_meta_delta = Some(delta);
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Win);
        }
    }

    // === Wood Sudoku Views ===

    pub(super) fn view_sudoku_level_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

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
                text(SudokuI18n::t(lang, SudokuI18nKey::Title))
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
        .padding([10, 16])
        .style(theme::toolbar_strip_style_mat(mat));

        // 3 size chapter tabs: 4×4 / 6×6 / 9×9 with per-size stamp counts (X/6).
        let mut size_tabs = row![].spacing(10).align_y(Alignment::Center);
        for size in SudokuSize::all() {
            let group = sudoku::level::levels_for_size(size);
            let stamped = group.iter().filter(|l| self.meta.profile.has_stamp(&l.key)).count();
            let active = self.sudoku_size_tab == size;
            let label = format!("{} ({stamped}/{})", SudokuI18n::size_label(lang, size), group.len());
            let btn = if active {
                button(text(label).size(ts.caption + 2.0))
                    .padding([9, 18])
                    .style(theme::active_pill_button_mat(mat))
                    .on_press(Message::SudokuSelectSizeTab(size))
            } else {
                button(text(label).size(ts.caption + 2.0))
                    .padding([9, 18])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::SudokuSelectSizeTab(size))
            };
            size_tabs = size_tabs.push(btn);
        }

        // 3×2 grid of the 6 curated levels in the active size chapter.
        let levels = sudoku::level::levels_for_size(self.sudoku_size_tab);
        let mut grid = column![].spacing(14).align_x(Alignment::Center);
        for (chunk_idx, chunk) in levels.chunks(3).enumerate() {
            let mut r = row![].spacing(14).width(Length::Fill);
            for (offset, level) in chunk.iter().enumerate() {
                let num = chunk_idx * 3 + offset + 1;
                let stamped = self.meta.profile.has_stamp(&level.key);
                let stars = self.meta.profile.stars.get(&level.key).copied();
                let best_time = self.meta.best_time(&level.key);
                let clues_str = format_sudoku_clues(lang, level.clue_count());

                let mut top_row = row![text(format!("#{num}")).size(ts.caption + 1.0).color(p.ink_secondary)]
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
                    text(level.localized_name(lang).to_string())
                        .size(ts.body)
                        .color(p.ink_primary),
                    text(clues_str).size(ts.caption).color(p.ink_secondary),
                ]
                .spacing(6)
                .width(Length::Fill);

                if let Some(best_str) = format_sudoku_best_time(lang, best_time) {
                    card_col = card_col.push(text(best_str).size(ts.caption).color(p.accent_sage));
                }

                let card = button(card_col)
                    .width(Length::FillPortion(1))
                    .height(Length::Fixed(124.0))
                    .padding([12, 16])
                    .style(theme::card_button_mat(mat))
                    .on_press(Message::SudokuSelectLevel(level.key.clone()));
                r = r.push(card);
            }
            for _ in chunk.len()..3 {
                r = r.push(Space::new(Length::FillPortion(1), Length::Shrink));
            }
            grid = grid.push(r);
        }

        let grid_well = container(grid)
            .max_width(860.0)
            .width(Length::Fill)
            .padding(18)
            .style(theme::recessed_well_style_mat(mat));

        let center = column![size_tabs, grid_well]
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

    pub(super) fn view_sudoku_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let level_title = format_sudoku_toolbar_title(lang, &self.sudoku.level);
        let time_str = format_sudoku_time(self.sudoku.elapsed_secs);
        let can_hint = self.sudoku_phase == SudokuPhase::Playing && self.sudoku.hint_level < 3;
        let can_solve = self.sudoku_phase == SudokuPhase::Playing && hint_cost(HintLevel::L4, self.meta.tier).is_some();
        let can_undo = self.sudoku.can_undo();
        let can_redo = self.sudoku.can_redo();

        let btn_back = button(
            row![
                themed_icon(UiIcon::Back, 16.0, p.ink_primary),
                text(SudokuI18n::t(lang, SudokuI18nKey::BackToLevels))
                    .size(ts.toolbar)
                    .color(p.ink_primary),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .style(theme::secondary_button_mat(mat))
        .on_press(Message::SudokuBackToLevels);

        let btn_hint = button(
            row![
                themed_icon(UiIcon::Hint, 16.0, p.accent_gold),
                text(SudokuI18n::t(lang, SudokuI18nKey::Hint))
                    .size(ts.toolbar)
                    .color(p.ink_primary),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .style(theme::secondary_button_mat(mat))
        .on_press_maybe(if can_hint { Some(Message::SudokuHint) } else { None });

        let btn_solve = button(text(SudokuI18n::t(lang, SudokuI18nKey::SolveStep)).size(ts.toolbar))
            .padding([6, 9])
            .style(theme::ghost_button_mat(mat))
            .on_press_maybe(if can_solve { Some(Message::SudokuAutoStep) } else { None });

        let btn_undo = button(themed_icon(
            UiIcon::Undo,
            18.0,
            if can_undo { p.ink_primary } else { p.btn_disabled_ink },
        ))
        .padding([6, 8])
        .style(theme::ghost_button_mat(mat))
        .on_press_maybe(if can_undo { Some(Message::SudokuUndo) } else { None });

        let btn_redo = button(themed_icon(
            UiIcon::Redo,
            18.0,
            if can_redo { p.ink_primary } else { p.btn_disabled_ink },
        ))
        .padding([6, 8])
        .style(theme::ghost_button_mat(mat))
        .on_press_maybe(if can_redo { Some(Message::SudokuRedo) } else { None });

        let btn_reset = button(themed_icon(UiIcon::Reset, 18.0, p.accent_alert))
            .padding([6, 8])
            .style(theme::alert_button_mat(mat))
            .on_press(Message::SudokuReset);

        let header = container(
            row![
                btn_back,
                text(level_title).size(ts.toolbar + 2.0).color(p.ink_primary),
                text(format!("\u{00B7}  {time_str}"))
                    .size(ts.toolbar + 1.0)
                    .color(p.ink_secondary),
                horizontal_space(),
                btn_hint,
                btn_solve,
                btn_undo,
                btn_redo,
                btn_reset,
                self.view_global_controls(false),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([8, 10])
        .style(theme::toolbar_strip_style_mat(mat));

        let game_canvas: Canvas<&PuzzleApp, Message> =
            canvas(self as &PuzzleApp).width(Length::Fill).height(Length::Fill);

        // Tactile bottom Wooden Numpad Bar (>= 48px targets) with remaining counts,
        // completed-digit dimming, and L2 candidate highlighting (P6).
        let dim = self.sudoku.dim();
        let digit_width = if dim <= 6 { 56.0 } else { 50.0 };
        let mut numpad_row = row![].spacing(6).align_y(Alignment::Center);
        for d in 1..=(dim as u8) {
            let remaining = self.sudoku.digit_remaining_count(d);
            let is_complete = remaining == 0;
            let is_l2_candidate = self.sudoku.hint_level == 2 && self.sudoku.hint_candidates.contains(&d);
            let digit_color = if is_l2_candidate {
                p.ink_primary
            } else if is_complete {
                p.btn_disabled_ink
            } else {
                p.ink_primary
            };
            let count_text = if is_complete {
                "\u{00B7}".to_string()
            } else {
                remaining.to_string()
            };
            let count_color = if is_l2_candidate {
                p.accent_gold
            } else if is_complete {
                p.accent_sage
            } else {
                p.ink_secondary
            };

            let key_face = column![
                text(d.to_string()).size(ts.h2 - 2.0).color(digit_color),
                text(count_text).size(10).color(count_color),
            ]
            .spacing(0)
            .align_x(Alignment::Center);

            let digit_btn = if is_l2_candidate {
                button(
                    container(key_face)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center)
                        .align_y(iced::alignment::Vertical::Center),
                )
                .width(Length::Fixed(digit_width))
                .height(Length::Fixed(52.0))
                .padding([2, 2])
                .style(theme::active_pill_button_mat(mat))
                .on_press(Message::SudokuInputDigit(d))
            } else if is_complete {
                button(
                    container(key_face)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center)
                        .align_y(iced::alignment::Vertical::Center),
                )
                .width(Length::Fixed(digit_width))
                .height(Length::Fixed(52.0))
                .padding([2, 2])
                .style(theme::ghost_button_mat(mat))
                .on_press(Message::SudokuInputDigit(d))
            } else {
                button(
                    container(key_face)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center)
                        .align_y(iced::alignment::Vertical::Center),
                )
                .width(Length::Fixed(digit_width))
                .height(Length::Fixed(52.0))
                .padding([2, 2])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::SudokuInputDigit(d))
            };
            numpad_row = numpad_row.push(digit_btn);
        }

        let notes_label = if self.sudoku.note_mode {
            SudokuI18n::t(lang, SudokuI18nKey::NotesOn)
        } else {
            SudokuI18n::t(lang, SudokuI18nKey::Notes)
        };
        let btn_notes = if self.sudoku.note_mode {
            button(text(notes_label).size(ts.body - 1.0))
                .height(Length::Fixed(48.0))
                .padding([8, 16])
                .style(theme::active_pill_button_mat(mat))
                .on_press(Message::SudokuToggleNoteMode)
        } else {
            button(text(notes_label).size(ts.body - 1.0))
                .height(Length::Fixed(48.0))
                .padding([8, 16])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::SudokuToggleNoteMode)
        };

        let btn_erase = button(text(SudokuI18n::t(lang, SudokuI18nKey::Erase)).size(ts.body - 1.0))
            .height(Length::Fixed(48.0))
            .padding([8, 16])
            .style(theme::alert_button_mat(mat))
            .on_press(Message::SudokuClearCell);

        numpad_row = numpad_row
            .push(Space::new(Length::Fixed(8.0), Length::Shrink))
            .push(btn_notes)
            .push(btn_erase);

        let numpad_bar = container(
            container(numpad_row)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .padding([7, 12])
        .style(theme::toolbar_strip_style_mat(mat));

        let controls = container(
            text(SudokuI18n::t(lang, SudokuI18nKey::Controls))
                .size(12)
                .color(p.ink_secondary),
        )
        .width(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center);

        let mut content = column![header]
            .spacing(6)
            .padding([10, 12])
            .width(Length::Fill)
            .height(Length::Fill);

        // Live conflict or hint status banner cleanly above canvas (never overlapping board).
        if !self.sudoku.conflicts().is_empty() {
            let banner = container(
                container(
                    text(SudokuI18n::t(lang, SudokuI18nKey::ConflictWarn))
                        .size(ts.caption + 1.0)
                        .color(p.ink_primary),
                )
                .padding([5, 16])
                .style(theme::alert_banner_style_mat(mat)),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center);
            content = content.push(banner);
        } else if let Some(ref msg) = self.sudoku.status_message {
            let notice_box = if self.sudoku.hint_level > 0 {
                container(text(msg.as_str()).size(ts.caption + 1.0).color(p.ink_primary))
                    .padding([5, 16])
                    .style(theme::stamp_badge_style_mat(mat))
            } else {
                container(text(msg.as_str()).size(ts.caption + 1.0).color(p.ink_primary))
                    .padding([5, 16])
                    .style(theme::alert_banner_style_mat(mat))
            };
            let banner = container(notice_box)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center);
            content = content.push(banner);
        }

        content = content.push(game_canvas).push(numpad_bar).push(controls);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn view_sudoku_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let game_canvas: Canvas<&PuzzleApp, Message> =
            canvas(self as &PuzzleApp).width(Length::Fill).height(Length::Fill);

        let level_title = format_sudoku_toolbar_title(lang, &self.sudoku.level);
        let stars = star_from_hint_max(self.sudoku.max_hint_used);
        let stats_str = format!(
            "{}: {}  \u{00B7}  {}: {}",
            SudokuI18n::t(lang, SudokuI18nKey::Time),
            format_sudoku_time(self.sudoku.elapsed_secs),
            SudokuI18n::t(lang, SudokuI18nKey::Moves),
            self.sudoku.moves,
        );

        let mut modal_col = column![
            text(SudokuI18n::t(lang, SudokuI18nKey::Won))
                .size(ts.h1)
                .color(p.accent_sage),
            text(format!(
                "{level_title}  \u{00B7}  {}",
                SudokuI18n::t(lang, SudokuI18nKey::WonSub)
            ))
            .size(ts.caption + 1.0)
            .color(p.ink_secondary),
            text(format_stars(stars)).size(38).color(p.accent_gold),
            text(stats_str).size(ts.body).color(p.ink_primary),
        ]
        .spacing(12)
        .align_x(Alignment::Center);

        if let Some(ceremony) = self.view_victory_ceremony_badges() {
            modal_col = modal_col.push(ceremony);
        }

        let has_next = next_sudoku_level_key(self.sudoku.level_key()).is_some();
        let replay_label = match lang {
            Language::Chinese => "再玩一次",
            Language::English => "Play Again",
        };

        let mut primary_row = row![].spacing(12).align_y(Alignment::Center);
        if has_next {
            primary_row = primary_row.push(
                button(text(SudokuI18n::t(lang, SudokuI18nKey::NextLevel)).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 28])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::SudokuNextLevel),
            );
            primary_row = primary_row.push(
                button(text(replay_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 22])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::SudokuReset),
            );
        } else {
            primary_row = primary_row.push(
                button(text(replay_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 28])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::SudokuReset),
            );
        }

        let secondary_row = row![
            button(text(SudokuI18n::t(lang, SudokuI18nKey::SelectLevel)).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::SudokuBackToLevels),
            button(text(I18n::t(lang, I18nKey::BackToHome)).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::ghost_button_mat(mat))
                .on_press(Message::BackToHome),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        modal_col = modal_col.push(primary_row).push(secondary_row);

        let card = container(modal_col)
            .padding([26, 36])
            .style(theme::wooden_modal_style_mat(mat));

        let overlay = container(card)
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
}

/// Format compact toolbar level title such as `4×4 启蒙 #1` / `4×4 Starter #1`.
pub(super) fn format_sudoku_toolbar_title(lang: &Language, level: &SudokuLevel) -> String {
    let group = sudoku::level::levels_for_size(level.size);
    let idx = group.iter().position(|l| l.key == level.key).unwrap_or(0) + 1;
    format!("{} #{idx}", SudokuI18n::size_label(lang, level.size))
}

/// Format clue count badge (zero tofu glyphs).
pub(super) fn format_sudoku_clues(lang: &Language, clue_count: usize) -> String {
    match lang {
        Language::Chinese => format!("{clue_count} 已知格"),
        Language::English => format!("{clue_count} clues"),
    }
}

/// Format elapsed seconds as `MM:SS`.
pub(super) fn format_sudoku_time(elapsed_secs: f64) -> String {
    let secs = if elapsed_secs.is_finite() && elapsed_secs >= 0.0 {
        elapsed_secs as u64
    } else {
        0
    };
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// Format optional best completion time on a Wood Sudoku level card.
pub(super) fn format_sudoku_best_time(lang: &Language, best_time: Option<f64>) -> Option<String> {
    let t = best_time.filter(|v| v.is_finite() && *v >= 0.0)?;
    Some(format!(
        "{} {}",
        I18n::t(lang, I18nKey::BestTime),
        format_sudoku_time(t)
    ))
}

/// Return the next level key across all 18 curated Wood Sudoku puzzles, or `None` at #18.
pub(super) fn next_sudoku_level_key(current_key: &str) -> Option<String> {
    let lib = sudoku::level::library();
    let idx = lib.iter().position(|l| l.key == current_key)?;
    lib.get(idx + 1).map(|l| l.key.clone())
}

/// Translate game-local `SudokuInput` intents into UI `Message` variants.
pub(super) fn sudoku_input_to_ui(input: SudokuInput) -> Message {
    match input {
        SudokuInput::SelectCell(r, c) => Message::SudokuSelectCell(r, c),
        SudokuInput::InputDigit(d) => Message::SudokuInputDigit(d),
        SudokuInput::ClearCell => Message::SudokuClearCell,
        SudokuInput::MoveSelection(dr, dc) => Message::SudokuMoveSelection(dr, dc),
        SudokuInput::ToggleNoteMode => Message::SudokuToggleNoteMode,
        SudokuInput::Undo => Message::SudokuUndo,
        SudokuInput::Redo => Message::SudokuRedo,
        SudokuInput::Reset => Message::SudokuReset,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::fresh_app;
    use super::*;
    use crate::core::Tier;
    use crate::meta::DesktopMaterial;

    #[test]
    fn sudoku_level_select_digit_notes_conflict_and_undo_redo() {
        let mut app = fresh_app();
        let _ = app.update(Message::SelectGame(GameKind::Sudoku));
        assert_eq!(app.active_game, GameKind::Sudoku);
        assert_eq!(app.sudoku_phase, SudokuPhase::LevelSelection);

        // Switch size tabs and launch 4×4 #1.
        for size in SudokuSize::all() {
            let _ = app.update(Message::SudokuSelectSizeTab(size));
            assert_eq!(app.sudoku_size_tab, size);
            drop(app.view());
        }
        let _ = app.update(Message::SudokuSelectLevel("sudoku_4x4_1".into()));
        assert_eq!(app.sudoku_phase, SudokuPhase::Playing);
        assert_eq!(app.sudoku.level_key(), "sudoku_4x4_1");

        // Find an empty cell and a conflicting digit already in its row.
        let dim = app.sudoku.dim();
        let (er, ec, dup_digit) = (0..dim)
            .flat_map(|r| (0..dim).map(move |c| (r, c)))
            .find_map(|(r, c)| {
                if app.sudoku.value_at(r, c) != 0 {
                    return None;
                }
                let row_digit = (0..dim).map(|cc| app.sudoku.value_at(r, cc)).find(|&v| v != 0)?;
                Some((r, c, row_digit))
            })
            .expect("empty cell with row neighbor");

        // Toggle note mode, place note, toggle off, place duplicate digit -> conflict!
        let _ = app.update(Message::SudokuSelectCell(er, ec));
        let _ = app.update(Message::SudokuToggleNoteMode);
        assert!(app.sudoku.note_mode);
        let _ = app.update(Message::SudokuInputDigit(dup_digit));
        assert_ne!(app.sudoku.notes_at(er, ec) & (1u16 << dup_digit), 0);

        let _ = app.update(Message::SudokuToggleNoteMode);
        assert!(!app.sudoku.note_mode);
        let _ = app.update(Message::SudokuInputDigit(dup_digit));
        assert_eq!(app.sudoku.value_at(er, ec), dup_digit);
        assert!(!app.sudoku.conflicts().is_empty(), "duplicate must report conflict");

        // Smoke-render playing screen with conflict banner visible.
        drop(app.view());

        // Undo clears conflict; Redo restores it; ClearCell erases it.
        let _ = app.update(Message::SudokuUndo);
        assert_eq!(app.sudoku.value_at(er, ec), 0);
        assert!(app.sudoku.conflicts().is_empty());
        let _ = app.update(Message::SudokuRedo);
        assert_eq!(app.sudoku.value_at(er, ec), dup_digit);
        let _ = app.update(Message::SudokuClearCell);
        assert_eq!(app.sudoku.value_at(er, ec), 0);
    }

    #[test]
    fn sudoku_free_hints_and_master_disables_l3_l4_without_coin_deduction() {
        let mut app = fresh_app();
        let _ = app.update(Message::SelectGame(GameKind::Sudoku));
        let _ = app.update(Message::SudokuSelectLevel("sudoku_4x4_1".into()));
        let coins_before = app.meta.profile.coins;

        // Artisan: L1 -> L2 -> L3 -> L4 all free, zero coin deduction.
        app.meta.tier = Tier::Artisan;
        let _ = app.update(Message::SudokuHint);
        assert_eq!(app.sudoku.hint_level, 1);
        assert!(app.sudoku.hint_cell.is_some());
        let _ = app.update(Message::SudokuHint);
        assert_eq!(app.sudoku.hint_level, 2);
        assert!(!app.sudoku.hint_candidates.is_empty());
        let _ = app.update(Message::SudokuHint);
        assert_eq!(app.sudoku.hint_level, 3);
        assert!(app.sudoku.hint_exact.is_some());
        let filled_before = app.sudoku.filled_count();
        let _ = app.update(Message::SudokuAutoStep);
        assert_eq!(app.sudoku.filled_count(), filled_before + 1);
        assert_eq!(app.sudoku.max_hint_used, Some(HintLevel::L4));
        assert_eq!(app.meta.profile.coins, coins_before, "hints never deduct coins");

        // Master: L1 and L2 work; L3 and L4 are disabled.
        let _ = app.update(Message::SudokuReset);
        app.meta.tier = Tier::Master;
        let _ = app.update(Message::SudokuHint);
        assert_eq!(app.sudoku.hint_level, 1);
        let _ = app.update(Message::SudokuHint);
        assert_eq!(app.sudoku.hint_level, 2);
        let _ = app.update(Message::SudokuHint);
        assert_eq!(app.sudoku.hint_level, 2, "Master must refuse L3");
        assert!(app.sudoku.hint_exact.is_none());
        let filled_master = app.sudoku.filled_count();
        let _ = app.update(Message::SudokuAutoStep);
        assert_eq!(app.sudoku.filled_count(), filled_master, "Master must refuse L4");
        assert_eq!(app.meta.profile.coins, coins_before);
    }

    #[test]
    fn sudoku_victory_captures_meta_delta_and_advances_across_all_18_levels() {
        let mut app = fresh_app();
        let _ = app.update(Message::SelectGame(GameKind::Sudoku));
        let _ = app.update(Message::SudokuSelectLevel("sudoku_4x4_6".into()));

        // Solve 4×4 #6 cleanly without hints -> 3★ + MetaDelta.
        let dim = app.sudoku.dim();
        let sol = app.sudoku.level.solution.clone();
        for r in 0..dim {
            for c in 0..dim {
                if !app.sudoku.is_fixed(r, c) {
                    let _ = app.update(Message::SudokuSelectCell(r, c));
                    let _ = app.update(Message::SudokuInputDigit(sol[r * dim + c]));
                }
            }
        }
        assert_eq!(app.sudoku_phase, SudokuPhase::Won);
        assert_eq!(app.sudoku.phase, SudokuPhase::Won);
        let delta = app.last_meta_delta.as_ref().expect("victory captures MetaDelta");
        assert!(delta.is_new_stamp);
        assert!(delta.best_stars_improved);
        assert_eq!(delta.new_stars, 3);
        assert!(app.meta.profile.has_stamp("sudoku_4x4_6"));

        // Smoke-render Victory Stamp Ceremony across all 4 materials & 2 languages.
        for mat in DesktopMaterial::all() {
            app.meta.material = mat;
            app.meta.theme = mat.theme_mode();
            for lang in [Language::Chinese, Language::English] {
                app.meta.language = lang;
                drop(app.view());
            }
        }

        // NextLevel advances across size boundary 4x4_6 -> 6x6_1!
        let _ = app.update(Message::SudokuNextLevel);
        assert_eq!(app.sudoku.level_key(), "sudoku_6x6_1");
        assert_eq!(app.sudoku_size_tab, SudokuSize::Mid6x6);
        assert_eq!(app.sudoku_phase, SudokuPhase::Playing);
        assert!(app.last_meta_delta.is_none());

        // Final level (sudoku_9x9_6) stops cleanly.
        let _ = app.update(Message::SudokuSelectLevel("sudoku_9x9_6".into()));
        assert_eq!(next_sudoku_level_key("sudoku_9x9_6"), None);
        let _ = app.update(Message::SudokuNextLevel);
        assert_eq!(app.sudoku.level_key(), "sudoku_9x9_6");
    }

    #[test]
    fn sudoku_input_maps_all_variants_to_ui_messages() {
        assert!(matches!(
            sudoku_input_to_ui(SudokuInput::SelectCell(1, 2)),
            Message::SudokuSelectCell(1, 2)
        ));
        assert!(matches!(
            sudoku_input_to_ui(SudokuInput::InputDigit(7)),
            Message::SudokuInputDigit(7)
        ));
        assert!(matches!(
            sudoku_input_to_ui(SudokuInput::ClearCell),
            Message::SudokuClearCell
        ));
        assert!(matches!(
            sudoku_input_to_ui(SudokuInput::MoveSelection(-1, 0)),
            Message::SudokuMoveSelection(-1, 0)
        ));
        assert!(matches!(
            sudoku_input_to_ui(SudokuInput::ToggleNoteMode),
            Message::SudokuToggleNoteMode
        ));
        assert!(matches!(sudoku_input_to_ui(SudokuInput::Undo), Message::SudokuUndo));
        assert!(matches!(sudoku_input_to_ui(SudokuInput::Redo), Message::SudokuRedo));
        assert!(matches!(sudoku_input_to_ui(SudokuInput::Reset), Message::SudokuReset));
    }
}
