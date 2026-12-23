# Memory Match

A responsive card-flipping game with 15 carved wooden nature totems.

## Overview

- **`mod.rs` / `state.rs`**: Core game logic. Supports 4 grid sizes (4x3 to 6x5) with high-bit LCG shuffling, Solo timed mode, and 2-player local Co-Play (`MemoryPlayMode`, `PlayerTurn`, per-player scoring, bonus turns on match, and draw/winner resolution).
- **`input.rs`**: Hit-testing mapping mouse events to `MemoryInput`, based on `compute_memory_grid_layout` which dynamically centers the grid in the canvas.
- **`hint.rs`**: `MemoryHintProvider` returns free progressive hints up to L3/L4 (with Master tier blocking L3/L4). 
- **`difficulty.rs`**: Tier and par scoring.
