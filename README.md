# Logic Wood Puzzle

English | [简体中文](README.zh-CN.md)

A desktop puzzle game built with Rust + [iced](https://github.com/iced-rs/iced) framework. Players need to drag, rotate, and flip 19 colorful wooden blocks of different shapes to fill a 6x11 rectangular board.

## Screenshots

> TODO: Add game screenshots

## Features

- Three game modes: Full Challenge (6x11), Progressive Levels (5 stages: 6x4 → 6x6 → 6x9 → 6x10 → 6x11), Free Play
- Creative Puzzle mode: 5 preset patterns (Robot, Flower, Rocket, Heart, House)
- First-launch tutorial: 5-step guided introduction for new players
- Drag and drop blocks with automatic grid snapping
- Rotate (R key) and flip (F key) blocks while dragging or hovering
- Right-click to remove placed blocks
- Undo/Redo (Ctrl+Z / Ctrl+Shift+Z)
- Layered hint system: area highlight → block type → exact position (progressive reveal)
- Built-in solver: full solution animation (bitmap-optimized, solves large boards instantly)
- Timer and best score tracking per mode (persisted locally)
- Collection-wide progression: per-level star ratings (1–3★: clear / par steps / zero hints; auto-solve = 0★), wood-shavings hint currency (L2 costs 1 / L3 costs 3, first 3★ awards shavings), progressive unlock (Sokoban unlocks after Tiling Lv3 or Memory Beginner)
- Sound effects: placement success, failure, victory (toggleable)
- Block counter: placed/remaining count and area
- Difficulty stats: attempt count, hint usage
- Simplified toolbar with icons (Undo/Redo/Hint/Settings), collapsible settings panel
- Keyboard shortcuts help panel (H key)
- Game state persistence: auto-save on exit, resume from main menu
- Chinese/English language toggle (auto-fallback to English without CJK fonts)
- 30-minute break reminder for eye health
- Placement bounce animation, victory particle effects
- Liquid Glass UI style (translucent frosted glass panels, gradient backgrounds, 3D blocks)

## Block Configuration

19 blocks, 10 shapes, total area 66 cells = 6x11:

| ID | Shape | Area | Count | Color |
|----|-------|------|-------|-------|
| A | I-3 Bar | 3 | 2 | Red |
| B | I-4 Bar | 4 | 2 | Orange |
| C | O Square | 4 | 2 | Yellow |
| D | Small L | 3 | 4 | Green |
| E | Large L | 4 | 2 | Cyan |
| F | T-Shape | 4 | 1 | Blue |
| G | Z-Shape | 4 | 1 | Purple |
| H | Small Plus | 4 | 2 | Pink |
| I | I-2 Bar | 2 | 1 | Wood |
| J | U-Shape | 5 | 1 | Dark Blue |
| - | Single Cell | 1 | 1 | White |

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

29 tests (16 unit tests + 13 property tests) using [proptest](https://github.com/proptest-rs/proptest).

## Controls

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

## Project Structure

```
src/
├── main.rs        # App entry, font loading, tutorial check
├── block.rs       # Block shapes, rotation/flip transforms
├── board.rs       # Board grid management, placement validation, win detection
├── game/
│   ├── mod.rs         # Game state struct, enums (GameMode, GamePhase, TutorialStep)
│   ├── state.rs       # Core methods (start_game, undo/redo, timer, hints)
│   ├── i18n.rs        # Type-safe i18n with I18nKey enum (Chinese/English)
│   ├── persistence.rs # Save/load game state and best times (JSON)
│   ├── creative.rs    # Creative mode patterns (Robot, Flower, etc.)
│   └── animation.rs   # Animation/drag state types (particles, undo actions)
├── solver.rs      # Backtracking solver (bitmap-optimized)
├── sound.rs       # Sound effects (rodio synthesized)
└── ui/
    ├── mod.rs     # iced app framework, view layout, toolbar
    ├── draw.rs    # Canvas rendering (Liquid Glass style, layered hints)
    └── event.rs   # Canvas event handling (mouse, keyboard)
docs/
├── product-spec.md    # Product specification
├── requirements.md    # Requirements document
└── design.md          # Design document
```

## Tech Stack

- **Language**: Rust
- **GUI**: [iced](https://github.com/iced-rs/iced) 0.13 (Elm Architecture)
- **Rendering**: iced Canvas widget
- **Audio**: [rodio](https://github.com/RustAudio/rodio) 0.19 (synthesized sine waves)
- **Testing**: [proptest](https://github.com/proptest-rs/proptest) (property testing)
- **Architecture**: Model-View-Update (Elm Architecture)

## License

[MIT](LICENSE)
