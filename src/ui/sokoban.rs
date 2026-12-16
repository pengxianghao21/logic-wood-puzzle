// Sokoban views, update handlers, and input message mapping.

use std::time::Instant;

use iced::widget::{button, canvas, column, container, row, scrollable, text, Canvas};
use iced::{Element, Length};

use crate::core::{CompletionReport, Language, ProgressionSink};
use crate::games::sokoban::i18n::I18n as SokoI18n;
use crate::games::sokoban::i18n::I18nKey as SokoI18nKey;
use crate::games::sokoban::level::{Difficulty as SokoDifficulty, Direction};
use crate::games::sokoban::state::{MoveOutcome, SokobanPhase};
use crate::games::sokoban::{self, SokobanState};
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

    pub(super) fn handle_soko_back_to_levels(&mut self) {
        self.soko_phase = SokoShellPhase::LevelSelection;
    }

    /// Record a Sokoban completion into both `best_steps` and `ProgressionSink::complete_level`.
    fn complete_sokoban_level(&mut self) {
        let elapsed_secs = self
            .soko_start_time
            .map(|start| start.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        let key = self.sokoban.level_key().to_string();
        self.meta.record_steps(&key, self.sokoban.steps);
        let report = CompletionReport {
            level_key: key,
            elapsed_secs,
            hint_count: self.sokoban.hint_count,
            hint_max: None,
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
            .map(|b| format!("   {}: {b}", SokoI18n::t(lang, SokoI18nKey::Best)))
            .unwrap_or_default();
        let stats = format!(
            "{}: {}   {}: {}{}",
            SokoI18n::t(lang, SokoI18nKey::Steps),
            self.sokoban.steps,
            SokoI18n::t(lang, SokoI18nKey::Par),
            self.sokoban.par().unwrap_or(0),
            best_part,
        );
        let undo_label = format!("\u{21A9} {}", SokoI18n::t(lang, SokoI18nKey::Undo));
        let redo_label = format!("\u{21AA} {}", SokoI18n::t(lang, SokoI18nKey::Redo));
        let reset_label = format!("\u{1F504} {}", SokoI18n::t(lang, SokoI18nKey::Reset));
        let back_label = format!("\u{2190} {}", I18n::t(lang, I18nKey::BackToHome));

        let header = row![
            text(SokoI18n::t(lang, SokoI18nKey::Title)).size(18).color(TEXT_CREAM),
            text(stats).size(14).color(TEXT_CREAM),
            button(text(undo_label).size(13))
                .padding([6, 12])
                .on_press(Message::SokoUndo),
            button(text(redo_label).size(13))
                .padding([6, 12])
                .on_press(Message::SokoRedo),
            button(text(reset_label).size(13))
                .padding([6, 12])
                .on_press(Message::SokoReset),
            button(text(back_label).size(13))
                .padding([6, 12])
                .on_press(Message::BackToHome),
            btn_lang_button(lang, self.meta.cjk_available),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        let cw = self.sokoban_canvas_width();
        let ch = self.sokoban_canvas_height();
        let game_canvas: Canvas<&PuzzleApp, Message> = canvas(self as &PuzzleApp)
            .width(Length::Fixed(cw))
            .height(Length::Fixed(ch));

        let controls = text(SokoI18n::t(lang, SokoI18nKey::Controls))
            .size(12)
            .color(TEXT_MUTED);

        let deadlock_banner: Element<'_, Message> = if !self.sokoban.deadlocked_boxes().is_empty() {
            text(format!("\u{26A0} {}", SokoI18n::t(lang, SokoI18nKey::DeadlockWarn)))
                .size(14)
                .color(TEXT_ERROR)
                .into()
        } else {
            text("").size(12).into()
        };

        let content = column![header, controls, deadlock_banner, game_canvas]
            .spacing(8)
            .padding(20);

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
        let stars = self
            .meta
            .profile
            .stars
            .get(self.sokoban.level_key())
            .copied()
            .unwrap_or(3);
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
}
