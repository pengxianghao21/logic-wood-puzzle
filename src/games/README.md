# Games (`src/games`)

## Overview
Aggregates all playable game variant plugins in `logic-wood-puzzle` under a single module namespace (`memory`, `sokoban`, `tiling`), each implementing `crate::core::GamePlugin` with self-contained rules, state, and localization (plus persistence integration in `sokoban` and `tiling`, and mode-key helpers in `memory`), alongside cross-game victory integration tests (`victory_integration_tests.rs`).

## Interface
- **Public Submodules** `[mod.rs:memory]`, `[mod.rs:sokoban]`, `[mod.rs:tiling]`: Declares `pub mod memory`, `pub mod sokoban`, and `pub mod tiling` (plus `#[cfg(test)] mod victory_integration_tests`).
- **Child Contracts**:
  - [`./memory/README.md`](./memory/README.md) — Memory Match plugin (`MemoryPlugin`, `MemoryState`, `MemoryDifficulty`, `MemoryPhase`, `MemoryI18n`).
  - [`./sokoban/README.md`](./sokoban/README.md) — Sokoban plugin (`SokobanPlugin`, `SokobanState`, `SokobanCanvasState`, `SokobanMessage`, XSB level library and `SOKO_*` layout constants).
  - [`./tiling/README.md`](./tiling/README.md) — Tiling Puzzle plugin (`TilingPlugin`, `TilingState`, `Board`, `Block`, `Solver`, `TilingHintProvider`, `TilingDifficultyScorer`, `TilingCanvasState`, layout helpers, and atomic versioned save persistence).

## Invariants
- None

## Side Effects
- None

## Verification
- Run: `cargo test`
