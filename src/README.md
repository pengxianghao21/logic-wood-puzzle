# Application Source (`src`)

## Overview
Binary crate root for `logic-wood-puzzle`. Bootstraps the `iced` desktop application with `Theme::Dark` (and `--smoke` headless startup check), discovers and loads system CJK fonts (propagating the loaded family name into `src/ui`) with automatic English fallback, registers all playable game plugins (`TilingPlugin`, `MemoryPlugin`, `SokobanPlugin`) into `MetaState`, triggers daily check-in on GUI startup, synthesizes non-blocking `rodio` sine-wave sound effects via a single lazy persistent worker thread, and composes the `core`, `games`, `meta`, and `ui` subsystems.

## Interface
- **Crate Modules** `[main.rs:mod core]`, `[main.rs:mod games]`, `[main.rs:mod meta]`, `[main.rs:mod sound]`, `[main.rs:mod ui]`: Declares the five top-level modules of the binary crate.
- **Entry Point & CLI Flag** `[main.rs:main]`, `[main.rs:--smoke]`, `[main.rs:has_smoke_flag]`, `[main.rs:build_initial_state]`, `[main.rs:load_cjk_font]`:
  - `fn main() -> Result<(), iced::Error>` parses CLI args, handles `--smoke` headless initialization check, discovers a system CJK font, configures `.theme(|_| iced::Theme::Dark)`, and launches `iced::application(PuzzleApp::title, PuzzleApp::update, PuzzleApp::view).subscription(PuzzleApp::subscription)` (running `state.run_startup_checkin()` inside `run_with` on GUI launch).
  - Private bootstrap helpers `has_smoke_flag`, `build_initial_state(cjk_available: bool) -> PuzzleApp`, and `load_cjk_font() -> Option<(Vec<u8>, &'static str)>`.
- **Synthesized Audio** `[sound.rs:SoundEffect]`, `[sound.rs:play]`, `[sound.rs:SineWave]`:
  - `pub enum SoundEffect` (`Place`, `Error`, `Win`, `Match`, `Mismatch`).
  - `pub fn play(effect: SoundEffect)` enqueues a sound cue onto a lazy persistent background `rodio` worker (`OnceLock<mpsc::Sender<SoundEffect>>`).
- **Child Contracts**:
  - [`./core/README.md`](./core/README.md) — Game-agnostic traits (`GamePlugin`, `Game`, `HintProvider`, `DifficultyScorer`, `ProgressionSink`), enums (`GameKind`, `Language`, `HintLevel`, `Tier`), and pure progression/economy functions.
  - [`./games/README.md`](./games/README.md) — Game plugin modules (`memory`, `sokoban`, `tiling`) implementing rules, solvers, hints, input, i18n, and persistence.
  - [`./meta/README.md`](./meta/README.md) — Cross-game `MetaState` (`ProgressionSink`), atomic `Profile` persistence, `WorldMap` unlock logic, and `Registry`.
  - [`./ui/README.md`](./ui/README.md) — `PuzzleApp` Elm-architecture shell (`Message`, `update`, `view`, `subscription`, `canvas::Program`), background Tokio solver orchestration, and procedural wood `draw` renderer.

## Invariants
- **CLI Smoke Flag & No Disk Mutation** `[main.rs:has_smoke_flag]`, `[main.rs:main]`: Matches only exact `"--smoke"` across `std::env::args().skip(1)`; when present, constructs initial `PuzzleApp` state (without invoking `run_startup_checkin()`), prints confirmation, and exits `Ok(())` without launching the GUI or writing to the user data directory.
- **Startup Registration & Language Fallback** `[main.rs:build_initial_state]`: Always registers `TilingPlugin`, `MemoryPlugin`, and `SokobanPlugin` in `meta.registry`; sets `meta.cjk_available = cjk_available` and forces `meta.language = Language::English` whenever `!cjk_available`.
- **Mandatory Shipped Sokoban Level** `[main.rs:build_initial_state]`: Requires `"sokoban_intro_1"` to resolve via `SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists")` and panics if missing.
- **Tutorial vs. Home Exclusivity & Window Bounds** `[main.rs:build_initial_state]`, `[main.rs:main]`: Startup sets `on_home = !PuzzleApp::should_show_tutorial()`, putting `tiling.phase` into `GamePhase::Tutorial(TutorialStep::Welcome)` when the tutorial is active; initializes `active_game = GameKind::Tiling`, `soko_phase = SokoShellPhase::LevelSelection`, `memory_last_tick = None`, `memory_status = None`, `soko_start_time = None`, `checkin_bonus = 0`, `pattern_select = false`, `show_settings = false`, `solver_task = None`, `solver_token_seq = 0`. GUI window starts at `1000.0 x 640.0` with minimum size `900.0 x 600.0`, `Theme::Dark`, and initial command `iced::Task::none()`.
- **Deterministic Font Probe Order** `[main.rs:load_cjk_font]`: Probes up to 11 hardcoded system font paths in fixed macOS -> Linux -> Windows order and returns the first readable file and family name (or `None`).
- **Audio Synthesis & Graceful Failure** `[sound.rs:SineWave]`, `[sound.rs:play]`: Lazily initializes a single persistent worker thread (`OnceLock<mpsc::Sender<SoundEffect>>` + `Sink::detach()`), synthesizes finite mono `44,100 Hz` `f32` PCM tones with linear fade-out at sink volume `0.3` (`Place`: 523/659 Hz, `Error`: 200/150 Hz, `Win`: 523/659/784/1047 Hz, `Match`: 659/784 Hz, `Mismatch`: 440/349 Hz), and degrades cleanly to a no-op if audio device initialization fails.

## Side Effects
- **Process Args, Stdout & GUI Loop** `[main.rs:main]`, `[main.rs:--smoke]`: Reads `std::env::args().skip(1)`; prints `"smoke: core state constructed OK"` in `--smoke` mode; creates an OS desktop window and runs the `iced` event loop in normal mode.
- **Startup User-Data Reads & GUI Check-In** `[main.rs:build_initial_state]`, `[main.rs:main]`: Both `--smoke` and GUI modes invoke `MetaState::new()` (reading `<data_dir>/logic-wood-puzzle/{best_times,best_steps,profile}.json` if present) and `PuzzleApp::should_show_tutorial()` (probing `tutorial_done`); GUI mode additionally runs `state.run_startup_checkin()` which may update and atomically persist `profile.json`.
- **System Font Reads, Static Leak & Family Propagation** `[main.rs:load_cjk_font]`, `[main.rs:main]`: Reads candidate OS font files via `std::fs::read`; when a CJK font is found in GUI mode, leaks the byte buffer via `Box::leak(font_data.into_boxed_slice())` for the process lifetime, calls `ui::set_cjk_font_family(family_name)`, and configures `iced`'s `.font(...)` and `.default_font(family_name)`.
- **Persistent Audio Worker & Hardware Output** `[sound.rs:play]`: Lazily spawns one persistent background OS thread opening the default `rodio::OutputStream::try_default()` and dispatching detached `Sink` playback per cue.

## Verification
- Run: `cargo test`
