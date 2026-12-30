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

## 4. Build, Test, Parity & Performance Governance

- **Current Version & MSRV**: `v1.1.0` (desktop P1–P6 parity, offline PWA Web/WASM, and L1–L3 QA/perf governance), Rust `1.87+` (`wasm32-unknown-unknown` target for `web/wasm/`).
- **Zero Real Config Pollution**: Tests, Monkey fuzzers, perf benchmarks, and GUI QA MUST NEVER mutate the user's real OS data directory (`~/Library/Application Support/logic-wood-puzzle/`). Always use `MetaState::with_data_dir(None)` or isolated temporary `HOME` directories.

### 4.1 Mandatory Regression Test Rule & Test Lifecycle (No Fix Without Regression Test)
- **Every bug fix, defect patch, or edge-case fix MUST ship with at least 1 automated regression test** reproducing the exact root cause (`// Regression: <root cause>`) — in `src/` (`cargo test` / `proptest`), `web/wasm/` (`cargo test --manifest-path web/wasm/Cargo.toml`), or `scripts/web-e2e.py`.
- A bug found in manual QA, Monkey testing, or user feedback is by definition a test-coverage gap: never patch production code alone without closing the test gap.
- **Test Lifecycle & Retirement (No Zombie Tests)**:
  - **Feature evolved / behavior intentionally changed**: update or replace the affected regression test in the *same PR* to assert the new contract.
  - **Feature removed / deprecated**: delete obsolete regression tests in the *same PR* that removes the feature, noting the retired feature in the commit message (tests protect live invariants, never dead code).
  - **Strictly forbidden**: deleting, weakening, or skipping (`#[ignore]` / `test.skip`) a failing regression test merely to silence CI while its underlying feature or invariant is still live.
- **Zero-Tolerance Flake Governance**: Flaky tests are treated as P1 test defects, never "rerun until green". Every randomized test (Monkey / `proptest` / Web Monkey) MUST be deterministically seeded and print its reproducing seed on failure; timing-sensitive benchmarks use median-of-3 plus CPU-independent deterministic workload counters (`sudoku_18_nodes_explored`, `sokoban_54_optimal_steps_total`, `tiling_24_stages_pieces_total`).
- Only pure OS window/pixel rendering defects that cannot be asserted headlessly may omit a unit test — and MUST record the exemption reason plus isolated real GUI/browser screenshot evidence in [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md).

### 4.2 Cross-Platform Parity & Anti-Drift Policy (`Desktop src/` ↔ `Web/WASM web/`)
- **Mandatory Synchronous Parity**: Shared gameplay rules, `P1–P6` interaction invariants, cross-game shortcuts (`Shift+R` reset, `Escape` state stack, `Ctrl/Cmd+Z` / `Ctrl/Cmd+Shift+Z` / `Ctrl/Cmd+Y`), 4 Craft Material semantics, and shared bug fixes MUST stay aligned across BOTH Desktop (`src/`) and Web/WASM (`web/`).
- If a cross-platform fix must be split across PRs due to size, open/record a tracked parity debt item immediately; **no new release tag (`v*`) may be cut while an open cross-platform parity gap exists**.
- **Documented Product Scope Boundaries (Intentional, Never Silent Drift)**:
  - Desktop (`src/`): full 101-level local archive, Silhouette Blueprint Editor (JSON import/export), external `.xsb`/`.json` Sokoban level packs, native rodio audio, signed installers.
  - Web/WASM (`web/`): zero-install offline mobile & desktop edition (`< 120 KiB` gzipped WASM, `< 250 KiB` gzipped core shell+WASM, `0` external URLs) with 15 curated Workshop Stamps.
  - Never excuse an unported bug fix or UX regression as a "platform difference."

### 4.3 Three-Tier Automated QA Pyramid, Monkey Stability & Performance Ownership
Performance and stability naturally regress across versions unless guarded by automated baselines and explicit ownership:

1. **L1 · Every PR / Push Hard Gate (`.github/workflows/ci.yml`, `< 5 min`)**:
   - `cargo fmt -- --check` & `bash -n scripts/*.sh` & `python3 -m py_compile scripts/web-e2e.py`
   - `cargo clippy --all-targets -- -D warnings` (Linux / macOS / Windows, latest stable Rust)
   - `cargo test` (`539+` tests, including P1–P6 regressions, **cross-platform differential parity** against [`benchmarks/parity-cases.tsv`](benchmarks/parity-cases.tsv), **asset manifest & bilingual README/screenshot/user-guide sync checks**, **v0.3/v1.0 golden upgrade fixtures**, **`proptest` untrusted XSB/JSON/blueprint parser fuzzing**, and deterministic **Monkey stability smoke** `2,000` ops/game + UI shell Monkey `1,500` ops)
   - `cargo test --release -- perf_under_100ms_release` & `perf_suite_all_four_games_release --nocapture` (all 4 game engines, median of 3 + deterministic workload counters)
   - Web parity & browser E2E gate on every PR: `cargo clippy` + `cargo test` for `web/wasm/` (asserting the same [`benchmarks/parity-cases.tsv`](benchmarks/parity-cases.tsv) contract), `node --check web/app.js`, `./scripts/build-web-demo.sh` (`0` external URLs, `< 120 KiB` WASM, `< 250 KiB` core shell), and **headless Chromium E2E** (`python3 scripts/web-e2e.py --browsers chromium`: `?lang=en|zh` & `navigator.language` auto-detection, square icon aspect ratio, `_|` cavity snap, drag-and-drop, Memory click-through cancel, Sokoban swipe, corrupted `localStorage`, 100-step Web Monkey + DOM leak guard, Mobile `390×844` non-overlap & A11y)
   - Automated `./scripts/perf-guard.sh` against [`benchmarks/perf-baseline.json`](benchmarks/perf-baseline.json) (12 metrics: median latency + deterministic search/step counters + gzip payloads; posts Markdown scorecard to GitHub Actions Step Summary)
2. **L2 · Weekly Scheduled & Pre-Release Deep QA (`.github/workflows/nightly-qa.yml`)**:
   - **Deep Monkey Soak**: `LWP_MONKEY_STEPS=50000 cargo test --release -- monkey_ --nocapture` (prints reproducible seed on any failure)
   - **Cross-Engine Headless Chromium + WebKit (iOS Safari) Web E2E**: `python3 scripts/web-e2e.py --browsers chromium,webkit --screenshots-dir qa-screenshots` across Desktop (`1280×800`) and Mobile (`390×844`), uploading screenshots as a 14-day CI artifact
   - **Automated Performance Regression Reporter**: runs `./scripts/perf-guard.sh --report-out perf-report.md`; warns above `+15%` latency / `+10%` bundle / `+5%` deterministic node drift (beyond `min_delta`), fails above `+30%` latency / `+20%` bundle / `+15%` deterministic node regression or any hard budget breach, and **automatically opens or updates a `[Perf Regression]` GitHub Issue** labeled `perf-regression`.
3. **L3 · Release Tag Sign-Off (`v*`)**:
   - Confirm zero open cross-platform parity debt and zero open `perf-regression` issues; execute **Release Visual, Doc & Bilingual Consistency Test Cases (`TC-REL-01`–`TC-REL-05` in [`docs/RELEASE-SIGNING.md`](docs/RELEASE-SIGNING.md))** including fresh isolated-`HOME` ZH/EN desktop & Web screenshot review; archive the release scorecard in [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md).

**Explicit Ownership (Authoring vs. Verification Split)**:
- **Automated Sentinel (`ci.yml` + `nightly-qa.yml` + `scripts/perf-guard.sh`)**: 24/7 continuous monitor & automated reporter (Step Summary + `[Perf Regression]` Issue).
- **PR Author / Coding Agent**: First-line owner — must supply regression tests for every bug fix, verify cross-platform parity, and resolve red CI/perf gates before merge (never loosen budgets to silence a regression).
- **Independent Release Reviewer / Maintainer**: Audits L2/L3 QA reports independently of authoring; ONLY an independent reviewer may approve updating [`benchmarks/perf-baseline.json`](benchmarks/perf-baseline.json) (`./scripts/perf-guard.sh --update-baseline`) when intentional content growth justifies a new baseline.

---

## 5. Repository Layout Snapshot

```text
AGENTS.md                        # Canonical AI agent governance & P1–P6 gameplay invariants (this file)
CLAUDE.md                        # Bridge pointer to AGENTS.md for Claude Code
README.md / README.zh-CN.md      # Bilingual Pyramid-Principle user entrypoints
assets/                          # 31 SVGs, 7 wooden Foley WAVs, icons (.icns/.ico/hicolor), packs/, screenshots/
benchmarks/                      # Version-controlled perf-baseline.json for automated regression guard
docs/                            # MASTER-SPEC.md, RELEASE-SIGNING.md, design-collection.md, user-guide.md, archive/
packaging/                       # macOS entitlements.plist + Windows NSIS / WiX v4 MSI definitions
scripts/                         # Packaging, signing, Web/WASM build, perf-guard.sh & headless web-e2e.py
web/                             # Zero-CDN offline Web/WASM app (index.html, style.css, app.js, wasm/ crate)
src/
├── main.rs & sound.rs           # Entry, --smoke, CJK font loading, lazy rodio Foley worker thread
├── core/                        # GamePlugin, Game, HintProvider, DifficultyScorer, ProgressionSink, pure math
├── games/                       # tiling, memory, sokoban, sudoku (full trait parity, 0 crate::ui imports)
├── meta/                        # MetaState, Profile, Settings, WorldMap v0.5, Registry, regression suites
└── ui/                          # Screen-split Elm PuzzleApp, 4-material theme, Collection Book, Canvas draw
```
