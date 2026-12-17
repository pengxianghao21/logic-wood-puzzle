# UI Module (`PuzzleApp`)

The UI shell and rendering layer for Logic Wood Puzzle, built on the `iced` Elm-like architecture.

## Overview

- **`mod.rs`**: Root `PuzzleApp` shell, Elm loop (`update`, `view`, `subscription`), CJK font loading, zero-tofu glyph enforcement, and the global 56-variant `Message` enum.
- **`theme.rs`**: Exact Sunlit/Walnut hex tokens and styling for all widgets (0 default iced blue buttons).
- **`svg_assets.rs`**: Embedded 30+ bespoke SVGs for home boxes, toolbar icons, and memory cards.
- **`home.rs`**: Localized collection home showing 3 SVG game boxes and continue save cards.
- **`meta_hud.rs`**: Home HUD displaying stamps/stars, tier switcher, and setting persistence.
- **`tiling.rs`**: Tiling views (Ladder Lv1–Lv5, Creative, Full), on-screen rotate/flip buttons, and `MetaDelta` victory modals.
- **`memory.rs`**: Memory views, responsive SVG card rendering, real-dt tick loop, and `MetaDelta` victory modals.
- **`sokoban.rs`**: Sokoban views, carved wooden puppet, and single-line toolbar with `MetaDelta` modals.
- **`draw.rs`**: Procedural wood renderer for the Sunlit/Walnut themes, 11 Morandi piece types with `TextureSig`, and centered responsive layouts.

## Architecture Rules
- UI modules translate game-specific input events into shell messages.
- The UI layer strictly imports from `src/core`, `src/meta`, and `src/games`.
- `src/games/*` must never import from `crate::ui`.
