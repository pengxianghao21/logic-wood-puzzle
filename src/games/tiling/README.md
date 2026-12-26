# Tiling Puzzle

The flagship game module of Logic Wood Puzzle.

## Overview

- **`mod.rs` / `state.rs`**: Core game logic and `TilingState`. Tracks `selected_block: Option<usize>`, `rotate_selected_block`, `flip_selected_block` for on-screen buttons, and custom blueprint playback (`custom_blueprint: Option<CustomBlueprint>`, `start_custom_blueprint`, preserved across `reset`).
- **`board.rs`**: 6x12 backing board clamping `active_cols` up to 12, plus permanent obstacle/cutout cells (`Board.blocked`, `Board::with_obstacles`, `Board::is_blocked`).
- **`stages.rs`**: 24 handcrafted 4-chapter obstacle stages (`StageChapter`: WorkshopBasics, ChamferedFrames, PeggedBoards, MasterSilhouettes; 6 stages per chapter).
- **`daily.rs`**: Deterministic local Daily Seed challenge (`daily_puzzle_for_date(NaiveDate)`), guaranteed solvable with zero streak counters or missed-day penalties.
- **`block.rs`**: 11 Morandi wood piece types (19 blocks total), providing `TextureSig` (grain, knots, notch) for colorblind safety.
- **`input.rs`**: Maps `canvas` mouse events to `TilingInput`.
- **`solver.rs`**: Obstacle-aware bitmask cancellable DFS solver with symmetry pruning.
- **`hint.rs`**: `TilingHintProvider` offering constraint-based L1-L2 and solver-based L3-L4 hints.
- **`persistence.rs`**: Versioned atomic saves.
- **`creative.rs`**: 26 curated 5-category Creative blueprints (`CreativeCategory`: Nature, Animals, Architecture, Vehicles, Workshop) and `starter_guide_cells`.
- **`blueprint_io.rs`**: Silhouette Blueprint Editor engine (`CustomBlueprint`, `BlueprintEditorState`, `BlueprintVerifyStatus`, `BlueprintError`): bounded exact-solvability verification (`verify_blueprint_exact_solvability`), versioned JSON schema (`schema_version = 1`), safe filename slugs, atomic `export_blueprint_to_path` / `export_blueprint_to_dir`, `import_blueprint_from_path`, and `discover_blueprints_in_dir` (always accepting explicit `&Path` with zero UI imports).
