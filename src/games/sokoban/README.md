# Sokoban

A box-pushing puzzle featuring a carved wooden puppet, braced crates, and mossy goals.

## Overview

- **`mod.rs` / `state.rs`**: Core game logic (`SokobanState::new` / `from_level` / `from_key`), freeze-deadlock detection, and `SokobanPlugin`.
- **`input.rs`**: Hit-testing and mapping mouse/keyboard events to `SokobanMessage` via `compute_sokoban_board_layout` which dynamically centers the warehouse on the canvas.
- **`level.rs`**: XSB parser, bounded BFS par solver with lossless freeze-deadlock pruning, and 54 handcrafted chaptered levels (`Intro` 12 + `Beginner` 14 + `Intermediate` 14 + `Advanced` 14).
- **`pack.rs`**: External XSB (`.xsb`/`.txt`) and JSON (`.json`) level pack loader, directory discovery, and embedded Workshop Bonus pack (`assets/packs/workshop_bonus.xsb`).
- **`hint.rs`**: `SokobanHintProvider` provides free bounded BFS hints up to L4 (with Master tier blocking L3/L4).
- **`difficulty.rs`**: Deterministic `SokobanDifficultyScorer` across all four chapters.
- **`i18n.rs`**: Localized bilingual UI text, chapter labels, and external pack strings.
