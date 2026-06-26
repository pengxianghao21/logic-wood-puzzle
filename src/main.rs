mod block;
mod board;
mod game;
mod solver;
mod sound;
mod ui;

use game::Language;
use ui::PuzzleApp;

/// Returns true if `--smoke` is present in the given arg list.
///
/// `--smoke` is a CI self-check: construct the core game state and exit 0
/// immediately, bypassing GPU/window init. Used by the linux-smoke CI job to
/// verify the binary links and core state construction succeeds without a
/// real display — a real Rust panic (exit 101) is surfaced as a failure
/// instead of being masked as a "headless CI limitation".
fn has_smoke_flag(args: &[String]) -> bool {
    args.iter().any(|a| a == "--smoke")
}

/// Build the initial `PuzzleApp` (game state + tutorial gate), shared by the
/// real entry point and the `--smoke` self-check so they cannot drift.
fn build_initial_state(cjk_available: bool) -> PuzzleApp {
    let mut game = game::GameState::new();
    game.cjk_available = cjk_available;
    // 如果没有 CJK 字体，默认使用英文
    if !cjk_available {
        game.language = Language::English;
    }
    // 首次启动显示教程
    if PuzzleApp::should_show_tutorial() {
        game.phase = game::GamePhase::Tutorial(game::TutorialStep::Welcome);
    }
    PuzzleApp {
        game,
        pattern_select: false,
        show_settings: false,
    }
}

/// 加载系统中文字体 (macOS / Linux / Windows)，返回 (字体数据, 字体族名)
fn load_cjk_font() -> Option<(Vec<u8>, &'static str)> {
    let candidates: &[(&str, &str)] = &[
        // macOS
        ("/System/Library/Fonts/PingFang.ttc", "PingFang SC"),
        ("/System/Library/Fonts/STHeiti Light.ttc", "STHeiti"),
        ("/System/Library/Fonts/Hiragino Sans GB.ttc", "Hiragino Sans GB"),
        // Linux (Ubuntu/Debian)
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
        // Windows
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
        // Verify linking + core state construction, then exit. Audio is lazy
        // (spawned in sound::play) and GPU only initializes in
        // iced::application().run(), so neither is touched here.
        let _app = build_initial_state(load_cjk_font().is_some());
        println!("smoke: core state constructed OK");
        return Ok(());
    }

    let font_info = load_cjk_font();
    let cjk_available = font_info.is_some();

    let mut app = iced::application(PuzzleApp::title, PuzzleApp::update, PuzzleApp::view)
        .subscription(PuzzleApp::subscription)
        .window(iced::window::Settings {
            size: iced::Size::new(1000.0, 640.0),
            min_size: Some(iced::Size::new(900.0, 600.0)),
            ..Default::default()
        });

    if let Some((font_data, family_name)) = font_info {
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
}
