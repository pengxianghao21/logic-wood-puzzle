// Memory Match views (centered wooden SVG totem grid, Solo & 2-Player Local Co-Play),
// update handlers, free progressive hints, and Victory Stamp / Winner Ceremonies.

use std::time::Instant;

use iced::widget::{button, canvas, column, container, horizontal_space, row, text, Space};
use iced::{mouse, Alignment, Background, Border, Element, Length, Rectangle, Size};

use crate::core::{
    hint_cost, resolve_hint, star_from_hint_max, CompletionReport, Game, GameKind, HintLevel, HintProvider, HintResult,
    Language, ProgressionSink,
};
use crate::games::memory::{
    CardState, MemoryCanvasState, MemoryDifficulty, MemoryHintProvider, MemoryI18n, MemoryI18nKey, MemoryInput,
    MemoryPhase, MemoryPlayMode, MemoryState, PlayerTurn,
};
use crate::games::tiling::{I18n, I18nKey};
use crate::sound::{self, SoundEffect};

use super::svg_assets::{memory_totem_accent_color, memory_totem_svg, themed_icon, UiIcon};
use super::theme::MemoryCardVisual;
use super::{format_stars, theme, type_scale, Message, PuzzleApp};

impl PuzzleApp {
    pub(super) fn handle_memory_set_play_mode(&mut self, mode: MemoryPlayMode) {
        self.memory.play_mode = mode;
    }

    pub(super) fn handle_memory_select_difficulty(&mut self, d: MemoryDifficulty) {
        self.memory.start_game_with_mode(d, self.memory.play_mode);
        self.memory_last_tick = Some(Instant::now());
        self.memory_status = None;
        self.last_meta_delta = None;
    }

    pub(super) fn handle_memory_flip_card(&mut self, idx: usize) {
        self.memory_status = None;
        // When input_locked is true, clicking a 3rd face-down card immediately resolves
        // the old mismatch and flips card #1 of the next turn (P4).
        let was_second = !self.memory.input_locked && self.memory.flipped_this_turn.len() == 1;
        let accepted = self.memory.flip_card(idx);
        if accepted {
            if was_second {
                // Second card flipped — match or mismatch sound.
                if !self.memory.input_locked {
                    if self.meta.sound_enabled {
                        sound::play(SoundEffect::Match);
                    }
                    if self.memory.is_won() {
                        self.finish_memory_round();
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

    pub(super) fn handle_memory_skip_preview(&mut self) {
        if self.memory.skip_preview() && self.meta.sound_enabled {
            sound::play(SoundEffect::Rotate);
        }
    }

    pub(super) fn handle_memory_undo_reset(&mut self) {
        if self.memory.undo_reset() {
            self.memory_status = None;
            self.last_meta_delta = None;
            if self.meta.sound_enabled {
                sound::play(SoundEffect::Rotate);
            }
        }
    }

    pub(super) fn handle_memory_reset(&mut self) {
        self.memory.restart_current();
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
                    self.finish_memory_round();
                }
            }
        }
    }

    /// Execute free Memory Match L4 auto-solve via `MemoryHintProvider`
    /// (disabled in 2-Player Co-Play and on `Tier::Master`).
    pub(super) fn handle_memory_auto_solve(&mut self) {
        if self.memory.is_coplay() {
            return;
        }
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

    /// Finalize a won Memory Match round: Solo records Meta stamps/stars; Co-Play
    /// celebrates locally without mutating Solo Meta progression.
    fn finish_memory_round(&mut self) {
        if self.memory.is_coplay() {
            self.memory_last_tick = None;
            self.last_meta_delta = None;
            if self.meta.sound_enabled {
                sound::play(SoundEffect::Win);
            }
        } else {
            self.complete_memory_level();
        }
    }

    /// Record a Solo Memory level completion via `MetaState::complete_level` and capture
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
        .style(theme::toolbar_strip_style_mat(mat));

        // Wooden segmented Solo vs 2-Player Co-Play toggle bar (>= 48px targets).
        let is_coplay = self.memory.is_coplay();
        let solo_btn = if !is_coplay {
            button(
                text(format!("\u{2605} {}", MemoryI18n::t(lang, MemoryI18nKey::SoloMode)))
                    .size(ts.body)
                    .color(p.ink_primary),
            )
            .height(Length::Fixed(48.0))
            .padding([10, 24])
            .style(theme::active_pill_button_mat(mat))
            .on_press(Message::MemorySetPlayMode(MemoryPlayMode::Solo))
        } else {
            button(
                text(MemoryI18n::t(lang, MemoryI18nKey::SoloMode))
                    .size(ts.body)
                    .color(p.ink_primary),
            )
            .height(Length::Fixed(48.0))
            .padding([10, 24])
            .style(theme::secondary_button_mat(mat))
            .on_press(Message::MemorySetPlayMode(MemoryPlayMode::Solo))
        };

        let coplay_btn = if is_coplay {
            button(
                text(format!("\u{2605} {}", MemoryI18n::t(lang, MemoryI18nKey::CoPlayMode)))
                    .size(ts.body)
                    .color(p.ink_primary),
            )
            .height(Length::Fixed(48.0))
            .padding([10, 24])
            .style(theme::active_pill_button_mat(mat))
            .on_press(Message::MemorySetPlayMode(MemoryPlayMode::CoPlay))
        } else {
            button(
                text(MemoryI18n::t(lang, MemoryI18nKey::CoPlayMode))
                    .size(ts.body)
                    .color(p.ink_primary),
            )
            .height(Length::Fixed(48.0))
            .padding([10, 24])
            .style(theme::secondary_button_mat(mat))
            .on_press(Message::MemorySetPlayMode(MemoryPlayMode::CoPlay))
        };

        let mode_note = match (lang, is_coplay) {
            (Language::Chinese, false) => "单人计时专注翻牌 · 赢取工坊印章与星级",
            (Language::English, false) => "Timed solo focus · Earn Workshop Stamps & stars",
            (Language::Chinese, true) => "双人轮流翻牌 · 配对成功奖励连续翻牌，互不影响单人印章",
            (Language::English, true) => "Local 2-player turns · Matches grant a bonus turn",
        };

        let mode_switcher = container(
            column![
                row![solo_btn, coplay_btn].spacing(12).align_y(Alignment::Center),
                text(mode_note).size(ts.caption).color(p.ink_secondary),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .padding([10, 20])
        .style(theme::wooden_card_style_mat(mat));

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
            if !is_coplay {
                if stamped {
                    badge_row = badge_row.push(themed_icon(UiIcon::Stamp, 16.0, p.accent_gold));
                }
                if let Some(s) = stars {
                    badge_row = badge_row.push(text(format_stars(s)).size(ts.caption + 2.0).color(p.accent_gold));
                } else {
                    badge_row = badge_row.push(text(pairs_text).size(ts.caption).color(p.ink_secondary));
                }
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
            .height(Length::Fixed(104.0))
            .padding([16, 20])
            .style(theme::card_button_mat(mat))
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
            mode_switcher,
            grid,
        ]
        .spacing(16)
        .align_x(Alignment::Center)
        .width(Length::Fill);

        let body = container(center)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center);

        let page = column![top_bar, body]
            .spacing(10)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn view_memory_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);
        let is_coplay = self.memory.is_coplay();

        let pairs = self.memory.difficulty.pairs();
        let timer_str = if self.memory.phase == MemoryPhase::Preview {
            match lang {
                Language::Chinese => "记忆预览...".to_string(),
                Language::English => "Preview...".to_string(),
            }
        } else {
            format!("{:.0}s", self.memory.elapsed_secs)
        };
        let stats = if is_coplay {
            format!(
                "{}: {}/{}",
                MemoryI18n::t(lang, MemoryI18nKey::Pairs),
                self.memory.matched_pairs,
                pairs,
            )
        } else {
            format!(
                "{}: {}/{}  \u{00B7}  {}: {}",
                MemoryI18n::t(lang, MemoryI18nKey::Pairs),
                self.memory.matched_pairs,
                pairs,
                MemoryI18n::t(lang, MemoryI18nKey::Time),
                timer_str,
            )
        };
        let (hint_label, solve_label, reset_label, _back_label) = memory_toolbar_labels(lang);
        let can_hint =
            self.memory.phase == MemoryPhase::Playing && self.memory.hint_count < self.memory.difficulty.hint_limit();
        let can_auto_solve = !is_coplay
            && self.memory.phase == MemoryPhase::Playing
            && hint_cost(HintLevel::L4, self.meta.tier).is_some();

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
        .style(theme::secondary_button_mat(mat))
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
        .style(theme::secondary_button_mat(mat))
        .on_press_maybe(if can_hint { Some(Message::MemoryHint) } else { None });

        let btn_solve = button(text(solve_label).size(ts.toolbar))
            .padding([7, 10])
            .style(theme::ghost_button_mat(mat))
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
        .style(theme::alert_button_mat(mat))
        .on_press(Message::MemoryReset);

        let mut header_row = row![
            btn_back,
            text(MemoryI18n::t(lang, MemoryI18nKey::Title))
                .size(ts.h2 - 2.0)
                .color(p.ink_primary),
            text(stats).size(ts.toolbar + 1.0).color(p.ink_secondary),
            horizontal_space(),
            btn_hint,
            btn_solve,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        if self.memory.can_undo_reset() {
            let undo_reset_label = match lang {
                Language::Chinese => "撤销重置",
                Language::English => "Undo Reset",
            };
            header_row = header_row.push(
                button(
                    row![
                        themed_icon(UiIcon::Undo, 16.0, p.ink_primary),
                        text(undo_reset_label).size(ts.toolbar).color(p.ink_primary),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding([7, 10])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::MemoryUndoReset),
            );
        }

        let header = container(header_row.push(btn_reset).push(self.view_global_controls(false)))
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::toolbar_strip_style_mat(mat));

        let extra_chrome = if is_coplay { 54.0 } else { 0.0 }
            + if self.memory.phase == MemoryPhase::Preview {
                52.0
            } else {
                0.0
            };
        let (card_size, gap, icon_size) = if extra_chrome > 0.0 {
            compute_memory_widget_sizes_with_chrome(self.memory.rows, self.memory.cols, self.window_size, extra_chrome)
        } else {
            compute_memory_widget_sizes(self.memory.rows, self.memory.cols, self.window_size)
        };
        let back_emblem_size = (card_size * 0.34).clamp(18.0, 42.0);
        let in_preview = self.memory.phase == MemoryPhase::Preview;
        // P4: allow clicking a 3rd face-down card during mismatch to immediately resolve & flip.
        let can_click_face_down = self.memory.phase == MemoryPhase::Playing;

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

                let (visual, card_content, press_msg): (MemoryCardVisual, Element<'_, Message>, Option<Message>) =
                    match card.state {
                        CardState::Matched if is_coplay => {
                            let is_p1 = card.matched_by != Some(PlayerTurn::Player2);
                            let tint = if is_p1 { p.btn_primary_bg } else { p.accent_sage };
                            (
                                MemoryCardVisual::MatchedByPlayer(is_p1),
                                memory_totem_svg(
                                    card.pattern_id,
                                    icon_size * 0.85,
                                    Some(theme::with_alpha(tint, 0.78)),
                                ),
                                None,
                            )
                        }
                        CardState::Matched => (
                            MemoryCardVisual::Matched,
                            memory_totem_svg(
                                card.pattern_id,
                                icon_size * 0.85,
                                Some(theme::with_alpha(p.accent_sage, 0.72)),
                            ),
                            None,
                        ),
                        CardState::FaceUp if is_mismatch => (
                            MemoryCardVisual::Mismatch,
                            memory_totem_svg(card.pattern_id, icon_size, None),
                            None,
                        ),
                        CardState::FaceUp => (
                            MemoryCardVisual::FaceUp(memory_totem_accent_color(card.pattern_id)),
                            memory_totem_svg(card.pattern_id, icon_size, None),
                            if in_preview {
                                Some(Message::MemorySkipPreview)
                            } else {
                                None
                            },
                        ),
                        CardState::FaceDown if is_peek => (
                            MemoryCardVisual::PeekGold,
                            memory_totem_svg(card.pattern_id, icon_size, None),
                            can_click_face_down.then_some(Message::MemoryFlipCard(idx)),
                        ),
                        CardState::FaceDown if is_hint_glow => (
                            MemoryCardVisual::HintGlow,
                            themed_icon(UiIcon::Stamp, back_emblem_size, p.accent_gold),
                            can_click_face_down.then_some(Message::MemoryFlipCard(idx)),
                        ),
                        CardState::FaceDown => {
                            let back_tint = if mat.is_dark() {
                                theme::with_alpha(p.accent_gold, 0.48)
                            } else {
                                theme::with_alpha(p.ink_secondary, 0.52)
                            };
                            (
                                MemoryCardVisual::FaceDown,
                                themed_icon(UiIcon::Stamp, back_emblem_size, back_tint),
                                can_click_face_down.then_some(Message::MemoryFlipCard(idx)),
                            )
                        }
                    };

                // Zero-reflow horizontal turn animation inside fixed card slot (P4).
                let flip_scale = if card.flip_anim > 0.0 {
                    let t = (1.0 - card.flip_anim).clamp(0.0, 1.0);
                    (0.24 + 0.76 * (t * std::f32::consts::FRAC_PI_2).sin()).clamp(0.24, 1.0)
                } else {
                    1.0
                };
                let animated_w = (card_size * flip_scale).max(12.0);

                let tile = button(
                    container(card_content)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(iced::alignment::Horizontal::Center)
                        .align_y(iced::alignment::Vertical::Center),
                )
                .width(Length::Fixed(animated_w))
                .height(Length::Fixed(card_size))
                .padding(4)
                .style(theme::memory_card_button_mat(mat, visual))
                .on_press_maybe(press_msg);

                let slot = container(tile)
                    .width(Length::Fixed(card_size))
                    .height(Length::Fixed(card_size))
                    .align_x(iced::alignment::Horizontal::Center)
                    .align_y(iced::alignment::Vertical::Center);

                row_w = row_w.push(slot);
            }
            grid_col = grid_col.push(row_w);
        }

        let well = container(grid_col)
            .padding(14)
            .style(theme::recessed_well_style_mat(mat));

        let centered_stage = container(well).center_x(Length::Fill).center_y(Length::Fill);

        let mut page_col = column![header]
            .spacing(8)
            .padding(12)
            .width(Length::Fill)
            .height(Length::Fill);

        if is_coplay {
            let p1_active = self.memory.current_turn == PlayerTurn::Player1;
            let p2_active = self.memory.current_turn == PlayerTurn::Player2;
            let p1_name = MemoryI18n::t(lang, MemoryI18nKey::Player1);
            let p2_name = MemoryI18n::t(lang, MemoryI18nKey::Player2);
            let p1_text = if p1_active {
                format!("\u{2605} {p1_name} \u{00B7} {}", self.memory.player_scores[0])
            } else {
                format!("{p1_name} \u{00B7} {}", self.memory.player_scores[0])
            };
            let p2_text = if p2_active {
                format!("\u{2605} {p2_name} \u{00B7} {}", self.memory.player_scores[1])
            } else {
                format!("{p2_name} \u{00B7} {}", self.memory.player_scores[1])
            };

            let p1_pill = container(text(p1_text).size(ts.caption + 2.0).color(if p1_active {
                p.ink_primary
            } else {
                p.ink_secondary
            }))
            .padding([6, 16])
            .style(theme::coplay_player_pill_style(mat, true, p1_active));

            let p2_pill = container(text(p2_text).size(ts.caption + 2.0).color(if p2_active {
                p.ink_primary
            } else {
                p.ink_secondary
            }))
            .padding([6, 16])
            .style(theme::coplay_player_pill_style(mat, false, p2_active));

            let center_cue: Element<'_, Message> = if self.memory.last_turn_bonus {
                container(
                    text(MemoryI18n::t(lang, MemoryI18nKey::BonusTurn))
                        .size(ts.caption + 1.0)
                        .color(p.ink_primary),
                )
                .padding([5, 14])
                .style(theme::stamp_badge_style_mat(mat))
                .into()
            } else {
                let active_name = if p1_active { p1_name } else { p2_name };
                let cue = format!("{}: {active_name}", MemoryI18n::t(lang, MemoryI18nKey::TurnPrompt));
                text(cue).size(ts.caption + 1.0).color(p.ink_secondary).into()
            };

            let turn_plaque = container(
                row![p1_pill, horizontal_space(), center_cue, horizontal_space(), p2_pill]
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .width(Length::Fill),
            )
            .max_width(760.0)
            .width(Length::Fill)
            .padding([6, 14])
            .style(theme::wooden_card_style_mat(mat));

            page_col = page_col.push(
                container(turn_plaque)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            );
        }

        if in_preview {
            let rem = self.memory.preview_remaining.max(0.0);
            let frac = self.memory.preview_fraction();
            let bar_total = 180.0_f32;
            let bar_fill = (bar_total * frac).clamp(0.0, bar_total);
            let preview_text = match lang {
                Language::Chinese => format!("记忆预览 {rem:.1}s · 点击牌面可提前开始"),
                Language::English => format!("Memorize {rem:.1}s · Click any card to start"),
            };
            let skip_label = match lang {
                Language::Chinese => "立即开始",
                Language::English => "Start Now",
            };
            let fill_color = p.accent_gold;
            let track_color = p.cell_slot;
            let border_color = p.board_frame_edge;
            let bar = container(
                container(Space::new(Length::Fixed(bar_fill), Length::Fixed(8.0))).style(move |_t: &iced::Theme| {
                    container::Style {
                        background: Some(Background::Color(fill_color)),
                        border: Border {
                            radius: 4.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }),
            )
            .width(Length::Fixed(bar_total))
            .height(Length::Fixed(8.0))
            .style(move |_t: &iced::Theme| container::Style {
                background: Some(Background::Color(track_color)),
                border: Border {
                    color: border_color,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..Default::default()
            });

            let preview_banner = container(
                row![
                    text(preview_text).size(ts.caption + 1.0).color(p.ink_primary),
                    bar,
                    button(text(skip_label).size(ts.caption + 1.0))
                        .padding([6, 14])
                        .style(theme::primary_button_mat(mat))
                        .on_press(Message::MemorySkipPreview),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding([6, 16])
            .style(theme::wooden_card_style_mat(mat));

            page_col = page_col.push(
                container(preview_banner)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            );
        }

        if let Some(ref msg) = self.memory_status {
            let notice = container(
                container(text(msg.as_str()).size(ts.caption + 1.0).color(p.ink_primary))
                    .padding([5, 14])
                    .style(theme::alert_banner_style_mat(mat)),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center);
            page_col = page_col.push(notice);
        }

        page_col = page_col.push(centered_stage);

        container(page_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn view_memory_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        if self.memory.is_coplay() {
            let winner = self.memory.coplay_winner().flatten();
            let (headline, headline_color) = match winner {
                Some(PlayerTurn::Player1) => (MemoryI18n::t(lang, MemoryI18nKey::CoPlayWinP1), p.btn_primary_bg),
                Some(PlayerTurn::Player2) => (MemoryI18n::t(lang, MemoryI18nKey::CoPlayWinP2), p.accent_sage),
                None => (MemoryI18n::t(lang, MemoryI18nKey::CoPlayDraw), p.accent_gold),
            };
            let p1_score = self.memory.player_scores[0];
            let p2_score = self.memory.player_scores[1];
            let p1_highlight = winner != Some(PlayerTurn::Player2);
            let p2_highlight = winner != Some(PlayerTurn::Player1);

            let pair_unit = |n: usize| -> String {
                match lang {
                    Language::Chinese => format!("{n} 对"),
                    Language::English => format!("{n} pairs"),
                }
            };

            let p1_card = container(
                column![
                    text(MemoryI18n::t(lang, MemoryI18nKey::Player1))
                        .size(ts.body)
                        .color(p.ink_primary),
                    text(pair_unit(p1_score)).size(ts.h1).color(p.btn_primary_bg),
                ]
                .spacing(6)
                .align_x(Alignment::Center),
            )
            .width(Length::Fixed(156.0))
            .padding([14, 18])
            .style(theme::coplay_player_pill_style(mat, true, p1_highlight));

            let p2_card = container(
                column![
                    text(MemoryI18n::t(lang, MemoryI18nKey::Player2))
                        .size(ts.body)
                        .color(p.ink_primary),
                    text(pair_unit(p2_score)).size(ts.h1).color(p.accent_sage),
                ]
                .spacing(6)
                .align_x(Alignment::Center),
            )
            .width(Length::Fixed(156.0))
            .padding([14, 18])
            .style(theme::coplay_player_pill_style(mat, false, p2_highlight));

            let (play_again, back_label) = memory_won_button_labels(lang);
            let primary_row = row![
                button(text(play_again).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 26])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::MemoryReset),
                button(text(back_label).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 22])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::MemoryBackToDifficulty),
            ]
            .spacing(12)
            .align_y(Alignment::Center);

            let home_btn = button(text(I18n::t(lang, I18nKey::BackToHome)).size(ts.caption + 1.0))
                .height(Length::Fixed(48.0))
                .padding([10, 22])
                .style(theme::ghost_button_mat(mat))
                .on_press(Message::MemoryBackToGames);

            let modal_col = column![
                text(headline).size(ts.h1).color(headline_color),
                row![p1_card, p2_card].spacing(18).align_y(Alignment::Center),
                primary_row,
                home_btn,
            ]
            .spacing(16)
            .align_x(Alignment::Center);

            let card = container(modal_col)
                .padding([28, 38])
                .style(theme::wooden_modal_style_mat(mat));

            let overlay = container(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center)
                .align_y(iced::alignment::Vertical::Center)
                .style(theme::scrim_overlay_style_mat(mat));

            return iced::widget::stack![self.view_memory_playing(), overlay].into();
        }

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
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::MemorySelectDifficulty(next_d)),
            );
            primary_row = primary_row.push(
                button(text(play_again).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 22])
                    .style(theme::secondary_button_mat(mat))
                    .on_press(Message::MemoryReset),
            );
        } else {
            primary_row = primary_row.push(
                button(text(play_again).size(ts.body))
                    .height(Length::Fixed(48.0))
                    .padding([10, 26])
                    .style(theme::primary_button_mat(mat))
                    .on_press(Message::MemoryReset),
            );
        }

        let secondary_row = row![
            button(text(back_label).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::secondary_button_mat(mat))
                .on_press(Message::MemoryBackToDifficulty),
            button(text(I18n::t(lang, I18nKey::BackToHome)).size(ts.caption + 1.0))
                .padding([8, 18])
                .style(theme::ghost_button_mat(mat))
                .on_press(Message::MemoryBackToGames),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        modal_col = modal_col.push(primary_row).push(secondary_row);

        let card = container(modal_col)
            .padding([28, 38])
            .style(theme::wooden_modal_style_mat(mat));

        let overlay = container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(theme::scrim_overlay_style_mat(mat));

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
/// with optional extra vertical chrome (e.g. the 2-Player Co-Play Turn Plaque).
pub(super) fn compute_memory_widget_sizes_with_chrome(
    rows: usize,
    cols: usize,
    window: Size,
    extra_vertical_chrome: f32,
) -> (f32, f32, f32) {
    let safe_rows = rows.max(1);
    let safe_cols = cols.max(1);
    let avail_w = (window.width - 72.0).max(240.0);
    let avail_h = (window.height - 160.0 - extra_vertical_chrome).max(200.0);
    let gap = if safe_rows >= 5 { 9.0 } else { 12.0 };
    let max_w = (avail_w - gap * (safe_cols - 1) as f32) / safe_cols as f32;
    let max_h = (avail_h - gap * (safe_rows - 1) as f32) / safe_rows as f32;
    let card_size = max_w.min(max_h).clamp(48.0, 132.0);
    let icon_size = (card_size * 0.62).clamp(28.0, 82.0);
    (card_size, gap, icon_size)
}

/// Compute `(card_size, gap, icon_size)` for the centered SVG Memory Match widget grid
/// so `4×3` / `4×4` / `6×4` fill ~75–85% of the stage and `6×5` Hard fits cleanly at `900×600` without clipping.
pub(super) fn compute_memory_widget_sizes(rows: usize, cols: usize, window: Size) -> (f32, f32, f32) {
    compute_memory_widget_sizes_with_chrome(rows, cols, window, 0.0)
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
        MemoryInput::SkipPreview => Message::MemorySkipPreview,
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

    #[test]
    fn memory_coplay_mode_turns_bonus_winner_ceremony_and_solo_isolation() {
        use crate::meta::DesktopMaterial;
        use std::time::Duration;

        let mut app = fresh_app();
        app.active_game = GameKind::Memory;
        app.on_home = false;
        app.memory.phase = MemoryPhase::DifficultySelection;

        // 1. Toggle Solo -> CoPlay on difficulty select screen.
        assert_eq!(app.memory.play_mode, MemoryPlayMode::Solo);
        let _ = app.update(Message::MemorySetPlayMode(MemoryPlayMode::CoPlay));
        assert!(app.memory.is_coplay());
        drop(app.view());

        // Start a deterministic Co-Play Beginner board.
        app.memory
            .start_game_seeded_with_mode(MemoryDifficulty::Beginner, MemoryPlayMode::CoPlay, 99);
        app.memory.tick(app.memory.difficulty.preview_secs() + 0.01);
        assert_eq!(app.memory.phase, MemoryPhase::Playing);
        assert_eq!(app.memory.current_turn, PlayerTurn::Player1);

        // L4 auto-solve must be a no-op in Co-Play.
        let _ = app.update(Message::MemoryAutoSolve);
        assert_eq!(app.memory.phase, MemoryPhase::Playing);
        assert_eq!(app.memory.matched_pairs, 0);

        // 2. P1 flips a matching pair -> P1 scores 1, keeps turn, last_turn_bonus == true.
        let (m0, m1) = (0..app.memory.cards.len())
            .find_map(|i| {
                ((i + 1)..app.memory.cards.len())
                    .find(|&j| app.memory.cards[i].pattern_id == app.memory.cards[j].pattern_id)
                    .map(|j| (i, j))
            })
            .expect("matching pair exists");
        let _ = app.update(Message::MemoryFlipCard(m0));
        let _ = app.update(Message::MemoryFlipCard(m1));
        assert_eq!(app.memory.current_turn, PlayerTurn::Player1);
        assert_eq!(app.memory.player_scores, [1, 0]);
        assert!(app.memory.last_turn_bonus);
        assert_eq!(app.memory.cards[m0].matched_by, Some(PlayerTurn::Player1));
        drop(app.view()); // Renders Turn Plaque with Bonus Turn cue + MatchedByPlayer(true)

        // 3. P1 flips a mismatch -> locks input; after tick cooldown, switches to Player 2.
        let (x0, x1) = (0..app.memory.cards.len())
            .find_map(|i| {
                if app.memory.cards[i].state != CardState::FaceDown {
                    return None;
                }
                ((i + 1)..app.memory.cards.len())
                    .find(|&j| {
                        app.memory.cards[j].state == CardState::FaceDown
                            && app.memory.cards[i].pattern_id != app.memory.cards[j].pattern_id
                    })
                    .map(|j| (i, j))
            })
            .expect("mismatch pair exists");
        let _ = app.update(Message::MemoryFlipCard(x0));
        let _ = app.update(Message::MemoryFlipCard(x1));
        assert!(app.memory.input_locked);
        for _ in 0..40 {
            app.memory_last_tick = Instant::now().checked_sub(Duration::from_millis(50));
            let _ = app.update(Message::Tick);
            if !app.memory.input_locked {
                break;
            }
        }
        assert!(!app.memory.input_locked);
        assert_eq!(app.memory.current_turn, PlayerTurn::Player2);
        assert!(!app.memory.last_turn_bonus);

        // 4. P2 finishes all remaining pairs -> P2 wins (5 vs 1), ZERO Solo stamps/stars mutated!
        while app.memory.phase == MemoryPhase::Playing {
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
        assert_eq!(app.memory.player_scores, [1, 5]);
        assert_eq!(app.memory.coplay_winner(), Some(Some(PlayerTurn::Player2)));
        assert!(
            app.meta.profile.cleared.is_empty(),
            "Co-Play win must NEVER pollute Solo Workshop Stamps"
        );
        assert!(
            app.meta.profile.stars.is_empty(),
            "Co-Play win must NEVER pollute Solo stars"
        );
        assert!(app.last_meta_delta.is_none());

        // 5. Render Co-Play winner ceremony across all 4 materials, both languages, and P1/P2/Draw outcomes.
        for scores in [[1, 5], [4, 2], [3, 3]] {
            app.memory.player_scores = scores;
            for mat in DesktopMaterial::all() {
                app.meta.material = mat;
                app.meta.theme = mat.theme_mode();
                for lang in [Language::Chinese, Language::English] {
                    app.meta.language = lang;
                    drop(app.view());
                }
            }
        }

        // 6. Reset in Co-Play keeps Co-Play mode cleanly.
        let _ = app.update(Message::MemoryReset);
        assert!(app.memory.is_coplay());
        assert_eq!(app.memory.player_scores, [0, 0]);
        assert_eq!(app.memory.current_turn, PlayerTurn::Player1);

        // 7. Co-Play Hard 6x5 fits cleanly inside 900x600 min window with Turn Plaque.
        let (rows, cols) = MemoryDifficulty::Hard.grid();
        let (card_size, gap, _) = compute_memory_widget_sizes_with_chrome(rows, cols, Size::new(900.0, 600.0), 54.0);
        assert!(card_size >= 48.0);
        let total_h = rows as f32 * card_size + (rows - 1) as f32 * gap + 28.0;
        assert!(
            total_h <= 600.0 - 160.0,
            "Co-Play Hard 6x5 height {total_h} must fit cleanly with Turn Plaque"
        );
    }
}
