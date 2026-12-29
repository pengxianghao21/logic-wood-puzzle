# Logic Wood Puzzle — WebAssembly Zero-Install Demo (`web/`)

Offline, zero-CDN, zero-external-dependency browser demo of **Logic Wood Puzzle** (*Sunlit Craft Workshop* edition), powered live by a pure-Rust `wasm32-unknown-unknown` solver and puzzle engine.

- **Live Online Demo (GitHub Pages HTTPS)**: https://pengxianghao21.github.io/logic-wood-puzzle/
- **UX & Gameplay Invariants**: Follows `P1–P6` in [`AGENTS.md`](../AGENTS.md) (in-hand piece orientation + entity-cell magnetic snap + dual drag/click + distinct wood seams, persistent-DOM 3D Memory flips + click-through mismatch + Hint, direct Sokoban canvas click/swipe + recoverable reset, Sudoku auto peer-note pruning + L1/L2/L3 hints, clickable Stamp Album, unified `Esc` stack, and single-screen `390×844` mobile ergonomics).

## Quick Start (Local Build & Preview)

Prerequisites:
- Rust toolchain with the `wasm32-unknown-unknown` target installed (`rustup target add wasm32-unknown-unknown`)
- Python 3 (or any static HTTP server)

```bash
# 1. Build the Rust WASM engine, stage assets into web/dist/, and verify size budgets
./scripts/build-web-demo.sh

# 2. Serve the self-contained static bundle locally
python3 -m http.server -d web/dist 8080
```

Then open `http://127.0.0.1:8080` in any modern desktop or mobile browser.

## Architecture Decision: Isolated Pure-Rust WASM Engine vs. `iced_wgpu` Web

Compiling the full desktop `iced` + `wgpu` + `rodio` stack to WebAssembly would bundle multi-megabyte WebGL/WebGPU shader pipelines, font shapers, and async runtimes — hurting cold-start first paint and inflating payloads well past typical instant-play budgets.

Instead, `web/wasm/` is an isolated standalone Cargo workspace (`[workspace]`, zero `[dependencies]`, `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`) exposing a compact C-ABI over linear memory (`wasm_alloc`, `wasm_free`, `wasm_result_ptr`, `wasm_result_len`):

| Game | Rust WASM Engine (`web/wasm/src/lib.rs`) | Exported ABI |
| --- | --- | --- |
| **Wood Sudoku** | Curated 4×4 (×2), 6×6 (×2), 9×9 (×2) unique-solution grids; stack bitmask MRV solver; live conflict detector & L1→L3 free hints | `sudoku_levels_json`, `sudoku_conflicts_json`, `sudoku_hint_json` |
| **Sokoban** | Curated 4 XSB levels (Intro 1, Intro 3, Beginner 1, Workshop Bonus 1 / Cedar Entry); cycle-safe greatest-fixpoint freeze-deadlock detector; bounded BFS shortest-path solver with `par` | `sokoban_levels_json`, `sokoban_deadlocks_json`, `sokoban_hint_dir` |
| **Tiling Puzzle** | Curated 3 stages (Ladder Lv1 `6×4` 7 blocks, Ladder Lv2 `6×6` 10 blocks, Ch.3 Pegged `6×6` with 2 obstacle pegs & 8 blocks); `u128` bitmask backtracking solver with obstacle masks & identical-block symmetry pruning | `tiling_stages_json`, `tiling_hint_json` |
| **Memory Match** | Deterministic upper-32-bit LCG Fisher-Yates deck shuffler supporting 4×3 (6 pairs) & 4×4 (8 pairs) for Solo and 2P Local Co-Play | `memory_new_deck_json` |

The web shell (`web/index.html`, `web/style.css`, `web/app.js`, `web/manifest.webmanifest`, `web/sw.js`) implements verbatim **Sunlit Craft Workshop** palettes across all four desktop materials (`SunlitBirch`, `WarmWalnut`, `SageFelt`, `HoneyCedar`), reuses the workshop SVG emblems, 15 carved wood nature totems, and wooden Foley `.wav` audio, supports **installable offline PWA (Add to Home Screen)** via a zero-dependency precaching Service Worker, and enforces zero external CDN/font/network calls.

## Measured Payload Budgets

Measured via `./scripts/build-web-demo.sh`:

| Artifact | Raw Size | `gzip -9` Size | Budget |
| --- | ---: | ---: | --- |
| `logic_wood_wasm.wasm` | 82,760 B (80.82 KB) | **32,888 B (32.12 KB)** | `< 120 KB` |
| `index.html` | 22,334 B (21.81 KB) | 4,296 B (4.20 KB) | — |
| `style.css` | 38,371 B (37.47 KB) | 7,277 B (7.11 KB) | — |
| `app.js` | 115,543 B (112.83 KB) | 26,908 B (26.28 KB) | — |
| **Core Shell + WASM** | **259,008 B (252.94 KB)** | **71,369 B (69.70 KB)** | **`< 250 KB`** |
| Total Bundle (`web/dist/`, incl. 32 SVGs + 7 WAVs + PWA icons/SW) | 428,235 B (418.20 KB) | 201,516 B (196.79 KB) | 100% offline |

## Running Tests & Lints

```bash
# Native Rust unit tests (12 tests covering all 4 engines, solvers, deadlocks & cross-platform parity)
cargo test --manifest-path web/wasm/Cargo.toml

# Zero-warning Clippy lint across native & WASM targets
cargo clippy --manifest-path web/wasm/Cargo.toml --all-targets -- -D warnings
cargo clippy --manifest-path web/wasm/Cargo.toml --target wasm32-unknown-unknown -- -D warnings

# Reproducible static build + payload & zero-CDN budget verification
./scripts/build-web-demo.sh
```

## Static Deployment

- **GitHub Pages** (`.github/workflows/pages.yml`): automatically builds and publishes `web/dist/` on `main` pushes once GitHub Pages is enabled (Source: GitHub Actions).
- **Alibaba Cloud SWAS (Nginx)**: deploy directly via the authenticated local `aliyun` CLI (`swas-open RunCommand`) with `application/wasm` MIME type and `gzip`:

```bash
./scripts/deploy-web-aliyun.sh
```
