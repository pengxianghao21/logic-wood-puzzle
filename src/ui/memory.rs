// Memory Match views, update handlers, and canvas hit-testing.

use std::time::Instant;

use iced::widget::{button, canvas, column, container, row, text, Canvas};
use iced::{mouse, Element, Length, Rectangle};

use crate::core::{
    hint_cost, resolve_hint, star_from_hint_max, CompletionReport, GameKind, HintLevel, Language, ProgressionSink,
};
use crate::games::memory::{MemoryDifficulty, MemoryI18n, MemoryI18nKey, MemoryPhase};
use crate::games::tiling::{I18n, I18nKey};
use crate::sound::{self, SoundEffect};

use super::{
    btn_lang_button, dark_wood_page_style, dark_wood_panel_style, draw, format_stars, Message, PuzzleApp, ACCENT_GOLD,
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
    pub(super) fn handle_memory_auto_solve(&mut self) {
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

    /// Parse a canvas click into a Memory card-flip message using `draw::compute_memory_grid_layout`
    /// so click hit-testing stays aligned with responsive grid rendering at every window size.
    pub(super) fn memory_handle_event(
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

#[cfg(test)]
mod tests {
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
}
