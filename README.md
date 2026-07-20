# Logic Wood Puzzle

English | [简体中文](README.zh-CN.md)

A desktop puzzle game **collection** built with Rust + [iced](https://github.com/iced-rs/iced) 0.13. Three games — a tiling block puzzle, a memory match, and a sokoban — share one meta-progression layer, one hand-drawn wood visual system, and a unified four-level hint system. Switch games from the main-menu game-picker.

## Screenshots

> TODO: Add game screenshots (main-menu collection home + one in-game screen). Captured via a local release build, embedded or placed under `assets/`.

## Games

### Tiling Puzzle (铺块拼图)
The flagship game. Drag, rotate, and flip 19 wooden blocks of 10 shapes to fill a 6×11 board.
- Three modes: Full Challenge (6×11), Progressive Ladder (5 stages: 6×4 → 6×6 → 6×9 → 6×10 → 6×11), Free Play
- Creative mode: 5 preset patterns (Robot, Flower, Rocket, Heart, House)
- First-launch tutorial: 5-step guided introduction
- Built-in backtracking solver (bitmap-optimized, solves large boards instantly) with full-solution animation
- Drag-and-drop with automatic grid snapping, rotate (R) / flip (F), right-click to remove, undo/redo

### Memory Match (记忆翻牌)
Card-flip pairing puzzle — the collection's second game.
- Four difficulties: Beginner (4×3), Easy (4×4), Medium (6×4), Hard (6×5)

### Sokoban (推箱子)
Sequential push puzzle — the collection's third game.
- 12 hand-authored levels (XSB parser, BFS par solver, deadlock detection)
- Click-to-move or keyboard control, undo/redo/reset

### Sudoku (Planned)
Declared in the `GameKind` enum (`src/core/kinds.rs`) but **not yet implemented**. Reserved for a future release.

## Meta Layer
A cross-game progression layer (spec: `docs/meta-layer-spec.md`, LOG-9) shared by every game:
- **Economy**: coins, stars, experience, and player level
- **Daily check-in** reward
- **Region-progressive unlock**: a world map gates new levels/regions as the profile grows
- **Achievements**
- **Difficulty tiers**: Sprout (萌新) / Artisan (匠人) / Master (大师) — drive the earn multiplier and hint availability (Master disables L3/L4)

## Hint System (4-level, LOG-8)
A unified four-level contract (`HintProvider` trait, `src/core/hint.rs`), implemented per game:
- **L1 nudge** — highlight the most-constrained region (cheap heuristic, no solver)
- **L2 direction** — reveal what to focus on next (e.g. block type), no position
- **L3 exact** — reveal the next precise move (re-solves from the *current* state)
- **L4 auto-solve** — play the full solution sequence (always 0★)

Hints re-solve from where the player actually is, not the original level. Dead ends are detected and reported.

## Visual System
Hand-drawn **wood aesthetic** (LOG-6/LOG-36, spec: `docs/visual-system.md`). Replaced the earlier Liquid Glass skin.
- Single light source (upper-left, 315°): beveled wood blocks with consistent highlight/shadow
- Wood-grain gradients and grain lines (warm + dark), knots, drop shadows — all canvas-drawn, no external image assets
- **Colorblind-safe texture signatures** (`TextureSig`): each of the 11 block types carries a pairwise-distinct combination of grain direction, knot count, and notch mark, so every type is distinguishable without relying on hue alone
- **Three-stage victory animation** (LOG-35)

## Controls (Tiling)

| Action | Method |
|--------|--------|
| Place block | Drag from right tray to board |
| Rotate block | Press R (while dragging or hovering) |
| Flip block | Press F (while dragging or hovering) |
| Remove block | Right-click on placed block |
| Pick up block | Left-click on placed block |
| Undo | Ctrl+Z (macOS: Cmd+Z) |
| Redo | Ctrl+Shift+Z (macOS: Cmd+Shift+Z) |
| Help panel | Press H |

Additional features: timer and per-mode best-score tracking (persisted locally), sound effects (rodio-synthesized, toggleable), block counter (placed/remaining + area), difficulty stats (attempts, hint usage), collapsible settings panel, Chinese/English language toggle (auto-fallback to English without CJK fonts), 30-minute break reminder, game-state persistence (auto-save on exit, resume from main menu).

## Block Configuration (Tiling)

19 blocks, 10 shapes + 1 filler, total area 66 cells = 6×11:

| ID | Shape | Area | Count | Wood-palette color |
|----|-------|------|-------|--------------------|
| A | I-3 Bar | 3 | 2 | Terracotta |
| B | I-4 Bar | 4 | 2 | Amber |
| C | O Square | 4 | 2 | Honey |
| D | Small L | 3 | 4 | Sage |
| E | Large L | 4 | 2 | Teal |
| F | T-Shape | 4 | 1 | Cobalt |
| G | Z-Shape | 4 | 1 | Amethyst |
| H | Small Bump | 4 | 2 | Rose |
| I | I-2 Bar | 2 | 1 | Natural Wood |
| J | U-Shape | 5 | 1 | Navy |
| - | Single Cell (Filler) | 1 | 1 | Ivory |

Each type also has a distinct `TextureSig` (grain + knots + notch) for colorblind accessibility.

## Build & Run

### Requirements

- Rust 1.75+ (stable recommended)
- macOS / Linux / Windows

### macOS

```bash
cargo build --release
./target/release/logic-wood-puzzle
```

### Linux (Ubuntu/Debian)

```bash
# Install dependencies
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libvulkan-dev libasound2-dev

# Ensure CJK fonts (optional, auto-fallback to English without CJK fonts)
sudo apt install fonts-noto-cjk

cargo build --release
./target/release/logic-wood-puzzle
```

### Windows

```bash
cargo build --release
.\target\release\logic-wood-puzzle.exe
```

## Testing

```bash
cargo test
```

**253 tests** pass — unit tests, property tests ([proptest](https://github.com/proptest-rs/proptest)), a cross-platform matrix, a meta-layer economic regression suite, and cross-game victory-condition integration tests.

## Project Structure

```
src/
├── main.rs              # App entry, font loading, game-picker + meta wiring
├── core/                # Game-agnostic types shared across all games
│   ├── mod.rs           #   Module root + re-exports
│   ├── kinds.rs         #   GameKind enum (Tiling/Memory/Sudoku/Sokoban)
│   ├── traits.rs        #   Game + GamePlugin traits (plugin architecture)
│   ├── hint.rs          #   HintProvider trait — 4-level hint contract (LOG-8)
│   ├── difficulty.rs    #   DifficultyScorer (LOG-7)
│   ├── progression.rs   #   Tier, HintLevel, CompletionReport, ProgressionSink
│   └── language.rs      #   Language enum
├── games/               # One sub-module per game
│   ├── mod.rs           #   Module root + cross-game victory integration tests
│   ├── tiling/          #   Tiling puzzle (block, board, solver, state, hint, …)
│   ├── memory/          #   Memory match (state machine)
│   └── sokoban/         #   Sokoban (state, input, level, i18n, persistence)
├── meta/                # Cross-game meta layer (LOG-9)
│   ├── mod.rs           #   Module root + regression suites
│   ├── state.rs         #   MetaState — coins/stars/exp/level/check-in/map
│   ├── profile.rs       #   Persisted player profile
│   ├── registry.rs      #   GamePlugin registry (game-picker source of truth)
│   ├── map.rs           #   Region-progressive unlock world map
│   ├── regression.rs    #   Economic regression tests (LOG-30)
│   └── region_unlock_regression.rs  # Region-unlock integration tests (LOG-34)
├── sound.rs             # Sound effects (rodio synthesized)
└── ui/
    ├── mod.rs           # iced app framework, view layout, toolbar, game-picker
    └── draw.rs          # Canvas rendering (wood visual system, layered hints)
docs/
├── product-spec.md          # Product specification
├── requirements.md          # Requirements document
├── design.md                # Design document
├── meta-layer-spec.md       # Meta progression layer spec (LOG-9)
├── visual-system.md         # Master wood visual system spec (LOG-6)
└── visual-tiling-reskin.md  # Tiling-specific reskin spec (LOG-6)
```

## Tech Stack

- **Language**: Rust
- **GUI**: [iced](https://github.com/iced-rs/iced) 0.13 (Elm Architecture)
- **Rendering**: iced Canvas widget (procedural wood textures, no image assets)
- **Audio**: [rodio](https://github.com/RustAudio/rodio) 0.19 (synthesized sine waves, no external audio files)
- **Testing**: [proptest](https://github.com/proptest-rs/proptest) (property testing) + integration/regression suites
- **Architecture**: Model-View-Update (Elm) with a GamePlugin registry

## License

[MIT](LICENSE)
