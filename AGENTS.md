# Project Governance & Design Invariants (`AGENTS.md`)

This file is the canonical instruction and anti-drift specification for all AI coding agents (Codex, Antigravity, Claude Code, OpenCode, Cursor, Copilot) working on **Logic Wood Puzzle**. `CLAUDE.md` defers directly to this file so there is a single root source of truth.

---

## 1. Gameplay & Interaction Design Invariants (P1–P6)

Synthesized from Don Norman (*The Design of Everyday Things*), Celia Hodent (*The Gamer's Brain*), Jesse Schell (*The Art of Game Design*), Steve Swink (*Game Feel*), and Scott Kim / GMTK. **Every gameplay or UI change (desktop `src/` and online `web/`) MUST preserve these 6 invariants — eliminate accidental interface friction while keeping the core logical puzzle intact:**

1. **P1 · In-Hand Manipulation Before Placement (`手中塑形，再落盘面`)**
   - Physical wooden pieces are oriented *in the player's hand* before touching the board — never require empty board space to rotate/flip a piece, and never hide the active orientation when moving the pointer away from the board.
   - Tiling MUST provide an in-hand preview with adjacent Rotate/Flip controls plus mid-air orientation (`R` / `F` / mouse wheel / right-click) and a cursor-following ghost during drag.
2. **P2 · Direct Manipulation & Entity-Cell Magnetic Snap (`直接操纵与磁吸容错`)**
   - Players act directly on board objects: dual drag-and-drop + click-to-place in Tiling, direct click/straight-walk/swipe on the Sokoban canvas, direct cell click/type in Sudoku.
   - Tiling placement MUST resolve via **solid-cell coverage & nearest-valid-cavity centroid snap** — **NEVER** anchor exclusively to bounding-box `(0, 0)` (which makes `_|` cavities unplaceable whenever `(0, 0)` is occupied by another piece).
3. **P3 · Physical Seam & Gestalt Clarity (`物理分界与格式塔清晰度`)**
   - Every placed polyomino MUST read as one discrete wooden object: fuse internal edges within the same piece (`join-t/r/b/l`) while keeping clear recessed wood seams between adjacent blocks (even of identical color).
   - Invalid placement previews MUST stay clamped in-bounds showing the full silhouette and explicitly marking colliding cells (`×`) — never clip silently off-board to a single ambiguous red square.
4. **P4 · Continuous Motion & Zero Artificial Dead-Locks (`动作连续性与即时响应`)**
   - Preserve object permanence during animations: update persistent card DOM nodes in-place so CSS 3D flips actually animate — **NEVER** destroy/recreate active boards with `innerHTML = ""` mid-turn.
   - Avoid sluggish dead-time: clicking a 3rd card during a Memory mismatch immediately resolves the old pair and flips the new card; interpolate Sokoban puppet/crate steps smoothly; hide face-down Memory faces from accessibility/DOM spoilers (`aria-hidden="true"`).
5. **P5 · Cross-Game Consistency & Fearless Reversibility (`跨游戏一致与无惧试错`)**
   - All 4 games provide free progressive hints (never jump L1 straight to L3 auto-fill when an L2 candidate/direction nudge fits).
   - **Every Reset MUST push a pre-reset snapshot onto `undoStack`** so accidental resets are 1-click recoverable; avoid cross-game destructive shortcut collisions (in Sokoban, bare `R` MUST NOT reset — require `Shift+R` or the Reset button).
   - Maintain a uniform `Escape` state stack (`Modal → Popover → Active Drag/Selection → Home`) and uniform Undo/Redo (`Ctrl/Cmd+Z`, `Ctrl/Cmd+Shift+Z`).
   - Zero false affordances: never style a non-interactive indicator like a clickable button (e.g., top-bar Stamp pill opens the Stamp Album).
6. **P6 · Low Cognitive Workload & Single-Screen Ergonomics (`低认知负荷与单屏工效`)**
   - Automate mechanical bookkeeping without spoiling puzzles: Sudoku digit entry MUST auto-prune peer pencil notes across row/column/box (undo-safe) and display remaining counts + completed dimming on the numpad.
   - On mobile viewports (`390×844`), board + in-hand controls + piece strip MUST fit vertically in one screen with **zero horizontal page overflow** (always use `minmax(0, 1fr)` and `min-width: 0` on CSS Grid tracks holding horizontally scrollable strips).

---

## 2. Product, Visual & Security Redlines (Never Drift)

- **Canonical Spec**: [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md) (*Sunlit Craft Workshop* — Montessori-meets-Nordic-Wood aesthetic, 4 live Craft Materials: `SunlitBirch`, `WarmWalnut`, `SageFelt`, `HoneyCedar`).
- **Zero F2P & Zero Cloud Lock-In**: 100% offline, zero ads, zero coins/stamina/streak-loss traps, zero online accounts, zero external CDN/font/script requests in `web/`.
- **Zero Default Blue Widgets & Zero Tofu Glyphs**: Every `iced` `button`/`text_input` uses custom wooden styles from `src/ui/theme.rs`. Runtime UI/i18n avoids emoji and tofu-prone Unicode glyphs (enforced by unit tests in `src/ui/mod.rs`).
- **Strict Layer Isolation**: `ui → games → core ← meta`. Zero `crate::ui` imports under `src/games/` — games emit local input types (`TilingInput`, `MemoryInput`, `SokobanMessage`, `SudokuInput`).
- **Platform Boundary**: Desktop native builds target macOS / Windows / Linux via Rust + `iced 0.13`; mobile (iOS / Android / HarmonyOS) is served via the zero-install responsive Web/WASM app (`web/`), never by forcing `iced` onto native mobile SDKs.
- **Public Repository Hygiene**: This repository is **public** (`https://github.com/pengxianghao21/logic-wood-puzzle`) with live GitHub Pages (`https://pengxianghao21.github.io/logic-wood-puzzle/`). **NEVER** commit personal server IPs, cloud instance IDs, absolute local home paths (`/Users/<name>`), API keys, signing certificates, or `.env` files.

---

## 3. Language, Style & Doc Sync Rules

- **Code comments, identifiers, commit messages**: English.
- **Documentation**:
  - Root user-facing READMEs MUST stay bilingual-synced (`README.md` + `README.zh-CN.md`) using the **Pyramid Principle** (value + screenshots + Quick Start first; developer/architecture links at the bottom).
  - Module contracts (`src/**/README.md`, `scripts/README.md`, `web/README.md`) stay in English alongside code.
  - Specs/guides under `docs/` use single-language ownership (`docs/MASTER-SPEC.md` in Chinese with exact English code identifiers).
- **Formatting & Docs**: `cargo fmt` (`rustfmt.toml`: `edition = "2021"`, `max_width = 120`, `use_field_init_shorthand = true`); public Rust items carry `///` doc comments.
- **Doc Update Rule**: Any behavioral, UX invariant, architecture, or packaging change MUST update the relevant contract docs (`README.md`, `README.zh-CN.md`, `docs/MASTER-SPEC.md`, `web/README.md`, `AGENTS.md`).

---

## 4. Build, Test & Verification Policy

- **Current Version & MSRV**: `v1.0.1`, Rust `1.87+` (`wasm32-unknown-unknown` target for `web/wasm/`).
- **Zero Real Config Pollution**: Tests and GUI QA MUST NEVER mutate the user's real OS data directory (`~/Library/Application Support/logic-wood-puzzle/`). Always use `MetaState::with_data_dir(None)` or isolated temporary `HOME` directories.
- **Required Gates Before Commit / Release**:
  - Desktop Rust changes:
    - `cargo fmt -- --check`
    - `cargo clippy --all-targets -- -D warnings` (compatible with latest stable Rust clippy)
    - `cargo test` (`507` desktop tests passing)
    - `cargo test --release -- perf_under_100ms_release` (`< 100ms` budget; `~0.02s` actual)
    - `cargo run -- --smoke`
  - Web/WASM changes (`web/`):
    - `cargo test --manifest-path web/wasm/Cargo.toml` (`11` WASM engine tests)
    - `cargo clippy --manifest-path web/wasm/Cargo.toml --target wasm32-unknown-unknown -- -D warnings`
    - `node --check web/app.js`
    - `./scripts/build-web-demo.sh` (verifies `0` external URLs, `< 120 KiB` gzipped WASM, `< 250 KiB` gzipped core shell+WASM)
    - Live browser verification on desktop (`1280×800`) and mobile (`390×844`) viewports with `0` console/network errors
  - Packaging scripts: `bash -n scripts/*.sh`

---

## 5. Repository Layout Snapshot

```text
AGENTS.md                        # Canonical AI agent governance & P1–P6 gameplay invariants (this file)
CLAUDE.md                        # Bridge pointer to AGENTS.md for Claude Code
README.md / README.zh-CN.md      # Bilingual Pyramid-Principle user entrypoints
assets/                          # 31 SVGs, 7 wooden Foley WAVs, icons (.icns/.ico/hicolor), packs/, screenshots/
docs/                            # MASTER-SPEC.md, RELEASE-SIGNING.md, design-collection.md, user-guide.md, archive/
packaging/                       # macOS entitlements.plist + Windows NSIS / WiX v4 MSI definitions
scripts/                         # Cross-platform packaging, signing, Web/WASM build & deploy scripts
web/                             # Zero-CDN offline Web/WASM app (index.html, style.css, app.js, wasm/ crate)
src/
├── main.rs & sound.rs           # Entry, --smoke, CJK font loading, lazy rodio Foley worker thread
├── core/                        # GamePlugin, Game, HintProvider, DifficultyScorer, ProgressionSink, pure math
├── games/                       # tiling, memory, sokoban, sudoku (full trait parity, 0 crate::ui imports)
├── meta/                        # MetaState, Profile, Settings, WorldMap v0.5, Registry, regression suites
└── ui/                          # Screen-split Elm PuzzleApp, 4-material theme, Collection Book, Canvas draw
```
