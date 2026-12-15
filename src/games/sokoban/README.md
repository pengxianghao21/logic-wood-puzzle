# Sokoban (`src/games/sokoban`)

## Overview
Implements the Sokoban wooden-box pushing game plugin for `logic-wood-puzzle`. It provides XSB level parsing (validating equal box and goal counts) and a built-in 12-level solvable library with lazy BFS par-step computation, deterministic movement/push/undo/redo and boundary-safe corner-deadlock detection (rendered in `src/ui` with terracotta warning tint, `×` mark, hover highlight, and an in-game warning banner), iced canvas keyboard/click input handling, bilingual (`Chinese`/`English`) UI strings, and best-step persistence delegation to `MetaState` (with `ProgressionSink::complete_level` wired in `src/ui/mod.rs`).

## Interface
- **Module & Re-exports** `[mod.rs:i18n]`, `[mod.rs:input]`, `[mod.rs:level]`, `[mod.rs:persistence]`, `[mod.rs:state]`, `[mod.rs:SokobanState]`: Exposes `pub mod i18n`, `input`, `level`, `persistence`, `state`, and re-exports `pub use state::SokobanState`.
- **Plugin Registration** `[mod.rs:SokobanPlugin]`: Implements `GamePlugin` with `id() -> GameKind::Sokoban`, `display_name() -> "推箱仓库 / Sokoban"`, and `level_list() -> Vec<String>` derived from `level::library()`.
- **Canvas Constants & Messages** `[mod.rs:SOKO_CELL_SIZE]`, `[mod.rs:SOKO_BOARD_OFFSET_X]`, `[mod.rs:SOKO_BOARD_OFFSET_Y]`, `[mod.rs:SokobanCanvasState]`, `[mod.rs:SokobanMessage]`: Crate-visible layout constants (`44.0`, `40.0`, `24.0`), `SokobanCanvasState { pub hover_cell: Option<(usize, usize)> }`, and `SokobanMessage` (`Move(Direction)`, `Undo`, `Redo`, `Reset`, `ClickMove(Direction)`).
- **Level Model & Library** `[level.rs:Difficulty]`, `[level.rs:Cell]`, `[level.rs:Level]`, `[level.rs:parse_xsb]`, `[level.rs:Direction]`, `[level.rs:ALL_DIRECTIONS]`, `[level.rs:library]`, `[level.rs:find]`:
  - `Difficulty` (`Intro`, `Beginner`, `Intermediate`, `Advanced`) with `par_coefficient(self) -> f64` (`1.2`, `1.15`, `1.1`, `1.05`).
  - `Cell` (`Wall`, `Floor`, `Goal`), `Direction` (`Up`, `Down`, `Left`, `Right`) with `delta(self) -> (i32, i32)`, and `ALL_DIRECTIONS`.
  - `Level` (`pub key`, `pub name`, `pub difficulty`, `pub grid`, `pub height`, `pub width`, `pub boxes`, `pub player`) with `cell`, `is_wall`, `is_goal`, and `par(&self) -> Option<u32>`; `parse_xsb` parses XSB ASCII maps; `library()` returns all 12 built-in solvable levels (`sokoban_intro_1..6`, `sokoban_beginner_1..6`); `find(key)` looks up a built-in level by exact key.
- **Game State** `[state.rs:SokobanPhase]`, `[state.rs:MoveOutcome]`, `[state.rs:SokobanState]`:
  - `SokobanPhase` (`Playing`, `Won`) and `MoveOutcome` (`Moved`, `Pushed`, `Blocked`, `Won`).
  - `SokobanState` with public fields (`level`, `boxes`, `player`, `steps`, `phase`, `hint_count`, `status_message`) and methods `new`, `from_key`, `move_player`, `undo`, `redo`, `reset`, `is_won`, `boxes_remaining`, `is_deadlocked`, `deadlocked_boxes`, `level_key`, `par`, `difficulty`, `can_undo`, `can_redo`.
- **Input Integration** `[input.rs:SokobanState::handle_event]`: Implements `crate::core::Game` (`Message = SokobanMessage`, `CanvasState = SokobanCanvasState`), mapping keyboard shortcuts (`Command+Z` -> `Undo`, `Command+Shift+Z` -> `Redo`, Arrow/WASD -> `Move`, `R` -> `Reset`) and left-clicks on orthogonally adjacent cells (`ClickMove`).
- **Localization** `[i18n.rs:I18nKey]`, `[i18n.rs:I18n::t]`: 15 localization keys (`Title`, `SelectLevel`, `Reset`, `Undo`, `Redo`, `Steps`, `Par`, `Best`, `Won`, `DeadlockWarn`, `Controls`, `Back`, `LevelLabel`, `Intro`, `Beginner`) resolved for `Language::Chinese` and `Language::English`.
- **Persistence Helpers** `[persistence.rs:record_win]`, `[persistence.rs:best_steps_for]`: Thin wrappers delegating to `MetaState::record_steps` and `MetaState::best_steps`.

## Invariants
- **XSB Parsing** `[level.rs:parse_xsb]`: Recognizes `#` (`Wall`), `' '` / `'-'` (`Floor`), `'.'` / `'_'` (`Goal`), `$` (box on floor), `*` (box on goal), `@` (player on floor), and `+` (player on goal); ragged rows and unrecognized characters are padded/treated as `Cell::Wall`; multiple player markers keep the last coordinate seen. Returns `None` if `height == 0`, `width == 0`, no player (`@`/`+`) is found, `boxes.is_empty()`, or `boxes.len() != goal_count`.
- **Out-of-Bounds Wall Guard** `[level.rs:Level::cell]`: Any out-of-bounds `(row, col)` returns `Cell::Wall`, acting as the boundary check for `is_wall`, `solve_par`, and `move_player`.
- **Par Solver Bounds** `[level.rs:solve_par]`: BFS explores `(player, sorted boxes)` up to `VISIT_CAP = 200_000` states (returning `None` if unsolvable or cap exceeded), returns `Some(0)` if already solved, and computes `((optimal as f64 * coef).ceil() as u32).max(optimal)` so par is never below optimal.
- **Shipped Library Validity** `[level.rs:library]`: All 12 embedded levels in `INTRO_XSB` and `BEGINNER_XSB` (including 3-box / 3-goal `sokoban_beginner_6`) must parse cleanly with equal box/goal counts (enforced via `.expect("shipped XSB levels must parse")`) and solve within `VISIT_CAP` (`par().is_some()`, verified by regression test).
- **State Transitions** `[state.rs:SokobanState::new]`, `[state.rs:SokobanState::move_player]`, `[state.rs:SokobanState::undo]`, `[state.rs:SokobanState::redo]`, `[state.rs:SokobanState::reset]`:
  - `new()` initializes `steps = 0`, `hint_count = 0`, `phase = Playing`, `status_message = None`, and empty undo/redo stacks without checking `is_won()`.
  - `move_player()` returns `MoveOutcome::Blocked` with no mutation when `phase == Won`, target is a wall, or a box's destination is a wall/box; valid moves increment `steps`, push onto `undo_stack`, clear `redo_stack`, and enter `SokobanPhase::Won` (`MoveOutcome::Won`) only after a push makes `is_won()` true.
  - `undo()` returns `false` if `undo_stack` is empty; otherwise reverts `Won -> Playing`, restores coordinates, decrements `steps` via `saturating_sub(1)`, and pushes onto `redo_stack`. `redo()` reverses `undo()` and re-evaluates `is_won()`.
  - `reset()` restores `boxes` and `player` from `self.level`, resets `steps`, `hint_count`, `phase = Playing`, `status_message = None`, and clears undo/redo stacks.
- **Victory & Boundary-Safe Corner Deadlock** `[state.rs:SokobanState::is_won]`, `[state.rs:SokobanState::deadlocked_boxes]`: `is_won()` holds iff every box sits on a `Goal` cell; `deadlocked_boxes()` excludes boxes on goals and flags any non-goal box trapped by `(wall_up || wall_down) && (wall_left || wall_right)` using `checked_sub(1).is_none_or(...)` so coordinates at `r == 0` / `c == 0` treat out-of-bounds edges as walls safely.
- **Input Priority, Modifiers & Adjacency** `[input.rs:SokobanState::handle_event]`: Keyboard `KeyPressed` events run before cursor bounds checks so shortcuts work when the pointer is outside the canvas; keys match case-insensitively (`to_lowercase()`), non-`Z` command chords (`Cmd+W`/`Cmd+R`/`Cmd+A`/`Cmd+S`) return `Ignored` so OS shortcuts pass through, and left-clicks emit `ClickMove` only when the clicked grid cell has Manhattan distance 1 from `player`.
- **Platform Shortcut Labels** `[i18n.rs:I18n::t]`: Uses `#[cfg(target_os = "macos")]` for `Cmd` vs `Ctrl` strings consistently across `Undo`, `Redo`, and `Controls`.

## Side Effects
- **Canvas Hover Mutation** `[input.rs:SokobanState::handle_event]`: Updates caller-owned `SokobanCanvasState.hover_cell` on all events other than `keyboard::Event::KeyPressed` (`Some((row, col))` over a valid cell, `None` otherwise), rendered by `src/ui/draw.rs:draw_sokoban_board_with_hover`.
- **Lazy Par Memoization** `[level.rs:Level::par]`: First call initializes a private `OnceLock<Option<u32>>` via in-memory BFS (up to `200_000` visited states).
- **Panic on Malformed Built-in Data** `[level.rs:library]`: Panics via `.expect(...)` if an embedded XSB definition fails to parse.
- **MetaState Mutation & Transitive Disk Write** `[persistence.rs:record_win]`: Mutates caller-owned `MetaState` via `meta.record_steps(key, steps)`, which transitively performs an atomic write to `best_steps.json` when a new minimum is recorded and `meta.data_dir` is `Some` (in UI victory handling, `src/ui/mod.rs:complete_sokoban_level` also invokes `meta.complete_level(...)` for coins/stars/EXP).
- **In-Memory State Mutation** `[state.rs:SokobanState::move_player]`: `move_player`, `undo`, `redo`, and `reset` mutate in-memory `SokobanState` fields and undo/redo stacks.

## Verification
- Run: `cargo test`
