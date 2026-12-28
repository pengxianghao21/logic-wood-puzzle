// Four-Card Wooden Box Collection Home screen view and navigation handlers.

use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Background, Border, Element, Length};

use crate::core::{GameKind, Language};
use crate::games::memory::{MemoryDifficulty, MemoryPhase};
use crate::games::sokoban;
use crate::games::sudoku::{self, SudokuPhase};
use crate::games::tiling::{self, GameMode, GamePhase, I18n, I18nKey, TilingState};

use super::svg_assets::{game_emblem_svg, themed_icon, UiIcon};
use super::{theme, type_scale, Message, PuzzleApp, SokoShellPhase};

const PLAYABLE_GAMES: [GameKind; 4] = [GameKind::Tiling, GameKind::Memory, GameKind::Sokoban, GameKind::Sudoku];

/// Stampable Memory Match difficulties in progression order.
const STAMPABLE_MEMORY_DIFFICULTIES: [MemoryDifficulty; 4] = [
    MemoryDifficulty::Beginner,
    MemoryDifficulty::Easy,
    MemoryDifficulty::Medium,
    MemoryDifficulty::Hard,
];

impl PuzzleApp {
    /// Compute `(stamped_count, total_levels, earned_stars)` for a game kind
    /// against its actual v0.5 persisted profile level keys.
    ///
    /// - `Tiling`: 25 built-in stampable keys (`"full"` + all 24 `all_stages()` keys;
    ///   stages 0..5 share `"ladder_Level1..5"` so there is zero double-counting).
    /// - `Memory`: 4 Solo difficulty keys (`memory_beginner..hard`).
    /// - `Sokoban`: all 54 built-in `sokoban::level::library()` keys.
    /// - `Sudoku`: all 18 built-in `sudoku::level::library()` keys.
    fn game_stamp_progress(&self, kind: GameKind) -> (usize, usize, u32) {
        let keys: Vec<String> = match kind {
            GameKind::Tiling => {
                let mut v = Vec::with_capacity(tiling::STAGE_COUNT + 1);
                v.push(TilingState::mode_key(&GameMode::FullBoard));
                for stage in tiling::all_stages() {
                    v.push(stage.key.to_string());
                }
                v
            }
            GameKind::Memory => STAMPABLE_MEMORY_DIFFICULTIES
                .iter()
                .map(|d| d.key().to_string())
                .collect(),
            GameKind::Sokoban => sokoban::level::library().into_iter().map(|l| l.key).collect(),
            GameKind::Sudoku => sudoku::level::library().into_iter().map(|l| l.key).collect(),
        };
        let total = keys.len();
        let stamped = keys.iter().filter(|k| self.meta.profile.has_stamp(k)).count();
        let stars: u32 = keys.iter().map(|k| u32::from(self.meta.profile.stars_for(k))).sum();
        (stamped, total, stars)
    }

    pub(super) fn view_collection_home(&self) -> Element<'_, Message> {
        let lang = &self.meta.language;
        let mat = self.meta.material;
        let p = theme::palette_for_material(mat);
        let ts = type_scale(self.meta.tier);

        let top_bar = self.view_workshop_top_bar();

        let workshop_tagline = match lang {
            Language::Chinese => "阳光手作益智木盒 · 选择一盒开始解谜",
            Language::English => "Sunlit Craft Workshop · Pick a Wooden Puzzle Box",
        };
        let play_cta_label = match lang {
            Language::Chinese => "打开木盒",
            Language::English => "Open Box",
        };

        let mut cards_row = row![].spacing(12).align_y(Alignment::Center);
        for kind in PLAYABLE_GAMES {
            let title = localized_game_title(lang, kind);
            let subtitle = localized_game_subtitle(lang, kind);
            let (stamped, total, stars) = self.game_stamp_progress(kind);
            let progress_str = if total > 0 {
                format!("{stamped}/{total} \u{00B7} {stars}\u{2605}")
            } else {
                format!("{stars}\u{2605}")
            };

            let progress_badge = container(
                row![
                    themed_icon(UiIcon::Stamp, 14.0, p.accent_gold),
                    text(progress_str).size(13).color(p.ink_primary),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([3, 10])
            .style(theme::stamp_badge_style_mat(mat));

            let cta_pill = container(text(play_cta_label).size(ts.body).color(p.ink_on_accent))
                .width(Length::Fill)
                .height(Length::Fixed(48.0))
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
                });

            let card_body = column![
                game_emblem_svg(kind, 64.0),
                text(title).size(ts.h2 - 2.0).color(p.ink_primary),
                text(subtitle).size(13).color(p.ink_secondary),
                progress_badge,
                cta_pill,
            ]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fill);

            let card_btn = button(card_body)
                .width(Length::FillPortion(1))
                .padding([10, 10])
                .style(theme::card_button_mat(mat))
                .on_press(Message::SelectGame(kind));

            cards_row = cards_row.push(card_btn);
        }

        let cards_container = container(cards_row)
            .max_width(960.0)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center);

        let mut center_col = column![
            column![
                text(I18n::t(lang, I18nKey::Title))
                    .size(ts.display - 4.0)
                    .color(p.ink_primary),
                text(workshop_tagline).size(ts.caption + 2.0).color(p.ink_secondary),
            ]
            .spacing(2)
            .align_x(Alignment::Center),
            cards_container,
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .width(Length::Fill);

        if self.has_save_file() {
            let resume_hint = match lang {
                Language::Chinese => "继续上次未完成的木块拼图",
                Language::English => "Resume saved Tiling Puzzle",
            };
            let resume_btn = button(
                row![
                    text(I18n::t(lang, I18nKey::Continue))
                        .size(ts.body)
                        .color(p.ink_on_accent),
                    text(format!("\u{00B7}  {resume_hint}"))
                        .size(ts.caption)
                        .color(p.ink_on_accent),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(48.0))
            .padding([8, 24])
            .style(theme::primary_button_mat(mat))
            .on_press(Message::LoadGame);
            center_col = center_col.push(resume_btn);
        }

        center_col = center_col.push(self.view_tier_selector());

        let body = container(
            container(center_col)
                .width(Length::Fill)
                .padding([2, 12])
                .align_x(iced::alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center);

        let page = column![top_bar, body]
            .spacing(6)
            .padding([10, 14])
            .width(Length::Fill)
            .height(Length::Fill);

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::tabletop_page_style_mat(mat))
            .into()
    }

    pub(super) fn handle_select_game(&mut self, kind: GameKind) {
        self.cancel_active_solver();
        self.cancel_tiling_drag();
        self.tiling.solution_anim = None;
        self.memory_last_tick = None;
        self.memory_status = None;
        self.last_meta_delta = None;
        self.pattern_select = false;
        self.ladder_select = false;
        self.blueprint_editor_open = false;
        self.on_collection = false;
        self.show_material_picker = false;
        self.active_game = kind;
        self.on_home = false;
        match kind {
            GameKind::Memory => self.memory.phase = MemoryPhase::DifficultySelection,
            GameKind::Tiling => self.tiling.phase = GamePhase::ModeSelection,
            GameKind::Sokoban => self.soko_phase = SokoShellPhase::LevelSelection,
            GameKind::Sudoku => {
                self.sudoku.phase = SudokuPhase::LevelSelection;
                self.sudoku_phase = SudokuPhase::LevelSelection;
            }
        }
    }

    pub(super) fn handle_back_to_home(&mut self) {
        self.cancel_active_solver();
        self.cancel_tiling_drag();
        self.tiling.solution_anim = None;
        self.tiling.show_deadlock_nudge = false;
        self.memory_last_tick = None;
        self.memory_status = None;
        self.last_meta_delta = None;
        self.pattern_select = false;
        self.ladder_select = false;
        self.blueprint_editor_open = false;
        self.on_collection = false;
        self.show_settings = false;
        self.show_material_picker = false;
        self.meta.show_help = false;
        self.meta.show_break_reminder = false;
        self.on_home = true;
    }

    pub(super) fn handle_load_game(&mut self) {
        if self.tiling.load_game(&mut self.meta) {
            self.active_game = GameKind::Tiling;
            self.last_meta_delta = None;
            self.pattern_select = false;
            self.ladder_select = false;
            self.blueprint_editor_open = false;
            self.on_collection = false;
            self.show_material_picker = false;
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
        (Language::Chinese, GameKind::Sudoku) => "木刻数独",
        (Language::English, GameKind::Sudoku) => "Wood Sudoku",
    }
}

/// Concise 1-line subtitle displayed on each Collection Home wooden box card.
pub(super) fn localized_game_subtitle(lang: &Language, kind: GameKind) -> &'static str {
    match (lang, kind) {
        (Language::Chinese, GameKind::Tiling) => "24 关 · 每日与蓝图编辑",
        (Language::English, GameKind::Tiling) => "24 stages · Daily & Editor",
        (Language::Chinese, GameKind::Memory) => "15 木刻图腾 · 单双人",
        (Language::English, GameKind::Memory) => "15 totems · Solo & 2P",
        (Language::Chinese, GameKind::Sokoban) => "54 关推箱 · 扩展关卡包",
        (Language::English, GameKind::Sokoban) => "54 stages & level packs",
        (Language::Chinese, GameKind::Sudoku) => "18 关 · 4\u{00D7}4 / 6\u{00D7}6 / 9\u{00D7}9",
        (Language::English, GameKind::Sudoku) => "18 puzzles · 4\u{00D7}4 to 9\u{00D7}9",
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fresh_app, fresh_app_with_dir, TempTestDir};
    use super::*;
    use crate::games::tiling::{GameMode, TilingState};
    use crate::meta::DesktopMaterial;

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
    fn select_game_sudoku_enters_level_selection() {
        let mut app = fresh_app();
        app.on_home = true;
        app.active_game = GameKind::Tiling;
        let _ = app.update(Message::SelectGame(GameKind::Sudoku));
        assert!(!app.on_home, "SelectGame(Sudoku) must leave home");
        assert_eq!(app.active_game, GameKind::Sudoku);
        assert_eq!(app.sudoku_phase, SudokuPhase::LevelSelection);
    }

    #[test]
    fn collection_home_shows_all_four_playable_games() {
        let mut app = fresh_app();
        app.meta.registry = crate::meta::registry::Registry::new();
        app.meta.registry.register(Box::new(crate::games::tiling::TilingPlugin));
        app.meta.registry.register(Box::new(crate::games::memory::MemoryPlugin));
        app.meta
            .registry
            .register(Box::new(crate::games::sokoban::SokobanPlugin));
        app.meta.registry.register(Box::new(crate::games::sudoku::SudokuPlugin));
        let count = app.meta.registry.all().count();
        assert_eq!(count, 4, "registry must list all four playable games");
        assert_eq!(PLAYABLE_GAMES.len(), 4, "Home displays all 4 wooden box cards");
        assert!(PLAYABLE_GAMES.contains(&GameKind::Sudoku));
    }

    #[test]
    fn newly_registered_game_auto_appears_in_registry() {
        let mut registry = crate::meta::registry::Registry::new();
        registry.register(Box::new(crate::games::tiling::TilingPlugin));
        assert_eq!(registry.all().count(), 1);
        registry.register(Box::new(crate::games::memory::MemoryPlugin));
        assert_eq!(registry.all().count(), 2);
    }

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

    #[test]
    fn back_to_home_clears_stale_ui_flags() {
        let mut app = fresh_app();
        app.pattern_select = true;
        app.ladder_select = true;
        app.show_settings = true;
        app.show_material_picker = true;
        let _ = app.update(Message::BackToHome);
        assert!(app.on_home);
        assert!(!app.pattern_select, "pattern_select must clear on BackToHome");
        assert!(!app.ladder_select, "ladder_select must clear on BackToHome");
        assert!(!app.show_settings, "show_settings must clear on BackToHome");
        assert!(
            !app.show_material_picker,
            "show_material_picker must clear on BackToHome"
        );
    }

    #[test]
    fn home_game_titles_and_all_four_materials_render_cleanly() {
        assert_eq!(localized_game_title(&Language::Chinese, GameKind::Tiling), "木块拼图");
        assert_eq!(localized_game_title(&Language::Chinese, GameKind::Memory), "记忆翻牌");
        assert_eq!(localized_game_title(&Language::Chinese, GameKind::Sokoban), "推箱仓库");
        assert_eq!(localized_game_title(&Language::Chinese, GameKind::Sudoku), "木刻数独");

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
            "Wood Sudoku"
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

        // Smoke-render Collection Home across all 4 craft materials and both languages.
        let mut app = fresh_app();
        app.meta.registry.register(Box::new(crate::games::tiling::TilingPlugin));
        app.meta.registry.register(Box::new(crate::games::memory::MemoryPlugin));
        app.meta
            .registry
            .register(Box::new(crate::games::sokoban::SokobanPlugin));
        app.meta.registry.register(Box::new(crate::games::sudoku::SudokuPlugin));
        app.on_home = true;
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
    fn home_card_stamp_progress_tracks_real_persisted_level_keys() {
        let mut app = fresh_app();
        // Initially empty across all four playable games with exact v0.5 built-in stampable totals.
        assert_eq!(app.game_stamp_progress(GameKind::Tiling), (0, 25, 0));
        assert_eq!(app.game_stamp_progress(GameKind::Memory), (0, 4, 0));
        assert_eq!(app.game_stamp_progress(GameKind::Sokoban), (0, 54, 0));
        assert_eq!(app.game_stamp_progress(GameKind::Sudoku), (0, 18, 0));

        // Seed completed stamps & stars using the exact persisted keys written on win.
        app.meta.profile.cleared.insert("ladder_Level1".into());
        app.meta.profile.stars.insert("ladder_Level1".into(), 3);
        app.meta.profile.cleared.insert("tiling_stage_06".into());
        app.meta.profile.stars.insert("tiling_stage_06".into(), 2);
        // FreePlay key is never counted in Tiling's 25 built-in stampable challenge keys.
        app.meta.profile.cleared.insert("free".into());
        app.meta.profile.stars.insert("free".into(), 3);

        app.meta.profile.cleared.insert("memory_beginner".into());
        app.meta.profile.stars.insert("memory_beginner".into(), 2);

        app.meta.profile.cleared.insert("sokoban_intro_1".into());
        app.meta.profile.stars.insert("sokoban_intro_1".into(), 3);
        app.meta.profile.cleared.insert("sokoban_advanced_14".into());
        app.meta.profile.stars.insert("sokoban_advanced_14".into(), 3);

        app.meta.profile.cleared.insert("sudoku_4x4_1".into());
        app.meta.profile.stars.insert("sudoku_4x4_1".into(), 3);
        app.meta.profile.cleared.insert("sudoku_9x9_6".into());
        app.meta.profile.stars.insert("sudoku_9x9_6".into(), 2);

        assert_eq!(app.game_stamp_progress(GameKind::Tiling), (2, 25, 5));
        assert_eq!(app.game_stamp_progress(GameKind::Memory), (1, 4, 2));
        assert_eq!(app.game_stamp_progress(GameKind::Sokoban), (2, 54, 6));
        assert_eq!(app.game_stamp_progress(GameKind::Sudoku), (2, 18, 5));

        // Completing Tiling FullBoard ("full") also counts toward Tiling's 25 stampable levels.
        app.meta.profile.cleared.insert("full".into());
        app.meta.profile.stars.insert("full".into(), 2);
        assert_eq!(app.game_stamp_progress(GameKind::Tiling), (3, 25, 7));
    }
}
