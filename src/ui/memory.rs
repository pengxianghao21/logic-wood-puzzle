// Memory Match views, update handlers, and canvas hit-testing.

use std::time::Instant;

use iced::widget::{button, canvas, column, container, row, text, Canvas};
use iced::{mouse, Element, Length, Rectangle};

use crate::core::{
    hint_cost, resolve_hint, star_from_hint_max, CompletionReport, Game, GameKind, HintLevel, HintProvider, HintResult,
    Language, ProgressionSink,
};
use crate::games::memory::{
    MemoryCanvasState, MemoryDifficulty, MemoryHintProvider, MemoryI18n, MemoryI18nKey, MemoryInput, MemoryPhase,
    MemoryState,
};
use crate::games::tiling::{I18n, I18nKey};
use crate::sound::{self, SoundEffect};

use super::{
    btn_lang_button, dark_wood_page_style, dark_wood_panel_style, format_stars, Message, PuzzleApp, ACCENT_GOLD,
    MODAL_BORDER, TEXT_CREAM, TEXT_ERROR, TEXT_SUCCESS,
};

impl PuzzleApp {
    pub(super) fn handle_memory_select_difficulty(&mut self, d: MemoryDifficulty) {
        self.memory.start_game(d);
        self.memory_last_tick = Some(Instant::now());
        self.memory_status = None;
    }

    pub(super) fn handle_memory_flip_card(&mut self, idx: usize) {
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

    pub(super) fn handle_memory_reset(&mut self) {
        self.memory.reset();
        self.memory_last_tick = None;
        self.memory_status = None;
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

    /// Execute a progressive Memory Match hint (L1 → L2 → L3) gated by the shared
    /// meta hint economy (`resolve_hint` / `charge_hint`). Never charges coins when
    /// disabled, downgraded to an already-used tier, or when no valid target exists.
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
        // Pre-validate hint availability via `MemoryHintProvider` before charging coins.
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

    /// Execute Memory Match L4 auto-solve via `MemoryHintProvider`, gated by
    /// `meta.charge_hint(L4, tier)`.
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

    pub(super) fn view_memory_difficulty_select(&self) -> Element<'_, Message> {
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

    pub(super) fn view_memory_playing(&self) -> Element<'_, Message> {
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
        let (hint_label, solve_label, reset_label, back_label) = memory_toolbar_labels(lang);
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

    pub(super) fn view_memory_won(&self) -> Element<'_, Message> {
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
        let (play_again, back_label) = memory_won_button_labels(lang);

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

/// Localized Memory Match playing toolbar labels `(hint, solve, reset, back)` with no tofu icons.
pub(super) fn memory_toolbar_labels(lang: &Language) -> (&'static str, &'static str, &'static str, String) {
    (
        MemoryI18n::t(lang, MemoryI18nKey::Hint),
        I18n::t(lang, I18nKey::Solution),
        MemoryI18n::t(lang, MemoryI18nKey::Reset),
        format!("\u{2190} {}", MemoryI18n::t(lang, MemoryI18nKey::Back)),
    )
}

/// Localized Memory Match victory-card button labels `(play_again, back)` with no tofu icons.
pub(super) fn memory_won_button_labels(lang: &Language) -> (&'static str, String) {
    (
        MemoryI18n::t(lang, MemoryI18nKey::Reset),
        format!("\u{2190} {}", MemoryI18n::t(lang, MemoryI18nKey::Back)),
    )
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
    fn memory_input_layout_matches_draw_layout_across_sizes() {
        let sizes = [
            iced::Size::new(1000.0, 640.0),
            iced::Size::new(860.0, 512.0),
            iced::Size::new(500.0, 340.0),
            iced::Size::new(420.0, 360.0),
            iced::Size::new(200.0, 500.0),
            iced::Size::new(600.0, 160.0),
            iced::Size::new(70.0, 60.0),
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
    fn memory_l2_dead_end_does_not_charge_coins() {
        let mut app = fresh_app();
        app.active_game = GameKind::Memory;
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 5;
        app.memory.start_game_seeded(MemoryDifficulty::Easy, 19);
        app.memory.tick(app.memory.difficulty.preview_secs() + 0.01);

        // Consume L1 so next requested hint is L2 (cost 1 coin at Artisan).
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.memory.hint_tier, 1);
        assert_eq!(app.meta.profile.coins, 5);

        // Leave no FaceDown cards while still having an unmatched pair so L2 returns DeadEnd.
        for c in &mut app.memory.cards {
            c.state = crate::games::memory::CardState::FaceUp;
        }
        let _ = app.update(Message::MemoryHint);
        assert_eq!(app.meta.profile.coins, 5, "DeadEnd L2 must not charge coins");
        assert_eq!(app.memory.hint_count, 1, "DeadEnd L2 must not increment hint_count");
        assert_eq!(app.memory.hint_tier, 1);
    }
}
