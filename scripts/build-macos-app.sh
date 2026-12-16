#!/usr/bin/env bash
# Build an unsigned macOS .app bundle for Logic Wood Puzzle.
#
# Requirements: cargo, rsvg-convert (brew: librsvg), iconutil (macOS built-in).
# Output: target/release/bundle/osx/Logic Wood Puzzle.app
#
# Usage: ./scripts/build-macos-app.sh
set -euo pipefail

cd "$(dirname "$0")/.."

TMP_DIR=""
cleanup() {
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR"
    fi
}
trap cleanup EXIT

VERSION="$(awk -F '"' '/^\[package\]/{p=1; next} /^\[/{p=0} p && /^version *=/{print $2; exit}' Cargo.toml)"
if [ -z "$VERSION" ]; then
    echo "Error: failed to read package version from Cargo.toml" >&2
    exit 1
fi

echo "==> Building release binary..."
cargo build --release

APP_DIR="target/release/bundle/osx/Logic Wood Puzzle.app"
BINARY="target/release/logic-wood-puzzle"

echo "==> Assembling .app bundle..."
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

cp "$BINARY" "$APP_DIR/Contents/MacOS/logic-wood-puzzle"
chmod +x "$APP_DIR/Contents/MacOS/logic-wood-puzzle"

# Regenerate .icns from icon.svg if missing or stale.
if [ ! -f assets/logo.icns ] || [ assets/icon.svg -nt assets/logo.icns ]; then
    echo "==> Generating .icns from icon.svg..."
    if ! command -v rsvg-convert >/dev/null 2>&1; then
        echo "Error: rsvg-convert not found. Install with: brew install librsvg" >&2
        exit 1
    fi
    TMP_DIR=$(mktemp -d)
    TMP_ICONSET="$TMP_DIR/logo.iconset"
    mkdir -p "$TMP_ICONSET"
    for size in 16 32 128 256 512; do
        size2x=$((size * 2))
        rsvg-convert --keep-aspect-ratio -w "$size"   -h "$size"   assets/icon.svg -o "$TMP_ICONSET/icon_${size}x${size}.png"
        rsvg-convert --keep-aspect-ratio -w "$size2x" -h "$size2x" assets/icon.svg -o "$TMP_ICONSET/icon_${size}x${size}@2x.png"
    done
    iconutil -c icns "$TMP_ICONSET" -o assets/logo.icns
    rm -rf "$TMP_DIR"
    TMP_DIR=""
fi
cp assets/logo.icns "$APP_DIR/Contents/Resources/logo.icns"

echo "==> Writing Info.plist (version $VERSION)..."
awk -v ver="$VERSION" '
    /<key>CFBundleShortVersionString<\/key>/ { print; next_ver = 1; next }
    next_ver { sub(/<string>[^<]*<\/string>/, "<string>" ver "</string>"); next_ver = 0 }
    { print }
' scripts/Info.plist.template > "$APP_DIR/Contents/Info.plist"

echo "==> Done."
echo "    $APP_DIR"
echo ""
echo "Note: This .app is unsigned. To open it the first time:"
echo "    right-click the .app -> Open -> Open anyway"
echo "    (or: xattr -cr \"$APP_DIR\")"
