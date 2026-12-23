# UI Module (`PuzzleApp`)

The UI shell and rendering layer for Logic Wood Puzzle, built on the `iced` Elm-like architecture.

## Overview

- **`mod.rs`**: Root `PuzzleApp` shell, Elm loop (`update`, `view`, `subscription`), CJK font loading, zero-tofu glyph enforcement, and the global 71-variant `Message` enum.
- **`theme.rs`**: Exact hex tokens and widget styles for all 4 live Craft Desktop Materials (`SunlitBirch`, `WarmWalnut`, `SageFelt`, `HoneyCedar`; 0 default iced blue buttons).
- **`svg_assets.rs`**: Embedded 30+ bespoke SVGs for home boxes, toolbar icons, and memory cards.
- **`home.rs`**: Localized collection home showing 3 SVG game boxes, live Material Switcher, and continue save cards.
- **`meta_hud.rs`**: Home HUD displaying stamps/stars, Material Switcher, tier switcher, and setting persistence.
- **`tiling.rs`**: Tiling views (24 4-chapter obstacle stages, 26 5-category Creative blueprints, Daily Seed, Full/FreePlay), on-screen rotate/flip buttons, and `MetaDelta` victory modals.
- **`memory.rs`**: Memory views (Solo + 2-Player Local Co-Play turn plaque, bonus turn, P1/P2 scoring & winner ceremony), responsive SVG card rendering, real-dt tick loop, and `MetaDelta` victory modals.
- **`sokoban.rs`**: Sokoban views (5-tab 54-level chaptered & custom-pack selector), carved wooden puppet, and single-line toolbar with `MetaDelta` modals.
- **`draw.rs`**: 4-material procedural wood renderer (`SunlitBirch`/`WarmWalnut`/`SageFelt`/`HoneyCedar`), carved inlaid obstacle pegs (`Board.blocked`), 11 Morandi piece types with `TextureSig`, and centered responsive layouts.

## Architecture Rules
- UI modules translate game-specific input events into shell messages.
- The UI layer strictly imports from `src/core`, `src/meta`, and `src/games`.
- `src/games/*` must never import from `crate::ui`.
