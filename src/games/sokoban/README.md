# Sokoban (`src/games/sokoban`)

## Overview
Implements the Sokoban wooden-box pushing game plugin for `logic-wood-puzzle`. It provides XSB level parsing (validating equal box and goal counts), a built-in 12-level solvable library with lazy BFS par-step computation, deterministic movement/push/undo/redo, cycle-safe greatest-fixpoint freeze-deadlock detection (single-box corners, two-box wall locks, and 2×2 box/wall clusters, rendered in `src/ui/draw.rs` with terracotta warning tint and `×` mark), a bounded BFS `core::HintProvider` (`SokobanHintProvider` supporting L1–L4 hints with canvas box/arrow highlights and unified meta coin/star economy), a deterministic `core::DifficultyScorer` (`SokobanDifficultyScorer`), iced canvas keyboard/click input handling (`core::Game`), bilingual (`Chinese`/`English`) UI strings, and best-step persistence delegation to `MetaState`.

## Implemented `core` Traits
- `crate::core::GamePlugin` (`mod.rs:SokobanPlugin`): Registers `GameKind::Sokoban` in `meta::Registry` with `"推箱仓库 / Sokoban"` and the 12-level library key list.
- `crate::core::Game` (`input.rs:SokobanState`): Parses canvas keyboard (`Arrows`/`WASD`, `Cmd/Ctrl+Z`, `Cmd/Ctrl+Shift+Z`, `R`) and orthogonally adjacent mouse clicks into `SokobanMessage`.
- `crate::core::HintProvider` (`hint.rs:SokobanHintProvider`): Implements all four hint levels (`key_decision_points`, `direction_hint`, `exact_hint`, `full_solution`) backed by bounded shortest-path BFS with lossless freeze-deadlock pruning.
- `crate::core::DifficultyScorer` (`difficulty.rs:SokobanDifficultyScorer`): Scores a `Level` from BFS `par()`, box count, and walkable board area into `DifficultyScore { scalar, tier_hint, diagnostics }`.

## Interface
- **Module & Re-exports** `[mod.rs]`: Exposes `pub mod difficulty`, `hint`, `i18n`, `input`, `level`, `persistence`, `state`, and re-exports `pub use difficulty::SokobanDifficultyScorer`, `pub use hint::SokobanHintProvider`, `pub use state::SokobanState`.
- **Canvas Constants & Messages** `[mod.rs:SOKO_CELL_SIZE]`, `[mod.rs:SOKO_BOARD_OFFSET_X]`, `[mod.rs:SOKO_BOARD_OFFSET_Y]`, `[mod.rs:SokobanCanvasState]`, `[mod.rs:SokobanMessage]`: Crate-visible layout constants (`44.0`, `40.0`, `24.0`), `SokobanCanvasState { pub hover_cell: Option<(usize, usize)> }`, and `SokobanMessage` (`Move(Direction)`, `Undo`, `Redo`, `Reset`, `ClickMove(Direction)`).
- **Level Model & Library** `[level.rs]`:
  - `Difficulty` (`Intro`, `Beginner`, `Intermediate`, `Advanced`) with `par_coefficient(self) -> f64` (`1.2`, `1.15`, `1.1`, `1.05`).
  - `Cell` (`Wall`, `Floor`, `Goal`), `Direction` (`Up`, `Down`, `Left`, `Right`) with `delta(self) -> (i32, i32)`, and `ALL_DIRECTIONS`.
  - `Level` (`pub key`, `pub name`, `pub difficulty`, `pub grid`, `pub height`, `pub width`, `pub boxes`, `pub player`) with `cell`, `is_wall`, `is_goal`, and `par(&self) -> Option<u32>`; `parse_xsb` parses XSB ASCII maps; `library()` returns all 12 built-in solvable levels (`sokoban_intro_1..6`, `sokoban_beginner_1..6`); `find(key)` looks up a built-in level by exact key.
- **Game State & Freeze Deadlocks** `[state.rs]`:
  - `SokobanPhase` (`Playing`, `Won`) and `MoveOutcome` (`Moved`, `Pushed`, `Blocked`, `Won`).
  - `SokobanState` with public fields (`level`, `boxes`, `player`, `steps`, `phase`, `hint_count`, `max_hint_used`, `hint_box`, `hint_dir`, `hint_level`, `status_message`) and methods `new`, `from_key`, `load_level`, `clear_active_hint`, `record_hint_used`, `move_player`, `undo`, `redo`, `reset`, `is_won`, `boxes_remaining`, `is_deadlocked`, `deadlocked_boxes`, `level_key`, `par`, `difficulty`, `can_undo`, `can_redo`.
  - Crate-internal freeze helpers `compute_deadlocked_boxes` and `has_freeze_deadlock` shared between `SokobanState` and `hint.rs`.
- **Hint Provider** `[hint.rs]`:
  - `HINT_BFS_NODE_BUDGET` (`200_000`) and `SokobanHintProvider` (`new`, `with_budget`, `Default`).
  - `l1_nudge` (`key_decision_points` -> `HintResult<Vec<(usize, usize)>>`): next box to push along a shortest solution path.
  - `l2_direction` (`direction_hint` -> `HintResult<((usize, usize), Direction)>`): next box to push plus its push direction.
  - `l3_exact` (`exact_hint` -> `HintResult<Direction>`): exact next player move along a shortest solution path.
  - `l4_solve` (`full_solution` -> `HintResult<Vec<Direction>>`): full remaining move sequence from the live state.
- **Difficulty Scorer** `[difficulty.rs]`:
  - `SokobanDifficultyScorer` (`new`, `Default`) implementing `DifficultyScorer<Level = Level>` with calibrated weights (`0.50 * par_factor + 0.35 * box_factor + 0.15 * board_factor`) and full diagnostics (`box_count`, `goal_count`, `board_area`, `walkable_cells`, `par`, `par_factor`, `box_factor`, `board_factor`, or `unsolvable`).
- **Input Integration** `[input.rs:SokobanState::handle_event]`: Implements `crate::core::Game` (`Message = SokobanMessage`, `CanvasState = SokobanCanvasState`).
- **Localization** `[i18n.rs:I18nKey]`, `[i18n.rs:I18n::t]`, `[i18n.rs:I18n::direction]`: 25 localization keys (core controls, HUD, deadlock warning, Hint/Solve Step labels, L1–L3 feedback, dead-end notice, and 4 direction names) resolved for `Language::Chinese` and `Language::English`.
- **Persistence Helpers** `[persistence.rs:record_win]`, `[persistence.rs:best_steps_for]`: Thin wrappers delegating to `MetaState::record_steps` and `MetaState::best_steps`.

## Invariants
- **Strict Layer Isolation**: Zero `crate::ui` imports exist anywhere under `src/games/sokoban/`.
- **XSB Parsing** `[level.rs:parse_xsb]`: Recognizes `#` (`Wall`), `' '` / `'-'` (`Floor`), `'.'` / `'_'` (`Goal`), `$` (box on floor), `*` (box on goal), `@` (player on floor), and `+` (player on goal); ragged rows and unrecognized characters become `Cell::Wall`. Returns `None` if empty, missing player, zero boxes, or `boxes.len() != goal_count`.
- **Out-of-Bounds Wall Guard** `[level.rs:Level::cell]`: Out-of-bounds `(row, col)` reads as `Cell::Wall`.
- **Shipped Library Validity** `[level.rs:library]`: All 12 embedded levels parse cleanly, have zero initial freeze deadlocks, solve within `VISIT_CAP = 200_000`, and have lower average `SokobanDifficultyScorer` scalar for `Intro` than for `Beginner`.
- **Cycle-Safe Freeze Deadlock Soundness** `[state.rs:compute_deadlocked_boxes]`: Greatest-fixpoint iterative unfreezing starts with all boxes frozen (including on-goal boxes, which still immobilize adjacent boxes) and unfreezes any box with an unblocked vertical or horizontal axis; only frozen boxes NOT on goals are returned (sorted for determinism). Zero false positives: any flagged box is mathematically guaranteed immovable along every legal move sequence.
- **Hint Monotonicity & Clearing** `[state.rs]`: `move_player` (on valid move/push/win), `undo`, and `redo` clear transient `hint_box`, `hint_dir`, `hint_level`, and `status_message` while preserving `hint_count` and monotonic `max_hint_used`; only `load_level` / `new` / `reset` clear `max_hint_used` and `hint_count`.
- **Bounded Hint Solver** `[hint.rs:solve_from_state]`: Parent-indexed deterministic BFS bounded by `node_budget` (default `200_000`) with lossless freeze-deadlock pruning. Deadlocked, unsolvable, or over-budget states cleanly return `HintResult::DeadEnd`; already-won states return `DeadEnd` for L1–L3 and `Ok(vec![])` for L4.
- **UI & Meta Economy Wiring** (`src/ui/sokoban.rs`, `src/ui/mod.rs`, `src/ui/draw.rs`): `Message::SokoHint` (progressive L1 -> L2 -> L3) and `Message::SokoAutoStep` (L4 single optimal step) route through `resolve_hint` / `charge_hint` before deducting coins, never charge on disabled/downgraded/dead-end outcomes, pass `max_hint_used` into `ProgressionSink::complete_level`, and omit `record_steps` on L4 clears.

## Side Effects
- **Canvas Hover Mutation** `[input.rs:SokobanState::handle_event]`: Updates caller-owned `SokobanCanvasState.hover_cell` on non-keyboard events.
- **Lazy Par Memoization** `[level.rs:Level::par]`: First call initializes a private `OnceLock<Option<u32>>` via in-memory BFS (up to `200_000` visited states).
- **MetaState Mutation & Transitive Disk Write** `[persistence.rs:record_win]`: Delegates to `MetaState::record_steps`, which persists `best_steps.json` atomically when `meta.data_dir` is `Some`.
- **In-Memory State Mutation** `[state.rs]`: `move_player`, `undo`, `redo`, `reset`, `load_level`, `clear_active_hint`, and `record_hint_used` mutate in-memory `SokobanState` fields only.

## Verification
- Run: `cargo fmt -- --check && cargo clippy --all-targets --offline -- -D warnings && cargo test --offline`
