# Sokoban

A box-pushing puzzle featuring a carved wooden puppet, braced crates, and mossy goals.

## Overview

- **`mod.rs` / `state.rs`**: Core game logic. Tracks `player: (usize, usize)` and `last_dir: crate::games::sokoban::input::Direction`.
- **`input.rs`**: Hit-testing and mapping mouse/keyboard events to `SokobanMessage` via `compute_sokoban_board_layout` which dynamically centers the warehouse on the canvas.
- **`level.rs`**: XSB parser and 12 built-in levels with BFS-derived pars.
- **`hint.rs`**: `SokobanHintProvider` provides free bounded BFS hints up to L4 (with Master tier blocking L3/L4).
- **`i18n.rs`**: Level names and UI text keys.
