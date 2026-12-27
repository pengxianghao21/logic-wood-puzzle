#!/usr/bin/env bash
# Package, sign, optionally notarize, and verify a macOS DMG for Logic Wood Puzzle.
#
# Modes:
#   1. Dry-run / local mode (--dry-run OR APPLE_SIGNING_IDENTITY unset):
#      - Ad-hoc signs the .app (codesign --force --deep --sign -)
#      - Verifies signature (codesign --verify --deep --strict --verbose=2)
#      - Builds compressed UDZO DMG with Logic Wood Puzzle.app + /Applications symlink
#      - Mounts DMG read-only, runs isolated-HOME --smoke test on the mounted .app, detaches cleanly
#      - Prints Gatekeeper spctl --assess & notarization release checklist
#   2. Full release signing & notarization mode (APPLE_SIGNING_IDENTITY set, no --dry-run):
#      - Hardened Runtime codesign with packaging/macos/entitlements.plist + secure timestamp
#      - Builds compressed UDZO DMG and signs the DMG itself
#      - Submits DMG via xcrun notarytool submit --wait (--keychain-profile or Apple ID/Team ID/App Password)
#      - Staples & validates notarization ticket on BOTH .app and .dmg
#      - Assesses via spctl --assess --type execute --verbose=4 and verifies mounted DMG --smoke
#
# Usage:
#   ./scripts/package-macos-dmg.sh [--dry-run] [--universal] [--skip-build]
set -euo pipefail

cd "$(dirname "$0")/.."

DRY_RUN=false
UNIVERSAL=false
SKIP_BUILD=false

usage() {
    cat <<'EOF'
Usage: ./scripts/package-macos-dmg.sh [OPTIONS]

Options:
  --dry-run      Force ad-hoc signing and skip Apple Developer ID / notarytool submission.
                 (Also enabled automatically when APPLE_SIGNING_IDENTITY is unset.)
  --universal    Forward --universal to scripts/build-macos-app.sh (arm64 + x86_64).
  --skip-build   Forward --skip-build to scripts/build-macos-app.sh.
  -h, --help     Show this help message.

Environment variables for full release signing & notarization:
  APPLE_SIGNING_IDENTITY       Developer ID Application certificate name
  APPLE_NOTARY_PROFILE         Keychain profile created with `xcrun notarytool store-credentials`
    -- OR --
  APPLE_ID                     Apple ID email for notarization
  APPLE_TEAM_ID                10-character Apple Developer Team ID
  APPLE_APP_SPECIFIC_PASSWORD  App-specific password for notarytool
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --dry-run)
            DRY_RUN=true
            shift
            ;;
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

STAGE_DIR=""
MOUNT_DIR=""
MOUNTED=false
SMOKE_HOME=""

cleanup() {
    if [ "$MOUNTED" = true ] && [ -n "$MOUNT_DIR" ]; then
        hdiutil detach "$MOUNT_DIR" -quiet 2>/dev/null || hdiutil detach "$MOUNT_DIR" -force -quiet 2>/dev/null || true
        MOUNTED=false
    fi
    if [ -n "$MOUNT_DIR" ] && [ -d "$MOUNT_DIR" ]; then
        rmdir "$MOUNT_DIR" 2>/dev/null || rm -rf "$MOUNT_DIR"
    fi
    if [ -n "$STAGE_DIR" ] && [ -d "$STAGE_DIR" ]; then
        rm -rf "$STAGE_DIR"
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

if [ "$UNIVERSAL" = true ]; then
    ARCH="universal"
else
    ARCH="$(uname -m)"
fi

BUILD_ARGS=()
if [ "$UNIVERSAL" = true ]; then
    BUILD_ARGS+=(--universal)
fi
if [ "$SKIP_BUILD" = true ]; then
    BUILD_ARGS+=(--skip-build)
fi

echo "==> Step 1: Building macOS .app bundle (v$VERSION, $ARCH)..."
if [ "${#BUILD_ARGS[@]}" -gt 0 ]; then
    ./scripts/build-macos-app.sh "${BUILD_ARGS[@]}"
else
    ./scripts/build-macos-app.sh
fi

APP_DIR="target/release/bundle/osx/Logic Wood Puzzle.app"
ENTITLEMENTS="packaging/macos/entitlements.plist"
DMG_DIR="target/release/bundle/dmg"
DMG_PATH="$DMG_DIR/Logic-Wood-Puzzle-${VERSION}-${ARCH}.dmg"

if [ "$DRY_RUN" = false ] && [ -z "${APPLE_SIGNING_IDENTITY:-}" ]; then
    echo "==> APPLE_SIGNING_IDENTITY is unset; automatically entering --dry-run (ad-hoc) mode."
    DRY_RUN=true
fi

if [ "$DRY_RUN" = true ]; then
    echo "==> Step 2 [DRY-RUN]: Ad-hoc signing .app bundle..."
    codesign --force --deep --sign - "$APP_DIR"
else
    if [ ! -f "$ENTITLEMENTS" ]; then
        echo "Error: entitlements file not found: $ENTITLEMENTS" >&2
        exit 1
    fi
    plutil -lint "$ENTITLEMENTS"
    echo "==> Step 2 [RELEASE]: Hardened Runtime signing .app with Developer ID..."
    codesign --force --deep --options runtime --timestamp \
        --entitlements "$ENTITLEMENTS" \
        --sign "$APPLE_SIGNING_IDENTITY" \
        "$APP_DIR"
fi

echo "==> Step 3: Verifying .app code signature..."
codesign --verify --deep --strict --verbose=2 "$APP_DIR"

echo "==> Step 4: Staging DMG directory (Logic Wood Puzzle.app + /Applications symlink)..."
STAGE_DIR="$(mktemp -d)"
ditto "$APP_DIR" "$STAGE_DIR/Logic Wood Puzzle.app"
ln -s /Applications "$STAGE_DIR/Applications"

mkdir -p "$DMG_DIR"
rm -f "$DMG_PATH"

echo "==> Step 5: Creating compressed UDZO DMG ($DMG_PATH)..."
hdiutil create \
    -volname "Logic Wood Puzzle" \
    -srcfolder "$STAGE_DIR" \
    -ov \
    -format UDZO \
    "$DMG_PATH"

rm -rf "$STAGE_DIR"
STAGE_DIR=""

if [ "$DRY_RUN" = false ]; then
    echo "==> Step 6 [RELEASE]: Signing DMG container..."
    codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$DMG_PATH"
    codesign --verify --verbose=2 "$DMG_PATH"

    echo "==> Step 7 [RELEASE]: Submitting DMG for Apple notarization..."
    if [ -n "${APPLE_NOTARY_PROFILE:-}" ]; then
        xcrun notarytool submit "$DMG_PATH" \
            --keychain-profile "$APPLE_NOTARY_PROFILE" \
            --wait
    elif [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ] && [ -n "${APPLE_APP_SPECIFIC_PASSWORD:-}" ]; then
        xcrun notarytool submit "$DMG_PATH" \
            --apple-id "$APPLE_ID" \
            --team-id "$APPLE_TEAM_ID" \
            --password "$APPLE_APP_SPECIFIC_PASSWORD" \
            --wait
    else
        echo "Error: APPLE_SIGNING_IDENTITY is set, but notarization credentials are missing." >&2
        echo "Provide APPLE_NOTARY_PROFILE or (APPLE_ID + APPLE_TEAM_ID + APPLE_APP_SPECIFIC_PASSWORD)." >&2
        exit 1
    fi

    echo "==> Step 8 [RELEASE]: Stapling and validating notarization tickets (.app & .dmg)..."
    xcrun stapler staple "$APP_DIR"
    xcrun stapler staple "$DMG_PATH"
    xcrun stapler validate "$APP_DIR"
    xcrun stapler validate "$DMG_PATH"

    echo "==> Step 9 [RELEASE]: Gatekeeper assessment (spctl)..."
    spctl --assess --type execute --verbose=4 "$APP_DIR"
fi

echo "==> Verifying mounted DMG (.app signature + isolated --smoke)..."
MOUNT_DIR="$(mktemp -d)"
hdiutil attach -nobrowse -readonly -mountpoint "$MOUNT_DIR" "$DMG_PATH"
MOUNTED=true

if [ ! -L "$MOUNT_DIR/Applications" ]; then
    echo "Error: /Applications symlink missing inside mounted DMG" >&2
    exit 1
fi
MOUNTED_APP="$MOUNT_DIR/Logic Wood Puzzle.app"
if [ ! -d "$MOUNTED_APP" ]; then
    echo "Error: Logic Wood Puzzle.app missing inside mounted DMG" >&2
    exit 1
fi

codesign --verify --deep --strict --verbose=2 "$MOUNTED_APP"
if [ "$DRY_RUN" = false ]; then
    spctl --assess --type execute --verbose=4 "$MOUNTED_APP"
fi

SMOKE_HOME="$(mktemp -d)"
HOME="$SMOKE_HOME" "$MOUNTED_APP/Contents/MacOS/logic-wood-puzzle" --smoke
rm -rf "$SMOKE_HOME"
SMOKE_HOME=""

echo "==> Detaching mounted DMG cleanly..."
hdiutil detach "$MOUNT_DIR"
MOUNTED=false
rmdir "$MOUNT_DIR"
MOUNT_DIR=""

DMG_BYTES="$(stat -f%z "$DMG_PATH")"
DMG_SHA256="$(shasum -a 256 "$DMG_PATH" | awk '{print $1}')"

echo ""
echo "==> DMG packaging succeeded!"
echo "    Path:    $DMG_PATH"
echo "    Size:    $DMG_BYTES bytes"
echo "    SHA-256: $DMG_SHA256"

if [ "$DRY_RUN" = true ]; then
    cat <<EOF

------------------------------------------------------------------------
Gatekeeper & Notarization Release Checklist (skipped in --dry-run mode):
  1. Export Developer ID Application identity:
       export APPLE_SIGNING_IDENTITY="Developer ID Application: <Name> (<TEAMID>)"
  2. Configure notarytool credentials (choose one):
       xcrun notarytool store-credentials "logic-wood-notary" \\
         --apple-id "<apple-id>" --team-id "<TEAMID>" --password "<app-specific-password>"
       export APPLE_NOTARY_PROFILE="logic-wood-notary"
     (or set APPLE_ID, APPLE_TEAM_ID, APPLE_APP_SPECIFIC_PASSWORD)
  3. Run full release packaging without --dry-run:
       ./scripts/package-macos-dmg.sh
  4. Verify Gatekeeper acceptance on a clean machine:
       codesign --verify --deep --strict --verbose=2 "$APP_DIR"
       xcrun stapler validate "$DMG_PATH"
       spctl --assess --type execute --verbose=4 "$APP_DIR"
       # Expected: accepted / source=Notarized Developer ID
------------------------------------------------------------------------
EOF
fi
