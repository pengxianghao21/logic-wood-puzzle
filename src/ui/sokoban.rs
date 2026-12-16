// Sokoban views, update handlers, and input message mapping.

use std::time::Instant;

use iced::widget::{button, canvas, column, container, row, scrollable, text, Canvas};
use iced::{Element, Length};

use crate::core::{
    hint_cost, resolve_hint, star_from_hint_max, CompletionReport, HintLevel, HintProvider, HintResult, Language,
    ProgressionSink,
};
use crate::games::sokoban::i18n::I18n as SokoI18n;
use crate::games::sokoban::i18n::I18nKey as SokoI18nKey;
use crate::games::sokoban::level::{Difficulty as SokoDifficulty, Direction};
use crate::games::sokoban::state::{MoveOutcome, SokobanPhase};
use crate::games::sokoban::{self, SokobanHintProvider, SokobanState};
use crate::games::tiling::{I18n, I18nKey};
use crate::sound::{self, SoundEffect};

use super::{
    btn_lang_button, dark_wood_page_style, dark_wood_panel_style, format_stars, Message, PuzzleApp, SokoShellPhase,
    ACCENT_GOLD, MODAL_BORDER, TEXT_CREAM, TEXT_ERROR, TEXT_MUTED, TEXT_SUCCESS,
};

impl PuzzleApp {
    pub(super) fn handle_soko_select_level(&mut self, key: String) {
        if let Some(state) = SokobanState::from_key(&key) {
            self.sokoban = state;
            self.soko_phase = SokoShellPhase::InGame;
            self.soko_start_time = Some(Instant::now());
        }
    }

    pub(super) fn handle_soko_move(&mut self, dir: Direction) {
        let outcome = self.sokoban.move_player(dir);
        match outcome {
            MoveOutcome::Pushed if self.meta.sound_enabled => sound::play(SoundEffect::Place),
            MoveOutcome::Blocked if self.meta.sound_enabled => sound::play(SoundEffect::Error),
            MoveOutcome::Won => {
                self.complete_sokoban_level();
            }
            _ => {}
        }
    }

    pub(super) fn handle_soko_undo(&mut self) {
        self.sokoban.undo();
    }

    pub(super) fn handle_soko_redo(&mut self) {
        let was_won = self.sokoban.phase == SokobanPhase::Won;
        self.sokoban.redo();
        if !was_won && self.sokoban.phase == SokobanPhase::Won {
            self.complete_sokoban_level();
        }
    }

    pub(super) fn handle_soko_reset(&mut self) {
        self.sokoban.reset();
        self.soko_start_time = Some(Instant::now());
    }

    /// Execute a progressive Sokoban hint (L1 -> L2 -> L3) routed through the
    /// unified meta economy (`resolve_hint` / `charge_hint`). Never charges
    /// coins when disabled, downgraded to an already-shown level, or deadlocked.
    pub(super) fn handle_soko_hint(&mut self) {
        if self.sokoban.phase == SokobanPhase::Won || self.sokoban.hint_level >= 3 {
            return;
        }
        let lang = self.meta.language;
        let requested = match self.sokoban.hint_level + 1 {
            1 => HintLevel::L1,
            2 => HintLevel::L2,
            _ => HintLevel::L3,
        };
        let Some(resolved) = resolve_hint(requested, self.meta.tier, self.meta.profile.coins) else {
            self.sokoban.status_message = Some(I18n::t(&lang, I18nKey::HintDisabled).to_string());
            return;
        };
        let resolved_ord = match resolved {
            HintLevel::L1 => 1u8,
            HintLevel::L2 => 2,
            HintLevel::L3 => 3,
            HintLevel::L4 => 4,
        };
        if resolved_ord <= self.sokoban.hint_level {
            let key = if hint_cost(requested, self.meta.tier).is_none() {
                I18nKey::HintDisabled
            } else {
                I18nKey::HintDowngraded
            };
            self.sokoban.status_message = Some(I18n::t(&lang, key).to_string());
            return;
        }

        let provider = SokobanHintProvider::new();
        match resolved {
            HintLevel::L1 => match provider.key_decision_points(&self.sokoban) {
                HintResult::Ok(boxes) => {
                    let Some(&target_box) = boxes.first() else {
                        self.sokoban.clear_active_hint();
                        self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
                        return;
                    };
                    let charged = self.meta.charge_hint(resolved, self.meta.tier);
                    debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
                    self.sokoban.hint_count = self.sokoban.hint_count.saturating_add(1);
                    self.sokoban.record_hint_used(HintLevel::L1);
                    self.sokoban.hint_box = Some(target_box);
                    self.sokoban.hint_dir = None;
                    self.sokoban.hint_level = 1;
                    self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintL1).to_string());
                }
                HintResult::DeadEnd => {
                    self.sokoban.clear_active_hint();
                    self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
                }
            },
            HintLevel::L2 => match provider.direction_hint(&self.sokoban) {
                HintResult::Ok((target_box, push_dir)) => {
                    let charged = self.meta.charge_hint(resolved, self.meta.tier);
                    debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
                    self.sokoban.hint_count = self.sokoban.hint_count.saturating_add(1);
                    self.sokoban.record_hint_used(HintLevel::L2);
                    self.sokoban.hint_box = Some(target_box);
                    self.sokoban.hint_dir = Some(push_dir);
                    self.sokoban.hint_level = 2;
                    self.sokoban.status_message = Some(format!(
                        "{} ({})",
                        SokoI18n::t(&lang, SokoI18nKey::HintL2),
                        SokoI18n::direction(&lang, push_dir),
                    ));
                }
                HintResult::DeadEnd => {
                    self.sokoban.clear_active_hint();
                    self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
                }
            },
            HintLevel::L3 => match provider.exact_hint(&self.sokoban) {
                HintResult::Ok(next_move) => {
                    let target_box = self
                        .sokoban
                        .hint_box
                        .or_else(|| match provider.l1_nudge(&self.sokoban) {
                            HintResult::Ok(boxes) => boxes.first().copied(),
                            HintResult::DeadEnd => None,
                        });
                    let charged = self.meta.charge_hint(resolved, self.meta.tier);
                    debug_assert_eq!(charged, Some(resolved), "resolve_hint and charge_hint disagreed");
                    self.sokoban.hint_count = self.sokoban.hint_count.saturating_add(1);
                    self.sokoban.record_hint_used(HintLevel::L3);
                    self.sokoban.hint_box = target_box;
                    self.sokoban.hint_dir = Some(next_move);
                    self.sokoban.hint_level = 3;
                    self.sokoban.status_message = Some(format!(
                        "{} ({})",
                        SokoI18n::t(&lang, SokoI18nKey::HintL3),
                        SokoI18n::direction(&lang, next_move),
                    ));
                }
                HintResult::DeadEnd => {
                    self.sokoban.clear_active_hint();
                    self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
                }
            },
            HintLevel::L4 => {}
        }
    }

    /// Execute one L4 auto-solve step along the shortest winning path, gated
    /// through `resolve_hint` / `charge_hint` (disabled on Master tier).
    pub(super) fn handle_soko_auto_step(&mut self) {
        if self.sokoban.phase == SokobanPhase::Won {
            return;
        }
        let lang = self.meta.language;
        if resolve_hint(HintLevel::L4, self.meta.tier, self.meta.profile.coins).is_none() {
            self.sokoban.status_message = Some(I18n::t(&lang, I18nKey::HintDisabled).to_string());
            return;
        }
        let provider = SokobanHintProvider::new();
        match provider.full_solution(&self.sokoban) {
            HintResult::Ok(moves) => {
                let Some(&first_dir) = moves.first() else {
                    return;
                };
                let charged = self.meta.charge_hint(HintLevel::L4, self.meta.tier);
                debug_assert_eq!(charged, Some(HintLevel::L4), "resolve_hint and charge_hint disagreed");
                self.sokoban.record_hint_used(HintLevel::L4);
                self.handle_soko_move(first_dir);
            }
            HintResult::DeadEnd => {
                self.sokoban.clear_active_hint();
                self.sokoban.status_message = Some(SokoI18n::t(&lang, SokoI18nKey::HintDeadEnd).to_string());
            }
        }
    }

    pub(super) fn handle_soko_back_to_levels(&mut self) {
        self.soko_phase = SokoShellPhase::LevelSelection;
    }

    /// Record a Sokoban completion into both `best_steps` (excluding L4 auto-solve)
    /// and `ProgressionSink::complete_level` using monotonic `max_hint_used`.
    fn complete_sokoban_level(&mut self) {
        let elapsed_secs = self
            .soko_start_time
            .map(|start| start.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        let key = self.sokoban.level_key().to_string();
        if self.sokoban.max_hint_used != Some(HintLevel::L4) {
            self.meta.record_steps(&key, self.sokoban.steps);
        }
        let report = CompletionReport {
            level_key: key,
            elapsed_secs,
            hint_count: self.sokoban.hint_count,
            hint_max: self.sokoban.max_hint_used,
            tier: self.meta.tier,
        };
        self.meta.complete_level(report);
        if self.meta.sound_enabled {
            sound::play(SoundEffect::Win);
        }
    }

    pub(super) fn view_sokoban_level_select(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;

        let mut list = column![].spacing(10).align_x(iced::Alignment::Center);

        for level in sokoban::level::library() {
            let tier_name = match level.difficulty {
                SokoDifficulty::Intro => SokoI18n::t(lang, SokoI18nKey::Intro),
                SokoDifficulty::Beginner => SokoI18n::t(lang, SokoI18nKey::Beginner),
                SokoDifficulty::Intermediate => match lang {
                    Language::Chinese => "中级",
                    Language::English => "Intermediate",
                },
                SokoDifficulty::Advanced => match lang {
                    Language::Chinese => "高级",
                    Language::English => "Advanced",
                },
            };
            let number = level.key.rsplit('_').next().unwrap_or("1");
            let par_str = level
                .par()
                .map(|p| format!("{}: {p}", SokoI18n::t(lang, SokoI18nKey::Par)))
                .unwrap_or_default();
            let best_str = self
                .meta
                .best_steps(&level.key)
                .map(|b| format!("  ·  {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
                .unwrap_or_default();
            let star_str = self
                .meta
                .profile
                .stars
                .get(&level.key)
                .copied()
                .map(|s| format!("  {}", format_stars(s)))
                .unwrap_or_default();
            let label = format!("{tier_name} {number}  ·  {par_str}{best_str}{star_str}");
            let btn = button(text(label).size(15))
                .padding([8, 22])
                .on_press(Message::SokoSelectLevel(level.key.clone()));
            list = list.push(btn);
        }

        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));
        let footer = row![
            button(text(back_label).size(13))
                .padding([6, 14])
                .on_press(Message::BackToHome),
            btn_lang_button(lang, self.meta.cjk_available),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center);

        let content = column![
            text(SokoI18n::t(lang, SokoI18nKey::Title)).size(30).color(TEXT_CREAM),
            text(SokoI18n::t(lang, SokoI18nKey::SelectLevel))
                .size(16)
                .color(TEXT_MUTED),
            scrollable(
                container(list)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .height(Length::Fill),
            footer,
        ]
        .spacing(12)
        .padding(20)
        .align_x(iced::Alignment::Center);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .style(dark_wood_page_style)
            .into()
    }

    pub(super) fn view_sokoban_playing(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;

        let best_part = self
            .meta
            .best_steps(self.sokoban.level_key())
            .map(|b| format!("  {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
            .unwrap_or_default();
        let stats = format!(
            "{}: {}  {}: {}{}",
            SokoI18n::t(lang, SokoI18nKey::Steps),
            self.sokoban.steps,
            SokoI18n::t(lang, SokoI18nKey::Par),
            self.sokoban.par().unwrap_or(0),
            best_part,
        );
        let (hint_label, solve_label, undo_label, redo_label, reset_label, back_label) = soko_toolbar_labels(lang);
        let can_hint = self.sokoban.phase == SokobanPhase::Playing;
        let can_solve =
            self.sokoban.phase == SokobanPhase::Playing && hint_cost(HintLevel::L4, self.meta.tier).is_some();

        let header = row![
            text(SokoI18n::t(lang, SokoI18nKey::Title)).size(18).color(TEXT_CREAM),
            text(stats).size(14).color(TEXT_CREAM),
            button(text(hint_label).size(13))
                .padding([6, 10])
                .on_press_maybe(if can_hint { Some(Message::SokoHint) } else { None }),
            button(text(solve_label).size(13))
                .padding([6, 10])
                .on_press_maybe(if can_solve { Some(Message::SokoAutoStep) } else { None }),
            button(text(undo_label).size(13))
                .padding([6, 10])
                .on_press(Message::SokoUndo),
            button(text(redo_label).size(13))
                .padding([6, 10])
                .on_press(Message::SokoRedo),
            button(text(reset_label).size(13))
                .padding([6, 10])
                .on_press(Message::SokoReset),
            button(text(back_label).size(13))
                .padding([6, 10])
                .on_press(Message::BackToHome),
            btn_lang_button(lang, self.meta.cjk_available),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);

        let cw = self.sokoban_canvas_width();
        let ch = self.sokoban_canvas_height();
        let game_canvas: Canvas<&PuzzleApp, Message> = canvas(self as &PuzzleApp)
            .width(Length::Fixed(cw))
            .height(Length::Fixed(ch));

        let controls = text(SokoI18n::t(lang, SokoI18nKey::Controls))
            .size(12)
            .color(TEXT_MUTED);

        let status_banner: Element<'_, Message> = if !self.sokoban.deadlocked_boxes().is_empty() {
            text(format_soko_deadlock_banner(lang))
                .size(14)
                .color(TEXT_ERROR)
                .into()
        } else if let Some(ref msg) = self.sokoban.status_message {
            let color = if self.sokoban.hint_level > 0 {
                ACCENT_GOLD
            } else {
                TEXT_ERROR
            };
            text(msg.as_str()).size(14).color(color).into()
        } else {
            text("").size(12).into()
        };

        let content = column![header, controls, status_banner, game_canvas]
            .spacing(8)
            .padding(16);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(dark_wood_page_style)
            .into()
    }

    pub(super) fn view_sokoban_won(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;

        let best_part = self
            .meta
            .best_steps(self.sokoban.level_key())
            .map(|b| format!("   {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
            .unwrap_or_default();
        let steps_str = format!(
            "{}: {}   {}: {}{}",
            SokoI18n::t(lang, SokoI18nKey::Steps),
            self.sokoban.steps,
            SokoI18n::t(lang, SokoI18nKey::Par),
            self.sokoban.par().unwrap_or(0),
            best_part,
        );
        let stars = if self.sokoban.is_won() {
            star_from_hint_max(self.sokoban.max_hint_used)
        } else {
            0
        };
        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));

        let card = container(
            column![
                text(SokoI18n::t(lang, SokoI18nKey::Won)).size(28).color(TEXT_SUCCESS),
                text(format_stars(stars)).size(34).color(ACCENT_GOLD),
                text(steps_str).size(16).color(TEXT_CREAM),
                button(text(SokoI18n::t(lang, SokoI18nKey::SelectLevel)).size(16))
                    .padding([10, 24])
                    .on_press(Message::SokoBackToLevels),
                button(text(back_label).size(13))
                    .padding([6, 14])
                    .on_press(Message::BackToHome),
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

    fn sokoban_canvas_width(&self) -> f32 {
        sokoban::SOKO_BOARD_OFFSET_X * 2.0 + self.sokoban.level.width as f32 * sokoban::SOKO_CELL_SIZE
    }

    fn sokoban_canvas_height(&self) -> f32 {
        sokoban::SOKO_BOARD_OFFSET_Y * 2.0 + self.sokoban.level.height as f32 * sokoban::SOKO_CELL_SIZE
    }
}

/// Compact, single-line Sokoban playing toolbar labels
/// `(hint, solve, undo, redo, reset, back)` with no tofu icons or redundant shortcut suffixes
/// (the full shortcut legend renders directly below in `Controls`).
pub(super) fn soko_toolbar_labels(
    lang: &Language,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    let back = match lang {
        Language::Chinese => "\u{2190} 返回",
        Language::English => "\u{2190} Home",
    };
    (
        SokoI18n::t(lang, SokoI18nKey::Hint),
        SokoI18n::t(lang, SokoI18nKey::SolveStep),
        I18n::t(lang, I18nKey::Undo),
        I18n::t(lang, I18nKey::Redo),
        I18n::t(lang, I18nKey::Reset),
        back,
    )
}

/// Localized Sokoban deadlock warning text (plain error-colored text, no `\u{26A0}` tofu).
pub(super) fn format_soko_deadlock_banner(lang: &Language) -> &'static str {
    SokoI18n::t(lang, SokoI18nKey::DeadlockWarn)
}

pub(super) fn sokoban_message_to_ui(msg: sokoban::SokobanMessage) -> Message {
    match msg {
        sokoban::SokobanMessage::Move(d) | sokoban::SokobanMessage::ClickMove(d) => Message::SokoMove(d),
        sokoban::SokobanMessage::Undo => Message::SokoUndo,
        sokoban::SokobanMessage::Redo => Message::SokoRedo,
        sokoban::SokobanMessage::Reset => Message::SokoReset,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::fresh_app;
    use super::*;
    use crate::core::GameKind;

    #[test]
    fn soko_select_level_loads_state_and_enters_game() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::LevelSelection;
        let _ = app.update(Message::SokoSelectLevel("sokoban_beginner_1".into()));
        assert_eq!(app.soko_phase, SokoShellPhase::InGame);
        assert_eq!(app.sokoban.level_key(), "sokoban_beginner_1");
    }

    #[test]
    fn soko_move_wins_records_steps() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        // Intro 1 solution: R, U, L(push) wins.
        let _ = app.update(Message::SokoMove(Direction::Right));
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.best_steps("sokoban_intro_1"), Some(3));
    }

    #[test]
    fn soko_back_to_levels_from_won() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.sokoban.phase = SokobanPhase::Won;
        let _ = app.update(Message::SokoBackToLevels);
        assert_eq!(app.soko_phase, SokoShellPhase::LevelSelection);
    }

    #[test]
    fn sokoban_win_and_redo_record_progression_without_double_award() {
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        let coins_before = app.meta.profile.coins;

        // Solve intro 1: R, U, L(push).
        let _ = app.update(Message::SokoMove(Direction::Right));
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));

        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.best_steps("sokoban_intro_1"), Some(3));
        assert!(app.meta.profile.cleared.contains("sokoban_intro_1"));
        assert_eq!(app.meta.profile.stars.get("sokoban_intro_1"), Some(&3));
        let coins_after_win = app.meta.profile.coins;
        assert!(coins_after_win > coins_before, "Sokoban first clear must award coins");

        // Undo then Redo back into Won: anti-grind ensures no double coin award.
        let _ = app.update(Message::SokoUndo);
        assert_eq!(app.sokoban.phase, SokobanPhase::Playing);
        let _ = app.update(Message::SokoRedo);
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(
            app.meta.profile.coins, coins_after_win,
            "Redo win must not double-award"
        );
    }

    #[test]
    fn soko_hints_escalate_l1_l2_l3_and_respect_coin_economy_and_stars() {
        use crate::core::Tier;

        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 5;

        // L1 (free): highlights box (2,2), no direction yet.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 1);
        assert_eq!(app.sokoban.hint_box, Some((2, 2)));
        assert_eq!(app.sokoban.hint_dir, None);
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L1));
        assert_eq!(app.sokoban.hint_count, 1);
        assert_eq!(app.meta.profile.coins, 5, "L1 is free at Artisan");

        // L2 (costs 1 coin at Artisan): highlights box (2,2) + push Left.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 2);
        assert_eq!(app.sokoban.hint_box, Some((2, 2)));
        assert_eq!(app.sokoban.hint_dir, Some(Direction::Left));
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L2));
        assert_eq!(app.sokoban.hint_count, 2);
        assert_eq!(app.meta.profile.coins, 4, "L2 deducts 1 coin at Artisan");

        // L3 (costs 3 coins at Artisan): exact next player move Right.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 3);
        assert_eq!(app.sokoban.hint_dir, Some(Direction::Right));
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L3));
        assert_eq!(app.sokoban.hint_count, 3);
        assert_eq!(app.meta.profile.coins, 1, "L3 deducts 3 coins at Artisan");

        // Extra press at L3 does not re-charge coins.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.meta.profile.coins, 1);
        assert_eq!(app.sokoban.hint_count, 3);

        // Solve intro 1 manually after using L3 -> earns 1 star (unified hint formula).
        let _ = app.update(Message::SokoMove(Direction::Right));
        assert_eq!(app.sokoban.hint_level, 0, "moving clears active hint");
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.profile.stars.get("sokoban_intro_1"), Some(&1));
    }

    #[test]
    fn soko_hints_respect_master_tier_and_downgrade_without_charging() {
        use crate::core::Tier;

        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Master;
        app.meta.profile.coins = 10;

        // L1 free on Master.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 1);
        assert_eq!(app.meta.profile.coins, 10);

        // L2 costs 1 coin on Master.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 2);
        assert_eq!(app.meta.profile.coins, 9);

        // L3 disabled on Master -> blocked without charging coins, status = HintDisabled.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 2);
        assert_eq!(app.meta.profile.coins, 9, "disabled L3 must not deduct coins");
        assert_eq!(
            app.sokoban.status_message.as_deref(),
            Some(I18n::t(&app.meta.language, I18nKey::HintDisabled))
        );

        // L4 auto-step disabled on Master -> player does not move, max_hint_used stays L2.
        let player_before = app.sokoban.player;
        let _ = app.update(Message::SokoAutoStep);
        assert_eq!(app.sokoban.player, player_before);
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L2));
        assert_eq!(
            app.sokoban.status_message.as_deref(),
            Some(I18n::t(&app.meta.language, I18nKey::HintDisabled))
        );

        // Solving now yields 2 stars (max_hint_used == L2).
        let _ = app.update(Message::SokoMove(Direction::Right));
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoMove(Direction::Left));
        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.profile.stars.get("sokoban_intro_1"), Some(&2));
    }

    #[test]
    fn soko_hints_downgrade_when_insufficient_coins_without_charging() {
        use crate::core::Tier;

        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 1;

        // L1 free.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 1);
        assert_eq!(app.meta.profile.coins, 1);

        // L2 costs 1 coin -> balance becomes 0.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 2);
        assert_eq!(app.meta.profile.coins, 0);

        // L3 needs 3 coins -> downgrades to L1 (<= current hint_level 2) -> blocked without charge.
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 2);
        assert_eq!(app.meta.profile.coins, 0);
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L2));
        assert_eq!(
            app.sokoban.status_message.as_deref(),
            Some(I18n::t(&app.meta.language, I18nKey::HintDowngraded))
        );
    }

    #[test]
    fn soko_auto_step_solves_level_with_zero_stars_and_no_best_steps() {
        use crate::core::Tier;

        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Artisan;
        let coins_before = app.meta.profile.coins;

        // Intro 1 takes 3 steps via L4 auto-step.
        let _ = app.update(Message::SokoAutoStep);
        assert_eq!(app.sokoban.steps, 1);
        assert_eq!(app.sokoban.max_hint_used, Some(HintLevel::L4));
        let _ = app.update(Message::SokoAutoStep);
        assert_eq!(app.sokoban.steps, 2);
        let _ = app.update(Message::SokoAutoStep);

        assert_eq!(app.sokoban.phase, SokobanPhase::Won);
        assert_eq!(app.meta.profile.coins, coins_before, "L4 is free and earns 0 coins");
        assert!(app.meta.profile.cleared.contains("sokoban_intro_1"));
        assert!(
            !app.meta.profile.stars.contains_key("sokoban_intro_1"),
            "L4 clear awards 0 stars"
        );
        assert_eq!(
            app.meta.best_steps("sokoban_intro_1"),
            None,
            "L4 auto-solve must not record human best_steps"
        );
    }

    #[test]
    fn soko_hint_on_deadlocked_board_reports_dead_end_without_charging() {
        use crate::core::Tier;

        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.tier = Tier::Artisan;
        app.meta.profile.coins = 5;

        // Push box in intro 1 UP from (2,2) to (1,2) against top wall, then walk around?
        // Actually in intro 1, pushing UP puts box at (1,2) with goal at (2,1): top wall prevents
        // ever pushing it down to row 2 -> unsolvable!
        let _ = app.update(Message::SokoMove(Direction::Up));
        let _ = app.update(Message::SokoHint);
        assert_eq!(app.sokoban.hint_level, 0);
        assert_eq!(app.sokoban.hint_box, None);
        assert_eq!(app.sokoban.max_hint_used, None);
        assert_eq!(app.sokoban.hint_count, 0);
        assert_eq!(app.meta.profile.coins, 5, "DeadEnd hint must not charge coins");
        assert_eq!(
            app.sokoban.status_message.as_deref(),
            Some(SokoI18n::t(&app.meta.language, SokoI18nKey::HintDeadEnd))
        );

        // L4 auto-step on the same unsolvable board also reports DeadEnd without moving or setting L4.
        let player_before = app.sokoban.player;
        let _ = app.update(Message::SokoAutoStep);
        assert_eq!(app.sokoban.player, player_before);
        assert_eq!(app.sokoban.max_hint_used, None);
        assert_eq!(
            app.sokoban.status_message.as_deref(),
            Some(SokoI18n::t(&app.meta.language, SokoI18nKey::HintDeadEnd))
        );
    }

    #[test]
    fn soko_playing_toolbar_labels_are_compact_for_single_line_layout() {
        let (hint_en, solve_en, undo_en, redo_en, reset_en, back_en) = soko_toolbar_labels(&Language::English);
        assert_eq!(hint_en, "Hint");
        assert_eq!(solve_en, "Solve Step");
        assert_eq!(undo_en, "Undo");
        assert_eq!(redo_en, "Redo");
        assert_eq!(reset_en, "Reset");
        assert_eq!(back_en, "\u{2190} Home");
        assert!(
            !back_en.contains("Collection"),
            "Back label must stay short so the English toolbar fits one line at 900x600"
        );
        let en_total_chars: usize = [hint_en, solve_en, undo_en, redo_en, reset_en, back_en]
            .iter()
            .map(|s| s.chars().count())
            .sum();
        assert!(
            en_total_chars <= 40,
            "English Sokoban toolbar button text ({en_total_chars} chars) should stay compact for 900px min width"
        );

        let (hint_zh, solve_zh, undo_zh, redo_zh, reset_zh, back_zh) = soko_toolbar_labels(&Language::Chinese);
        assert_eq!(hint_zh, "提示");
        assert_eq!(solve_zh, "单步解法");
        assert_eq!(undo_zh, "撤销");
        assert_eq!(redo_zh, "重做");
        assert_eq!(reset_zh, "重置");
        assert_eq!(back_zh, "\u{2190} 返回");

        // Smoke-render Sokoban playing view in both languages with Best steps populated.
        let mut app = fresh_app();
        app.active_game = GameKind::Sokoban;
        app.soko_phase = SokoShellPhase::InGame;
        app.meta.record_steps(app.sokoban.level_key(), 14);
        app.meta.language = Language::English;
        drop(app.view());
        app.meta.language = Language::Chinese;
        drop(app.view());
    }
}
