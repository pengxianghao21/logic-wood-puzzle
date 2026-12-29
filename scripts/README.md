# Build & Packaging Scripts (`scripts`)

## Overview
Contains cross-platform desktop packaging, signing, and Web/WASM demo build scripts for `logic-wood-puzzle` (`v1.0.0`, MSRV Rust `1.87+` per `Cargo.toml`):
- **macOS `.app` & signed/notarized `.dmg`**: `build-macos-app.sh`, `package-macos-dmg.sh`, `Info.plist.template` (paired with `packaging/macos/entitlements.plist`).
- **Windows Authenticode signing**: `sign-windows.ps1` (paired with `packaging/windows/installer.nsi` and `packaging/windows/logic-wood-puzzle.wxs`).
- **Linux AppImage**: `build-linux-appimage.sh` (consumes `assets/icons/hicolor/*.png`, `assets/icon.svg`, and `assets/logic-wood-puzzle.desktop`).
- **Web/WASM playable demo**: `build-web-demo.sh` (compiles `web/wasm` to `wasm32-unknown-unknown`, stages `web/dist/`, and enforces payload budgets).

## Interface

### 1. `build-macos-app.sh`
- **Usage**: `./scripts/build-macos-app.sh [--universal] [--skip-build]`
- **Inputs**: `Cargo.toml` (`[package].version`), `scripts/Info.plist.template`, `assets/icon.svg`, `assets/logo.icns`.
- **Outputs**: `target/release/bundle/osx/Logic Wood Puzzle.app` containing `Contents/MacOS/logic-wood-puzzle`, `Contents/Resources/logo.icns`, and `Contents/Info.plist`.
- **Behavior**:
  - Defaults to host-architecture `cargo build --release`; `--universal` builds both `aarch64-apple-darwin` and `x86_64-apple-darwin` and combines via `lipo -create`; `--skip-build` reuses existing release binary/binaries.
  - Regenerates `assets/logo.icns` from `assets/icon.svg` only when missing or stale (verifying `rsvg-convert` and `iconutil` before touching the output bundle).
  - Injects `[package].version` into BOTH `CFBundleShortVersionString` and `CFBundleVersion`.
  - Verifies executable permissions, non-empty `logo.icns`, `plutil -lint` + version match on `Info.plist`, and runs `--smoke` under an isolated temporary `HOME`.

### 2. `package-macos-dmg.sh`
- **Usage**: `./scripts/package-macos-dmg.sh [--dry-run] [--universal] [--skip-build]`
- **Outputs**: `target/release/bundle/dmg/Logic-Wood-Puzzle-<version>-<arch>.dmg` (plus signed `.app` at `target/release/bundle/osx/Logic Wood Puzzle.app`).
- **Modes**:
  - **Dry-run mode** (`--dry-run` or `APPLE_SIGNING_IDENTITY` unset): ad-hoc signs `.app` (`codesign --force --deep --sign -`), verifies (`codesign --verify --deep --strict --verbose=2`), builds compressed `UDZO` DMG containing `Logic Wood Puzzle.app` + `/Applications` symlink, mounts read-only, verifies signature and isolated-`HOME` `--smoke` inside the mounted volume, detaches cleanly, and prints the Gatekeeper `spctl --assess` & notarization checklist.
  - **Release signing & notarization mode** (`APPLE_SIGNING_IDENTITY` set without `--dry-run`): signs `.app` with Hardened Runtime + timestamp + `packaging/macos/entitlements.plist`, creates & signs DMG, submits via `xcrun notarytool submit --wait` (`APPLE_NOTARY_PROFILE` or `APPLE_ID` + `APPLE_TEAM_ID` + `APPLE_APP_SPECIFIC_PASSWORD`), staples & validates both `.app` and `.dmg`, assesses with `spctl --assess --type execute --verbose=4`, and runs mounted `--smoke` verification before detaching.

### 3. `Info.plist.template`
- XML Property List (v1.0) template declaring `Logic Wood Puzzle` (`com.pengxianghao21.logic-wood-puzzle`), default `CFBundleShortVersionString` = `1.0.0`, `CFBundleVersion` = `1.0.0`, `CFBundleExecutable` = `logic-wood-puzzle`, `CFBundleIconFile` = `logo`, `LSMinimumSystemVersion` = `10.15`, `LSApplicationCategoryType` = `public.app-category.puzzle-games`, `NSHighResolutionCapable` = `true`.

### 4. `sign-windows.ps1`
- **Usage**: `pwsh -File scripts/sign-windows.ps1 -Files <path...> [-Mode auto|signtool|trusted-signing] [-DryRun]`
- Supports both **classic `signtool.exe`** (`WINDOWS_PFX_PATH` / `WINDOWS_PFX_BASE64` + `WINDOWS_PFX_PASSWORD` or `WINDOWS_CERT_THUMBPRINT`, SHA-256 + RFC 3161 DigiCert timestamp with Sectigo fallback) and **Azure Trusted Signing** (`Invoke-TrustedSigning` via `AZURE_TRUSTED_SIGNING_*`).
- `-DryRun` validates file existence, prints SHA-256 digests, reports current `Get-AuthenticodeSignature` status and available signing tools, and exits 0 without mutating binaries.

### 5. `build-linux-appimage.sh`
- **Usage**: `./scripts/build-linux-appimage.sh [--skip-build] [--stage-only] [--output <path>]`
- Builds release binary (unless `--skip-build`), runs isolated-`HOME`/`XDG_CONFIG_HOME` `--smoke`, lints `assets/logic-wood-puzzle.desktop` when `desktop-file-validate` is installed, stages `AppDir` with all 6 hicolor PNG icons (`16, 32, 48, 128, 256, 512`) + scalable `assets/icon.svg` + `.desktop` + `LICENSE`/`README.md`, downloads & SHA-256-verifies pinned `linuxdeploy` (`1-alpha-20251107-1`), builds the AppImage, and runs isolated `--smoke` on the final AppImage.

### 6. `build-web-demo.sh`
- **Usage**: `./scripts/build-web-demo.sh`
- Compiles `web/wasm` for `wasm32-unknown-unknown --release`, stages offline bundle in `web/dist/`, and enforces payload & zero-external-CDN budgets (see `web/README.md`).

### 7. `perf-guard.sh`
- **Usage**: `./scripts/perf-guard.sh [--skip-build] [--offline] [--report-out FILE] [--update-baseline]`
- Measures all 4 Rust game engines under `--release` (`perf_suite_all_four_games_release`, median of 3 runs + 3 CPU-independent deterministic workload counters), exact `gzip -9` Web/WASM payload sizes (`web/dist/`), and isolated-`HOME` `--smoke` startup latency (median of 3 runs), compares all 12 metrics against `benchmarks/perf-baseline.json`, outputs a Markdown scorecard (plus `$GITHUB_STEP_SUMMARY`), and exits non-zero on budget breach or regression.

### 8. `web-e2e.py`
- **Usage**: `./scripts/build-web-demo.sh && python3 scripts/web-e2e.py [--browsers chromium[,webkit]] [--screenshots-dir DIR]`
- Serves `web/dist/` on an ephemeral localhost port with strict `application/wasm` MIME headers and runs headless Playwright E2E checks (Chromium on every PR; Chromium + WebKit on Nightly) across Desktop (`1280×800`) and Mobile (`390×844`) viewports: 0 console/page errors, 0 failed/external requests, corrupted/legacy `localStorage` resilience, real `_|` cavity snap & pointer drag-and-drop, Memory click-through mismatch cancellation, Sokoban pointer swipe, 100-step deterministic Web Monkey + DOM leak guard, basic A11y, and Mobile `390×844` zero horizontal overflow & non-overlap checks.

## Invariants
- **Strict Shell Safety & Cleanup Traps**: Every `.sh` script uses `set -euo pipefail`, anchors to repository root, and registers `trap cleanup EXIT` to remove temporary staging directories, isolated smoke `HOME` directories, and cleanly detach any mounted DMG volume on both success and failure.
- **Zero User-Data Mutation**: Every local `--smoke` check runs with an ephemeral `mktemp -d` `HOME` (and `XDG_CONFIG_HOME` on Linux), never touching `~/Library/Application Support/logic-wood-puzzle` or `~/.config/logic-wood-puzzle`.
- **Supply-Chain Pinning**: External packaging tools (`linuxdeploy`) use immutable release tags verified against hardcoded SHA-256 checksums.

## Verification
- Shell syntax: `bash -n scripts/*.sh`
- Plist lint (macOS): `plutil -lint scripts/Info.plist.template packaging/macos/entitlements.plist`
- Local macOS DMG dry-run: `./scripts/package-macos-dmg.sh --dry-run`
- Full signing/release runbook: [`docs/RELEASE-SIGNING.md`](../docs/RELEASE-SIGNING.md)
