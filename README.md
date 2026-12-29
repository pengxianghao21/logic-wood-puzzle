# Logic Wood Puzzle

English | [简体中文](README.zh-CN.md)

**A warm, 100% offline wooden puzzle box — four classic logic games in one native desktop app and a zero-install WebAssembly demo. No ads, no accounts, no paywalls.**

> **[Play Online Now (Zero-Install Web/WASM Demo) →](https://pengxianghao21.github.io/logic-wood-puzzle/?lang=en)** · **[Download Desktop App →](https://github.com/pengxianghao21/logic-wood-puzzle/releases)**

![Logic Wood Puzzle — Sunlit Craft Workshop Home](assets/screenshots/en/home.png)

| Tiling Puzzle | Memory Match | Sokoban | Wood Sudoku |
|:-:|:-:|:-:|:-:|
| ![Tiling Puzzle](assets/screenshots/en/tiling.png) | ![Memory Match](assets/screenshots/en/memory.png) | ![Sokoban](assets/screenshots/en/sokoban.png) | ![Wood Sudoku](assets/screenshots/en/sudoku.png) |

### Why Logic Wood Puzzle?

- **4 complete wooden games, 120+ handcrafted challenges** — Tiling Puzzle (24 obstacle stages + 26 blueprints + blueprint editor + daily puzzle), Memory Match (solo & 2-player local co-play), Sokoban (54 levels + external `.xsb`/`.json` packs), and Wood Sudoku (4×4, 6×6, 9×9).
- **Zero distractions, kid-friendly by design** — 100% offline, no coins, no stamina, no streak penalties. Every game includes free 4-step progressive hints, real wooden Foley sound effects, undo-safe resets (`Shift+R`), and colorblind-safe wood grain & notch textures.
- **Play anywhere in seconds** — Native macOS / Windows / Linux installers, or run the installable offline PWA / pure-Rust WebAssembly demo (`~70 KiB` gzipped core shell + WASM, `~197 KiB` full offline bundle, zero CDN) in any desktop or mobile browser.

---

## Quick Start

### Option 1: Play Online Instantly (Zero Install · Offline PWA)

Open **[https://pengxianghao21.github.io/logic-wood-puzzle/?lang=en](https://pengxianghao21.github.io/logic-wood-puzzle/?lang=en)** in any modern desktop or mobile browser (iOS / Android / HarmonyOS) — runs 100% locally via pure-Rust WebAssembly, supports **Add to Home Screen** full-screen offline play via Service Worker, zero trackers, zero external CDN requests, and auto-detects browser language.

### Option 2: Download Prebuilt Desktop App (Full Experience)

Download the latest native package from [GitHub Releases](https://github.com/pengxianghao21/logic-wood-puzzle/releases) for all 120+ desktop stages, the Silhouette Blueprint Editor, external Sokoban packs, and local saves:

- **macOS**: `Logic-Wood-Puzzle-<version>-arm64.dmg` (or `.app.zip`)
- **Windows**: `Logic-Wood-Puzzle-<version>-x86_64-setup.exe` (installer) or portable `.zip` (no VC++ Redistributable needed)
- **Linux**: `.deb` (Ubuntu/Debian), `.AppImage` (portable), or `.rpm` (Fedora/RHEL)

> **First-launch note**: Community builds do not carry paid Apple/Microsoft signing certificates yet. On macOS, right-click the app and choose **Open** (or allow in *System Settings → Privacy & Security*). On Windows SmartScreen, click **More info → Run anyway**.

### Option 3: Build & Run Locally from Source

Requires **Rust 1.87+**.

```bash
git clone https://github.com/pengxianghao21/logic-wood-puzzle.git
cd logic-wood-puzzle
cargo run --release
```

On **Ubuntu / Debian Linux**, install the system GUI/audio libraries first:

```bash
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libvulkan-dev libasound2-dev
sudo apt install fonts-noto-cjk   # optional; auto-falls back to English without CJK fonts
cargo run --release
```

To build and preview the Web/WASM demo locally instead:

```bash
rustup target add wasm32-unknown-unknown
./scripts/build-web-demo.sh
python3 -m http.server -d web/dist 8080
```

---

## What's Inside

### Four Wooden Games

| Game | Highlights | Content |
|------|-----------|---------|
| **Tiling Puzzle** | In-hand piece orientation (`R` / `F` / wheel / right-click), dual drag-and-drop + click-to-place with solid-cell magnetic snap, seamless intra-piece wood joins, instant backtracking solver (`0.02s`), local Daily Seed, and a 6×11 **Silhouette Blueprint Editor** with JSON export/import | 24 obstacle stages · 26 creative silhouettes · Daily Seed · Custom blueprints |
| **Memory Match** | Tactile flip-card pairing with 15 carved wooden nature totems (colorblind-safe), skippable peek countdown bar, click-through mismatch cancel (zero dead-time), and **2-Player Local Co-Play** on one screen with turn plaques and bonus turns | 4 grid sizes (`4×3`, `4×4`, `6×4`, `6×5`) · Solo & 2P Co-Play |
| **Sokoban** | Classic box-pushing with direct canvas click/straight-line walk, swipe, or keyboard controls, smooth slide animation, real-time **two-box / 2×2 freeze-deadlock warnings**, shortest-path BFS hints, and an external level-pack loader | 54 handcrafted levels (4 chapters) + bundled bonus `.xsb` pack + `.xsb`/`.txt`/`.json` import |
| **Wood Sudoku** | Tactile wooden Sudoku with unique-solution verification (`0.04ms` MRV solver), pencil notes with undo-safe peer auto-pruning, numpad remaining counts & completed dimming, real-time conflict highlights, and L1–L4 progressive hints | 18 verified puzzles (`4×4` Starter, `6×6` Artisan, `9×9` Classic) |

### Workshop Experience

| Warm Walnut Theme | Workshop Collection Book | Web / WASM Browser Demo |
|:-:|:-:|:-:|
| ![Warm Walnut](assets/screenshots/en/home_walnut.png) | ![Workshop Collection Book](assets/screenshots/en/collection.png) | ![Web WASM Demo](assets/screenshots/en/web_demo.png) |

- **Workshop Collection Book**: Track progress across a 4-region **Stamp Map** (56 curated stages), preview & switch **4 tabletop materials** (*Sunlit Birch*, *Warm Walnut*, plus *Sage Felt* at 6 stamps and *Honey Cedar* at 12 stamps), and collect all **15 carved nature totems**.
- **Free 4-Step Progressive Hints**: Stuck on a puzzle? Hints escalate gently from **L1** (region glow) → **L2** (block/direction/candidates) → **L3** (exact next step) → **L4** (auto-solve, 0★ without overwriting personal bests). Switch to **Master** tier to disable L3/L4 for spoiler-free play.
- **Thoughtful Details**: Bilingual English/Chinese toggle (persisted locally alongside audio, tier, and tabletop material), 30-minute break reminder, and automatic single-use resume saves for Tiling Puzzle.

### Controls & Shortcuts

| Action | Control |
|--------|---------|
| Layered Back / Dismiss | `Esc` (Modal → Popover → Active Drag/Selection → Collection Home) |
| Tiling: place / pick up / remove block | Drag from tray or left-click (magnetic snap) · Right-click to remove |
| Tiling: orient in hand / mid-drag | `R` (rotate) · `F` (flip) · mouse wheel or right-click while dragging |
| Sokoban & Sudoku: move / select cell | `Arrow keys` / `WASD` or direct board click / swipe |
| Undo / Redo | `Ctrl+Z` / `Ctrl+Shift+Z` or `Ctrl+Y` (macOS: `Cmd+Z` / `Cmd+Shift+Z` / `Cmd+Y`; bare `Z` also undoes in Sokoban) |
| Undo-Safe Reset | `Shift+R` or Reset button (pushes pre-reset snapshot onto Undo stack) |
| Help panel | `H` |

---

## Development & Contributing

### Verify & Test

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test                                         # 539+ desktop unit, parity, upgrade, fuzz & Monkey tests
cargo test --release -- perf_under_100ms_release   # solver budget (< 100ms; ~0.02s actual)
cargo test --manifest-path web/wasm/Cargo.toml     # 12 pure-Rust WASM engine & parity tests
./scripts/perf-guard.sh                            # 12-metric performance, node-count & payload baseline guard
python3 scripts/web-e2e.py --browsers chromium     # headless Desktop (1280×800) & Mobile (390×844) Web E2E
bash -n scripts/*.sh
```

### Packaging & Release Scripts

- **macOS `.app` & `.dmg`**: `./scripts/package-macos-dmg.sh --dry-run`
- **Linux `.deb` / AppImage**: `cargo deb` or `./scripts/build-linux-appimage.sh`
- **Web/WASM offline bundle**: `./scripts/build-web-demo.sh` (deployed automatically to GitHub Pages via `.github/workflows/pages.yml`)

### Project Layout & Deep-Dive Docs

```text
src/         # Rust desktop app (core traits, 4 game engines, meta progression, iced UI)
web/         # Isolated zero-dependency Rust wasm32 engine + offline browser shell
assets/      # 31 bespoke SVGs, 7 wooden Foley WAVs, icons, bonus Sokoban pack, ZH/EN screenshots
benchmarks/  # Cross-platform differential parity fixtures & 12-metric performance baseline
scripts/     # Cross-platform packaging, signing, Web/WASM build, perf-guard & Web E2E scripts
packaging/   # macOS entitlements + Windows NSIS / WiX v4 MSI installer definitions
docs/        # Master product spec, release/signing & L3 QA runbook, and player guide
```

| Looking for… | Read |
|--------------|------|
| Gameplay invariants (`P1–P6`), parity & QA governance | [`AGENTS.md`](AGENTS.md) |
| Desktop architecture, trait boundaries & module docs | [`src/README.md`](src/README.md) |
| Web/WASM C-ABI design & payload budgets | [`web/README.md`](web/README.md) |
| Build, packaging, signing & L3 release QA checklist | [`docs/RELEASE-SIGNING.md`](docs/RELEASE-SIGNING.md) · [`scripts/README.md`](scripts/README.md) |
| Canonical product & visual design spec | [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md) |
| Player guide (中文) | [`docs/user-guide.md`](docs/user-guide.md) |

**Tech Stack**: Rust (`1.87+`) · [iced](https://github.com/iced-rs/iced) 0.13 · [rodio](https://github.com/RustAudio/rodio) 0.19 · zero-dependency `wasm32-unknown-unknown` · [proptest](https://github.com/proptest-rs/proptest)

## License

[MIT](LICENSE)
