mod core;
mod games;
mod meta;
mod sound;
mod ui;

use games::sokoban;
use games::sudoku;
use games::tiling;
use meta::MetaState;
use ui::{CollectionTab, PuzzleApp, SokoSelectTab, SokoShellPhase};

const DEFAULT_WINDOW_WIDTH: f32 = 1000.0;
const DEFAULT_WINDOW_HEIGHT: f32 = 640.0;

fn has_smoke_flag(args: &[String]) -> bool {
    args.iter().any(|a| a == "--smoke")
}

fn build_initial_state(cjk_available: bool) -> PuzzleApp {
    let tiling = tiling::TilingState::new();
    let mut meta = MetaState::new_with_cjk(cjk_available);
    meta.registry.register(Box::new(tiling::TilingPlugin));
    meta.registry.register(Box::new(games::memory::MemoryPlugin));
    meta.registry.register(Box::new(sokoban::SokobanPlugin));
    meta.registry.register(Box::new(sudoku::SudokuPlugin));
    let (soko_packs, soko_pack_errors) = ui::reload_soko_packs(meta.data_dir.as_deref());
    let (saved_blueprints, saved_blueprint_errors) = ui::reload_saved_blueprints(meta.data_dir.as_deref());
    let mut sudoku_state = sudoku::SudokuState::from_key("sudoku_4x4_1").expect("sudoku 4x4 1 exists");
    sudoku_state.phase = sudoku::SudokuPhase::LevelSelection;
    PuzzleApp {
        tiling,
        memory: games::memory::MemoryState::new(),
        memory_last_tick: None,
        memory_status: None,
        sokoban: sokoban::SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists"),
        soko_phase: SokoShellPhase::LevelSelection,
        soko_start_time: None,
        soko_select_tab: SokoSelectTab::Chapter(sokoban::level::Difficulty::Intro),
        soko_packs,
        soko_pack_errors,
        soko_active_pack: None,
        sudoku: sudoku_state,
        sudoku_phase: sudoku::SudokuPhase::LevelSelection,
        sudoku_size_tab: sudoku::SudokuSize::Mini4x4,
        sudoku_start_time: None,
        active_game: core::GameKind::Tiling,
        on_home: true,
        on_collection: false,
        collection_tab: CollectionTab::StampMap,
        meta,
        last_meta_delta: None,
        window_size: iced::Size::new(DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT),
        pattern_select: false,
        ladder_select: false,
        blueprint_editor_open: false,
        blueprint_editor: tiling::BlueprintEditorState::new(),
        blueprint_import_path: String::new(),
        saved_blueprints,
        saved_blueprint_errors,
        show_settings: false,
        show_material_picker: false,
        tiling_stage_chapter: tiling::StageChapter::WorkshopBasics,
        tiling_creative_category: None,
        solver_task: None,
        solver_token_seq: 0,
    }
}

fn load_cjk_font() -> Option<(Vec<u8>, &'static str)> {
    let candidates: &[(&str, &str)] = &[
        ("/System/Library/Fonts/PingFang.ttc", "PingFang SC"),
        ("/System/Library/Fonts/STHeiti Light.ttc", "STHeiti"),
        ("/System/Library/Fonts/Hiragino Sans GB.ttc", "Hiragino Sans GB"),
        (
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "Noto Sans CJK SC",
        ),
        ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", "Noto Sans CJK SC"),
        (
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            "Noto Sans CJK SC",
        ),
        (
            "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
            "Droid Sans Fallback",
        ),
        ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", "WenQuanYi Zen Hei"),
        ("C:\\Windows\\Fonts\\msyh.ttc", "Microsoft YaHei"),
        ("C:\\Windows\\Fonts\\simsun.ttc", "SimSun"),
        ("C:\\Windows\\Fonts\\simhei.ttf", "SimHei"),
    ];
    for (path, name) in candidates {
        if let Ok(data) = std::fs::read(path) {
            return Some((data, name));
        }
    }
    None
}

fn main() -> Result<(), iced::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if has_smoke_flag(&args) {
        let _app = build_initial_state(load_cjk_font().is_some());
        println!("smoke: core state constructed OK");
        return Ok(());
    }

    let font_info = load_cjk_font();
    let cjk_available = font_info.is_some();

    let mut app = iced::application(PuzzleApp::title, PuzzleApp::update, PuzzleApp::view)
        .theme(|state| ui::theme::iced_theme_for_material(state.meta.material))
        .subscription(PuzzleApp::subscription)
        .window(iced::window::Settings {
            size: iced::Size::new(DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT),
            min_size: Some(iced::Size::new(900.0, 600.0)),
            ..Default::default()
        });

    if let Some((font_data, family_name)) = font_info {
        ui::set_cjk_font_family(family_name);
        let font_data: &'static [u8] = Box::leak(font_data.into_boxed_slice());
        app = app.font(font_data).default_font(iced::Font {
            family: iced::font::Family::Name(family_name),
            ..iced::Font::DEFAULT
        });
    }

    app.run_with(move || (build_initial_state(cjk_available), iced::Task::none()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_flag_detection() {
        assert!(!has_smoke_flag(&[]));
        assert!(has_smoke_flag(&["--smoke".to_string()]));
        assert!(has_smoke_flag(&["other".to_string(), "--smoke".to_string()]));
        assert!(!has_smoke_flag(&["--smoke-test".to_string()]));
        assert!(!has_smoke_flag(&["--verbose".to_string()]));
    }

    #[test]
    fn build_initial_state_registers_games_and_starts_directly_on_home() {
        let app = build_initial_state(false);
        assert!(app.meta.registry.get(core::GameKind::Tiling).is_some());
        let sokoban = app
            .meta
            .registry
            .get(core::GameKind::Sokoban)
            .expect("Sokoban plugin must be registered");
        assert_eq!(sokoban.display_name(), "推箱仓库 / Sokoban");
        assert_eq!(sokoban.level_list().len(), 54);
        let sudoku = app
            .meta
            .registry
            .get(core::GameKind::Sudoku)
            .expect("Sudoku plugin must be registered");
        assert_eq!(sudoku.display_name(), "Wood Sudoku");
        assert_eq!(sudoku.level_list().len(), 18);
        assert_eq!(app.meta.registry.all().count(), 4, "Tiling + Memory + Sokoban + Sudoku");
        assert!(
            app.on_home,
            "v0.5 startup must land directly on Collection Home (never ambush with 5-page tutorial)"
        );
        assert!(!app.on_collection);
        assert!(!app.blueprint_editor_open);
        assert_eq!(
            app.tiling.phase,
            tiling::GamePhase::ModeSelection,
            "initial tiling phase must be ModeSelection, not Tutorial"
        );
        assert_eq!(app.soko_phase, ui::SokoShellPhase::LevelSelection);
        assert_eq!(app.sudoku_phase, sudoku::SudokuPhase::LevelSelection);
        assert!(app.last_meta_delta.is_none());
    }
}
