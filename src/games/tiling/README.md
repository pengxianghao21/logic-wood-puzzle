# Tiling Puzzle

The flagship game module of Logic Wood Puzzle.

## Overview

- **`mod.rs` / `state.rs`**: Core game logic and `TilingState`. Tracks `selected_block: Option<usize>`, `rotate_selected_block`, and `flip_selected_block` for on-screen buttons.
- **`board.rs`**: 6x12 backing board, clamping `active_cols` up to 12.
- **`block.rs`**: 11 Morandi wood piece types (19 blocks total), providing `TextureSig` (grain, knots, notch) for colorblind safety.
- **`input.rs`**: Maps `canvas` mouse events to `TilingInput`.
- **`solver.rs`**: Bitmask cancellable DFS solver.
- **`hint.rs`**: `TilingHintProvider` offering constraint-based L1-L2 and solver-based L3-L4 hints.
- **`persistence.rs`**: Versioned atomic saves.
- **`creative.rs`**: Patterns (Robot, Flower, etc.) and `starter_guide_cells`.
