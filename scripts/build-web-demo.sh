#!/usr/bin/env bash
# Reproducible build & payload-budget check for the Logic Wood Puzzle Web WASM Demo.
#
# Requirements:
#   - cargo with `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`)
#   - gzip, wc, grep
#
# Output:
#   web/dist/  (self-contained offline static bundle; serve via `python3 -m http.server -d web/dist 8080`)
#
# Usage:
#   ./scripts/build-web-demo.sh
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

WASM_MANIFEST="web/wasm/Cargo.toml"
WASM_TARGET_FILE="web/wasm/target/wasm32-unknown-unknown/release/logic_wood_wasm.wasm"
DIST_DIR="web/dist"

# Strict gzipped payload budgets (bytes)
MAX_WASM_GZIP_BYTES=$((120 * 1024))   # 120 KB
MAX_CORE_GZIP_BYTES=$((250 * 1024))   # 250 KB

echo "==> Checking zero external CDN/URL policy in web shell..."
if grep -En 'https?://' web/index.html web/style.css web/app.js web/manifest.webmanifest web/sw.js; then
    echo "Error: external http:// or https:// URL detected in web shell!" >&2
    exit 1
fi
echo "    OK: 0 external URLs in web/index.html, web/style.css, web/app.js, web/manifest.webmanifest, web/sw.js"

echo "==> Building zero-dep Rust WASM engine (wasm32-unknown-unknown --release)..."
cargo build --manifest-path "$WASM_MANIFEST" --target wasm32-unknown-unknown --release

if [ ! -f "$WASM_TARGET_FILE" ]; then
    echo "Error: expected WASM artifact not found at $WASM_TARGET_FILE" >&2
    exit 1
fi

echo "==> Staging self-contained static bundle in $DIST_DIR/..."
rm -rf "$DIST_DIR"
mkdir -p "$DIST_DIR/svg" "$DIST_DIR/audio" "$DIST_DIR/icons"

cp web/index.html "$DIST_DIR/index.html"
cp web/style.css "$DIST_DIR/style.css"
cp web/app.js "$DIST_DIR/app.js"
cp web/manifest.webmanifest "$DIST_DIR/manifest.webmanifest"
cp web/sw.js "$DIST_DIR/sw.js"
cp "$WASM_TARGET_FILE" "$DIST_DIR/logic_wood_wasm.wasm"

cp assets/icon.svg "$DIST_DIR/svg/icon.svg"
cp assets/icons/pwa/icon-192.png "$DIST_DIR/icons/icon-192.png"
cp assets/icons/pwa/icon-512.png "$DIST_DIR/icons/icon-512.png"
cp assets/svg/*.svg "$DIST_DIR/svg/"
cp assets/audio/*.wav "$DIST_DIR/audio/"

# Sanity-check required staged files
for req in \
    "$DIST_DIR/index.html" \
    "$DIST_DIR/style.css" \
    "$DIST_DIR/app.js" \
    "$DIST_DIR/manifest.webmanifest" \
    "$DIST_DIR/sw.js" \
    "$DIST_DIR/logic_wood_wasm.wasm" \
    "$DIST_DIR/svg/icon.svg" \
    "$DIST_DIR/icons/icon-192.png" \
    "$DIST_DIR/icons/icon-512.png" \
    "$DIST_DIR/svg/game_tiling.svg" \
    "$DIST_DIR/svg/game_memory.svg" \
    "$DIST_DIR/svg/game_sokoban.svg" \
    "$DIST_DIR/svg/game_sudoku.svg" \
    "$DIST_DIR/svg/totem_01_leaf.svg" \
    "$DIST_DIR/svg/totem_15_feather.svg" \
    "$DIST_DIR/audio/place.wav" \
    "$DIST_DIR/audio/win.wav"; do
    if [ ! -f "$req" ]; then
        echo "Error: missing required staged asset: $req" >&2
        exit 1
    fi
done

raw_bytes() {
    wc -c < "$1" | tr -d ' '
}

gzip_bytes() {
    gzip -9 -c "$1" | wc -c | tr -d ' '
}

WASM_RAW=$(raw_bytes "$DIST_DIR/logic_wood_wasm.wasm")
WASM_GZ=$(gzip_bytes "$DIST_DIR/logic_wood_wasm.wasm")

HTML_RAW=$(raw_bytes "$DIST_DIR/index.html")
HTML_GZ=$(gzip_bytes "$DIST_DIR/index.html")

CSS_RAW=$(raw_bytes "$DIST_DIR/style.css")
CSS_GZ=$(gzip_bytes "$DIST_DIR/style.css")

JS_RAW=$(raw_bytes "$DIST_DIR/app.js")
JS_GZ=$(gzip_bytes "$DIST_DIR/app.js")

CORE_RAW=$((WASM_RAW + HTML_RAW + CSS_RAW + JS_RAW))
CORE_GZ=$((WASM_GZ + HTML_GZ + CSS_GZ + JS_GZ))

TOTAL_RAW=0
TOTAL_GZ=0
while IFS= read -r -d '' f; do
    f_raw=$(raw_bytes "$f")
    f_gz=$(gzip_bytes "$f")
    TOTAL_RAW=$((TOTAL_RAW + f_raw))
    TOTAL_GZ=$((TOTAL_GZ + f_gz))
done < <(find "$DIST_DIR" -type f -print0)

fmt_kb() {
    awk -v b="$1" 'BEGIN { printf "%.2f KB", b / 1024 }'
}

echo ""
echo "==> Payload Budget Report ($DIST_DIR/)"
printf "    %-26s %10d B (%9s)  |  gzip -9: %10d B (%9s)\n" "logic_wood_wasm.wasm" "$WASM_RAW" "$(fmt_kb "$WASM_RAW")" "$WASM_GZ" "$(fmt_kb "$WASM_GZ")"
printf "    %-26s %10d B (%9s)  |  gzip -9: %10d B (%9s)\n" "index.html" "$HTML_RAW" "$(fmt_kb "$HTML_RAW")" "$HTML_GZ" "$(fmt_kb "$HTML_GZ")"
printf "    %-26s %10d B (%9s)  |  gzip -9: %10d B (%9s)\n" "style.css" "$CSS_RAW" "$(fmt_kb "$CSS_RAW")" "$CSS_GZ" "$(fmt_kb "$CSS_GZ")"
printf "    %-26s %10d B (%9s)  |  gzip -9: %10d B (%9s)\n" "app.js" "$JS_RAW" "$(fmt_kb "$JS_RAW")" "$JS_GZ" "$(fmt_kb "$JS_GZ")"
printf "    %-26s %10d B (%9s)  |  gzip -9: %10d B (%9s)\n" "Core Shell + WASM" "$CORE_RAW" "$(fmt_kb "$CORE_RAW")" "$CORE_GZ" "$(fmt_kb "$CORE_GZ")"
printf "    %-26s %10d B (%9s)  |  gzip -9: %10d B (%9s)\n" "Total Bundle (+SVG+WAV)" "$TOTAL_RAW" "$(fmt_kb "$TOTAL_RAW")" "$TOTAL_GZ" "$(fmt_kb "$TOTAL_GZ")"
echo ""

if [ "$WASM_GZ" -ge "$MAX_WASM_GZIP_BYTES" ]; then
    echo "Error: logic_wood_wasm.wasm gzipped ($WASM_GZ B) exceeds budget ($MAX_WASM_GZIP_BYTES B)!" >&2
    exit 1
fi
if [ "$CORE_GZ" -ge "$MAX_CORE_GZIP_BYTES" ]; then
    echo "Error: Core Shell + WASM gzipped ($CORE_GZ B) exceeds budget ($MAX_CORE_GZIP_BYTES B)!" >&2
    exit 1
fi

echo "==> PASS: All payload budgets met!"
echo "    - WASM gzipped:        $(fmt_kb "$WASM_GZ") < 120.00 KB"
echo "    - Core Shell + WASM:   $(fmt_kb "$CORE_GZ") < 250.00 KB"
echo ""
echo "Serve locally:"
echo "    python3 -m http.server -d web/dist 8080"
echo "    open http://127.0.0.1:8080"
