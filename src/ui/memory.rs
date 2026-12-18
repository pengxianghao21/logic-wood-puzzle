// Memory Match views (centered wooden SVG totem grid), update handlers, free progressive hints,
// and Victory Stamp Ceremony.

use std::time::Instant;

use iced::widget::{button, canvas, column, container, horizontal_space, row, text};
use iced::{mouse, Alignment, Element, Length, Rectangle, Size};

use crate::core::{
    hint_cost, resolve_hint, star_from_hint_max, CompletionReport, Game, GameKind, HintLevel, HintProvider, HintResult,
    Language, ProgressionSink,
};
use crate::games::memory::{
    CardState, MemoryCanvasState, MemoryDifficulty, MemoryHintProvider, MemoryI18n, MemoryI18nKey, MemoryInput,
    MemoryPhase, MemoryState,
};
use crate::games::tiling::{I18n, I18nKey};
use crate::sound::{self, SoundEffect};

use super::svg_assets::{memory_totem_accent_color, memory_totem_svg, themed_icon, UiIcon};
use super::theme::MemoryCardVisual;
use super::{format_stars, theme, type_scale, Message, PuzzleApp};

impl PuzzleApp {
    pub(super) fn handle_memory_select_difficulty(&mut self, d: MemoryDifficulty) {
        self.memory.start_game(d);
        self.memory_last_tick = Some(Instant::now());
        self.memory_status = None;
        self.last_meta_delta = None;
    }

    pub(super) fn handle_memory_flip_card(&mut self, idx: usize) {
        self.memory_status = None;
        let flipped_two = self.memory.flipped_this_turn.len() == 1;
        let accepted = self.memory.flip_card(idx);
        if accepted {
            if flipped_two {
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
            } else if self.meta.sound_enabled {
                // First card flipped — crisp wooden tile tap.
                sound::play(SoundEffect::Rotate);
            }
        }
    }

    pub(super) fn handle_memory_reset(&mut self) {
        let diff = self.memory.difficulty;
        self.memory.start_game(diff);
        self.memory_last_tick = Some(Instant::now());
        self.memory_status = None;
        self.last_meta_delta = None;
    }

    pub(super) fn handle_memory_back_to_difficulty(&mut self) {
        self.memory.reset();
        self.memory_last_tick = None;
        self.memory_status = None;
        self.last_meta_delta = None;
        self.on_home = false;
    }

    /// Advance Memory Match preview countdown, timed hint visuals, and mismatch auto-resolve
    /// using real wall-clock delta (clamped to avoid large jumps after OS sleep).
    pub(super) fn tick_memory(&mut self) {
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

    /// Execute a free progressive Memory Match hint (L1 → L2 → L3).
    /// Zero coin deduction; `Tier::Master` disables L3 (no-spoiler mode).
    pub(super) fn handle_memory_hint(&mut self) {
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

        enum PendingMemoryHint {
            L1([usize; 2]),
            L2(usize),
            L3([usize; 2]),
        }

        let provider = MemoryHintProvider;
        let pending = match resolved {
            HintLevel::L1 => match provider.key_decision_points(&self.memory) {
                HintResult::Ok(cards) if cards.len() == 2 => PendingMemoryHint::L1([cards[0], cards[1]]),
                _ => return,
            },
            HintLevel::L2 => match provider.direction_hint(&self.memory) {
                HintResult::Ok(peek) => PendingMemoryHint::L2(peek.card_index),
                HintResult::DeadEnd => return,
            },
            HintLevel::L3 => match provider.exact_hint(&self.memory) {
                HintResult::Ok(exact) => PendingMemoryHint::L3(exact.pair),
                HintResult::DeadEnd => return,
            },
            HintLevel::L4 => return,
        };

        let charged = self.meta.charge_hint(resolved, self.meta.tier);
        debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
        self.memory_status = None;
        match pending {
            PendingMemoryHint::L1(pair) => {
                let applied = self.memory.hint_l1();
                debug_assert_eq!(applied, Some(pair));
            }
            PendingMemoryHint::L2(idx) => {
                let applied = self.memory.hint_l2(idx);
                debug_assert_eq!(applied, Some(idx));
            }
            PendingMemoryHint::L3(pair) => {
                let applied = self.memory.hint_l3();
                debug_assert_eq!(applied, Some(pair));
                if self.memory.is_won() {
                    self.complete_memory_level();
                }
            }
        }
    }

    /// Execute free Memory Match L4 auto-solve via `MemoryHintProvider`
    /// (disabled on `Tier::Master`).
    pub(super) fn handle_memory_auto_solve(&mut self) {
        let provider = MemoryHintProvider;
        let HintResult::Ok(solution) = provider.full_solution(&self.memory) else {
            return;
        };
        if solution.is_empty() {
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

    /// Record a Memory level completion via `MetaState::complete_level` and capture
    /// `MetaDelta` for the Victory Stamp Ceremony.
    fn complete_memory_level(&mut self) {
        self.memory_last_tick = None;
        let report = CompletionReport {
            level_key: self.memory.mode_key(),
            elapsed_secs: self.memory.elapsed_secs,
            hint_count: self.memory.hint_count as u32,
            hint_max: self.memory.max_hint_used(),
            tier: self.meta.tier,
        };
        let delta = self.meta.complete_level(report);
        self.last_meta_delta = Some(delta);
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Win);
        }
    }

    pub(super) fn view_memory_difficulty_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mode = self.meta.theme;
        let p = theme::palette(mode);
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
                .style(theme::secondary_button(mode))
                .on_press(Message::MemoryBackToGames),
                text(MemoryI18n::t(lang, MemoryI18nKey::Title))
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
        .style(theme::toolbar_strip_style(mode));

        let diffs = [
            MemoryDifficulty::Beginner,
            MemoryDifficulty::Easy,
            MemoryDifficulty::Medium,
            MemoryDifficulty::Hard,
        ];

        let make_card = |d: MemoryDifficulty| -> Element<'_, Message> {
            let label = MemoryI18n::t(
                lang,
                match d {
                    MemoryDifficulty::Beginner => MemoryI18nKey::Beginner,
                    MemoryDifficulty::Easy => MemoryI18nKey::Easy,
                    MemoryDifficulty::Medium => MemoryI18nKey::Medium,
                    MemoryDifficulty::Hard => MemoryI18nKey::Hard,
                },
            );
            let pairs_text = match lang {
                Language::Chinese => format!("{} 对木刻图腾", d.pairs()),
                Language::English => format!("{} carved totem pairs", d.pairs()),
            };
            let key = d.key();
            let stamped = self.meta.profile.has_stamp(key);
            let stars = self.meta.profile.stars.get(key).copied();

            let mut badge_row = row![].spacing(8).align_y(Alignment::Center);
            if stamped {
                badge_row = badge_row.push(themed_icon(UiIcon::Stamp, 16.0, p.accent_gold));
            }
            if let Some(s) = stars {
                badge_row = badge_row.push(text(format_stars(s)).size(ts.caption + 2.0).color(p.accent_gold));
            } else {
                badge_row = badge_row.push(text(pairs_text).size(ts.caption).color(p.ink_secondary));
            }

            button(
                column![text(label).size(ts.h2).color(p.ink_primary), badge_row,]
                    .spacing(8)
                    .align_x(Alignment::Center)
                    .width(Length::Fill),
            )
            .width(Length::FillPortion(1))
            .height(Length::Fixed(108.0))
            .padding([18, 20])
            .style(theme::card_button(mode))
            .on_press(Message::MemorySelectDifficulty(d))
            .into()
        };

        let grid = container(
            column![
                row![make_card(diffs[0]), make_card(diffs[1])].spacing(16),
                row![make_card(diffs[2]), make_card(diffs[3])].spacing(16),
            ]
            .spacing(16),
        )
        .max_width(680.0)
        .width(Length::Fill);

        let center = column![
            text(MemoryI18n::t(lang, MemoryI18nKey::SelectDifficulty))
                .size(ts.h1)
                .color(p.ink_primary),
            grid,
        ]
        .spacing(22)
        .align_x(Alignment::Center)
        .width(Length::Fill);

        let body = container(center)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center);

        let page = column![top_bar, body]
            .spacing(12)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style(mode))
            .into()
    }

    pub(super) fn view_memory_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mode = self.meta.theme;
        let p = theme::palette(mode);
        let ts = type_scale(self.meta.tier);

        let pairs = self.memory.difficulty.pairs();
        let timer_str = if self.memory.phase == MemoryPhase::Preview {
            match lang {
                Language::Chinese => "记忆预览...".to_string(),
                Language::English => "Preview...".to_string(),
            }
        } else {
            format!("{:.0}s", self.memory.elapsed_secs)
        };
        let stats = format!(
            "{}: {}/{}  \u{00B7}  {}: {}",
            MemoryI18n::t(lang, MemoryI18nKey::Pairs),
            self.memory.matched_pairs,
            pairs,
            MemoryI18n::t(lang, MemoryI18nKey::Time),
            timer_str,
        );
        let (hint_label, solve_label, reset_label, _back_label) = memory_toolbar_labels(lang);
        let can_hint =
            self.memory.phase == MemoryPhase::Playing && self.memory.hint_count < self.memory.difficulty.hint_limit();
        let can_auto_solve =
            self.memory.phase == MemoryPhase::Playing && hint_cost(HintLevel::L4, self.meta.tier).is_some();

        let btn_back = button(
            row![
                themed_icon(UiIcon::Back, 16.0, p.ink_primary),
                text(MemoryI18n::t(lang, MemoryI18nKey::Back))
                    .size(ts.toolbar)
                    .color(p.ink_primary),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([7, 12])
        .style(theme::secondary_button(mode))
        .on_press(Message::MemoryBackToDifficulty);

        let btn_hint = button(
            row![
                themed_icon(UiIcon::Hint, 16.0, p.accent_gold),
                text(hint_label).size(ts.toolbar).color(p.ink_primary),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([7, 12])
        .style(theme::secondary_button(mode))
        .on_press_maybe(if can_hint { Some(Message::MemoryHint) } else { None });

        let btn_solve = button(text(solve_label).size(ts.toolbar))
            .padding([7, 10])
            .style(theme::ghost_button(mode))
            .on_press_maybe(if can_auto_solve {
                Some(Message::MemoryAutoSolve)
            } else {
                None
            });

        let btn_reset = button(
            row![
                themed_icon(UiIcon::Reset, 16.0, p.accent_alert),
                text(reset_label).size(ts.toolbar).color(p.accent_alert),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([7, 10])
        .style(theme::alert_button(mode))
        .on_press(Message::MemoryReset);

        let header = container(
            row![
                btn_back,
                text(MemoryI18n::t(lang, MemoryI18nKey::Title))
                    .size(ts.h2 - 2.0)
                    .color(p.ink_primary),
                text(stats).size(ts.toolbar + 1.0).color(p.ink_secondary),
                horizontal_space(),
                btn_hint,
                btn_solve,
                btn_reset,
                self.view_global_controls(false),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .padding([8, 12])
        .style(theme::toolbar_strip_style(mode));

        let (card_size, gap, icon_size) =
            compute_memory_widget_sizes(self.memory.rows, self.memory.cols, self.window_size);
        let back_emblem_size = (card_size * 0.34).clamp(18.0, 42.0);
        let can_click_board = self.memory.phase == MemoryPhase::Playing && !self.memory.input_locked;

        let mut grid_col = column![].spacing(gap).align_x(Alignment::Center);
        for r in 0..self.memory.rows {
            let mut row_w = row![].spacing(gap).align_y(Alignment::Center);
            for c in 0..self.memory.cols {
                let idx = r * self.memory.cols + c;
                let Some(card) = self.memory.cards.get(idx) else {
                    continue;
                };
                let is_mismatch = self.memory.input_locked && self.memory.flipped_this_turn.contains(&idx);
                let is_peek = self.memory.peek_target == Some(idx);
                let is_hint_glow = self.memory.hint_flash.is_some_and(|[a, b]| idx == a || idx == b);

                let (visual, card_content, clickable): (MemoryCardVisual, Element<'_, Message>, bool) = match card.state
                {
                    CardState::Matched => (
                        MemoryCardVisual::Matched,
                        memory_totem_svg(
                            card.pattern_id,
                            icon_size * 0.85,
                            Some(theme::with_alpha(p.accent_sage, 0.72)),
                        ),
                        false,
                    ),
                    CardState::FaceUp if is_mismatch => (
                        MemoryCardVisual::Mismatch,
                        memory_totem_svg(card.pattern_id, icon_size, None),
                        false,
                    ),
                    CardState::FaceUp => (
                        MemoryCardVisual::FaceUp(memory_totem_accent_color(card.pattern_id)),
                        memory_totem_svg(card.pattern_id, icon_size, None),
                        false,
                    ),
                    CardState::FaceDown if is_peek => (
                        MemoryCardVisual::PeekGold,
                        memory_totem_svg(card.pattern_id, icon_size, None),
                        can_click_board,
                    ),
                    CardState::FaceDown if is_hint_glow => (
                        MemoryCardVisual::HintGlow,
                        themed_icon(UiIcon::Stamp, back_emblem_size, p.accent_gold),
                        can_click_board,
                    ),
                    CardState::FaceDown => {
                        let back_tint = match mode {
                            crate::meta::ThemeMode::Sunlit => theme::with_alpha(p.ink_secondary, 0.52),
                            crate::meta::ThemeMode::Walnut => theme::with_alpha(p.accent_gold, 0.48),
                        };
                        (
                            MemoryCardVisual::FaceDown,
                            themed_icon(UiIcon::Stamp, back_emblem_size, back_tint),
                            can_click_board,
                        )
                    }
                };

                let tile = button(
                    container(card_content)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center)
                        .align_y(iced::alignment::Vertical::Center),
                )
                .width(Length::Fixed(card_size))
                .height(Length::Fixed(card_size))
                .padding(4)
                .style(theme::memory_card_button(mode, visual))
                .on_press_maybe(if clickable {
                    Some(Message::MemoryFlipCard(idx))
                } else {
                    None
                });

                row_w = row_w.push(tile);
            }
            grid_col = grid_col.push(row_w);
        }

        let well = container(grid_col).padding(14).style(theme::recessed_well_style(mode));

        let centered_stage = container(well).center_x(Length::Fill).center_y(Length::Fill);

        let mut page_col = column![header]
            .spacing(8)
            .padding(12)
            .width(Length::Fill)
            .height(Length::Fill);

        if let Some(ref msg) = self.memory_status {
            let notice = container(
                container(text(msg.as_str()).size(ts.caption + 1.0).color(p.ink_primary))
                    .padding([5, 14])
                    .style(theme::alert_banner_style(mode)),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center);
            page_col = page_col.push(notice);
        }

        page_col = page_col.push(centered_stage);

        container(page_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style(mode))
            .into()
    }

    pub(super) fn view_memory_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mode = self.meta.theme;
        let p = theme::palette(mode);
        let ts = type_scale(self.meta.tier);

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
        let (play_again, back_label) = memory_won_button_labels(lang);
        let next_diff = next_memory_difficulty(self.memory.difficulty);
        let next_label = match lang {
            Language::Chinese => "下一难度",
            Language::English => "Next Difficulty",
        };

        let mut modal_col = column![
            text(MemoryI18n::t(lang, MemoryI18nKey::Congrats))
                .size(ts.h1)
                .color(p.accent_sage),
            text(star_str).size(38).color(p.accent_gold),
            text(time_str).size(ts.body).color(p.ink_secondary),
        ]
        .spacing(14)
        .align_x(Alignment::Center);

        if let Some(ceremony) = self.view_victory_ceremony_badges() {
            modal_col = modal_col.push(ceremony);
        }

        let mut primary_row = row![].spacing(12).align_y(Alignment::Center);
        if let Some(next_d) = next_diff {
            primary_row = primary_row.push(
                button(text(next_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 26])
                    .style(theme::primary_button(mode))
                    .on_press(Message::MemorySelectDifficulty(next_d)),
            );
            primary_row = primary_row.push(
                button(text(play_again).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 22])
                    .style(theme::secondary_button(mode))
                    .on_press(Message::MemoryReset),
            );
        } else {
            primary_row = primary_row.push(
                button(text(play_again).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 26])
                    .style(theme::primary_button(mode))
                    .on_press(Message::MemoryReset),
            );
        }

        let secondary_row = row![
            button(text(back_label).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::secondary_button(mode))
                .on_press(Message::MemoryBackToDifficulty),
            button(text(I18n::t(lang, I18nKey::BackToHome)).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::ghost_button(mode))
                .on_press(Message::MemoryBackToGames),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        modal_col = modal_col.push(primary_row).push(secondary_row);

        let card = container(modal_col)
            .padding([28, 38])
            .style(theme::wooden_modal_style(mode));

        let overlay = container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::scrim_overlay_style(mode));

        iced::widget::stack![self.view_memory_playing(), overlay].into()
    }

    /// Parse a canvas event into a Memory Match UI message by delegating to
    /// `<MemoryState as crate::core::Game>::handle_event`.
    pub(crate) fn memory_handle_event(
        &self,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let mut canvas_state = MemoryCanvasState::default();
        let (status, input) = <MemoryState as Game>::handle_event(&self.memory, &mut canvas_state, ev, bounds, cursor);
        (status, input.map(memory_input_to_ui))
    }
}

/// Compute `(card_size, gap, icon_size)` for the centered SVG Memory Match widget grid
/// so `4×3` / `4×4` / `6×4` fill ~75–85% of the stage and `6×5` Hard fits cleanly at `900×600` without clipping.
pub(super) fn compute_memory_widget_sizes(rows: usize, cols: usize, window: Size) -> (f32, f32, f32) {
    let safe_rows = rows.max(1);
    let safe_cols = cols.max(1);
    let avail_w = (window.width - 72.0).max(240.0);
    let avail_h = (window.height - 160.0).max(200.0);
    let gap = if safe_rows >= 5 { 9.0 } else { 12.0 };
    let max_w = (avail_w - gap * (safe_cols - 1) as f32) / safe_cols as f32;
    let max_h = (avail_h - gap * (safe_rows - 1) as f32) / safe_rows as f32;
    let card_size = max_w.min(max_h).clamp(48.0, 132.0);
    let icon_size = (card_size * 0.62).clamp(28.0, 82.0);
    (card_size, gap, icon_size)
}

fn next_memory_difficulty(d: MemoryDifficulty) -> Option<MemoryDifficulty> {
    match d {
        MemoryDifficulty::Beginner => Some(MemoryDifficulty::Easy),
        MemoryDifficulty::Easy => Some(MemoryDifficulty::Medium),
        MemoryDifficulty::Medium => Some(MemoryDifficulty::Hard),
        MemoryDifficulty::Hard => None,
    }
}

/// Localized Memory Match playing toolbar labels `(hint, solve, reset, back)` with no tofu icons.
pub(super) fn memory_toolbar_labels(lang: &Language) -> (&'static str, &'static str, &'static str, String) {
    (
        MemoryI18n::t(lang, MemoryI18nKey::Hint),
        I18n::t(lang, I18nKey::Solution),
        MemoryI18n::t(lang, MemoryI18nKey::Reset),
        format!("\u{2190} {}", MemoryI18n::t(lang, MemoryI18nKey::Back)),
    )
}

/// Localized Memory Match victory-card button labels `(play_again, select_difficulty)` with no tofu icons.
pub(super) fn memory_won_button_labels(lang: &Language) -> (&'static str, &'static str) {
    let play_again = match lang {
        Language::Chinese => "再玩一次",
        Language::English => "Play Again",
    };
    (play_again, MemoryI18n::t(lang, MemoryI18nKey::SelectDifficulty))
}

/// Map a game-local `MemoryInput` intent into a UI `Message`.
pub(super) fn memory_input_to_ui(input: MemoryInput) -> Message {
    match input {
        MemoryInput::FlipCard(idx) => Message::MemoryFlipCard(idx),
    }
}

#[cfg(test)]
mod tests {
    use super::super::draw;
    use super::super::tests::fresh_app;
    use super::*;
    use crate::core::Tier;
    use crate::games::tiling::GamePhase;
    use crate::meta::ThemeMode;

    #[test]
    fn memory_back_navigation_returns_to_difficulty_then_home() {
        let mut app = fresh_app();
        app.on_home = false;
        app.active_game = GameKind::Memory;
        app.memory.start_game_seeded(MemoryDifficulty::Beginner, 7);

        // From Playing -> DifficultySelection (stays in Memory).
        let _ = app.update(Message::MemoryBackToDifficulty);
        assert!(!app.on_home, "Back from Memory playing must go to difficulty select");
        assert_eq!(app.active_game, GameKind::Memory);
        assert_eq!(app.memory.phase, MemoryPhase::DifficultySelection);

        // From DifficultySelection -> Collection Home.
        let _ = app.update(Message::MemoryBackToGames);
        assert!(app.on_home, "MemoryBackToGames must go to collection home");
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
    fn memory_tick_drives_preview_mismatch_and_win() {
        use std::time::Duration;
        let mut app = fresh_app();
        app.tiling.phase = GamePhase::ModeSelection;
        let _ = app.update(Message::SelectGame(GameKind::Memory));
        app.memory.start_game_seeded(MemoryDifficulty::Beginner, 42);
        app.memory_last_tick = Some(Instant::now());
        assert_eq!(app.memory.phase, MemoryPhase::Preview);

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

        let total_pairs = app.memory.difficulty.pairs();
        for _ in 0..total_pairs {
            let (a, b) = (0..app.memory.cards.len())
                .find_map(|i| {
                    if app.memory.cards[i].state != CardState::FaceDown {
                        return None;
                    }
                    ((i + 1)..app.memory.cards.len())
                        .find(|&j| {
                            app.memory.cards[j].state == CardState::FaceDown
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
        let delta = app.last_meta_delta.as_ref().expect("victory captures MetaDelta");
        assert!(delta.is_new_stamp);
        assert!(delta.best_stars_improved);
        assert_eq!(delta.new_stars, 3);

        // Smoke-render Memory Won ceremony overlay across both themes & languages.
        for theme_mode in [ThemeMode::Sunlit, ThemeMode::Walnut] {
            app.meta.theme = theme_mode;
            for lang in [Language::Chinese, Language::English] {
                app.meta.language = lang;
                drop(app.view());
            }
        }

        // MemoryReset restarts the current difficulty cleanly.
        let _ = app.update(Message::MemoryReset);
        assert_eq!(app.memory.difficulty, MemoryDifficulty::Beginner);
        assert_eq!(app.memory.phase, MemoryPhase::Preview);
        assert!(app.last_meta_delta.is_none());
    }

    #[test]
    fn memory_handle_event_matches_responsive_grid_layout() {
        let mut app = fresh_app();
        app.active_game = GameKind::Memory;
        app.memory.start_game_seeded(MemoryDifficulty::Hard, 7);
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

        let gap_x = layout.offset_x + layout.card_size + layout.gap * 0.5;
        let (status, msg) = app.memory_handle_event(ev, bounds, mouse::Cursor::Available(iced::Point::new(gap_x, cy)));
        assert_eq!(status, canvas::event::Status::Ignored);
        assert!(msg.is_none());
    }

    // Craft Meta (v0.3): free progressive hints L1→L2→L3 (zero coin deduction even at 0 coins),
    // respects hint_limit cap and Master tier disabling L3/L4.
    #[test]
    fn memory_hints_and_auto_solve_are_free_and_respect_master_tier() {
        let mut app = fresh_app();
        app.active_game = GameKind::Memory;
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 0; // Even at 0 coins, Craft Meta hints are free!
        app.memory.start_game_seeded(MemoryDifficulty::Easy, 11);
        app.memory.tick(app.memory.difficulty.preview_secs() + 0.01);
        assert_eq!(app.memory.phase, MemoryPhase::Playing);

        // L1 free.
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_tier, 1);
        assert_eq!(app.memory.hint_count, 1);
        assert_eq!(app.meta.profile.coins, 0);

        // L2 free at Artisan.
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_tier, 2);
        assert_eq!(app.memory.hint_count, 2);
        assert_eq!(app.meta.profile.coins, 0);

        // L3 free at Artisan (auto-matches a pair).
        let matched_before = app.memory.matched_pairs;
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_tier, 3);
        assert_eq!(app.memory.hint_count, 3);
        assert_eq!(app.memory.matched_pairs, matched_before + 1);
        assert_eq!(app.meta.profile.coins, 0);

        // Hints #4 and #5 reach Easy's hint_limit (5) without coin cost.
        let _ = app.update(Message::MemoryHint);
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_count, 5);
        assert!(app.memory_status.is_none());

        // Hint #6 hits hint_limit cap -> blocked with clear status message.
        let matched_at_cap = app.memory.matched_pairs;
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_count, 5);
        assert_eq!(app.memory.matched_pairs, matched_at_cap);
        assert!(app.memory_status.is_some());

        // Master tier disables L3 and L4 auto-solve cleanly.
        app.meta.tier = Tier::Master;
        let _ = app.update(Message::MemoryAutoSolve);
        assert_eq!(
            app.memory.phase,
            MemoryPhase::Playing,
            "Master must block L4 auto-solve"
        );
        assert_eq!(
            app.memory_status.as_deref(),
            Some(I18n::t(&app.meta.language, I18nKey::HintDisabled))
        );

        // Artisan tier allows L4 auto-solve (free, 0★, stamps cleared + populates MetaDelta).
        app.meta.tier = Tier::Artisan;
        let _ = app.update(Message::MemoryAutoSolve);
        assert_eq!(app.memory.phase, MemoryPhase::Won);
        assert_eq!(star_from_hint_max(app.memory.max_hint_used()), 0);
        assert!(app.meta.profile.cleared.contains("memory_easy"));
        assert!(!app.meta.profile.stars.contains_key("memory_easy"));
        assert!(app.last_meta_delta.as_ref().is_some_and(|d| d.is_new_stamp));
    }

    #[test]
    fn memory_widget_grid_fits_all_difficulties_without_clipping_and_renders_svg_totems() {
        let mut app = fresh_app();
        app.active_game = GameKind::Memory;
        app.on_home = false;

        for window in [Size::new(900.0, 600.0), Size::new(1000.0, 640.0)] {
            app.window_size = window;
            for diff in [
                MemoryDifficulty::Beginner,
                MemoryDifficulty::Easy,
                MemoryDifficulty::Medium,
                MemoryDifficulty::Hard,
            ] {
                let (rows, cols) = diff.grid();
                let (card_size, gap, icon_size) = compute_memory_widget_sizes(rows, cols, window);
                let total_w = cols as f32 * card_size + (cols - 1) as f32 * gap + 28.0;
                let total_h = rows as f32 * card_size + (rows - 1) as f32 * gap + 28.0;
                assert!(
                    total_w <= window.width - 24.0,
                    "{diff:?} @ {window:?}: grid width {total_w} clips"
                );
                assert!(
                    total_h <= window.height - 110.0,
                    "{diff:?} @ {window:?}: grid height {total_h} clips"
                );
                assert!(card_size >= 48.0, "{diff:?}: card size {card_size} must stay >= 48px");
                assert!(icon_size >= 28.0 && icon_size < card_size);

                app.memory.start_game_seeded(diff, 13);
                for theme_mode in [ThemeMode::Sunlit, ThemeMode::Walnut] {
                    app.meta.theme = theme_mode;
                    drop(app.view());
                }
            }
        }
    }

    #[test]
    fn memory_input_layout_matches_draw_layout_across_sizes() {
        let sizes = [
            Size::new(1000.0, 640.0),
            Size::new(860.0, 512.0),
            Size::new(500.0, 340.0),
            Size::new(420.0, 360.0),
            Size::new(200.0, 500.0),
            Size::new(600.0, 160.0),
            Size::new(70.0, 60.0),
        ];
        let grids = [
            (0, 0),
            (0, 4),
            (4, 0),
            MemoryDifficulty::Beginner.grid(),
            MemoryDifficulty::Easy.grid(),
            MemoryDifficulty::Medium.grid(),
            MemoryDifficulty::Hard.grid(),
        ];

        for &(rows, cols) in &grids {
            for &size in &sizes {
                let ui_layout = draw::compute_memory_grid_layout(rows, cols, size);
                let game_layout = crate::games::memory::compute_memory_grid_layout(rows, cols, size);
                match (ui_layout, game_layout) {
                    (None, None) => {}
                    (Some(u), Some(g)) => {
                        assert_eq!(
                            u.card_size, g.card_size,
                            "card_size mismatch for {rows}x{cols} @ {size:?}"
                        );
                        assert_eq!(u.gap, g.gap, "gap mismatch for {rows}x{cols} @ {size:?}");
                        assert_eq!(u.offset_x, g.offset_x, "offset_x mismatch for {rows}x{cols} @ {size:?}");
                        assert_eq!(u.offset_y, g.offset_y, "offset_y mismatch for {rows}x{cols} @ {size:?}");
                    }
                    (u, g) => panic!("layout None/Some mismatch for {rows}x{cols} @ {size:?}: draw={u:?}, game={g:?}"),
                }
            }
        }
    }

    #[test]
    fn memory_input_maps_to_ui_message() {
        assert!(matches!(
            memory_input_to_ui(MemoryInput::FlipCard(9)),
            Message::MemoryFlipCard(9)
        ));
    }

    #[test]
    fn memory_l2_dead_end_does_not_increment_hints() {
        let mut app = fresh_app();
        app.active_game = GameKind::Memory;
        app.meta.tier = Tier::Artisan;
        app.memory.start_game_seeded(MemoryDifficulty::Easy, 19);
        app.memory.tick(app.memory.difficulty.preview_secs() + 0.01);

        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_tier, 1);

        for c in &mut app.memory.cards {
            c.state = CardState::FaceUp;
        }
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_count, 1, "DeadEnd L2 must not increment hint_count");
        assert_eq!(app.memory.hint_tier, 1);
    }

    #[test]
    fn memory_victory_button_labels_match_collection_conventions() {
        assert_eq!(memory_won_button_labels(&Language::Chinese), ("再玩一次", "选择难度"));
        assert_eq!(
            memory_won_button_labels(&Language::English),
            ("Play Again", "Select Difficulty")
        );
    }
}
