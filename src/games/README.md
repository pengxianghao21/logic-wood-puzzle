# Games (`src/games`)

## Overview
Aggregates all playable game variant plugins in `logic-wood-puzzle` under a single module namespace (`memory`, `sokoban`, `tiling`) alongside cross-game victory integration tests (`victory_integration_tests.rs`). All three playable games achieve full `crate::core` trait parity — implementing `GamePlugin`, `Game`, `HintProvider` (L1–L4), and `DifficultyScorer` — with self-contained rules, state, localization, and zero `crate::ui` reverse dependencies.

## Interface
- **Public Submodules** `[mod.rs:memory]`, `[mod.rs:sokoban]`, `[mod.rs:tiling]`: Declares `pub mod memory`, `pub mod sokoban`, and `pub mod tiling` (plus `#[cfg(test)] mod victory_integration_tests`).
- **Child Contracts**:
  - [`./memory/README.md`](./memory/README.md) — Memory Match plugin (`MemoryPlugin`, `MemoryState`, `MemoryInput`, `MemoryCanvasState`, `MemoryHintProvider`, `MemoryDifficultyScorer`, `MemoryDifficulty`, `MemoryPhase`, `MemoryI18n`).
  - [`./sokoban/README.md`](./sokoban/README.md) — Sokoban plugin (`SokobanPlugin`, `SokobanState`, `SokobanCanvasState`, `SokobanMessage`, `SokobanHintProvider`, `SokobanDifficultyScorer`, two-box / 2×2 freeze-deadlock detection, XSB level library, and `SOKO_*` layout constants).
  - [`./tiling/README.md`](./tiling/README.md) — Tiling Puzzle plugin (`TilingPlugin`, `TilingState`, `TilingInput`, `TilingCanvasState`, `Board`, `Block`, `Solver`, `TilingHintProvider`, `TilingDifficultyScorer`, layout helpers, and atomic versioned save persistence).

## Invariants
- **Full Cross-Game `core` Trait Parity**: Every playable game plugin under `src/games/` implements `crate::core::GamePlugin`, `crate::core::Game`, `crate::core::HintProvider` (L1–L4), and `crate::core::DifficultyScorer`.
- **Zero Reverse UI Dependency**: No file under `src/games/` imports `crate::ui`; each game emits its own input type (`TilingInput`, `MemoryInput`, `SokobanMessage`) that `src/ui/` translates into shell `Message` variants.

## Side Effects
- None

## Verification
- Run: `cargo test`
