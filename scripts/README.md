# Build Scripts (`scripts`)

## Overview
Contains macOS desktop application bundling assets for `logic-wood-puzzle`: a standalone Bash packager that compiles the Cargo release binary (MSRV Rust `1.87+` per `Cargo.toml`), optionally regenerates `assets/logo.icns` from the square `assets/icon.svg`, and assembles an unsigned `.app` bundle with `CFBundleShortVersionString` dynamically injected from `Cargo.toml` into `Info.plist.template`.

## Interface
- **macOS App Bundler** `[build-macos-app.sh:#!/usr/bin/env bash]`, `[build-macos-app.sh:VERSION]`, `[build-macos-app.sh:APP_DIR]`, `[build-macos-app.sh:BINARY]`: Standalone CLI script (`./scripts/build-macos-app.sh`) taking no positional arguments, flags, or environment variables; reads `[package].version` from `Cargo.toml`, builds `target/release/logic-wood-puzzle` via `cargo build --release`, consumes `assets/icon.svg`, `assets/logo.icns`, and `scripts/Info.plist.template`, and outputs `target/release/bundle/osx/Logic Wood Puzzle.app` containing `Contents/MacOS/logic-wood-puzzle`, `Contents/Resources/logo.icns`, and `Contents/Info.plist`.
- **External Toolchain Dependencies** `[build-macos-app.sh:rsvg-convert]`, `[build-macos-app.sh:iconutil]`: Always requires `cargo` (`rust-version = "1.87"`) and POSIX `awk`; when regenerating `assets/logo.icns`, requires `rsvg-convert` (`--keep-aspect-ratio`, `-w`, `-h`, `-o`) and macOS `iconutil` (`-c icns`, `-o`).
- **Bundle Metadata Template** `[Info.plist.template:CFBundleName]`, `[Info.plist.template:CFBundleIdentifier]`, `[Info.plist.template:CFBundleExecutable]`, `[Info.plist.template:CFBundleIconFile]`, `[Info.plist.template:CFBundleShortVersionString]`, `[Info.plist.template:LSMinimumSystemVersion]`: XML Property List (v1.0) template whose `CFBundleShortVersionString` is replaced at bundle time with `[package].version` from `Cargo.toml`, declaring:
  - `CFBundleName` / `CFBundleDisplayName` = `Logic Wood Puzzle`
  - `CFBundleIdentifier` = `com.pengxianghao21.logic-wood-puzzle`
  - `CFBundleVersion` = `1`, `CFBundleShortVersionString` = `0.2.0` (template default; dynamically injected from `Cargo.toml` on build)
  - `CFBundleExecutable` = `logic-wood-puzzle`, `CFBundleIconFile` = `logo` (stem without `.icns`)
  - `CFBundlePackageType` = `APPL`, `CFBundleSignature` = `????`, `CFBundleInfoDictionaryVersion` = `6.0`
  - `LSMinimumSystemVersion` = `10.15`, `LSApplicationCategoryType` = `public.app-category.puzzle-games`, `NSHighResolutionCapable` = `true`, `NSHumanReadableCopyright` = `Copyright (c) 2026 pengxianghao21. MIT License.`

## Invariants
- **Strict Shell Execution & Cleanup Trap** `[build-macos-app.sh:set -euo pipefail]`, `[build-macos-app.sh:cleanup]`: Aborts immediately on non-zero exit (`-e`), unset variable (`-u`), or pipeline error (`-o pipefail`), and registers `trap cleanup EXIT` to remove any temporary `mktemp -d` iconset directory on both success and failure.
- **Repository Root Anchoring** `[build-macos-app.sh:cd]`: Changes directory to `$(dirname "$0")/..`, requiring the script to live one directory below the repository root containing `Cargo.toml`, `assets/`, and `scripts/Info.plist.template`.
- **Binary, Package & Icon Name Alignment** `[build-macos-app.sh:BINARY]`, `[build-macos-app.sh:assets/logo.icns]`, `[Info.plist.template:CFBundleExecutable]`, `[Info.plist.template:CFBundleIconFile]`: `Cargo.toml`'s `[package].name` (`logic-wood-puzzle`), copied executable name (`logic-wood-puzzle`), and icon filename (`logo.icns`) must match `CFBundleExecutable` and the `CFBundleIconFile` stem (`logo`).
- **Icon Regeneration Gate** `[build-macos-app.sh:assets/logo.icns]`, `[build-macos-app.sh:rsvg-convert]`, `[build-macos-app.sh:TMP_ICONSET]`: Regenerates `assets/logo.icns` whenever missing or older than `assets/icon.svg`, rendering only the 10 standard `.iconset` entries (`16`, `32`, `128`, `256`, `512` and their `@2x` retina sizes) with `--keep-aspect-ratio`; exits with status `1` if `rsvg-convert` is absent from `PATH` (note: `rm -rf "$APP_DIR"` and binary copy execute before the `rsvg-convert` check, leaving a partial `.app` bundle on failure).
- **Dynamic Version Injection & Unsigned Output** `[build-macos-app.sh:VERSION]`, `[build-macos-app.sh:scripts/Info.plist.template]`, `[build-macos-app.sh:APP_DIR]`: Extracts `[package].version` from `Cargo.toml` (exiting `1` if empty), substitutes `CFBundleShortVersionString` via `awk` into `Contents/Info.plist`, and performs no `codesign` step.

## Side Effects
- **Cargo Build & Artifact Mutation** `[build-macos-app.sh:cargo build --release]`: Compiles the release binary and writes artifacts under `target/release/`.
- **Bundle Recreation** `[build-macos-app.sh:rm -rf]`, `[build-macos-app.sh:mkdir -p]`, `[build-macos-app.sh:cp]`, `[build-macos-app.sh:chmod +x]`: Recursively removes any prior `target/release/bundle/osx/Logic Wood Puzzle.app`, recreates its directory structure, copies the binary and icon, writes the version-substituted `Contents/Info.plist`, and marks the binary executable.
- **Working-Tree Icon Write & Temp Directory** `[build-macos-app.sh:mktemp -d]`, `[build-macos-app.sh:rsvg-convert]`, `[build-macos-app.sh:iconutil]`: When icon regeneration runs, creates a temporary `.iconset` directory (guaranteed to be removed by the `EXIT` trap) and writes/overwrites `assets/logo.icns` in the repository working tree.
- **Console Output** `[build-macos-app.sh:echo]`: Writes build progress and unsigned launch instructions (`xattr -cr "$APP_DIR"`) to stdout, and explicit stderr errors when `Cargo.toml` version extraction or `rsvg-convert` lookup fails (`cargo`/`iconutil` failures rely on `set -e`).

## Verification
- Shell syntax: `bash -n scripts/build-macos-app.sh`
- Plist lint (macOS): `plutil -lint scripts/Info.plist.template`
