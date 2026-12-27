# Logic Wood Puzzle (`v1.0.0`)

English | [简体中文](README.zh-CN.md)

> **Release `v1.0.0`** · Cross-platform Desktop (macOS / Windows / Linux) & Offline Zero-Install Web/WASM Demo · `507` Desktop + `11` WASM Tests Passing

## System Overview

A desktop puzzle game **collection** built with Rust + [iced](https://github.com/iced-rs/iced) 0.13 in the **Sunlit Craft Workshop** aesthetic. Four playable wooden games — **Tiling Puzzle**, **Memory Match**, **Sokoban**, and **Wood Sudoku** — share one procedural wood + SVG visual system (4 live Craft Desktop Materials), a unified cross-game Craft Meta layer (`ProgressionSink` with the Workshop Stamp Album, 3-tab **Workshop Collection Book**, milestone tabletop material unlocks, and free L1–L4 progressive hints), and tier-aware challenge rules (`Sprout` / `Artisan` / `Master`).

At runtime, the crate root (`src/main.rs`) loads optional system CJK fonts (propagating the discovered family name into `src/ui`), selects the active custom `iced::Theme` from `DesktopMaterial`, constructs `MetaState` (loading persisted profile, records, `WorldMap::workshop_v05()`, and `settings.json` with automatic CJK fallback), registers all **four** game plugins (`TilingPlugin`, `MemoryPlugin`, `SokobanPlugin`, `SudokuPlugin`), and launches `PuzzleApp` (`src/ui`) in an Elm-architecture (`update` / `view` / `subscription`) event loop. All four playable games achieve **full `crate::core` trait parity** (`GamePlugin`, `Game`, `HintProvider`, and `DifficultyScorer`) with zero `crate::ui` reverse dependencies under `src/games/`. `PuzzleApp` translates each game's local input events (`TilingInput`, `MemoryInput`, `SokobanMessage`, `SudokuInput`) into shell messages, delegates cross-game progression and atomic JSON persistence to `src/meta`, offloads Tiling backtracking solves onto Tokio's blocking thread pool via cancellable tokens, and decodes 7 embedded wooden Foley WAVs (`assets/audio/`) via `rodio` on a single lazy persistent worker thread (`src/sound.rs`).

```mermaid
flowchart LR
    Main["src/main.rs (CLI & iced bootstrap)"] --> UI["src/ui (Screen-split PuzzleApp, Collection Book & Canvas Draw)"]
    UI -->|sync update & Game::handle_event| Games["src/games (tiling, memory, sokoban, sudoku — 0 crate::ui imports)"]
    UI -->|sync progression, settings & records| Meta["src/meta (MetaState, Profile, Settings, WorldMap v0.5, Registry)"]
    UI -->|traits & pure rules| Core["src/core (GamePlugin, Game, HintProvider, DifficultyScorer, progression)"]
    Games -->|traits & pure rules| Core
    Meta -->|ProgressionSink & rules| Core
    UI -->|async tokio::task::spawn_blocking| Solver["src/games/tiling/solver.rs (Solver + CancelFlag)"]
    UI -->|sound::play| Sound["src/sound.rs (lazy worker thread + 7 embedded Foley WAVs)"]
    Meta -->|atomic JSON read/write/quarantine| Store["OS data_dir/logic-wood-puzzle/ (profile, settings, best_times, best_steps)"]
    Games -->|atomic JSON & packs/blueprints I/O| Save["OS data_dir/logic-wood-puzzle/ (save.json, packs/, blueprints/)"]
    UI -->|marker read/write via meta.data_dir| Tut["OS data_dir/logic-wood-puzzle/tutorial_done"]
```

## Subdirectories & System Boundaries

- **Application Source (`src`)**: [`./src/README.md`](./src/README.md) — Binary crate entry point (`main.rs` CLI `--smoke` flag, CJK font discovery & family propagation, material theme binding, 4-plugin registration) and 7 embedded wooden Foley WAVs (`assets/audio/`) via `rodio` on a lazy persistent worker thread (`sound.rs`).
  - **Core Abstractions (`src/core`)**: [`./src/core/README.md`](./src/core/README.md) — Shared game-agnostic traits (`GamePlugin`, `Game`, `HintProvider`, `DifficultyScorer`, `ProgressionSink`), enums (`GameKind`, `Language`, `HintLevel`, `Tier`), and pure tier/star/hint-cost/deadlock math.
  - **Game Plugins (`src/games`)**: [`./src/games/README.md`](./src/games/README.md) — Module namespace hosting all four playable game plugins (full `GamePlugin` / `Game` / `HintProvider` / `DifficultyScorer` parity, zero `crate::ui` imports) and cross-game victory integration tests:
    - **Tiling Puzzle (`src/games/tiling`)**: [`./src/games/tiling/README.md`](./src/games/tiling/README.md) — 11-type / 19-block polyominoes, `6x12` backing board with permanent obstacle/cutout cells (`Board.blocked`), 24 handcrafted 4-chapter obstacle stages (`stages.rs`), 26 curated 5-category Creative blueprints (`creative.rs`), **Silhouette Blueprint Editor** (`blueprint_io.rs`: interactive 6×11 grid, bounded exact-solvability verification, versioned JSON export/import, and live custom-blueprint playback), local deterministic Daily Seed (`daily.rs`, zero streak penalty), bitmask cancellable DFS solver with symmetry pruning, constrainedness L1–L2 + solver L3–L4 hints (`TilingHintProvider`), `TilingDifficultyScorer`, decoupled `TilingInput`, i18n, and atomic versioned save persistence.
    - **Memory Match (`src/games/memory`)**: [`./src/games/memory/README.md`](./src/games/memory/README.md) — 4-difficulty card-flipping state machine with high-bit LCG shuffle, Solo timed mode + 2-Player Local Co-Play (`MemoryPlayMode`, `PlayerTurn`, bonus turn on match, P1/P2 scoring & winner ceremony), 15 carved wooden nature totems, preview/mismatch timers, `core::Game` responsive grid layout & hit-testing (`MemoryInput`), `MemoryHintProvider` (L1–L4), `MemoryDifficultyScorer`, and `max_hint_used()` for unified star scoring.
    - **Sokoban (`src/games/sokoban`)**: [`./src/games/sokoban/README.md`](./src/games/sokoban/README.md) — XSB parser (`boxes == goals`), 54 handcrafted 4-chapter levels (Intro 12 / Beginner 14 / Intermediate 14 / Advanced 14) with lazy BFS par solver, external `.xsb`/`.txt`/`.json` level packs + bundled 4-level `assets/packs/workshop_bonus.xsb` (`pack.rs`), push/undo/redo, cycle-safe two-box / 2×2 freeze-deadlock detection, bounded BFS `SokobanHintProvider` (L1–L4), `SokobanDifficultyScorer`, keyboard/click `SokobanMessage` input, i18n, and `best_steps` helpers.
    - **Wood Sudoku (`src/games/sudoku`)**: [`./src/games/sudoku/README.md`](./src/games/sudoku/README.md) — 4×4 Starter (`2×2` boxes), 6×6 Artisan (`2×3` boxes), and 9×9 Classic (`3×3` boxes) wooden Sudoku with 18 curated unique-solution puzzles (`level.rs`), stack-allocated bitmask + MRV solver (`0.28ms` solve/verify, `solver.rs`), pencil notes with automatic peer pruning, lossless undo/redo, real-time conflict detection, `SudokuHintProvider` (L1–L4 + `DeadEnd`), `SudokuDifficultyScorer`, centered responsive `SudokuInput`, and zero-tofu bilingual `SudokuI18n`.
  - **Meta Layer (`src/meta`)**: [`./src/meta/README.md`](./src/meta/README.md) — `MetaState` (`ProgressionSink`), player `Profile` atomic Workshop Stamp Album & material-unlock persistence with corrupt quarantine, persisted user `Settings` (`settings.json`: `language`, `sound_enabled`, `tier`, `theme`, `material: DesktopMaterial`, atomic writes + `.corrupt` quarantine), populated 4-region `WorldMap::workshop_v05()` (56 levels spanning all 4 games, zero empty stubs), and `Registry`.
  - **UI Shell & Canvas Renderer (`src/ui`)**: [`./src/ui/README.md`](./src/ui/README.md) — Screen-split `PuzzleApp` Elm shell (`mod.rs`, `theme.rs`, `svg_assets.rs`, `home.rs`, `meta_hud.rs`, `collection.rs`, `tiling.rs`, `memory.rs`, `sokoban.rs`, `sudoku.rs`, `draw.rs`; 102-variant `Message`, 4 live Craft Desktop Materials `SunlitBirch`/`WarmWalnut`/`SageFelt`/`HoneyCedar`, custom `text_input_style_mat`, 31 embedded bespoke SVGs, 4-card Home, 3-tab **Workshop Collection Book** with isolated per-tab `scrollable::Id` scroll states, Tiling 24-stage / 26-blueprint / Daily Seed / **Silhouette Blueprint Editor**, Memory Solo + 2P Co-Play, Sokoban 5-tab 54-level & custom-pack selector, **Wood Sudoku** 3-size selector + tactile numpad + Victory Ceremony, zero-tofu glyph invariant, and background solver lifecycle).
- **Web/WASM Browser Demo (`web`)**: [`./web/README.md`](./web/README.md) — Offline, zero-CDN browser demo powered by an isolated zero-dependency pure-Rust `wasm32-unknown-unknown` puzzle & solver crate (`web/wasm/`, `32.09 KiB` gzipped WASM / `59.26 KiB` core shell+WASM gzipped / `165.25 KiB` total bundle incl. 32 SVGs & 7 WAVs, all 4 games & 4 Craft Materials).
- **Build, Packaging & Signing Scripts (`scripts` / `packaging`)**: [`./scripts/README.md`](./scripts/README.md) & [`./docs/RELEASE-SIGNING.md`](./docs/RELEASE-SIGNING.md) — Cross-platform `v1.0.0` release pipelines: macOS `.app` + signed/notarized `.dmg` (`build-macos-app.sh`, `package-macos-dmg.sh`, `Info.plist.template`, `packaging/macos/entitlements.plist`), Windows static-CRT NSIS/WiX installers + dual-backend Authenticode signing (`packaging/windows/installer.nsi`, `packaging/windows/logic-wood-puzzle.wxs`, `scripts/sign-windows.ps1`, `assets/icon.ico`), Linux `.deb` (`Recommends: fonts-noto-cjk` + 6 hicolor PNGs), AppImage (`build-linux-appimage.sh` with pinned `linuxdeploy` SHA-256) & `.rpm`, plus the Web/WASM demo builder (`build-web-demo.sh`).

## Global Invariants

- **Full Cross-Game Trait Parity & Unified Craft Progression Authority** `[src/core/progression.rs:star_from_hint_max]`, `[src/core/progression.rs:resolve_hint]`, `[src/meta/state.rs:MetaState::complete_level]`, `[src/meta/profile.rs:Profile::complete_level]`, `[src/ui/tiling.rs:PuzzleApp::complete_tiling_level]`, `[src/ui/memory.rs:PuzzleApp::complete_memory_level]`, `[src/ui/sokoban.rs:PuzzleApp::complete_sokoban_level]`, `[src/ui/sudoku.rs:PuzzleApp::complete_sudoku_level]`: All **four** playable games (Tiling, Memory Match, Sokoban, Wood Sudoku) implement `core::GamePlugin`, `core::Game`, `core::HintProvider` (L1–L4), and `core::DifficultyScorer` with zero `crate::ui` imports under `src/games/`. Star calculations (`None => 3`, `L1|L2 => 2`, `L3 => 1`, `L4 => 0`), free hint rules (`hint_cost == 0`, Master disables L3/L4), and milestone unlocks (`SageFelt` at 6 stamps, `HoneyCedar` at 12 stamps) are defined once in `src/core/progression.rs` and applied through `MetaState` (`ProgressionSink`). All four games route hints through `resolve_hint` + `meta.charge_hint` and report victories via `meta.complete_level(...)` (Sokoban also tracks `best_steps`). Stored stars never regress, `L4` auto-solve records `cleared` without granting stars, `first_clear`, or overwriting `best_times` / `best_steps`, and `WorldMap::workshop_v05()` populates 4 regions (56 levels across all 4 games) with derived unlock checks.
- **FreePlay / Creative & Custom Blueprint Isolation** `[src/ui/tiling.rs:PuzzleApp::awards_completion]`, `[src/ui/tiling.rs:PuzzleApp::handle_request_hint]`, `[src/ui/memory.rs:PuzzleApp::handle_memory_hint]`, `[src/ui/sokoban.rs:PuzzleApp::handle_soko_hint]`, `[src/ui/sudoku.rs:PuzzleApp::handle_sudoku_hint]`, `[src/ui/tiling.rs:PuzzleApp::handle_request_solution]`: `GameMode::FreePlay` (including Creative Mode and Custom Blueprint playback) never awards stamps or stars, disables L4 auto-solve, and caps hints at L2 (entering `Won` with particles/sound and celebration overlay without meta rewards). `PuzzleApp` resolves hint availability via `crate::core::resolve_hint` before applying provider results so disabled, limit-capped, or dead-end hints report cleanly.
- **Async Solver Snapshot, Token Fencing & Input Safety** `[src/ui/mod.rs:PuzzleApp::update]`, `[src/ui/tiling.rs:PuzzleApp::spawn_solver_task]`, `[src/games/tiling/solver.rs:Solver::solve_cancellable]`: While a background Tiling solver task or solution playback animation is active, `PuzzleApp` clones board/tray inputs, blocks live board-mutating messages, cancels in-flight work via `CancelFlag` (`Ordering::Relaxed`, checked at entry and every `2048` DFS entries) on reset/navigation, and discards `HintDone`/`SolveDone` messages carrying stale tokens. Tiling `Undo`/`Redo` are also blocked while dragging.
- **Startup Plugin, Persisted Settings, Locale & Zero-Tofu Guarantees** `[src/main.rs:build_initial_state]`, `[src/main.rs:main]`, `[src/meta/settings.rs:Settings::load]`, `[src/ui/mod.rs:all_ui_and_i18n_strings_avoid_tofu_glyphs]`, `[src/games/sokoban/level.rs:library]`, `[src/games/sudoku/level.rs:library]`: Startup always registers all 4 plugins (`TilingPlugin`, `MemoryPlugin`, `SokobanPlugin`, `SudokuPlugin`), loads persisted `settings.json` (`language`, `sound_enabled`, `tier`, `theme`, `material`) with in-memory fallback to `Language::English` when `!cjk_available`, enforces zero unstyled `button(`/`text_input(` widgets and zero tofu-prone Unicode symbols/emoji across runtime UI/i18n strings via unit tests, verifies all 54 built-in Sokoban levels + bundled bonus pack parse with equal boxes/goals and valid BFS `par()`, and verifies all 18 built-in Wood Sudoku puzzles have unique solutions.
- **Cross-Module Geometry & Save Schema Contracts** `[src/games/tiling/board.rs:Board::new]`, `[src/games/tiling/persistence.rs:parse_and_migrate]`, `[src/games/tiling/blueprint_io.rs:CustomBlueprint::from_json]`, `[src/games/memory/input.rs:compute_memory_grid_layout]`, `[src/games/sudoku/input.rs:compute_sudoku_board_layout]`, `[src/ui/draw.rs:draw_sudoku_board_material]`: `Board::new` clamps `active_cols` to `1..=12` (`rows * active_cols <= 128` for `u128` solver bitmasks); `parse_and_migrate` and `CustomBlueprint::from_json` reject future `schema_version > 1` and invalid bounds; Memory Match and Wood Sudoku canvas rendering (`src/ui/draw.rs`) and `core::Game` hit-testing (`src/games/{memory,sudoku}/input.rs`) share exact unit-tested layout math.

## Global Side Effects

- **Local User Data Directory Persistence** `[src/meta/state.rs:MetaState::data_dir]`, `[src/meta/profile.rs:write_atomic]`, `[src/meta/profile.rs:Profile::load]`, `[src/meta/settings.rs:Settings::load]`, `[src/games/tiling/persistence.rs:TilingState::save_game]`, `[src/games/tiling/blueprint_io.rs:export_blueprint_to_dir]`, `[src/ui/tiling.rs:PuzzleApp::mark_tutorial_done]`: Creates and atomically writes (sibling temp file + rename) JSON files under `<dirs::data_dir()>/logic-wood-puzzle/` (`profile.json`, `settings.json`, `best_times.json`, `best_steps.json`, `save.json`, `blueprints/<slug>.json`) plus the `tutorial_done` marker (honoring `meta.data_dir` so `None` performs zero disk I/O in tests). `Profile::load` and `Settings::load` quarantine corrupt/future-version files to `profile.json.corrupt` / `settings.json.corrupt`; `TilingState::load_game` deletes `save.json` upon successful load or renames invalid saves to `save.json.broken-<unix_ts>` and logs to stderr.
- **Background Concurrency & Hardware I/O** `[src/ui/tiling.rs:PuzzleApp::spawn_solver_task]`, `[src/sound.rs:play]`, `[src/main.rs:load_cjk_font]`, `[src/main.rs:main]`: Spawns blocking Tiling solver jobs on Tokio's blocking pool, lazily spawns one persistent audio worker thread (`OnceLock<mpsc::Sender<SoundEffect>>`) decoding embedded wooden Foley WAVs to the default `rodio` output device, reads platform system font files (leaking the loaded CJK font buffer for process lifetime and registering its family name in GUI mode), and drives the OS window/event loop (except under `--smoke`, which prints to stdout and exits without writing to disk).
- **System Clocks & Timers** `[src/meta/state.rs:MetaState::checkin_now]`, `[src/games/memory/state.rs:MemoryState::start_game]`, `[src/games/tiling/state.rs:TilingState::tick_timer]`, `[src/ui/mod.rs:PuzzleApp::subscription]`: Reads local calendar date (`chrono::Local`, with backwards-clock guard), wall clock (`SystemTime::now()`), and monotonic clock (`Instant::now()`), and registers periodic `iced` timer subscriptions (`16ms` for animations and active Memory Match rounds, `120ms` for solver spinner, `1s` for Tiling and Wood Sudoku gameplay ticks).
- **Packaging & CI Pipelines** `[scripts/build-macos-app.sh]`, `[scripts/package-macos-dmg.sh]`, `[scripts/sign-windows.ps1]`, `[scripts/build-linux-appimage.sh]`, `[scripts/build-web-demo.sh]`, `[.github/workflows/ci.yml]`, `[.github/workflows/packaging.yml]`: macOS packaging compiles `target/release/bundle/osx/Logic Wood Puzzle.app` and `Logic-Wood-Puzzle-<version>-<arch>.dmg` (ad-hoc dry-run locally; Hardened Runtime + `notarytool`/`stapler` in CI on `v*` tags when Apple signing secrets are configured). Windows packaging builds static-CRT binaries (`+crt-static`), NSIS (`installer.nsi`) / WiX v4 MSI (`logic-wood-puzzle.wxs`) installers preserving `%APPDATA%\logic-wood-puzzle`, and runs `scripts/sign-windows.ps1` (`signtool.exe` or Azure Trusted Signing, `-DryRun` fallback). Linux packaging builds `.deb` (6 hicolor PNGs + scalable SVG + `.desktop` + `Recommends: fonts-noto-cjk`), AppImage (pinned `linuxdeploy` SHA-256), and `.rpm` (converted from `.deb` via `fpm`). CI runs a 3-OS Clippy + test matrix, shell syntax lint (`bash -n scripts/*.sh`), WASM unit tests + `wasm32` release build, and tag releases publish `SHA256SUMS.txt` alongside all installers and the Web/WASM bundle.

## System Verification

- Desktop tests: `cargo test` (**`507`** passing tests, `0` failed, `0` ignored)
- WASM engine tests: `cargo test --manifest-path web/wasm/Cargo.toml` (**`11`** passing tests, `0` failed, `0` ignored)
- Release solver perf budget: `cargo test --release -- perf_under_100ms_release` (`0.02s`, well under `< 100ms`; Wood Sudoku MRV solver runs in `0.28ms`)
- Lint & format: `cargo clippy --all-targets -- -D warnings` + `cargo clippy --manifest-path web/wasm/Cargo.toml --target wasm32-unknown-unknown -- -D warnings` (`0` warnings), `cargo fmt -- --check`, and `bash -n scripts/*.sh`

## Screenshots

| Collection Home (Sunlit 4-Card) | Collection Home (Walnut) | Workshop Collection Book (Stamp Map) |
|:-:|:-:|:-:|
| ![Collection Home](assets/screenshots/home.png) | ![Home Walnut](assets/screenshots/home_walnut.png) | ![Workshop Collection Book](assets/screenshots/collection.png) |
| **Tiling Puzzle** | **Memory Match** | **Sokoban** |
| ![Tiling Puzzle](assets/screenshots/tiling.png) | ![Memory Match](assets/screenshots/memory.png) | ![Sokoban](assets/screenshots/sokoban.png) |
| **Wood Sudoku (9×9 Classic)** | **Web / WASM Browser Demo (v1.0)** | |
| ![Wood Sudoku](assets/screenshots/sudoku.png) | ![Web WASM Demo](assets/screenshots/web_demo.png) | |

## Games

### Tiling Puzzle (铺块拼图)
The flagship game. Drag, rotate, and flip 19 wooden blocks across 11 types (10 shapes + 1 single-cell filler) to fill a 6×11 board or shaped obstacle boards (`Board.blocked`).
- **24 handcrafted 4-chapter obstacle stages** (`stages.rs`: Workshop Basics, Chamfered Frames, Pegged Boards, Master Silhouettes) alongside Full Challenge (6×11) and Free Play, displaying earned stars and best times per stage
- **26 curated 5-category Creative blueprints** (`creative.rs`: Nature, Animals, Architecture, Vehicles, Workshop) with completion celebration (no meta rewards)
- **Silhouette Blueprint Editor** (`blueprint_io.rs`, v0.5): interactive 6×11 wooden grid with fast exact-solvability verification (`verify_blueprint_exact_solvability`), versioned JSON export/import (`<data_dir>/blueprints/<slug>.json`), saved blueprint loader, and instant golden-outline gameplay (`start_custom_blueprint`)
- **Local deterministic Daily Seed** (`daily.rs`): one guaranteed-solvable daily puzzle per calendar date with zero streak counters or missed-day penalties
- Built-in backtracking solver (u128 bitmap + obstacle masking + identical-block symmetry pruning, solves large boards in `0.02s` release) with full-solution animation
- Drag-and-drop with automatic grid snapping, on-screen + keyboard rotate (R) / flip (F), right-click to remove, undo/redo (blocked during active drag), decoupled via `TilingInput`

### Memory Match (记忆翻牌)
Card-flip pairing puzzle — the collection's second game, with full `core::Game` / `HintProvider` / `DifficultyScorer` trait parity.
- Four difficulties: Beginner (4×3), Easy (4×4), Medium (6×4), Hard (6×5)
- **Solo & 2-Player Local Co-Play** (`MemoryPlayMode::CoPlay`): dedicated turn plaque (`P1`/`P2`), bonus turn on match, live per-player pair scoring, and winner/draw ceremony
- Responsive scaling layout (layout-parity tested between `games/memory/input.rs` and `ui/draw.rs`) with 15 carved wooden nature totem SVGs (colorblind-safe)
- Real-time preview & mismatch timers, `MemoryHintProvider` free progressive L1–L3 hints (including face-revealed L2 peek) + L4 auto-solve

### Sokoban (推箱子)
Sequential push puzzle — the collection's third game, with full `core::Game` / `HintProvider` / `DifficultyScorer` trait parity.
- **54 handcrafted 4-chapter levels** (Intro 12 / Beginner 14 / Intermediate 14 / Advanced 14) with XSB parser (`boxes == goals` validation) and lazy BFS par solver
- **External `.xsb`/`.txt`/`.json` level packs** (`pack.rs`) + bundled 4-level `assets/packs/workshop_bonus.xsb`, loadable live from the Custom Packs tab
- 5-tab chaptered & custom-pack level picker showing `Par`, personal `Best` steps, and earned stars; compact single-line playing toolbar
- Adjacent click-to-move with hover highlight or keyboard control (Arrows / WASD), undo/redo/reset
- **Cycle-safe two-box / 2×2 freeze-deadlock detection** (single-box corners, horizontal/vertical two-box wall locks, and 2×2 box/wall clusters) rendered directly on deadlocked boxes (terracotta tint + `×` mark) plus an in-game warning banner
- **Bounded BFS L1–L4 hints** (`Hint` progressive L1→L2→L3 with canvas honey box ring, push-direction arrow, and sage next-move target/arrow; `Solve Step` L4 optimal single step)
- Victory progression wired to `MetaState::complete_level` + `best_steps` recording (L4 auto-solve omits `best_steps`)

### Wood Sudoku (木刻数独)
Tactile wooden Sudoku — the collection's fourth game, achieving full `core::GamePlugin` / `Game` / `HintProvider` / `DifficultyScorer` parity.
- **3 grid sizes, 18 verified unique-solution puzzles**: 4×4 Starter (`2×2` boxes, 6 levels), 6×6 Artisan (`2×3` boxes, 6 levels), and 9×9 Classic (`3×3` boxes, 6 levels)
- **Fast bitmask + MRV solver (`0.28ms`)**: guarantees unique solutions and powers live-board hints & conflict/dead-end detection
- **Pencil notes & tactile controls**: toggleable Notes mode with automatic peer pruning, lossless undo/redo, real-time conflict highlight, keyboard navigation/input, and an on-screen wooden numpad (`1..=dim` + Notes + Erase)
- **Free L1–L4 hints & `MetaDelta` Stamp Ceremony**: progressive hints (`SudokuHintProvider`) and full Workshop Stamp / star / material-unlock ceremony with one-click Next Level

## Workshop Collection Book & Craft Meta (v1.0)
A privacy-first, zero-F2P cross-game Craft Meta layer (`ProgressionSink::complete_level`, free progressive hints, Workshop Stamp Album, unified 0–3★ records, `Sprout` / `Artisan` / `Master` tiers, and persisted `settings.json`) is wired across all four games and surfaced through the full-screen **Workshop Collection Book (`工坊收藏册`)**:
- **Tab 1 — Stamp Map (`印章地图`)**: Visually renders all 4 populated `WorldMap::workshop_v05()` craft regions (**Sprout Grove** 12, **Artisan Valley** 16, **Master Peak** 16, **Craft Sanctuary** 12 — **56 levels** across Tiling, Memory, Sokoban, and Wood Sudoku) with live stamp medallions, star counters, craft-framed star gates, and 1-click level launch.
- **Tab 2 — Materials (`桌面材质`)**: 2×2 craft gallery of all 4 tabletop skins (`SunlitBirch`, `WarmWalnut`, `SageFelt` at 6 stamps, `HoneyCedar` at 12 stamps) with 3-swatch bars and 1-click live equip persisted to `settings.json`.
- **Tab 3 — Wood Totems (`木刻图腾`)**: 5×3 cabinet showcasing all **15 carved wooden nature totem SVGs** with bilingual craft notes and collection badges tied to Memory Match stamps.

## Hint System & Full Cross-Game Trait Parity (LOG-8 + v1.0)
All four playable games implement `crate::core::GamePlugin`, `crate::core::Game`, `crate::core::HintProvider` (L1–L4), and `crate::core::DifficultyScorer` with zero `crate::ui` reverse dependencies under `src/games/`. Every game provides **free** tier-aware hints (`hint_cost == 0`, with `Tier::Master` disabling L3/L4 as a no-spoiler challenge mode) and unified star scoring (`star_from_hint_max`):
- **Tiling Puzzle** (`TilingHintProvider`):
  - **L1 nudge** — highlight the most-constrained region (cheap heuristic, no solver)
  - **L2 direction** — reveal which block type to focus on next in the tray, no board position
  - **L3 exact** — reveal the next precise placement (re-solves asynchronously from the *current* state)
  - **L4 auto-solve** — play the full solution sequence (always 0★, does not record `best_times`)
- **Memory Match** (`MemoryHintProvider`, capped by per-difficulty `hint_limit()`):
  - **L1** flashes an unmatched pair region, **L2** reveals a target card's face under a golden peek outline, **L3** auto-matches a pair, **L4** completes all remaining pairs (0★, disabled on Master).
- **Sokoban** (`SokobanHintProvider`, bounded BFS with lossless freeze-deadlock pruning):
  - **L1** highlights the next box to push along a shortest path (honey glow ring), **L2** overlays the push-direction arrow on that box, **L3** highlights the exact next player move (sage target cell + move arrow), **L4 (`Solve Step`)** executes one optimal step along the shortest path (0★, skips `best_steps`, disabled on Master).
- **Wood Sudoku** (`SudokuHintProvider`, live-board bitmask + MRV solver):
  - **L1** highlights the most-constrained (MRV) empty cell, **L2** lists legal candidates for that cell, **L3** overlays the exact live-board digit on the canvas, **L4 (`Solve Step`)** fills one solved cell along the MRV sequence (0★, skips `best_times`, disabled on Master), and cleanly reports `DeadEnd` on conflicting entries.

Tiling, Sokoban, and Wood Sudoku hints re-solve from the player's current live state and cleanly report dead ends.

## Visual System & Craft Desktop Materials (v1.0)
Hand-drawn **Sunlit Craft Workshop** aesthetic (spec: [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md)) with **4 live Craft Desktop Material skins** switchable from both the Home Material Switcher and the Workshop Collection Book, persisted in `settings.json`:
- **`SunlitBirch`** (default daytime warm linen & birch wood) and **`WarmWalnut`** (evening dark walnut) — unlocked out of the box
- **`SageFelt`** (botanical sage-linen felt, unlocks at **6 Workshop stamps**) and **`HoneyCedar`** (warm glowing honey-cedar, unlocks at **12 Workshop stamps**)
- Paired with **31 bespoke SVGs** (`assets/svg/`, including `game_sudoku.svg`), 7 wooden Foley WAVs (`assets/audio/`), custom wooden `text_input_style_mat` (0 default iced blue controls), and a dedicated square `1024×1024` wooden plaque app icon (`assets/icon.svg` → standard 10-size `assets/logo.icns`).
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

Additional features: timer and per-mode best-score tracking (persisted atomically), persisted user settings (`settings.json`: language, sound toggle, difficulty tier, theme, and desktop material with atomic writes and `.corrupt` quarantine), sound effects (7 embedded wooden Foley WAVs decoded on a lazy `rodio` worker thread, toggleable), block counter (placed/remaining + area), difficulty stats (attempts, hint usage), collapsible settings panel, Chinese/English language toggle (auto-fallback to English without CJK fonts), 30-minute cross-game session break reminder, and Tiling game-state persistence (auto-saves an active non-won Tiling session when leaving via New Game, resume from Collection Home or mode selection via single-use atomic `save.json` deleted on load).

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

### Web / WASM Zero-Install Browser Demo

Play all four wooden games in any modern browser with zero installation and zero external CDN calls (details in [`web/README.md`](./web/README.md)):

```bash
rustup target add wasm32-unknown-unknown
./scripts/build-web-demo.sh
python3 -m http.server -d web/dist 8080
```

- Pure-Rust `wasm32-unknown-unknown` engine (`web/wasm/`, zero `[dependencies]`): **`32.09 KiB`** gzipped WASM (`80.70 KiB` raw), **`59.26 KiB`** core shell + WASM gzipped, **`165.25 KiB`** total offline bundle including 32 SVGs & 7 wooden Foley WAVs.

### Cross-Platform Packaging & Release Signing

Full build, signing, notarization, and static-hosting runbook: [`docs/RELEASE-SIGNING.md`](./docs/RELEASE-SIGNING.md) & [`scripts/README.md`](./scripts/README.md).

- **macOS (`.app` & `.dmg`)**: `./scripts/package-macos-dmg.sh --dry-run` (local ad-hoc signing + mounted `--smoke`; CI executes Apple Developer ID Hardened Runtime signing, `notarytool`, and `stapler` on `v*` tags when Apple secrets are configured).
- **Windows (NSIS / WiX v4 MSI & Portable `.zip`)**: static-CRT builds (`+crt-static`) with `assets/icon.ico`, `packaging/windows/installer.nsi` & `packaging/windows/logic-wood-puzzle.wxs` (preserving `%APPDATA%\logic-wood-puzzle`), and dual-backend Authenticode signing via `scripts/sign-windows.ps1` (`signtool.exe` or Azure Trusted Signing, plus `-DryRun`).
- **Linux (`.deb` / AppImage / `.rpm`)**: `cargo deb` (`assets/icons/hicolor/` 6-size PNGs + `Recommends: fonts-noto-cjk` with automatic English fallback when CJK fonts are absent), `./scripts/build-linux-appimage.sh` (pinned `linuxdeploy` SHA-256), and CI `.rpm` conversion via `fpm`.

## Testing

```bash
cargo test
cargo test --release -- perf_under_100ms_release
cargo test --manifest-path web/wasm/Cargo.toml
cargo clippy --all-targets -- -D warnings
cargo clippy --manifest-path web/wasm/Cargo.toml --target wasm32-unknown-unknown -- -D warnings
bash -n scripts/*.sh
```

**507 desktop tests** + **11 WASM engine tests** pass (`0` failed, `0` ignored, `0` clippy warnings across the 3-OS desktop + `wasm32` CI matrix; `perf_under_100ms_release` completes in `0.02s`) — unit tests, property tests ([proptest](https://github.com/proptest-rs/proptest)), full 4-game trait parity tests, Tiling 24-stage / 26-blueprint / Daily Seed / Silhouette Blueprint Editor JSON & solver tests, 54-level Sokoban & external pack parser tests, Memory 2P Co-Play tests, Wood Sudoku 4×4/6×6/9×9 unique-solution & MRV solver/hint tests, populated 4-region `WorldMap::workshop_v05()` & Workshop Collection Book (including per-tab scroll-ID isolation) tests, Craft Desktop Material unlock/persistence tests, pure-Rust WASM engine solver/deadlock/FFI tests, canvas renderer & input tests, profile/settings persistence & audio tests, meta-layer regression suites, and cross-game victory & UI/no-tofu-glyph integration tests.

## Project Structure

```text
assets/
├── audio/                           # 7 embedded wooden Foley WAVs
├── icons/hicolor/                   # 6-size Linux hicolor PNG app icons (16, 32, 48, 128, 256, 512)
├── packs/                           # Bundled external Sokoban level packs
│   └── workshop_bonus.xsb           #   4-level Workshop Bonus pack (.xsb)
├── svg/                             # 31 bespoke SVGs (4 game boxes incl. game_sudoku.svg, 12 toolbar icons, 15 nature totems)
├── icon.ico                         # Multi-resolution Windows app & installer icon
├── icon.svg                         # Dedicated 1024×1024 square wooden app icon source
├── logo.svg                         # Vector brand artwork (preserved for README/banners)
├── logo.icns                        # Standard 10-size macOS app icon bundle
├── logic-wood-puzzle.desktop        # Linux FreeDesktop entry (4 games + StartupWMClass)
└── screenshots/                     # Verified release-build & browser screenshots
    ├── home.png                     #   Collection Home (Sunlit Birch 4-Card + Collection Book pill)
    ├── home_walnut.png              #   Collection Home (Warm Walnut)
    ├── collection.png               #   Workshop Collection Book (4-region Stamp Map)
    ├── tiling.png                   #   Tiling Puzzle (Rotate/Flip buttons & 19-block tray)
    ├── memory.png                   #   Memory Match (15 carved wooden nature totems)
    ├── sokoban.png                  #   Sokoban (carved wooden puppet & single-line toolbar)
    ├── sudoku.png                   #   Wood Sudoku (9×9 Classic on Warm Walnut)
    └── web_demo.png                 #   Web / WASM zero-install browser demo (Sunlit Craft Workshop)
packaging/
├── macos/
│   └── entitlements.plist           # Minimal Hardened Runtime entitlements (<dict/>)
└── windows/
    ├── installer.nsi                # NSIS Windows installer (preserves %APPDATA%\logic-wood-puzzle)
    └── logic-wood-puzzle.wxs        # WiX v4 MSI installer definition (fixed UpgradeCode)
scripts/
├── README.md                        # Build, packaging & signing script contracts
├── build-macos-app.sh               # macOS .app packager (host/universal, 10-size .icns, Cargo.toml version)
├── package-macos-dmg.sh             # macOS DMG builder, codesign/notarytool/stapler & --dry-run verifier
├── Info.plist.template              # macOS bundle plist template (v1.0.0)
├── sign-windows.ps1                 # Windows Authenticode signer (signtool.exe & Azure Trusted Signing, -DryRun)
├── build-linux-appimage.sh          # Linux AppImage packager (pinned linuxdeploy SHA-256 + isolated --smoke)
└── build-web-demo.sh                # Web/WASM release builder, offline bundler & payload budget gate
web/
├── README.md                        # Web/WASM architecture, payload budgets & local preview guide
├── index.html                       # Offline Sunlit Craft Workshop browser shell
├── style.css                        # 4-material Craft Desktop palettes for web
├── app.js                           # Browser UI & WASM C-ABI glue (zero external URLs)
├── .gitignore                       # Ignores dist/, wasm/target/, wasm/Cargo.lock
└── wasm/                            # Isolated zero-dependency Rust wasm32-unknown-unknown engine
    ├── Cargo.toml                   #   Standalone [workspace] crate (opt-level="z", LTO, strip)
    └── src/lib.rs                   #   4-game solvers, deadlock detector, C-ABI exports & 11 unit tests
src/
├── main.rs                          # App entry, --smoke CLI, font loading, material theme, 4-plugin registration
├── sound.rs                         # 7 embedded wooden Foley WAVs on a lazy persistent rodio worker thread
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
│   ├── tiling/                      #   Tiling puzzle (animation, block, blueprint_io, board, creative, daily, difficulty, hint, i18n, input, mod, persistence, solver, stages, state)
│   ├── memory/                      #   Memory match (difficulty, hint, input, mod, state — Solo + 2P Co-Play)
│   ├── sokoban/                     #   Sokoban (difficulty, hint, i18n, input, level, mod, pack, persistence, state — 54 levels + external packs)
│   └── sudoku/                      #   Wood Sudoku (board, difficulty, hint, i18n, input, level, mod, solver, state — 4×4/6×6/9×9, 18 unique puzzles)
├── meta/                            # Cross-game meta layer & persisted settings (LOG-9)
│   ├── mod.rs                       #   Module root + re-exports (`MetaState`, `ThemeMode`, `DesktopMaterial`)
│   ├── state.rs                     #   MetaState — stamps/stars/materials/WorldMap v0.5/settings/best records
│   ├── profile.rs                   #   Persisted player profile (Workshop Stamp Album, material unlocks, atomic + quarantine)
│   ├── settings.rs                  #   Persisted user settings (`language`, `sound_enabled`, `tier`, `theme`, `material`)
│   ├── registry.rs                  #   GamePlugin registry (game-picker source of truth)
│   ├── map.rs                       #   WorldMap (`workshop_v05()` 4 populated regions / 56 levels + unlock helpers)
│   ├── regression.rs                #   Economic/craft meta regression tests
│   └── region_unlock_regression.rs  #   Region-unlock integration tests
└── ui/                              # Screen-split Elm shell & procedural wood renderer
    ├── mod.rs                       #   PuzzleApp root (102-variant Message, dispatch, subscription, canvas::Program, shared styles)
    ├── theme.rs                     #   4-material Craft palettes (`SunlitBirch`, `WarmWalnut`, `SageFelt`, `HoneyCedar`) & widget/text_input styles
    ├── svg_assets.rs                #   31 embedded bespoke SVGs + 15-totem bilingual `TotemMeta`
    ├── home.rs                      #   4-card Collection Home (localized titles, Material Switcher, Collection Book pill, Continue save)
    ├── meta_hud.rs                  #   Home Meta HUD, Stamp Album pill, Material Switcher, Tier switcher, persisted settings handlers
    ├── collection.rs                #   3-tab Workshop Collection Book (`StampMap`, `Materials`, 15-totem `Totems`, isolated per-tab scroll IDs)
    ├── tiling.rs                    #   Tiling views (24 stages, 26 blueprints, Daily Seed, Silhouette Blueprint Editor, gameplay), solver lifecycle
    ├── memory.rs                    #   Memory Match views (Solo + 2P Co-Play turn plaque & winner ceremony), real-dt tick
    ├── sokoban.rs                   #   Sokoban views (5-tab 54-level & custom-pack selector, compact toolbar, deadlock/hint banner)
    ├── sudoku.rs                    #   Wood Sudoku views (3-size 18-level selector, canvas + tactile numpad, hints, Victory Ceremony)
    └── draw.rs                      #   4-material Canvas renderer (carved obstacle pegs, blueprint overlay, Memory grid, Sokoban diorama, Wood Sudoku board)
docs/
├── MASTER-SPEC.md                   # Canonical product & design specification (v0.3–v1.0)
├── RELEASE-SIGNING.md               # Cross-platform v1.0 packaging, signing, notarization & static web runbook
├── design-collection.md             # Collection-level incremental architecture
├── user-guide.md                    # Player user guide (zh-CN)
└── archive/                         # Archived pre-v0.3 specs & historical design docs
```

## Tech Stack

- **Language**: Rust (`1.87+`)
- **Desktop GUI**: [iced](https://github.com/iced-rs/iced) 0.13 (Elm Architecture, `canvas` + `tokio` + `svg` features, 4 custom Craft Material themes)
- **Web Demo**: Isolated pure-Rust `wasm32-unknown-unknown` crate (`web/wasm/`, zero dependencies, `32.09 KiB` gzipped) + offline HTML/CSS/JS shell
- **Rendering**: iced Canvas procedural wood renderer + 31 compile-time embedded bespoke SVGs (`assets/svg/`)
- **Audio**: [rodio](https://github.com/RustAudio/rodio) 0.19 (7 compile-time embedded wooden Foley WAVs decoded on a lazy persistent worker thread)
- **Testing**: [proptest](https://github.com/proptest-rs/proptest) (property testing) + integration/regression suites (`507` desktop + `11` WASM tests)
- **Architecture**: Model-View-Update (Elm) with a 4-game `GamePlugin` registry

## License

[MIT](LICENSE)
