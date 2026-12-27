# Project Conventions (for AI Agents)

This file is read by Claude Code, Hermes Agent, OpenCode, and other AI assistants.

## Language Rules

- **Code comments**: English only
- **Documentation**:
  - Root user-facing docs MUST stay bilingual-synced in English and Chinese: `README.md` and `README.zh-CN.md`
  - Module contracts (`src/**/README.md`, `scripts/README.md`, `web/README.md`) are maintained in English alongside code
  - Specs and guides under `docs/` use single-language ownership (no forced duplication; update the canonical file in its own language whenever behavior/architecture changes)
  - Future root translations follow `<filename>.<lang>.md`
- **Identifiers**: English
- **Commit messages**: English

## Build & Testing Policy

- **Version & MSRV**: `v1.0.0`, Rust `1.87+` (`rust-version = "1.87"` in `Cargo.toml`, required by `u32::is_multiple_of` and `iced 0.13` with the `svg` feature for 31 bespoke SVGs); WASM demo requires `wasm32-unknown-unknown` target
- Every new feature MUST have corresponding tests
- Every bug fix MUST have a regression test
- Tests MUST NOT mutate the user's real OS data directory — use `MetaState::with_data_dir(None)` or temporary directories
- Before release / PR merge, all checks must pass:
  - `cargo fmt -- --check` (zero formatting drift per `rustfmt.toml`)
  - `cargo clippy --all-targets -- -D warnings` (zero warnings)
  - `cargo test` (all `507` desktop unit, property, regression, and integration tests pass)
  - `cargo test --release -- perf_under_100ms_release` (release solver perf budget `< 100ms`)
  - `cargo test --manifest-path web/wasm/Cargo.toml` (all `11` pure-Rust WASM engine tests pass)
  - `cargo clippy --manifest-path web/wasm/Cargo.toml --target wasm32-unknown-unknown -- -D warnings` (zero warnings)
  - `bash -n scripts/*.sh` (all build/packaging scripts syntax-clean)

## Code Style

- `cargo fmt` for formatting (`rustfmt.toml`: `edition = "2021"`, `max_width = 120`, `use_field_init_shorthand = true`)
- `cargo clippy --all-targets -- -D warnings` zero warnings
- Public functions must have `///` doc comments (in English)
- **No-tofu-glyph UI rule**: Do not put emoji or tofu-prone Unicode symbols in runtime UI labels or i18n strings; stick to plain localized text and verified crisp glyphs (`★`, `·`, `←`). Enforced by unit tests (`all_ui_and_i18n_strings_avoid_tofu_glyphs` and `format_stars_uses_only_verified_crisp_glyphs` in `src/ui/mod.rs`)
- **Strict layer isolation**: Zero `crate::ui` imports under `src/games/` — games emit game-local input types (`TilingInput`, `MemoryInput`, `SokobanMessage`, `SudokuInput`) translated by `src/ui/`

## Architecture

- **Language & GUI**: Rust + `iced 0.13` (with `svg` feature for 31 bespoke SVGs incl. `assets/svg/game_sudoku.svg`; Elm Architecture: Model-View-Update, 4 live Craft Desktop Material themes, custom wooden `text_input_style_mat`)
- **Visual System**: **Sunlit Craft Workshop** (`docs/MASTER-SPEC.md`) — 4 live Craft Desktop Materials (`SunlitBirch`, `WarmWalnut`, `SageFelt` at 6 stamps, `HoneyCedar` at 12 stamps), 4-card Wooden Box Home, 3-tab **Workshop Collection Book** (`StampMap` / `Materials` / 15-totem `Totems`, with isolated per-tab `scrollable::Id` & fixed slots in `src/ui/collection.rs`), procedural wood bevel/grain/knots/shadows, carved inlaid obstacle pegs (`Board.blocked`), pairwise-distinct 11-type `TextureSig` for colorblind safety, and 3-stage victory feedback
- **Plugin Collection & Full Trait Parity**: `GamePlugin` + `Registry` (`src/core/traits.rs`, `src/meta/registry.rs`) hosting all 4 playable wooden games: Tiling Puzzle (24 4-chapter obstacle stages, 26 5-category Creative blueprints, local deterministic Daily Seed, **Silhouette Blueprint Editor** with solver verification & JSON export/import), Memory Match (Solo + 2-Player Local Co-Play + 15 carved wood totems), Sokoban (54 4-chapter levels + external `.xsb`/`.txt`/`.json` packs & bundled `assets/packs/workshop_bonus.xsb`), and **Wood Sudoku** (4×4 Starter / 6×6 Artisan / 9×9 Classic, 18 verified unique-solution puzzles, `0.28ms` bitmask+MRV solver, pencil notes, free L1–L4 hints, `MetaDelta` stamps). All 4 playable games implement `core::GamePlugin`, `core::Game`, `core::HintProvider` (L1–L4), and `core::DifficultyScorer`, with zero `crate::ui` reverse dependencies under `src/games/`
- **Meta Layer**: `MetaState` (`ProgressionSink`) managing Craft Meta, Workshop Stamp Album, unlocked desktop materials (`DesktopMaterial`), tier challenge modes (`Sprout` / `Artisan` / `Master`), populated 4-region `WorldMap::workshop_v05()` (56 levels across all 4 games), atomic JSON profile/records persistence, and persisted user settings (`src/meta/settings.rs` -> `settings.json`: `language`, `sound_enabled`, `tier`, `theme`, `material`, atomic writes + `.corrupt` quarantine)
- **Web/WASM Zero-Install Demo**: Isolated zero-dependency pure-Rust `wasm32-unknown-unknown` workspace (`web/wasm/`, `32.09 KiB` gzipped WASM / `59.26 KiB` core shell+WASM gzipped / `165.25 KiB` total offline bundle) paired with an offline Sunlit Craft Workshop shell (`web/index.html`, `web/style.css`, `web/app.js`, `./scripts/build-web-demo.sh`, `web/README.md`)
- **Cross-Platform Packaging & Signing (`v1.0.0`)**: macOS `.app` & DMG (`scripts/build-macos-app.sh`, `scripts/package-macos-dmg.sh`, `packaging/macos/entitlements.plist`), Windows static-CRT NSIS/WiX v4 installers + `assets/icon.ico` + dual-backend Authenticode signing (`packaging/windows/`, `scripts/sign-windows.ps1`), Linux `.deb` (`assets/icons/hicolor/` 6-size PNGs + `Recommends: fonts-noto-cjk`) / AppImage (`scripts/build-linux-appimage.sh`) / `.rpm` (`fpm`); full runbook in `docs/RELEASE-SIGNING.md`
- **Concurrency & Audio**: Cancellable Tokio `spawn_blocking` Tiling solver (`CancelFlag` + token fencing); 7 embedded wooden Foley WAVs (`assets/audio/`) decoded on a lazy persistent `rodio` worker thread (`src/sound.rs`)
- **Testing**: `proptest` for property-based tests + economic/region-unlock/victory/UI/glyph/WASM regression suites (`507` desktop + `11` WASM tests passing, 0 clippy warnings across desktop & `wasm32`, `0.02s` release solver perf budget)
- **i18n**: Type-safe per-game `I18nKey` enums (`Chinese` / `English`, auto-fallback to English when no CJK font is available) and localized Home game titles

## File Structure

```text
assets/                          # Audio WAVs, 31 SVGs, icon.ico, icons/hicolor/ (6 PNGs), icon.svg, logo.icns, packs/, screenshots/ (incl. web_demo.png)
docs/                            # MASTER-SPEC.md, RELEASE-SIGNING.md, design-collection.md, user-guide.md, archive/
packaging/
├── macos/entitlements.plist     # Minimal macOS Hardened Runtime entitlements (<dict/>)
└── windows/                     # NSIS installer (installer.nsi) & WiX v4 MSI (logic-wood-puzzle.wxs)
scripts/                         # build-macos-app.sh, package-macos-dmg.sh, Info.plist.template, sign-windows.ps1, build-linux-appimage.sh, build-web-demo.sh, README.md
web/                             # Offline Sunlit Craft Workshop Web/WASM demo (index.html, style.css, app.js, README.md, wasm/ standalone Rust crate)
src/
├── main.rs                      # App entry, --smoke CLI, CJK font loading, 4-plugin registration, material theme
├── sound.rs                     # 7 embedded wooden Foley WAVs on a lazy persistent rodio worker thread
├── core/                        # Game-agnostic traits, enums & pure progression math
│   ├── mod.rs                   #   Module root + re-exports
│   ├── kinds.rs                 #   GameKind enum (Tiling/Memory/Sudoku/Sokoban)
│   ├── traits.rs                #   Game + GamePlugin traits
│   ├── hint.rs                  #   HintProvider trait & HintResult (4-level contract)
│   ├── difficulty.rs            #   DifficultyScorer trait & DifficultyScore
│   ├── progression.rs           #   Tier, HintLevel, CompletionReport, MetaDelta, ProgressionSink, pure progression math
│   └── language.rs              #   Language enum (Chinese/English)
├── games/                       # 4 playable game plugins + cross-game tests (zero crate::ui imports)
│   ├── mod.rs                   #   Module root
│   ├── victory_integration_tests.rs # Cross-game victory & progression integration tests
│   ├── tiling/                  #   Tiling Puzzle (animation, block, blueprint_io, board, creative, daily, difficulty, hint, i18n, input, mod, persistence, solver, stages, state)
│   ├── memory/                  #   Memory Match (difficulty, hint, input, mod, state — Solo + 2P Co-Play)
│   ├── sokoban/                 #   Sokoban (difficulty, hint, i18n, input, level, mod, pack, persistence, state — 54 levels + external packs)
│   └── sudoku/                  #   Wood Sudoku (board, difficulty, hint, i18n, input, level, mod, solver, state — 4×4/6×6/9×9, 18 unique puzzles)
├── meta/                        # Cross-game progression, settings & plugin registry
│   ├── mod.rs                   #   Module root + re-exports (`MetaState`, `ThemeMode`, `DesktopMaterial`)
│   ├── state.rs                 #   MetaState (ProgressionSink, stamps, materials, WorldMap v0.5, settings setters, best_times/best_steps)
│   ├── profile.rs               #   Persisted Profile (Workshop Stamp Album, material unlocks, atomic + quarantine)
│   ├── settings.rs              #   Persisted Settings (`language`, `sound_enabled`, `tier`, `theme`, `material`; atomic + quarantine)
│   ├── registry.rs              #   GamePlugin registry
│   ├── map.rs                   #   WorldMap (`workshop_v05()` 4 populated regions / 56 levels + unlock helpers)
│   ├── regression.rs            #   Craft Meta regression suite
│   └── region_unlock_regression.rs # Region-unlock integration tests
└── ui/                          # Screen-split Elm UI shell & procedural wood renderer
    ├── mod.rs                   #   PuzzleApp root (102-variant Message, dispatch, subscription, canvas::Program, CJK font hook, shared styles)
    ├── theme.rs                 #   4-material Craft palettes (`SunlitBirch`, `WarmWalnut`, `SageFelt`, `HoneyCedar`) & widget/text_input styles
    ├── svg_assets.rs            #   31 embedded bespoke SVGs + 15-totem bilingual `TotemMeta`
    ├── home.rs                  #   4-card Collection Home screen (localized game titles, Material Switcher, Collection Book pill, Continue save)
    ├── meta_hud.rs              #   Home Meta HUD, Stamp Album pill, Material Switcher, Tier switcher, persisted settings handlers
    ├── collection.rs            #   3-tab Workshop Collection Book (`StampMap`, `Materials`, 15-totem `Totems`, isolated per-tab scroll IDs)
    ├── tiling.rs                #   Tiling views (24 stages, 26 blueprints, Daily Seed, Silhouette Blueprint Editor, gameplay), drag/solver lifecycle
    ├── memory.rs                #   Memory Match views (Solo + 2P Co-Play turn plaque & winner ceremony), real-dt tick
    ├── sokoban.rs               #   Sokoban views (5-tab 54-level & custom-pack selector, compact toolbar, deadlock banner)
    ├── sudoku.rs                #   Wood Sudoku views (3-size 18-level selector, canvas + tactile numpad, hints, Victory Ceremony)
    └── draw.rs                  #   4-material Canvas wood renderer (carved obstacle pegs, blueprint overlay, Memory grid, Sokoban diorama, Wood Sudoku board)
```

## Doc Update Rule

When making ANY behavioral or architectural change, check if these need updating:
- `README.md` + `README.zh-CN.md` (always keep both languages in sync)
- Affected module contracts (`src/**/README.md`, `scripts/README.md`, `web/README.md`)
- Affected design/spec docs under `docs/` (`docs/user-guide.md`, `docs/MASTER-SPEC.md`, `docs/RELEASE-SIGNING.md`, `docs/design-collection.md`, etc.)
- `CLAUDE.md` (if architecture, layout, or build/test commands change)
