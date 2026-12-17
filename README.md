# Logic Wood Puzzle

English | [简体中文](README.zh-CN.md)

## System Overview

A desktop puzzle game **collection** built with Rust + [iced](https://github.com/iced-rs/iced) 0.13. Three playable games — Tiling Puzzle, Memory Match, and Sokoban — share one hand-drawn wood visual system, a unified cross-game meta-progression layer (`ProgressionSink` with coins, stars, EXP/level, daily check-in, and tier economy), and tier-aware hint support. Switch games and difficulty tiers from the Collection Home screen.

At runtime, the crate root (`src/main.rs`) loads optional system CJK fonts (propagating the discovered family name into `src/ui`), configures `iced::Theme::Dark`, constructs `MetaState` (loading persisted profile, records, and `settings.json` with automatic CJK fallback), registers the three game plugins, triggers the daily check-in in GUI mode, and launches `PuzzleApp` (`src/ui`) in an Elm-architecture (`update` / `view` / `subscription`) event loop. All three playable games — Tiling Puzzle, Memory Match, and Sokoban — achieve **full `crate::core` trait parity** (`GamePlugin`, `Game`, `HintProvider`, and `DifficultyScorer`) with zero `crate::ui` reverse dependencies under `src/games/`. `PuzzleApp` translates each game's local input events (`TilingInput`, `MemoryInput`, `SokobanMessage`) into shell messages, delegates cross-game progression and atomic JSON persistence to `src/meta`, offloads Tiling backtracking solves onto Tokio's blocking thread pool via cancellable tokens, and plays synthesized `rodio` sound cues via a single lazy persistent worker thread (`src/sound.rs`).

```mermaid
flowchart LR
    Main["src/main.rs (CLI & iced bootstrap)"] --> UI["src/ui (Screen-split PuzzleApp & Canvas Draw)"]
    UI -->|sync update & Game::handle_event| Games["src/games (tiling, memory, sokoban — 0 crate::ui imports)"]
    UI -->|sync progression, settings & records| Meta["src/meta (MetaState, Profile, Settings, WorldMap, Registry)"]
    UI -->|traits & pure rules| Core["src/core (GamePlugin, Game, HintProvider, DifficultyScorer, progression)"]
    Games -->|traits & pure rules| Core
    Meta -->|ProgressionSink & rules| Core
    UI -->|async tokio::task::spawn_blocking| Solver["src/games/tiling/solver.rs (Solver + CancelFlag)"]
    UI -->|sound::play| Sound["src/sound.rs (lazy worker thread + rodio SineWave)"]
    Meta -->|atomic JSON read/write/quarantine| Store["OS data_dir/logic-wood-puzzle/ (profile, settings, best_times, best_steps)"]
    Games -->|atomic JSON read/write/quarantine| Save["OS data_dir/logic-wood-puzzle/save.json"]
    UI -->|marker read/write via meta.data_dir| Tut["OS data_dir/logic-wood-puzzle/tutorial_done"]
```

## Subdirectories & System Boundaries

- **Application Source (`src`)**: [`./src/README.md`](./src/README.md) — Binary crate entry point (`main.rs` CLI `--smoke` flag, CJK font discovery & family propagation, `Theme::Dark`, plugin registration, GUI startup check-in) and 7 embedded wooden Foley WAVs (`assets/audio/`) via `rodio` on a lazy persistent worker thread (`sound.rs`).
  - **Core Abstractions (`src/core`)**: [`./src/core/README.md`](./src/core/README.md) — Shared game-agnostic traits (`GamePlugin`, `Game`, `HintProvider`, `DifficultyScorer`, `ProgressionSink`), enums (`GameKind`, `Language`, `HintLevel`, `Tier`), and pure tier/star/hint-cost/deadlock math.
  - **Game Plugins (`src/games`)**: [`./src/games/README.md`](./src/games/README.md) — Module namespace hosting all three playable game plugins (full `GamePlugin` / `Game` / `HintProvider` / `DifficultyScorer` parity, zero `crate::ui` imports) and cross-game victory integration tests:
    - **Tiling Puzzle (`src/games/tiling`)**: [`./src/games/tiling/README.md`](./src/games/tiling/README.md) — 11-type / 19-block polyominoes, `6x12` backing board (`active_cols` clamped to `1..=12`, playable modes `<= 11`), bitmask cancellable DFS solver with symmetry pruning, constrainedness L1–L2 + solver L3–L4 hints (`TilingHintProvider`), `TilingDifficultyScorer`, decoupled `TilingInput`, i18n, and atomic versioned save persistence.
    - **Memory Match (`src/games/memory`)**: [`./src/games/memory/README.md`](./src/games/memory/README.md) — 4-difficulty card-flipping state machine with high-bit LCG shuffle, preview/mismatch timers, `core::Game` responsive grid layout & hit-testing (`MemoryInput`), `MemoryHintProvider` (L1–L4), `MemoryDifficultyScorer`, and `max_hint_used()` for unified star scoring.
    - **Sokoban (`src/games/sokoban`)**: [`./src/games/sokoban/README.md`](./src/games/sokoban/README.md) — XSB parser (`boxes == goals`), 12 solvable levels with lazy BFS par solver, push/undo/redo, cycle-safe two-box / 2×2 freeze-deadlock detection, bounded BFS `SokobanHintProvider` (L1–L4), `SokobanDifficultyScorer`, keyboard/click `SokobanMessage` input, i18n, and `best_steps` helpers.
  - **Meta Layer (`src/meta`)**: [`./src/meta/README.md`](./src/meta/README.md) — `MetaState` (`ProgressionSink`), player `Profile` atomic economy/check-in persistence with corrupt quarantine, persisted user `Settings` (`settings.json`: `language`, `sound_enabled`, `tier`, atomic writes + `.corrupt` quarantine), `WorldMap` region-unlock derivation, and `Registry`.
  - **UI Shell & Canvas Renderer (`src/ui`)**: [`./src/ui/README.md`](./src/ui/README.md) — Screen-split `PuzzleApp` Elm shell (`mod.rs`, `home.rs`, `meta_hud.rs`, `tiling.rs`, `memory.rs`, `sokoban.rs`, `draw.rs`; `56`-variant `Message`, dark-wood theme & overlays, localized Home titles, Home Meta HUD + Tier switcher, Tiling Ladder Lv1–Lv5 picker, compact single-line Sokoban toolbar with L1–L4 hint highlights, real-`dt` Memory 16ms tick loop, zero-tofu glyph invariant, and background solver lifecycle).
- **Build Scripts (`scripts`)**: [`./scripts/README.md`](./scripts/README.md) — macOS unsigned `.app` bundle builder (`build-macos-app.sh`, generating standard 10-size `assets/logo.icns` from square 1024×1024 `assets/icon.svg` with `--keep-aspect-ratio`, dynamic `Cargo.toml` version injection, and `EXIT` trap cleanup) and bundle manifest template (`Info.plist.template`).

## Global Invariants

- **Full Cross-Game Trait Parity & Unified Economy Authority** `[src/core/progression.rs:star_from_hint_max]`, `[src/core/progression.rs:resolve_hint]`, `[src/meta/state.rs:MetaState::complete_level]`, `[src/meta/profile.rs:Profile::complete_level]`, `[src/ui/tiling.rs:PuzzleApp::complete_tiling_level]`, `[src/ui/memory.rs:PuzzleApp::complete_memory_level]`, `[src/ui/sokoban.rs:PuzzleApp::complete_sokoban_level]`: All three playable games (Tiling, Memory Match, Sokoban) implement `core::GamePlugin`, `core::Game`, `core::HintProvider` (L1–L4), and `core::DifficultyScorer` with zero `crate::ui` imports under `src/games/`. Star calculations (`None => 3`, `L1|L2 => 2`, `L3 => 1`, `L4 => 0`), tier earning multipliers (`1.0` / `1.5`), and hint cost/downgrade rules are defined once in `src/core/progression.rs` and applied through `MetaState` (`ProgressionSink`). All three games route hints through `resolve_hint` + `meta.charge_hint` and report victories via `meta.complete_level(...)` (Sokoban also tracks `best_steps`). Stored stars never regress, `L4` auto-solve records `cleared` without granting stars, `first_clear`, or overwriting `best_times` / `best_steps`, and `WorldMap::check_unlocks` derives unlocked region IDs purely from `(level, stars)` (excluding Region `1`).
- **FreePlay / Creative Isolation & Pure Pre-Resolution** `[src/ui/tiling.rs:PuzzleApp::awards_completion]`, `[src/ui/tiling.rs:PuzzleApp::handle_request_hint]`, `[src/ui/memory.rs:PuzzleApp::handle_memory_hint]`, `[src/ui/sokoban.rs:PuzzleApp::handle_soko_hint]`, `[src/ui/sokoban.rs:PuzzleApp::handle_soko_auto_step]`, `[src/ui/tiling.rs:PuzzleApp::handle_request_solution]`: `GameMode::FreePlay` (including Creative Mode) never awards coins or stars, disables L4 auto-solve, and caps hints at L2 (Creative Mode enters `Won` with particles/sound and displays `CreativeComplete` without meta rewards). `PuzzleApp` resolves hint availability/affordability via `crate::core::resolve_hint` and validates provider results before invoking `meta.charge_hint` so disabled, limit-capped, dead-end, or already-displayed hint levels never deduct coins.
- **Async Solver Snapshot, Token Fencing & Input Safety** `[src/ui/mod.rs:PuzzleApp::update]`, `[src/ui/tiling.rs:PuzzleApp::spawn_solver_task]`, `[src/games/tiling/solver.rs:Solver::solve_cancellable]`: While a background Tiling solver task or solution playback animation is active, `PuzzleApp` clones board/tray inputs, blocks live board-mutating messages, cancels in-flight work via `CancelFlag` (`Ordering::Relaxed`, checked at entry and every `2048` DFS entries) on reset/navigation, and discards `HintDone`/`SolveDone` messages carrying stale tokens. Tiling `Undo`/`Redo` are also blocked while dragging.
- **Startup Plugin, Persisted Settings, Locale & Zero-Tofu Guarantees** `[src/main.rs:build_initial_state]`, `[src/main.rs:main]`, `[src/meta/settings.rs:Settings::load]`, `[src/ui/mod.rs:all_ui_and_i18n_strings_avoid_tofu_glyphs]`, `[src/games/sokoban/level.rs:library]`: Startup always registers `TilingPlugin`, `MemoryPlugin`, and `SokobanPlugin` (with `GameKind::Sudoku` rendered as a disabled localized "Coming Soon" badge on Collection Home), loads persisted `settings.json` (`language`, `sound_enabled`, `tier`) with in-memory fallback to `Language::English` when `!cjk_available`, runs `run_startup_checkin()` on GUI launch (skipped under `--smoke` and unit tests), keeps tutorial mode and collection home mutually exclusive, enforces zero tofu-prone Unicode symbols/emoji across runtime UI/i18n strings via unit tests, and verifies all 12 built-in Sokoban levels parse with equal boxes/goals, zero initial freeze deadlocks, and valid BFS `par()`.
- **Cross-Module Geometry & Save Schema Contracts** `[src/games/tiling/board.rs:Board::new]`, `[src/games/tiling/persistence.rs:parse_and_migrate]`, `[src/games/memory/input.rs:compute_memory_grid_layout]`, `[src/ui/draw.rs:compute_memory_grid_layout]`: `Board::new` clamps `active_cols` to `1..=12` (`rows * active_cols <= 128` for `u128` solver bitmasks); `parse_and_migrate` rejects `schema_version > 1`, out-of-range `board_active_cols`, and negative/non-finite `elapsed_secs` before loading; Memory Match canvas rendering (`src/ui/draw.rs`) and `core::Game` hit-testing (`src/games/memory/input.rs`) maintain unit-tested layout parity (`MEM_CARD_SIZE = 72.0`, `MEM_CARD_GAP = 6.0`, dynamic scaling on tight bounds).

## Global Side Effects

- **Local User Data Directory Persistence** `[src/meta/state.rs:MetaState::data_dir]`, `[src/meta/profile.rs:write_atomic]`, `[src/meta/profile.rs:Profile::load]`, `[src/meta/settings.rs:Settings::load]`, `[src/games/tiling/persistence.rs:TilingState::save_game]`, `[src/games/tiling/persistence.rs:TilingState::load_game]`, `[src/ui/tiling.rs:PuzzleApp::mark_tutorial_done]`: Creates and atomically writes (sibling temp file + rename) JSON files under `<dirs::data_dir()>/logic-wood-puzzle/` (`profile.json`, `settings.json`, `best_times.json`, `best_steps.json`, `save.json`) plus the `tutorial_done` marker (honoring `meta.data_dir` so `None` performs zero disk I/O in tests). `Profile::load` and `Settings::load` quarantine corrupt/future-version files to `profile.json.corrupt` / `settings.json.corrupt`; `TilingState::load_game` deletes `save.json` upon successful load or renames invalid saves to `save.json.broken-<unix_ts>` and logs to stderr.
- **Background Concurrency & Hardware I/O** `[src/ui/tiling.rs:PuzzleApp::spawn_solver_task]`, `[src/sound.rs:play]`, `[src/main.rs:load_cjk_font]`, `[src/main.rs:main]`: Spawns blocking solver jobs on Tokio's blocking pool, lazily spawns one persistent audio worker thread (`OnceLock<mpsc::Sender<SoundEffect>>`) writing PCM audio to the default `rodio` output device, reads platform system font files (leaking the loaded CJK font buffer for process lifetime and registering its family name in GUI mode), and drives the OS window/event loop (except under `--smoke`, which prints to stdout and exits without running check-in or writing to disk).
- **System Clocks & Timers** `[src/meta/state.rs:MetaState::checkin_now]`, `[src/games/memory/state.rs:MemoryState::start_game]`, `[src/games/tiling/state.rs:TilingState::tick_timer]`, `[src/ui/mod.rs:PuzzleApp::subscription]`: Reads local calendar date (`chrono::Local`, with backwards-clock guard), wall clock (`SystemTime::now()`), and monotonic clock (`Instant::now()`), and registers periodic `iced` timer subscriptions (`16ms` for animations and active Memory Match rounds, `120ms` for solver spinner, `1s` for Tiling gameplay ticks).
- **Packaging & CI Pipelines** `[scripts/build-macos-app.sh]`, `[.github/workflows/ci.yml]`, `[.github/workflows/packaging.yml]`: `build-macos-app.sh` compiles into `target/release/`, replaces `target/release/bundle/osx/Logic Wood Puzzle.app`, injects `[package].version` from `Cargo.toml` into `Contents/Info.plist`, cleans temporary iconset dirs via an `EXIT` trap, and rebuilds standard 10-size `assets/logo.icns` from square `1024×1024` `assets/icon.svg` with `--keep-aspect-ratio`. CI runs a 3-OS `cargo clippy --all-targets -- -D warnings` + test matrix (`ubuntu-latest`, `macos-latest`, `windows-latest`), and Linux RPM packaging reuses the built `.deb` artifact via `fpm` instead of rebuilding from source.

## System Verification

- Tests: `cargo test` (**`399`** passing tests, `0` failed, `0` ignored)
- Release solver perf budget: `cargo test --release -- perf_under_100ms_release` (`0.02s–0.03s`, well under `< 100ms`)
- Lint & format: `cargo clippy --all-targets -- -D warnings` (`0` warnings, 3-OS CI matrix) and `cargo fmt -- --check`

## Screenshots

| Collection Home (Sunlit) | Collection Home (Walnut) | Tiling Puzzle |
|:-:|:-:|:-:|
| ![Collection Home](assets/screenshots/home.png) | ![Home Walnut](assets/screenshots/home_walnut.png) | ![Tiling Puzzle](assets/screenshots/tiling.png) |
| **Memory Match** | **Sokoban** |
| ![Memory Match](assets/screenshots/memory.png) | ![Sokoban](assets/screenshots/sokoban.png) |

## Games

### Tiling Puzzle (铺块拼图)
The flagship game. Drag, rotate, and flip 19 wooden blocks across 11 types (10 shapes + 1 single-cell filler) to fill a 6×11 board.
- Three modes: Full Challenge (6×11), **Progressive Ladder Lv1–Lv5 level selector** (5 stages: `6×4` → `6×6` → `6×9` → `6×10` → `6×11`, displaying earned stars and best times per level), Free Play
- Creative mode: 5 preset patterns (Robot, Flower, Rocket, Heart, House) with completion celebration (no meta rewards)
- First-launch tutorial: 5-step guided introduction
- Built-in backtracking solver (u128 bitmap + identical-block symmetry pruning, solves large boards in `0.02s–0.03s` release) with full-solution animation
- Drag-and-drop with automatic grid snapping, rotate (R) / flip (F), right-click to remove, undo/redo (blocked during active drag), decoupled via `TilingInput`

### Memory Match (记忆翻牌)
Card-flip pairing puzzle — the collection's second game, with full `core::Game` / `HintProvider` / `DifficultyScorer` trait parity.
- Four difficulties: Beginner (4×3), Easy (4×4), Medium (6×4), Hard (6×5)
- Responsive scaling layout (layout-parity tested between `games/memory/input.rs` and `ui/draw.rs`) with 15 pairwise-distinct wood-stain colors and carved geometric motifs (colorblind-safe)
- Real-time preview & mismatch timers, `MemoryHintProvider` progressive L1–L3 hints (including face-revealed L2 peek) + L4 auto-solve routed through the Meta economy

### Sokoban (推箱子)
Sequential push puzzle — the collection's third game, with full `core::Game` / `HintProvider` / `DifficultyScorer` trait parity.
- 12 solvable hand-authored levels (`sokoban_intro_1..6`, `sokoban_beginner_1..6`) with XSB parser (`boxes == goals` validation) and lazy BFS par solver
- Scrollable level picker showing `Par`, personal `Best` steps, and earned stars; compact single-line playing toolbar
- Adjacent click-to-move with hover highlight or keyboard control (Arrows / WASD), undo/redo/reset
- **Cycle-safe two-box / 2×2 freeze-deadlock detection** (single-box corners, horizontal/vertical two-box wall locks, and 2×2 box/wall clusters) rendered directly on deadlocked boxes (terracotta tint + `×` mark) plus an in-game warning banner
- **Bounded BFS L1–L4 hints** (`Hint` progressive L1→L2→L3 with canvas honey box ring, push-direction arrow, and sage next-move target/arrow; `Solve Step` L4 optimal single step) routed through the Meta economy
- Victory progression wired to `MetaState::complete_level` + `best_steps` recording (L4 auto-solve omits `best_steps`)

### Sudoku (Planned)
Declared in the `GameKind` enum (`src/core/kinds.rs`) and shown as a disabled localized **"Coming Soon"** badge on Collection Home, **not yet implemented**. Reserved for a future release.

## Meta Layer (Phase A Complete, Phase B HUD & Settings Persistence Live)
A cross-game meta-progression layer (wood coins, unified 0–3 stars, EXP/level, daily check-in streaks, `Sprout` / `Artisan` / `Master` difficulty tiers, and persisted user settings) is wired across Tiling, Memory Match, and Sokoban via `ProgressionSink::complete_level`.
- **Collection Home Meta HUD & Persisted Settings**: Displays current wood coins, total stars, level/EXP, daily check-in streak (+ today's startup bonus), localized game titles, and an interactive **Tier Switcher** (`Sprout` / `Artisan` / `Master`). User preferences (`language`, `sound_enabled`, `tier`) persist atomically to `settings.json` with `.corrupt` quarantine.
- **Planned for Phase B/C**: Interactive `WorldMap` UI, Regions 2–3 level content, coin sinks (shop/cosmetics), and `AchievementEngine`. See `docs/MASTER-SPEC.md`.

## Hint System & Full Cross-Game Trait Parity (LOG-8)
All three playable games implement `crate::core::Game`, `crate::core::HintProvider` (L1–L4), and `crate::core::DifficultyScorer` with zero `crate::ui` reverse dependencies under `src/games/`. Every game routes hints through the shared tier-aware economy (`resolve_hint` / `meta.charge_hint`) and unified star scoring (`star_from_hint_max`):
- **Tiling Puzzle** (`TilingHintProvider`):
  - **L1 nudge** — highlight the most-constrained region (cheap heuristic, no solver)
  - **L2 direction** — reveal which block type to focus on next in the tray, no board position
  - **L3 exact** — reveal the next precise placement (re-solves asynchronously from the *current* state)
  - **L4 auto-solve** — play the full solution sequence (always 0★, does not record `best_times`)
- **Memory Match** (`MemoryHintProvider`, capped by per-difficulty `hint_limit()`):
  - **L1** flashes an unmatched pair region, **L2** reveals a target card's face under a golden peek outline, **L3** auto-matches a pair, **L4** completes all remaining pairs (0★, disabled on Master).
- **Sokoban** (`SokobanHintProvider`, bounded BFS with lossless freeze-deadlock pruning):
  - **L1** highlights the next box to push along a shortest path (honey glow ring), **L2** overlays the push-direction arrow on that box, **L3** highlights the exact next player move (sage target cell + move arrow), **L4 (`Solve Step`)** executes one optimal step along the shortest path (0★, skips `best_steps`, disabled on Master).

Tiling and Sokoban hints re-solve from the player's current live state and cleanly report dead ends without charging coins.

## Visual System
Hand-drawn **wood aesthetic** (LOG-6/LOG-36, spec: `docs/MASTER-SPEC.md`) on a dark walnut application theme (`iced::Theme::Dark` + `#1F1812` page background and `#3A2318` modal overlays), paired with a dedicated square `1024×1024` wooden plaque app icon (`assets/icon.svg` → standard 10-size `assets/logo.icns`). Replaced the earlier Liquid Glass skin.
- Single light source (upper-left, 315°): beveled wood blocks with consistent highlight/shadow
- Wood-grain gradients and grain lines (warm + dark), knots, drop shadows — all canvas-drawn, no external raster textures
- **Colorblind-safe texture signatures** (`TextureSig`): each of the 11 Tiling block types carries a pairwise-distinct combination of `GrainDirection`, knot count (`0..=2`), and `NotchPos`; Memory Match pairs use 15 distinct wood stains + carved geometric motifs + numbers; Sokoban deadlocked crates carry a `×` mark
- **Zero-tofu glyph & localization discipline**: runtime UI/i18n strings avoid emoji and tofu-prone Unicode symbols (unit-tested), and Collection Home renders purely localized game titles matching the active language
- **Three-stage victory animation** (LOG-35)

## Controls (Tiling & Global)

| Action | Method |
|--------|--------|
| Return to collection home | Press Esc (from any screen) |
| Place block | Drag from right tray to board |
| Rotate block | Press R (while dragging or hovering) |
| Flip block | Press F (while dragging or hovering) |
| Remove block | Right-click on placed block |
| Pick up block | Left-click on placed block |
| Undo | Ctrl+Z (macOS: Cmd+Z) |
| Redo | Ctrl+Shift+Z (macOS: Cmd+Shift+Z) |
| Help panel | Press H |

Additional features: timer and per-mode best-score tracking (persisted atomically), persisted user settings (`settings.json`: language, sound toggle, difficulty tier with atomic writes and `.corrupt` quarantine), sound effects (rodio-synthesized on a lazy worker thread, toggleable), block counter (placed/remaining + area), difficulty stats (attempts, hint usage), collapsible settings panel, Chinese/English language toggle (auto-fallback to English without CJK fonts), 30-minute cross-game session break reminder, and Tiling game-state persistence (auto-saves an active non-won Tiling session when leaving via New Game, resume from Collection Home or mode selection via single-use atomic `save.json` deleted on load).

## Block Configuration (Tiling)

19 blocks, 11 types (10 shapes + 1 single-cell filler), total area 66 cells = 6×11:

| ID | Shape | Area | Count | Wood-palette color |
|----|-------|------|-------|--------------------|
| A | I-3 Bar | 3 | 2 | Terracotta |
| B | I-4 Bar | 4 | 2 | Amber |
| C | O Square | 4 | 2 | Honey |
| D | Small L | 3 | 4 | Sage |
| E | Large L | 4 | 2 | Teal |
| F | T-Shape | 4 | 1 | Cobalt |
| G | Z-Shape | 4 | 1 | Amethyst |
| H | Small Bump | 4 | 2 | Rose |
| I | I-2 Bar | 2 | 1 | Natural Wood |
| J | U-Shape | 5 | 1 | Navy |
| - | Single Cell (Filler) | 1 | 1 | Ivory |

Each type also has a distinct `TextureSig` (`GrainDirection` + `knots` + `NotchPos`) for colorblind accessibility.

## Build & Run

### Requirements

- Rust **1.87+** (`rust-version = "1.87"`, stable recommended)
- macOS / Linux / Windows

### macOS

```bash
cargo build --release
./target/release/logic-wood-puzzle
```

### Linux (Ubuntu/Debian)

```bash
# Install dependencies
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libvulkan-dev libasound2-dev

# Ensure CJK fonts (optional, auto-fallback to English without CJK fonts)
sudo apt install fonts-noto-cjk

cargo build --release
./target/release/logic-wood-puzzle
```

### Windows

```bash
cargo build --release
.\target\release\logic-wood-puzzle.exe
```

## Testing

```bash
cargo test
cargo test --release -- perf_under_100ms_release
```

**399 tests** pass (`0` failed, `0` ignored, `0` clippy warnings across the 3-OS CI matrix; `perf_under_100ms_release` completes in `0.02s–0.03s`) — unit tests, property tests ([proptest](https://github.com/proptest-rs/proptest)), full cross-game trait parity tests, Sokoban freeze-deadlock & bounded BFS hint tests, canvas renderer & input tests, profile/settings persistence & audio tests, a meta-layer economic/region-unlock regression suite, and cross-game victory & UI/no-tofu-glyph integration tests.

## Project Structure

```text
assets/
├── icon.svg                         # Dedicated 1024×1024 square wooden app icon source
├── logo.svg                         # Vector brand artwork (preserved for README/banners)
├── logo.icns                        # Standard 10-size macOS app icon bundle
├── logic-wood-puzzle.desktop        # Linux desktop entry
└── screenshots/                     # Verified release-build screenshots
    ├── home.png                     #   Collection Home (Sunlit)
    ├── home_walnut.png              #   Collection Home (Walnut)
    ├── tiling.png                   #   Tiling Puzzle (Rotate/Flip buttons & 19-block tray)
    ├── memory.png                   #   Memory Match (15 carved wooden nature totems)
    └── sokoban.png                  #   Sokoban (carved wooden puppet & single-line toolbar)
scripts/
├── build-macos-app.sh               # Unsigned macOS .app packager (icon.svg -> 10-size .icns, Cargo.toml version)
└── Info.plist.template              # macOS bundle plist template
src/
├── main.rs                          # App entry, --smoke CLI, font loading, Theme::Dark, startup check-in
├── sound.rs                         # Synthesized SFX on a lazy persistent rodio worker thread
├── core/                            # Game-agnostic types shared across all games
│   ├── mod.rs                       #   Module root + re-exports
│   ├── kinds.rs                     #   GameKind enum (Tiling/Memory/Sudoku/Sokoban)
│   ├── traits.rs                    #   Game + GamePlugin traits (plugin architecture)
│   ├── hint.rs                      #   HintProvider trait — 4-level hint contract (LOG-8)
│   ├── difficulty.rs                #   DifficultyScorer (LOG-7)
│   ├── progression.rs               #   Tier, HintLevel, CompletionReport, MetaDelta, ProgressionSink
│   └── language.rs                  #   Language enum
├── games/                           # One sub-module per game + cross-game tests (zero crate::ui imports)
│   ├── mod.rs                       #   Module root
│   ├── victory_integration_tests.rs #   Cross-game victory & progression integration tests
│   ├── tiling/                      #   Tiling puzzle (animation, block, board, creative, difficulty, hint, i18n, input, mod, persistence, solver, state)
│   ├── memory/                      #   Memory match (difficulty, hint, input, mod, state)
│   └── sokoban/                     #   Sokoban (difficulty, hint, i18n, input, level, mod, persistence, state)
├── meta/                            # Cross-game meta layer & persisted settings (LOG-9)
│   ├── mod.rs                       #   Module root + regression suites
│   ├── state.rs                     #   MetaState — coins/stars/exp/level/check-in/map/settings/best records
│   ├── profile.rs                   #   Persisted player profile (atomic writes + corrupt quarantine)
│   ├── settings.rs                  #   Persisted user settings (language, sound_enabled, tier; atomic + corrupt quarantine)
│   ├── registry.rs                  #   GamePlugin registry (game-picker source of truth)
│   ├── map.rs                       #   Region-progressive unlock world map
│   ├── regression.rs                #   Economic regression tests (LOG-30)
│   └── region_unlock_regression.rs  #   Region-unlock integration tests (LOG-34)
└── ui/                              # Screen-split Elm shell & procedural wood renderer
    ├── mod.rs                       #   PuzzleApp root (56-variant Message, dispatch, subscription, canvas::Program, shared styles)
    ├── home.rs                      #   Collection Home (localized titles, Continue save, top-level navigation)
    ├── meta_hud.rs                  #   Home Meta HUD, Tier switcher, startup check-in, persisted settings handlers
    ├── tiling.rs                    #   Tiling views (tutorial, mode/Ladder Lv1–Lv5/Creative pickers, gameplay), solver lifecycle, TilingInput map
    ├── memory.rs                    #   Memory Match views, MemoryHintProvider + economy handlers, real-dt tick, MemoryInput map
    ├── sokoban.rs                   #   Sokoban views (compact single-line toolbar, deadlock/hint banner), SokoHint/SokoAutoStep, SokobanMessage map
    └── draw.rs                      #   Canvas rendering (wood visual system, responsive Memory grid, Sokoban freeze-deadlock/hover/hint highlights)
docs/
├── product-spec.md                  # Physical hardware product specification (V1.1)
├── requirements.md                  # Single-game Tiling requirements (historical §1)
├── requirements-collection.md       # Collection-level incremental requirements
├── design.md                        # Single-game Tiling architecture (historical §1)
├── design-collection.md             # Collection-level incremental architecture
├── meta-layer-spec.md               # Meta progression layer spec (LOG-9)
├── user-guide.md                    # Player user guide (zh-CN)
├── visual-system.md                 # Master wood visual system spec (LOG-6)
└── visual-tiling-reskin.md          # Tiling-specific reskin spec (LOG-6)
```

## Tech Stack

- **Language**: Rust (`1.87+`)
- **GUI**: [iced](https://github.com/iced-rs/iced) 0.13 (Elm Architecture, `Theme::Dark`)
- **Rendering**: iced Canvas widget (procedural wood textures, no image assets)
- **Audio**: [rodio](https://github.com/RustAudio/rodio) 0.19 (synthesized sine waves on a lazy worker thread, no external audio files)
- **Testing**: [proptest](https://github.com/proptest-rs/proptest) (property testing) + integration/regression suites
- **Architecture**: Model-View-Update (Elm) with a GamePlugin registry

## License

[MIT](LICENSE)
