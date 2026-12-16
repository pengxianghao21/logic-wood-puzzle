// Collection Home screen view and navigation handlers.

use iced::widget::{button, column, container, scrollable, text};
use iced::{Element, Length};

use crate::core::{GameKind, Language};
use crate::games::memory::MemoryPhase;
use crate::games::tiling::{GamePhase, I18n, I18nKey};

use super::{btn_lang_button, dark_wood_page_style, Message, PuzzleApp, SokoShellPhase, TEXT_CREAM, TEXT_MUTED};

impl PuzzleApp {
    pub(super) fn view_collection_home(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let meta_bar = self.view_meta_hud();

        let mut content = column![
            text(I18n::t(lang, I18nKey::Title)).size(36).color(TEXT_CREAM),
            meta_bar,
            text(I18n::t(lang, I18nKey::SelectGame)).size(17).color(TEXT_CREAM),
        ]
        .spacing(12)
        .align_x(iced::Alignment::Center);

        let levels_label = I18n::t(lang, I18nKey::Levels);
        for plugin in self.meta.registry.all() {
            let name = localized_game_title(lang, plugin.id());
            let n = plugin.level_list().len();
            let detail = format!("{n} {levels_label}");
            let btn = button(
                column![text(name).size(18), text(detail).size(13).color(TEXT_CREAM)]
                    .spacing(2)
                    .align_x(iced::Alignment::Center),
            )
            .padding([12, 36])
            .on_press(Message::SelectGame(plugin.id()));
            content = content.push(btn);
        }

        // Sudoku is forward-declared in GameKind; display as planned/disabled instead of falling through.
        let sudoku_label = localized_game_title(lang, GameKind::Sudoku);
        content = content.push(button(text(sudoku_label).size(14).color(TEXT_MUTED)).padding([8, 28]));

        if self.has_save_file() {
            content = content.push(
                button(text(I18n::t(lang, I18nKey::Continue)).size(15))
                    .padding([8, 24])
                    .on_press(Message::LoadGame),
            );
        }

        content = content.push(btn_lang_button(lang, self.meta.cjk_available));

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

    pub(super) fn handle_select_game(&mut self, kind: GameKind) {
        self.cancel_active_solver();
        self.tiling.solution_anim = None;
        self.memory_last_tick = None;
        self.memory_status = None;
        self.pattern_select = false;
        self.ladder_select = false;
        if kind == GameKind::Sudoku {
            // Sudoku is planned (not yet implemented); stay on home instead of falling through.
            self.on_home = true;
            return;
        }
        self.active_game = kind;
        self.on_home = false;
        match kind {
            GameKind::Memory => self.memory.phase = MemoryPhase::DifficultySelection,
            GameKind::Tiling => self.tiling.phase = GamePhase::ModeSelection,
            GameKind::Sokoban => self.soko_phase = SokoShellPhase::LevelSelection,
            GameKind::Sudoku => unreachable!(),
        }
    }

    pub(super) fn handle_back_to_home(&mut self) {
        self.cancel_active_solver();
        self.tiling.solution_anim = None;
        self.memory_last_tick = None;
        self.memory_status = None;
        self.pattern_select = false;
        self.ladder_select = false;
        self.show_settings = false;
        self.on_home = true;
    }

    pub(super) fn handle_load_game(&mut self) {
        if self.tiling.load_game(&mut self.meta) {
            self.active_game = GameKind::Tiling;
            self.pattern_select = false;
            self.ladder_select = false;
            self.on_home = false;
        }
    }
}

/// Localized game title matching the active UI language (avoids mixed-language Home buttons).
pub(super) fn localized_game_title(lang: &Language, kind: GameKind) -> &'static str {
    match (lang, kind) {
        (Language::Chinese, GameKind::Tiling) => "木块拼图",
        (Language::English, GameKind::Tiling) => "Tiling Puzzle",
        (Language::Chinese, GameKind::Memory) => "记忆翻牌",
        (Language::English, GameKind::Memory) => "Memory Match",
        (Language::Chinese, GameKind::Sokoban) => "推箱仓库",
        (Language::English, GameKind::Sokoban) => "Sokoban",
        (Language::Chinese, GameKind::Sudoku) => "数独 (敬请期待)",
        (Language::English, GameKind::Sudoku) => "Sudoku (Coming Soon)",
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fresh_app, fresh_app_with_dir, TempTestDir};
    use super::*;
    use crate::games::tiling::{GameMode, TilingState};

    #[test]
    fn back_to_home_sets_on_home_true() {
        let mut app = fresh_app();
        app.on_home = false;
        let _ = app.update(Message::BackToHome);
        assert!(app.on_home, "BackToHome must set on_home=true");
    }

    #[test]
    fn select_game_tiling_enters_mode_selection() {
        let mut app = fresh_app();
        app.on_home = true;
        let _ = app.update(Message::SelectGame(GameKind::Tiling));
        assert!(!app.on_home, "SelectGame must leave home");
        assert_eq!(app.active_game, GameKind::Tiling);
        assert_eq!(app.tiling.phase, GamePhase::ModeSelection);
    }

    #[test]
    fn select_game_sokoban_enters_level_selection() {
        let mut app = fresh_app();
        app.on_home = true;
        let _ = app.update(Message::SelectGame(GameKind::Sokoban));
        assert!(!app.on_home);
        assert_eq!(app.active_game, GameKind::Sokoban);
        assert_eq!(app.soko_phase, SokoShellPhase::LevelSelection);
    }

    #[test]
    fn select_game_sudoku_stays_on_home() {
        let mut app = fresh_app();
        app.on_home = true;
        app.active_game = GameKind::Tiling;
        let _ = app.update(Message::SelectGame(GameKind::Sudoku));
        assert!(app.on_home, "Sudoku must stay on home while planned");
        assert_ne!(app.active_game, GameKind::Sudoku);
    }

    #[test]
    fn collection_home_shows_all_registered_games() {
        let mut app = fresh_app();
        app.meta.registry = crate::meta::registry::Registry::new();
        app.meta.registry.register(Box::new(crate::games::tiling::TilingPlugin));
        app.meta.registry.register(Box::new(crate::games::memory::MemoryPlugin));
        app.meta
            .registry
            .register(Box::new(crate::games::sokoban::SokobanPlugin));
        let count = app.meta.registry.all().count();
        assert_eq!(count, 3, "registry must list all three games");
    }

    #[test]
    fn newly_registered_game_auto_appears_in_registry() {
        let mut registry = crate::meta::registry::Registry::new();
        registry.register(Box::new(crate::games::tiling::TilingPlugin));
        assert_eq!(registry.all().count(), 1);
        registry.register(Box::new(crate::games::memory::MemoryPlugin));
        assert_eq!(registry.all().count(), 2);
    }

    // Regression (reviewer must-fix #1): LoadGame from collection home loaded
    // the save into TilingState but left on_home=true, so the user was stuck
    // on the home screen. Uses an isolated temp dir so tests never touch real user saves.
    #[test]
    fn load_game_from_home_leaves_home_on_success() {
        let dir = TempTestDir::new("load-home");

        // Case 1: no save exists -> LoadGame keeps user on home.
        let mut empty_app = fresh_app_with_dir(Some(dir.path()));
        empty_app.tiling = TilingState::new();
        empty_app.active_game = GameKind::Sokoban;
        empty_app.on_home = true;
        let _ = empty_app.update(Message::LoadGame);
        assert!(empty_app.on_home, "LoadGame must stay home when no save exists");
        assert_ne!(empty_app.tiling.phase, GamePhase::Playing);

        // Case 2: save exists in temp dir -> LoadGame leaves home and routes to Tiling.
        let mut writer = fresh_app_with_dir(Some(dir.path()));
        writer.tiling.start_game(GameMode::FullBoard);
        writer.tiling.save_game(&writer.meta);
        assert!(writer.has_save_file(), "save.json should exist in temp dir");

        let mut app = fresh_app_with_dir(Some(dir.path()));
        app.tiling = TilingState::new();
        app.active_game = GameKind::Sokoban;
        app.on_home = true;
        let _ = app.update(Message::LoadGame);
        assert!(!app.on_home, "LoadGame must leave home on successful load");
        assert_eq!(app.active_game, GameKind::Tiling);
        assert_eq!(app.tiling.phase, GamePhase::Playing);
    }

    // Reviewer should-fix #2: returning to collection home must clear stale
    // UI flags (pattern_select / show_settings) so they don't leak across games.
    #[test]
    fn back_to_home_clears_stale_ui_flags() {
        let mut app = fresh_app();
        app.pattern_select = true;
        app.ladder_select = true;
        app.show_settings = true;
        let _ = app.update(Message::BackToHome);
        assert!(app.on_home);
        assert!(!app.pattern_select, "pattern_select must clear on BackToHome");
        assert!(!app.ladder_select, "ladder_select must clear on BackToHome");
        assert!(!app.show_settings, "show_settings must clear on BackToHome");
    }

    #[test]
    fn home_game_titles_are_localized_without_mixing_languages() {
        assert_eq!(localized_game_title(&Language::Chinese, GameKind::Tiling), "木块拼图");
        assert_eq!(localized_game_title(&Language::Chinese, GameKind::Memory), "记忆翻牌");
        assert_eq!(localized_game_title(&Language::Chinese, GameKind::Sokoban), "推箱仓库");
        assert_eq!(
            localized_game_title(&Language::Chinese, GameKind::Sudoku),
            "数独 (敬请期待)"
        );

        assert_eq!(
            localized_game_title(&Language::English, GameKind::Tiling),
            "Tiling Puzzle"
        );
        assert_eq!(
            localized_game_title(&Language::English, GameKind::Memory),
            "Memory Match"
        );
        assert_eq!(localized_game_title(&Language::English, GameKind::Sokoban), "Sokoban");
        assert_eq!(
            localized_game_title(&Language::English, GameKind::Sudoku),
            "Sudoku (Coming Soon)"
        );

        for kind in [GameKind::Tiling, GameKind::Memory, GameKind::Sokoban, GameKind::Sudoku] {
            let zh = localized_game_title(&Language::Chinese, kind);
            assert!(
                !zh.chars().any(|c| c.is_ascii_alphabetic()),
                "Chinese Home title must not mix English letters: {zh}"
            );
            let en = localized_game_title(&Language::English, kind);
            assert!(en.is_ascii(), "English Home title must be pure ASCII: {en}");
        }

        // Smoke-render Collection Home in both languages with all plugins registered.
        let mut app = fresh_app();
        app.meta.registry.register(Box::new(crate::games::tiling::TilingPlugin));
        app.meta.registry.register(Box::new(crate::games::memory::MemoryPlugin));
        app.meta
            .registry
            .register(Box::new(crate::games::sokoban::SokobanPlugin));
        app.on_home = true;
        app.meta.language = Language::Chinese;
        drop(app.view());
        app.meta.language = Language::English;
        drop(app.view());
    }
}
