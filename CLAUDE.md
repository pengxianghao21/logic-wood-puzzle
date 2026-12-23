# Project Conventions (for AI Agents)

This file is read by Claude Code, Hermes Agent, OpenCode, and other AI assistants.

## Language Rules

- **Code comments**: English only
- **Documentation**:
  - Root user-facing docs MUST stay bilingual-synced in English and Chinese: `README.md` and `README.zh-CN.md`
  - Module contracts (`src/**/README.md`, `scripts/README.md`) are maintained in English alongside code
  - Specs and guides under `docs/` use single-language ownership (no forced duplication; update the canonical file in its own language whenever behavior/architecture changes)
  - Future root translations follow `<filename>.<lang>.md`
- **Identifiers**: English
- **Commit messages**: English

## Build & Testing Policy

- **MSRV**: Rust `1.87+` (`rust-version = "1.87"` in `Cargo.toml`, required by `u32::is_multiple_of` and `iced 0.13 (启用 `svg` feature 渲染 30+ SVG 素材)` (with `svg` feature for 30+ bespoke SVGs))
- Every new feature MUST have corresponding tests
- Every bug fix MUST have a regression test
- Tests MUST NOT mutate the user's real OS data directory — use `MetaState::with_data_dir(None)` or temporary directories
- Before release / PR merge, all checks must pass:
  - `cargo fmt -- --check` (zero formatting drift per `rustfmt.toml`)
  - `cargo clippy --all-targets -- -D warnings` (zero warnings)
  - `cargo test` (all unit, property, regression, and integration tests pass)
  - `cargo test --release -- perf_under_100ms_release` (release solver perf budget `< 100ms`)

## Code Style

- `cargo fmt` for formatting (`rustfmt.toml`: `edition = "2021"`, `max_width = 120`, `use_field_init_shorthand = true`)
- `cargo clippy --all-targets -- -D warnings` zero warnings
- Public functions must have `///` doc comments (in English)
- **No-tofu-glyph UI rule**: Do not put emoji or tofu-prone Unicode symbols in runtime UI labels or i18n strings; stick to plain localized text and verified crisp glyphs (`★`, `·`, `←`). Enforced by unit tests (`all_ui_and_i18n_strings_avoid_tofu_glyphs` and `format_stars_uses_only_verified_crisp_glyphs` in `src/ui/mod.rs`)
- **Strict layer isolation**: Zero `crate::ui` imports under `src/games/` — games emit game-local input types (`TilingInput`, `MemoryInput`, `SokobanMessage`) translated by `src/ui/`

## Architecture

- **Language & GUI**: Rust + `iced 0.13` (with `svg` feature for 30+ bespoke SVGs; Elm Architecture: Model-View-Update, 4 live Craft Desktop Material themes)
- **Visual System**: **Sunlit Craft Workshop** (`docs/MASTER-SPEC.md`) — 4 live Craft Desktop Materials (`SunlitBirch`, `WarmWalnut`, `SageFelt` at 6 stamps, `HoneyCedar` at 12 stamps), procedural wood bevel/grain/knots/shadows, carved inlaid obstacle pegs (`Board.blocked`), pairwise-distinct 11-type `TextureSig` for colorblind safety, and 3-stage victory feedback
- **Plugin Collection & Full Trait Parity**: `GamePlugin` + `Registry` (`src/core/traits.rs`, `src/meta/registry.rs`) hosting Tiling Puzzle (24 4-chapter obstacle stages, 26 5-category Creative blueprints, local deterministic Daily Seed), Memory Match (Solo + 2-Player Local Co-Play), and Sokoban (54 4-chapter levels + external `.xsb`/`.txt`/`.json` packs & bundled `assets/packs/workshop_bonus.xsb`); `GameKind::Sudoku` reserved for v0.5. All 3 playable games implement `core::Game`, `core::HintProvider` (L1–L4), and `core::DifficultyScorer`, with zero `crate::ui` reverse dependencies under `src/games/`
- **Meta Layer**: `MetaState` (`ProgressionSink`) managing Craft Meta, Workshop Stamp Album, unlocked desktop materials (`DesktopMaterial`), tier economy (`Sprout` / `Artisan` / `Master`), `WorldMap`, atomic JSON profile/records persistence, and persisted user settings (`src/meta/settings.rs` -> `settings.json`: `language`, `sound_enabled`, `tier`, `theme`, `material`, atomic writes + `.corrupt` quarantine)
- **Concurrency & Audio**: Cancellable Tokio `spawn_blocking` Tiling solver (`CancelFlag` + token fencing); 7 embedded wooden Foley WAVs (`assets/audio/`) decoded on a lazy persistent `rodio` worker thread (`src/sound.rs`)
- **Testing**: `proptest` for property-based tests + economic/region-unlock/victory/UI/glyph regression suites (`447` tests passing, 0 clippy warnings, `0.02s` release solver perf budget)
- **i18n**: Type-safe per-game `I18nKey` enums (`Chinese` / `English`, auto-fallback to English when no CJK font is available) and localized Home game titles

## File Structure

```text
src/
├── main.rs                      # App entry, --smoke CLI, CJK font loading, plugin registration, startup check-in
├── sound.rs                     # Procedural sine-wave SFX on a lazy persistent rodio worker thread
├── core/                        # Game-agnostic traits, enums & pure progression math
│   ├── mod.rs                   #   Module root + re-exports
│   ├── kinds.rs                 #   GameKind enum (Tiling/Memory/Sudoku/Sokoban)
│   ├── traits.rs                #   Game + GamePlugin traits
│   ├── hint.rs                  #   HintProvider trait & HintResult (4-level contract)
│   ├── difficulty.rs            #   DifficultyScorer trait & DifficultyScore
│   ├── progression.rs           #   Tier, HintLevel, CompletionReport, MetaDelta, ProgressionSink, pure economy math
│   └── language.rs              #   Language enum (Chinese/English)
├── games/                       # Playable game plugins + cross-game tests (zero crate::ui imports)
│   ├── mod.rs                   #   Module root
│   ├── victory_integration_tests.rs # Cross-game victory & progression integration tests
│   ├── tiling/                  #   Tiling Puzzle (animation, block, board, creative, daily, difficulty, hint, i18n, input, mod, persistence, solver, stages, state)
│   ├── memory/                  #   Memory Match (difficulty, hint, input, mod, state — Solo + 2P Co-Play)
│   └── sokoban/                 #   Sokoban (difficulty, hint, i18n, input, level, mod, pack, persistence, state — 54 levels + external packs)
├── meta/                        # Cross-game progression, settings & plugin registry
│   ├── mod.rs                   #   Module root + re-exports (`MetaState`, `ThemeMode`, `DesktopMaterial`)
│   ├── state.rs                 #   MetaState (ProgressionSink, stamps, materials, settings setters, best_times/best_steps)
│   ├── profile.rs               #   Persisted Profile (Workshop Stamp Album, material unlocks, atomic + quarantine)
│   ├── settings.rs              #   Persisted Settings (`language`, `sound_enabled`, `tier`, `theme`, `material`; atomic + quarantine)
│   ├── registry.rs              #   GamePlugin registry
│   ├── map.rs                   #   WorldMap region-unlock derivation
│   ├── regression.rs            #   Craft Meta regression suite
│   └── region_unlock_regression.rs # Region-unlock integration tests
└── ui/                          # Screen-split Elm UI shell & procedural wood renderer
    ├── mod.rs                   #   PuzzleApp root (71-variant Message, dispatch, subscription, canvas::Program, CJK font hook, shared styles)
    ├── theme.rs                 #   4-material Craft palettes (`SunlitBirch`, `WarmWalnut`, `SageFelt`, `HoneyCedar`) & widget styles
    ├── svg_assets.rs            #   30+ embedded bespoke SVGs
    ├── home.rs                  #   Collection Home screen (localized game titles, Material Switcher, Continue save, navigation)
    ├── meta_hud.rs              #   Home Meta HUD, Material Switcher, Tier switcher, persisted settings handlers
    ├── tiling.rs                #   Tiling views (24 stages, 26 blueprints, Daily Seed, gameplay/overlays), drag/solver lifecycle
    ├── memory.rs                #   Memory Match views (Solo + 2P Co-Play turn plaque & winner ceremony), real-dt tick
    ├── sokoban.rs               #   Sokoban views (5-tab 54-level & custom-pack selector, compact toolbar, deadlock banner)
    └── draw.rs                  #   4-material Canvas wood renderer (carved obstacle pegs, responsive Memory grid, Sokoban diorama)
```

## Doc Update Rule

When making ANY behavioral or architectural change, check if these need updating:
- `README.md` + `README.zh-CN.md` (always keep both languages in sync)
- Affected module contracts (`src/**/README.md`, `scripts/README.md`)
- Affected design/spec docs under `docs/` (`docs/user-guide.md`, `docs/MASTER-SPEC.md`, `docs/design-collection.md`, etc.)
- `CLAUDE.md` (if architecture, layout, or build/test commands change)
