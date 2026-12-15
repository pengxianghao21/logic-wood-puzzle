# Project Conventions (for AI Agents)

This file is read by Claude Code, Hermes Agent, OpenCode, and other AI assistants.

## Language Rules

- **Code comments**: English only
- **Documentation**:
  - Root user-facing docs MUST stay synced in both English and Chinese: `README.md` and `README.zh-CN.md`
  - Module contracts (`src/**/README.md`, `scripts/README.md`) are maintained in English alongside code
  - Design/product specs under `docs/` may be written in Chinese or English (update affected specs whenever behavior/architecture changes)
  - Future translations follow `<filename>.<lang>.md`
- **Identifiers**: English
- **Commit messages**: English

## Build & Testing Policy

- **MSRV**: Rust `1.87+` (`rust-version = "1.87"` in `Cargo.toml`, required by `u32::is_multiple_of` and `iced 0.13`)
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

## Architecture

- **Language & GUI**: Rust + `iced 0.13` (Elm Architecture: Model-View-Update, `Theme::Dark`)
- **Visual System**: Hand-drawn **Wood Visual System** (`docs/visual-system.md`) — procedural wood bevel/grain/knots/shadows, dark walnut surfaces, pairwise-distinct 11-type `TextureSig` for colorblind safety, and 3-stage victory feedback (replaced earlier Liquid Glass theme)
- **Plugin Collection**: `GamePlugin` + `Registry` (`src/core/traits.rs`, `src/meta/registry.rs`) hosting Tiling Puzzle, Memory Match, and Sokoban (`GameKind::Sudoku` reserved)
- **Meta Layer**: `MetaState` (`ProgressionSink`) managing coins, stars, EXP/level, daily check-in, tier economy (`Sprout` / `Artisan` / `Master`), `WorldMap`, and atomic JSON persistence
- **Concurrency & Audio**: Cancellable Tokio `spawn_blocking` Tiling solver (`CancelFlag` + token fencing); `rodio` programmatic sine-wave synthesis on a lazy persistent worker thread (`src/sound.rs`, no external audio files)
- **Testing**: `proptest` for property-based tests + economic/region-unlock/victory/UI regression suites
- **i18n**: Type-safe per-game `I18nKey` enums (`Chinese` / `English`, auto-fallback to English when no CJK font is available)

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
├── games/                       # Playable game plugins + cross-game tests
│   ├── mod.rs                   #   Module root
│   ├── victory_integration_tests.rs # Cross-game victory & progression integration tests
│   ├── tiling/                  #   Tiling Puzzle (animation, block, board, creative, difficulty, hint, i18n, input, persistence, solver, state)
│   ├── memory/                  #   Memory Match (mod, state)
│   └── sokoban/                 #   Sokoban (i18n, input, level, mod, persistence, state)
├── meta/                        # Cross-game progression & plugin registry
│   ├── mod.rs                   #   Module root
│   ├── state.rs                 #   MetaState (ProgressionSink, check-in, hint charging, best_times/best_steps)
│   ├── profile.rs               #   Persisted Profile (atomic writes + corrupt quarantine)
│   ├── registry.rs              #   GamePlugin registry
│   ├── map.rs                   #   WorldMap region-unlock derivation
│   ├── regression.rs            #   Economic regression suite
│   └── region_unlock_regression.rs # Region-unlock integration tests
└── ui/
    ├── mod.rs                   #   PuzzleApp Elm shell (52-variant Message, views, Home Meta HUD, Tier switcher, solver lifecycle)
    └── draw.rs                  #   Canvas wood renderer (Tiling, responsive Memory Match, Sokoban deadlock/hover)
```

## Doc Update Rule

When making ANY behavioral or architectural change, check if these need updating:
- `README.md` + `README.zh-CN.md` (always keep both languages in sync)
- Affected module contracts (`src/**/README.md`, `scripts/README.md`)
- Affected design/spec docs under `docs/` (`docs/user-guide.md`, `docs/meta-layer-spec.md`, `docs/design-collection.md`, etc.)
- `CLAUDE.md` (if architecture, layout, or build/test commands change)
