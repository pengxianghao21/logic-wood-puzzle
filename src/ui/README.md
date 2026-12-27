# UI Module (`PuzzleApp`)

The UI shell and rendering layer for Logic Wood Puzzle, built on the `iced` Elm-like architecture.

## Overview

- **`mod.rs`**: Root `PuzzleApp` shell, Elm loop (`update`, `view`, `subscription`), CJK font loading, zero-tofu glyph & zero-unstyled-control enforcement, and the global 102-variant `Message` enum.
- **`theme.rs`**: Exact hex tokens, button styles, and custom wooden `text_input_style_mat` for all 4 live Craft Desktop Materials (`SunlitBirch`, `WarmWalnut`, `SageFelt`, `HoneyCedar`; 0 default iced blue controls).
- **`svg_assets.rs`**: Embedded 31 bespoke SVGs (4 home game boxes including `game_sudoku.svg`, 12 toolbar icons, 15 carved wood nature totems) plus bilingual `TotemMeta` (`all_totem_meta`) for the Collection Book.
- **`home.rs`**: Localized 4-card wooden box Collection Home (`Tiling`, `Memory`, `Sokoban`, `Sudoku`), live Material Switcher, Collection Book trigger, and continue save card.
- **`meta_hud.rs`**: Global Workshop top bar displaying Stamp Album / Collection Book pill, Material Switcher, tier switcher, and persisted settings handlers.
- **`collection.rs`**: Full-screen 3-tab Workshop Collection Book (`CollectionTab::{StampMap, Materials, Totems}`): 4 populated `WorldMap::workshop_v05()` regions (56 levels with 1-click launch), 2×2 Desktop Material gallery, and 5×3 15-totem carved wood cabinet. Assigns an isolated, stable `scrollable::Id` per tab (`CollectionTab::scrollable_id()`) paired with fixed per-tab widget slots so switching between tabs never carries a stale scroll offset across views.
- **`tiling.rs`**: Tiling views (24 4-chapter obstacle stages, 26 5-category Creative blueprints, Daily Seed, Full/FreePlay), interactive **Silhouette Blueprint Editor** (6×11 grid, solver verification, JSON export/import, saved blueprint list, custom blueprint playback), on-screen rotate/flip buttons, and `MetaDelta` victory modals.
- **`memory.rs`**: Memory views (Solo + 2-Player Local Co-Play turn plaque, bonus turn, P1/P2 scoring & winner ceremony), responsive SVG card rendering, real-dt tick loop, and `MetaDelta` victory modals.
- **`sokoban.rs`**: Sokoban views (5-tab 54-level chaptered & custom-pack selector with 2-line stacked pack path/format header), carved wooden puppet, and single-line toolbar with `MetaDelta` modals.
- **`sudoku.rs`**: Wood Sudoku views (3-size 18-level selector for 4×4/6×6/9×9, centered canvas + tactile wooden numpad, pencil notes toggle, free L1–L4 progressive hints, conflict banner, and `MetaDelta` Victory Stamp Ceremony).
- **`draw.rs`**: 4-material procedural wood renderer (`SunlitBirch`/`WarmWalnut`/`SageFelt`/`HoneyCedar`), carved inlaid obstacle pegs (`Board.blocked`), custom blueprint golden silhouette overlay (`draw_target_cells_overlay_material`), 11 Morandi piece types with `TextureSig`, centered responsive Memory/Sokoban boards, and `draw_sudoku_board_material`.

## Architecture Rules
- UI modules translate game-specific input events into shell messages.
- The UI layer strictly imports from `src/core`, `src/meta`, and `src/games`.
- `src/games/*` must never import from `crate::ui`.
