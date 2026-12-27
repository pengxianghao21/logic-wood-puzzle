#!/usr/bin/env bash
# Build and verify a Linux AppImage for Logic Wood Puzzle.
#
# Stages a FreeDesktop-compliant AppDir with:
#   - target/release/logic-wood-puzzle -> usr/bin/logic-wood-puzzle
#   - all 6 hicolor PNG icons (16, 32, 48, 128, 256, 512)
#   - scalable SVG icon (assets/icon.svg)
#   - assets/logic-wood-puzzle.desktop (validated via desktop-file-validate when available)
#   - LICENSE and README.md
#
# Downloads pinned linuxdeploy release (verified against SHA-256) and runs
# an isolated --smoke check on both the staged binary and final AppImage.
#
# Usage:
#   ./scripts/build-linux-appimage.sh [--skip-build] [--stage-only] [--output <path>]
set -euo pipefail

cd "$(dirname "$0")/.."
REPO_ROOT="$(pwd)"

SKIP_BUILD=false
STAGE_ONLY=false
OUTPUT_PATH=""

# Pinned linuxdeploy release (never use mutable `continuous` tag).
LINUXDEPLOY_VERSION="1-alpha-20251107-1"
LINUXDEPLOY_URL="https://github.com/linuxdeploy/linuxdeploy/releases/download/${LINUXDEPLOY_VERSION}/linuxdeploy-x86_64.AppImage"
LINUXDEPLOY_SHA256="c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d"

usage() {
    cat <<'EOF'
Usage: ./scripts/build-linux-appimage.sh [OPTIONS]

Options:
  --skip-build       Reuse target/release/logic-wood-puzzle without running cargo build.
  --stage-only       Build/stage AppDir and verify icons + .desktop without running linuxdeploy.
  --output <path>    Destination path for the built AppImage.
                     Default: target/release/bundle/appimage/Logic-Wood-Puzzle-<version>-x86_64.AppImage
  -h, --help         Show this help message.
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --skip-build)
            SKIP_BUILD=true
            shift
            ;;
        --stage-only)
            STAGE_ONLY=true
            shift
            ;;
        --output)
            if [ "$#" -lt 2 ]; then
                echo "Error: --output requires a file path argument" >&2
                exit 1
            fi
            OUTPUT_PATH="$2"
            shift 2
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

WORK_DIR=""
SMOKE_HOME=""
cleanup() {
    if [ -n "$WORK_DIR" ] && [ -d "$WORK_DIR" ]; then
        rm -rf "$WORK_DIR"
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

if [ -z "$OUTPUT_PATH" ]; then
    OUTPUT_PATH="target/release/bundle/appimage/Logic-Wood-Puzzle-${VERSION}-x86_64.AppImage"
fi
case "$OUTPUT_PATH" in
    /*) ;;
    *) OUTPUT_PATH="${REPO_ROOT}/${OUTPUT_PATH}" ;;
esac

if [ "$SKIP_BUILD" = false ]; then
    echo "==> Building release binary..."
    cargo build --release
fi

BINARY="target/release/logic-wood-puzzle"
if [ ! -x "$BINARY" ]; then
    echo "Error: release binary missing or not executable: $BINARY" >&2
    exit 1
fi

echo "==> Running isolated --smoke check on release binary..."
SMOKE_HOME="$(mktemp -d)"
HOME="$SMOKE_HOME" XDG_CONFIG_HOME="$SMOKE_HOME/.config" "$BINARY" --smoke
rm -rf "$SMOKE_HOME"
SMOKE_HOME=""

if command -v desktop-file-validate >/dev/null 2>&1; then
    echo "==> Validating assets/logic-wood-puzzle.desktop..."
    desktop-file-validate assets/logic-wood-puzzle.desktop
else
    echo "==> Note: desktop-file-validate not installed; skipping .desktop lint."
fi

WORK_DIR="$(mktemp -d)"
APPDIR="$WORK_DIR/AppDir"

echo "==> Staging AppDir (binary + 6 hicolor PNGs + scalable SVG + .desktop + docs)..."
mkdir -p \
    "$APPDIR/usr/bin" \
    "$APPDIR/usr/share/applications" \
    "$APPDIR/usr/share/doc/logic-wood-puzzle" \
    "$APPDIR/usr/share/icons/hicolor/scalable/apps"

cp "$BINARY" "$APPDIR/usr/bin/logic-wood-puzzle"
chmod 755 "$APPDIR/usr/bin/logic-wood-puzzle"

for size in 16x16 32x32 48x48 128x128 256x256 512x512; do
    src_icon="assets/icons/hicolor/${size}.png"
    if [ ! -s "$src_icon" ]; then
        echo "Error: required hicolor icon missing: $src_icon" >&2
        exit 1
    fi
    mkdir -p "$APPDIR/usr/share/icons/hicolor/${size}/apps"
    cp "$src_icon" "$APPDIR/usr/share/icons/hicolor/${size}/apps/logic-wood-puzzle.png"
done

cp assets/icon.svg "$APPDIR/usr/share/icons/hicolor/scalable/apps/logic-wood-puzzle.svg"
cp assets/logic-wood-puzzle.desktop "$APPDIR/usr/share/applications/logic-wood-puzzle.desktop"
cp LICENSE "$APPDIR/usr/share/doc/logic-wood-puzzle/LICENSE"
cp README.md "$APPDIR/usr/share/doc/logic-wood-puzzle/README.md"

if [ "$STAGE_ONLY" = true ]; then
    echo "==> Stage-only verification passed ($APPDIR)."
    exit 0
fi

CACHE_DIR="${LINUXDEPLOY_CACHE_DIR:-target/release/bundle/cache}"
case "$CACHE_DIR" in
    /*) ;;
    *) CACHE_DIR="$REPO_ROOT/$CACHE_DIR" ;;
esac
mkdir -p "$CACHE_DIR"
LINUXDEPLOY_BIN="$CACHE_DIR/linuxdeploy-${LINUXDEPLOY_VERSION}-x86_64.AppImage"

if [ ! -f "$LINUXDEPLOY_BIN" ]; then
    echo "==> Downloading pinned linuxdeploy (${LINUXDEPLOY_VERSION})..."
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$LINUXDEPLOY_URL" -o "$LINUXDEPLOY_BIN"
    elif command -v wget >/dev/null 2>&1; then
        wget -q "$LINUXDEPLOY_URL" -O "$LINUXDEPLOY_BIN"
    else
        echo "Error: neither curl nor wget is available to fetch linuxdeploy" >&2
        exit 1
    fi
fi

echo "==> Verifying linuxdeploy SHA-256..."
echo "${LINUXDEPLOY_SHA256}  ${LINUXDEPLOY_BIN}" | sha256sum -c -
chmod +x "$LINUXDEPLOY_BIN"

echo "==> Building AppImage..."
OUT_DIR="$(dirname "$OUTPUT_PATH")"
mkdir -p "$OUT_DIR"

# Run linuxdeploy inside WORK_DIR so generated .AppImage lands in a clean temp directory.
# AppDir already contains usr/bin/logic-wood-puzzle, all 6 hicolor PNG icons, and the
# scalable SVG matching Exec=logic-wood-puzzle & Icon=logic-wood-puzzle in the .desktop file.
(
    cd "$WORK_DIR"
    export APPIMAGE_EXTRACT_AND_RUN=1
    export VERSION="$VERSION"
    "$LINUXDEPLOY_BIN" \
        --appdir "$APPDIR" \
        --desktop-file "$REPO_ROOT/assets/logic-wood-puzzle.desktop" \
        --output appimage
)

shopt -s nullglob
appimages=("$WORK_DIR"/Logic_Wood_Puzzle-*.AppImage)
if [ "${#appimages[@]}" -ne 1 ]; then
    echo "Error: expected exactly 1 AppImage, found ${#appimages[@]}: ${appimages[*]}" >&2
    ls -la "$WORK_DIR" >&2
    exit 1
fi

mv "${appimages[0]}" "$OUTPUT_PATH"
chmod +x "$OUTPUT_PATH"

echo "==> Running isolated --smoke check on final AppImage..."
SMOKE_HOME="$(mktemp -d)"
APPIMAGE_EXTRACT_AND_RUN=1 HOME="$SMOKE_HOME" XDG_CONFIG_HOME="$SMOKE_HOME/.config" "$OUTPUT_PATH" --smoke
rm -rf "$SMOKE_HOME"
SMOKE_HOME=""

echo "==> Done."
echo "    AppImage: $OUTPUT_PATH"
echo "    SHA-256:  $(sha256sum "$OUTPUT_PATH" | awk '{print $1}')"
