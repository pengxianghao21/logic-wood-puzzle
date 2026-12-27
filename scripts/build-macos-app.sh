#!/usr/bin/env bash
# Build a macOS .app bundle for Logic Wood Puzzle.
#
# Requirements: cargo, plutil (macOS built-in), lipo (for --universal),
#               rsvg-convert (brew: librsvg) & iconutil (only if logo.icns is stale).
# Output: target/release/bundle/osx/Logic Wood Puzzle.app
#
# Usage:
#   ./scripts/build-macos-app.sh [--universal] [--skip-build]
set -euo pipefail

cd "$(dirname "$0")/.."

UNIVERSAL=false
SKIP_BUILD=false

usage() {
    cat <<'EOF'
Usage: ./scripts/build-macos-app.sh [OPTIONS]

Options:
  --universal    Build a universal binary (aarch64-apple-darwin + x86_64-apple-darwin)
                 and combine via lipo -create. Defaults to host architecture.
  --skip-build   Reuse an already-built release binary instead of invoking cargo build.
  -h, --help     Show this help message.
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --universal)
            UNIVERSAL=true
            shift
            ;;
        --skip-build)
            SKIP_BUILD=true
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "Error: unknown option '$1'" >&2
            usage >&2
            exit 1
            ;;
    esac
done

TMP_DIR=""
SMOKE_HOME=""
cleanup() {
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR"
    fi
    if [ -n "$SMOKE_HOME" ] && [ -d "$SMOKE_HOME" ]; then
        rm -rf "$SMOKE_HOME"
    fi
}
trap cleanup EXIT

VERSION="$(awk -F '"' '/^\[package\]/{p=1; next} /^\[/{p=0} p && /^version *=/{print $2; exit}' Cargo.toml)"
if [ -z "$VERSION" ]; then
    echo "Error: failed to read package version from Cargo.toml" >&2
    exit 1
fi

# Check icon regeneration prerequisites BEFORE mutating the output bundle.
NEED_ICNS=false
if [ ! -f assets/logo.icns ] || [ assets/icon.svg -nt assets/logo.icns ]; then
    NEED_ICNS=true
    if ! command -v rsvg-convert >/dev/null 2>&1; then
        echo "Error: rsvg-convert not found (needed to refresh assets/logo.icns). Install with: brew install librsvg" >&2
        exit 1
    fi
    if ! command -v iconutil >/dev/null 2>&1; then
        echo "Error: iconutil not found (macOS built-in tool required to build .icns)." >&2
        exit 1
    fi
fi

APP_DIR="target/release/bundle/osx/Logic Wood Puzzle.app"
ARM64_BIN="target/aarch64-apple-darwin/release/logic-wood-puzzle"
X86_64_BIN="target/x86_64-apple-darwin/release/logic-wood-puzzle"
HOST_BIN="target/release/logic-wood-puzzle"

if [ "$UNIVERSAL" = true ]; then
    if ! command -v lipo >/dev/null 2>&1; then
        echo "Error: lipo not found (required for --universal builds)." >&2
        exit 1
    fi
    if [ "$SKIP_BUILD" = false ]; then
        if command -v rustup >/dev/null 2>&1; then
            INSTALLED_TARGETS="$(rustup target list --installed)"
            for target in aarch64-apple-darwin x86_64-apple-darwin; do
                if ! printf '%s\n' "$INSTALLED_TARGETS" | grep -qx "$target"; then
                    echo "Error: rustup target '$target' is not installed." >&2
                    echo "Install with: rustup target add aarch64-apple-darwin x86_64-apple-darwin" >&2
                    exit 1
                fi
            done
        fi
        echo "==> Building universal release binaries (aarch64 + x86_64)..."
        cargo build --release --target aarch64-apple-darwin
        cargo build --release --target x86_64-apple-darwin
    else
        echo "==> Skipping cargo build (--skip-build); reusing universal binaries..."
    fi
    for bin in "$ARM64_BIN" "$X86_64_BIN"; do
        if [ ! -f "$bin" ]; then
            echo "Error: expected binary not found: $bin" >&2
            exit 1
        fi
    done
else
    if [ "$SKIP_BUILD" = false ]; then
        echo "==> Building host release binary ($(uname -m))..."
        cargo build --release
    else
        echo "==> Skipping cargo build (--skip-build); reusing $HOST_BIN..."
    fi
    if [ ! -f "$HOST_BIN" ]; then
        echo "Error: expected binary not found: $HOST_BIN" >&2
        exit 1
    fi
fi

if [ "$NEED_ICNS" = true ]; then
    echo "==> Generating assets/logo.icns from assets/icon.svg..."
    TMP_DIR="$(mktemp -d)"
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

echo "==> Assembling .app bundle ($VERSION)..."
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

if [ "$UNIVERSAL" = true ]; then
    lipo -create "$ARM64_BIN" "$X86_64_BIN" -output "$APP_DIR/Contents/MacOS/logic-wood-puzzle"
else
    cp "$HOST_BIN" "$APP_DIR/Contents/MacOS/logic-wood-puzzle"
fi
chmod +x "$APP_DIR/Contents/MacOS/logic-wood-puzzle"
cp assets/logo.icns "$APP_DIR/Contents/Resources/logo.icns"

echo "==> Writing Info.plist (CFBundleShortVersionString=$VERSION, CFBundleVersion=$VERSION)..."
awk -v ver="$VERSION" '
    /<key>CFBundleShortVersionString<\/key>/ { print; next_ver = 1; next }
    /<key>CFBundleVersion<\/key>/ { print; next_ver = 1; next }
    next_ver { sub(/<string>[^<]*<\/string>/, "<string>" ver "</string>"); next_ver = 0 }
    { print }
' scripts/Info.plist.template > "$APP_DIR/Contents/Info.plist"

echo "==> Verifying .app bundle integrity..."
APP_BIN="$APP_DIR/Contents/MacOS/logic-wood-puzzle"
APP_ICON="$APP_DIR/Contents/Resources/logo.icns"
APP_PLIST="$APP_DIR/Contents/Info.plist"

if [ ! -x "$APP_BIN" ]; then
    echo "Error: executable missing or not executable: $APP_BIN" >&2
    exit 1
fi
if [ ! -s "$APP_ICON" ]; then
    echo "Error: icon missing or empty: $APP_ICON" >&2
    exit 1
fi
if [ ! -s "$APP_PLIST" ]; then
    echo "Error: Info.plist missing or empty: $APP_PLIST" >&2
    exit 1
fi
plutil -lint "$APP_PLIST"

SHORT_VER="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP_PLIST")"
BUNDLE_VER="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$APP_PLIST")"
if [ "$SHORT_VER" != "$VERSION" ] || [ "$BUNDLE_VER" != "$VERSION" ]; then
    echo "Error: Info.plist version mismatch (short=$SHORT_VER, bundle=$BUNDLE_VER, expected=$VERSION)" >&2
    exit 1
fi

echo "==> Running isolated --smoke check..."
SMOKE_HOME="$(mktemp -d)"
HOME="$SMOKE_HOME" "$APP_BIN" --smoke
rm -rf "$SMOKE_HOME"
SMOKE_HOME=""

echo "==> Done."
echo "    Bundle:  $APP_DIR"
echo "    Version: $VERSION"
if [ "$UNIVERSAL" = true ]; then
    echo "    Arch:    $(lipo -archs "$APP_BIN")"
fi
