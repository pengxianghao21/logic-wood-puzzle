#!/usr/bin/env bash
# Build an unsigned macOS .app bundle for Logic Wood Puzzle.
#
# Requirements: cargo, rsvg-convert (brew: librsvg), iconutil (macOS built-in).
# Output: target/release/bundle/osx/Logic Wood Puzzle.app
#
# Usage: ./scripts/build-macos-app.sh
set -euo pipefail

cd "$(dirname "$0")/.."

echo "==> Building release binary..."
cargo build --release

APP_DIR="target/release/bundle/osx/Logic Wood Puzzle.app"
BINARY="target/release/logic-wood-puzzle"

echo "==> Assembling .app bundle..."
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

cp "$BINARY" "$APP_DIR/Contents/MacOS/logic-wood-puzzle"
chmod +x "$APP_DIR/Contents/MacOS/logic-wood-puzzle"

# Regenerate .icns from logo.svg if missing or stale.
if [ ! -f assets/logo.icns ] || [ assets/logo.svg -nt assets/logo.icns ]; then
    echo "==> Generating .icns from logo.svg..."
    if ! command -v rsvg-convert >/dev/null 2>&1; then
        echo "Error: rsvg-convert not found. Install with: brew install librsvg" >&2
        exit 1
    fi
    TMP_ICONSET=$(mktemp -d)/logo.iconset
    mkdir -p "$TMP_ICONSET"
    for size in 16 32 64 128 256 512 1024; do
        rsvg-convert -w "$size" -h "$size" assets/logo.svg -o "$TMP_ICONSET/icon_${size}x${size}.png"
    done
    cp "$TMP_ICONSET/icon_32x32.png"   "$TMP_ICONSET/icon_16x16@2x.png"
    cp "$TMP_ICONSET/icon_64x64.png"   "$TMP_ICONSET/icon_32x32@2x.png"
    cp "$TMP_ICONSET/icon_256x256.png" "$TMP_ICONSET/icon_128x128@2x.png"
    cp "$TMP_ICONSET/icon_512x512.png" "$TMP_ICONSET/icon_256x256@2x.png"
    cp "$TMP_ICONSET/icon_1024x1024.png" "$TMP_ICONSET/icon_512x512@2x.png"
    iconutil -c icns "$TMP_ICONSET" -o assets/logo.icns
    rm -rf "$(dirname "$TMP_ICONSET")"
fi
cp assets/logo.icns "$APP_DIR/Contents/Resources/logo.icns"

echo "==> Writing Info.plist..."
cp scripts/Info.plist.template "$APP_DIR/Contents/Info.plist"

echo "==> Done."
echo "    $APP_DIR"
echo ""
echo "Note: This .app is unsigned. To open it the first time:"
echo "    right-click the .app -> Open -> Open anyway"
echo "    (or: xattr -cr \"$APP_DIR\")"
