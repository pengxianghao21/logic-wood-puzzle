# Logic Wood Puzzle

English | [简体中文](README.zh-CN.md)

**A warm, 100% offline wooden puzzle box — four classic logic games in one native desktop app and a zero-install WebAssembly demo. No ads, no accounts, no paywalls.**

> **[Play Online Now (Zero-Install Web/WASM Demo) →](https://pengxianghao21.github.io/logic-wood-puzzle/)** · **[Download Desktop App →](https://github.com/pengxianghao21/logic-wood-puzzle/releases)**

![Logic Wood Puzzle — Sunlit Craft Workshop Home](assets/screenshots/home.png)

| Tiling Puzzle | Memory Match | Sokoban | Wood Sudoku |
|:-:|:-:|:-:|:-:|
| ![Tiling Puzzle](assets/screenshots/tiling.png) | ![Memory Match](assets/screenshots/memory.png) | ![Sokoban](assets/screenshots/sokoban.png) | ![Wood Sudoku](assets/screenshots/sudoku.png) |

### Why Logic Wood Puzzle?

- **4 complete wooden games, 120+ handcrafted challenges** — Tiling Puzzle (24 obstacle stages + 26 blueprints + blueprint editor + daily puzzle), Memory Match (solo & 2-player local co-play), Sokoban (54 levels + external `.xsb`/`.json` packs), and Wood Sudoku (4×4, 6×6, 9×9).
- **Zero distractions, kid-friendly by design** — 100% offline, no coins, no stamina, no streak penalties. Every game includes free 4-step progressive hints, real wooden Foley sound effects, and colorblind-safe wood grain & notch textures.
- **Play anywhere in seconds** — Native macOS / Windows / Linux installers, or run the pure-Rust WebAssembly demo (`~165 KiB` gzipped, zero CDN) in any modern browser.

---

## Quick Start

### Option 1: Play Online Instantly (Zero Install)

Open **[https://pengxianghao21.github.io/logic-wood-puzzle/](https://pengxianghao21.github.io/logic-wood-puzzle/)** in any modern browser — runs 100% locally via pure-Rust WebAssembly (`~165 KiB` gzipped, zero trackers, works offline after load).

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
| **Tiling Puzzle** | Drag, rotate (`R`), and flip (`F`) 19 wooden polyomino blocks onto shaped boards with carved obstacle pegs; instant backtracking solver (`0.02s`), local Daily Seed, and a built-in 6×11 **Silhouette Blueprint Editor** with JSON export/import | 24 obstacle stages · 26 creative silhouettes · Daily Seed · Custom blueprints |
| **Memory Match** | Tactile flip-card pairing with 15 carved wooden nature totems (colorblind-safe), real-time peek timers, and **2-Player Local Co-Play** on one screen with turn plaques and bonus turns | 4 grid sizes (`4×3`, `4×4`, `6×4`, `6×5`) · Solo & 2P Co-Play |
| **Sokoban** | Classic box-pushing with click-to-move or keyboard controls, real-time **two-box / 2×2 freeze-deadlock warnings**, shortest-path BFS hints, and an external level-pack loader | 54 handcrafted levels (4 chapters) + bundled bonus `.xsb` pack + `.xsb`/`.txt`/`.json` import |
| **Wood Sudoku** | Tactile wooden Sudoku with unique-solution verification (`0.28ms` MRV solver), pencil notes with auto-pruning, real-time conflict highlights, keyboard & on-screen numpad | 18 verified puzzles (`4×4` Starter, `6×6` Artisan, `9×9` Classic) |

### Workshop Experience

| Dark Walnut Theme | Workshop Collection Book | Web / WASM Browser Demo |
|:-:|:-:|:-:|
| ![Warm Walnut](assets/screenshots/home_walnut.png) | ![Workshop Collection Book](assets/screenshots/collection.png) | ![Web WASM Demo](assets/screenshots/web_demo.png) |

- **Workshop Collection Book**: Track progress across a 4-region **Stamp Map** (56 curated stages), preview & switch **4 tabletop materials** (*Sunlit Birch*, *Warm Walnut*, plus *Sage Felt* at 6 stamps and *Honey Cedar* at 12 stamps), and collect all **15 carved nature totems**.
- **Free 4-Step Progressive Hints**: Stuck on a puzzle? Hints escalate gently from **L1** (region glow) → **L2** (block/direction/candidates) → **L3** (exact next step) → **L4** (auto-solve, 0★ without overwriting personal bests). Switch to **Master** tier to disable L3/L4 for spoiler-free play.
- **Thoughtful Details**: Bilingual Chinese/English toggle (persisted locally alongside audio, tier, and tabletop material), 30-minute break reminder, and automatic single-use resume saves for Tiling Puzzle.

### Controls & Shortcuts

| Action | Control |
|--------|---------|
| Return to Collection Home | `Esc` (from any screen) |
| Tiling: place / pick up / remove block | Drag from tray · Left-click · Right-click |
| Tiling: rotate / flip block | `R` / `F` (or on-screen buttons) |
| Sokoban & Sudoku: move / select cell | `Arrow keys` / `WASD` or click |
| Undo / Redo | `Ctrl+Z` / `Ctrl+Shift+Z` (macOS: `Cmd+Z` / `Cmd+Shift+Z`) |
| Help panel | `H` |

---

## Development & Contributing

### Verify & Test

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test                                         # 507 desktop unit & integration tests
cargo test --release -- perf_under_100ms_release   # solver budget (< 100ms; ~0.02s actual)
cargo test --manifest-path web/wasm/Cargo.toml     # 11 pure-Rust WASM engine tests
bash -n scripts/*.sh
```

### Packaging & Release Scripts

- **macOS `.app` & `.dmg`**: `./scripts/package-macos-dmg.sh --dry-run`
- **Linux `.deb` / AppImage**: `cargo deb` or `./scripts/build-linux-appimage.sh`
- **Web/WASM offline bundle**: `./scripts/build-web-demo.sh` (optional Aliyun SWAS deploy: `./scripts/deploy-web-aliyun.sh`)

### Project Layout & Deep-Dive Docs

```text
src/         # Rust desktop app (core traits, 4 game engines, meta progression, iced UI)
web/         # Isolated zero-dependency Rust wasm32 engine + offline browser shell
assets/      # 31 bespoke SVGs, 7 wooden Foley WAVs, icons, bonus Sokoban pack, screenshots
scripts/     # Cross-platform packaging, signing, Web/WASM build, and deploy scripts
packaging/   # macOS entitlements + Windows NSIS / WiX v4 MSI installer definitions
docs/        # Product spec, release/signing runbook, and player guide
```

| Looking for… | Read |
|--------------|------|
| Desktop architecture, trait boundaries & module docs | [`src/README.md`](src/README.md) |
| Web/WASM C-ABI design & payload budgets | [`web/README.md`](web/README.md) |
| Build, packaging, signing & notarization runbook | [`docs/RELEASE-SIGNING.md`](docs/RELEASE-SIGNING.md) · [`scripts/README.md`](scripts/README.md) |
| Canonical product & visual design spec | [`docs/MASTER-SPEC.md`](docs/MASTER-SPEC.md) |
| Player guide (中文) | [`docs/user-guide.md`](docs/user-guide.md) |

**Tech Stack**: Rust (`1.87+`) · [iced](https://github.com/iced-rs/iced) 0.13 · [rodio](https://github.com/RustAudio/rodio) 0.19 · zero-dependency `wasm32-unknown-unknown` · [proptest](https://github.com/proptest-rs/proptest)

## License

[MIT](LICENSE)
