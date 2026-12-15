mod core;
mod games;
mod meta;
mod sound;
mod ui;

use core::Language;
use games::sokoban;
use games::tiling;
use meta::MetaState;
use ui::{PuzzleApp, SokoShellPhase};

fn has_smoke_flag(args: &[String]) -> bool {
    args.iter().any(|a| a == "--smoke")
}

fn build_initial_state(cjk_available: bool) -> PuzzleApp {
    let mut tiling = tiling::TilingState::new();
    let mut meta = MetaState::new();
    meta.cjk_available = cjk_available;
    if !cjk_available {
        meta.language = Language::English;
    }
    meta.registry.register(Box::new(tiling::TilingPlugin));
    meta.registry.register(Box::new(games::memory::MemoryPlugin));
    meta.registry.register(Box::new(sokoban::SokobanPlugin));
    let show_tutorial = PuzzleApp::should_show_tutorial();
    if show_tutorial {
        tiling.phase = tiling::GamePhase::Tutorial(tiling::TutorialStep::Welcome);
    }
    PuzzleApp {
        tiling,
        memory: games::memory::MemoryState::new(),
        memory_last_tick: None,
        memory_status: None,
        sokoban: sokoban::SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists"),
        soko_phase: SokoShellPhase::LevelSelection,
        soko_start_time: None,
        active_game: core::GameKind::Tiling,
        on_home: !show_tutorial,
        meta,
        checkin_bonus: 0,
        pattern_select: false,
        show_settings: false,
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
        .theme(|_| iced::Theme::Dark)
        .subscription(PuzzleApp::subscription)
        .window(iced::window::Settings {
            size: iced::Size::new(1000.0, 640.0),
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

    app.run_with(move || {
        let mut state = build_initial_state(cjk_available);
        state.run_startup_checkin();
        (state, iced::Task::none())
    })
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
    fn build_initial_state_registers_tiling_and_sokoban() {
        let app = build_initial_state(false);
        assert!(app.meta.registry.get(core::GameKind::Tiling).is_some());
        let sokoban = app
            .meta
            .registry
            .get(core::GameKind::Sokoban)
            .expect("Sokoban plugin must be registered");
        assert_eq!(sokoban.display_name(), "推箱仓库 / Sokoban");
        assert_eq!(sokoban.level_list().len(), 12);
        assert_eq!(app.meta.registry.all().count(), 3, "Tiling + Memory + Sokoban");
        assert_eq!(app.on_home, !PuzzleApp::should_show_tutorial());
        assert_eq!(app.soko_phase, ui::SokoShellPhase::LevelSelection);
    }
}
