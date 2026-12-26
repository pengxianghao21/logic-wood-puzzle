# Wood Sudoku

A tactile wooden Sudoku puzzle supporting 4×4 Starter (`2×2` boxes), 6×6 Artisan (`2×3` boxes), and 9×9 Classic (`3×3` boxes) grids.

## Overview

- **`board.rs`**: `SudokuSize` variants (`Mini4x4`, `Mid6x6`, `Classic9x9`) and `SudokuGrid` flat-array operations (candidates bitmask, row/col/box conflict detection, completeness validation).
- **`solver.rs`**: Stack-allocated bitmask + MRV backtracking solver (`solve`, `count_solutions_capped`, `has_unique_solution`, `analyze_puzzle`) and deterministic seeded unique-solution generator (`generate_unique_puzzle`).
- **`level.rs`**: 18 curated unique-solution puzzles (`sudoku_4x4_1..6`, `sudoku_6x6_1..6`, `sudoku_9x9_1..6`) with progressive clue counts cached via `OnceLock` (`< 1 ms` init).
- **`state.rs`**: `SudokuState` live state machine with immutable given clues, pencil notes (`u16` bitmasks with automatic peer pruning), lossless undo/redo (`SudokuAction`), conflict queries, win detection, and monotonic hint tracking.
- **`hint.rs`**: `SudokuHintProvider` implementing `core::HintProvider` (L1 MRV cell nudge, L2 legal candidates, L3 live-board exact digit, L4 full MRV remaining sequence, and `DeadEnd` on conflicts/unsolvable entries).
- **`difficulty.rs`**: Deterministic `SudokuDifficultyScorer` (`core::DifficultyScorer`) combining grid size, empty-cell ratio, MRV branching/candidate freedom, and search nodes with strictly monotonic progression (`Mini4x4 < Mid6x6 < Classic9x9`).
- **`input.rs`**: Centered responsive board layout (`compute_sudoku_board_layout`, `pixel_to_cell`) with sub-box gaps and `core::Game` event parsing (`SudokuInput`, `SudokuCanvasState`), with zero `crate::ui` imports.
- **`i18n.rs`**: Zero-tofu bilingual Chinese/English UI strings (`I18n`, `I18nKey`).
- **`mod.rs`**: `SudokuPlugin` (`GameKind::Sudoku`) and public re-exports.
