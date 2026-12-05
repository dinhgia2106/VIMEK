#!/usr/bin/env bash
# Packages dist/macos-<arch>/VIMEK.app into:
#   dist/VIMEK-<version>-macOS-<arch>.zip
#   dist/VIMEK-<version>-macOS-<arch>.dmg
#   dist/SHA256-macOS-<arch>.txt
#
#   ./scripts/package-macos.sh --arch arm64 --version 1.10.1
set -euo pipefail

ARCH="arm64"
BINARY_ROOT="dist"
VERSION="1.13.0"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --arch) ARCH="$2"; shift 2 ;;
    --binary-root) BINARY_ROOT="$2"; shift 2 ;;
    --version) VERSION="$2"; shift 2 ;;
    *) echo "Unknown argument: $1" >&2; exit 2 ;;
  esac
done

case "$ARCH" in
  arm64|x64) ;;
  *) echo "Invalid --arch '$ARCH' (expected arm64 or x64)." >&2; exit 2 ;;
esac

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

APP_DIR="$ROOT/$BINARY_ROOT/macos-$ARCH"
APP_BUNDLE="$APP_DIR/VIMEK.app"
if [[ ! -d "$APP_BUNDLE" ]]; then
  echo "Missing $APP_BUNDLE: run ./scripts/build-macos.sh first." >&2
  exit 1
fi

# For Apple Silicon builds, ensure AI models and ONNX Runtime are bundled inside VIMEK.app.
if [[ "$ARCH" == "arm64" ]]; then
  MODEL_FILES=(
    "suggest/models/boundary/config.json"
    "suggest/models/boundary/lexicon.json"
    "suggest/models/boundary/boundary.int8.onnx"
    "suggest/models/tagger/config.json"
    "suggest/models/tagger/tagger.int8.onnx"
    "suggest/models/lm/config.json"
    "suggest/models/lm/syllables.json"
    "suggest/models/lm/lm.int8.onnx"
    "suggest/licenses/vimek-models.txt"
  )
  for f in "${MODEL_FILES[@]}"; do
    if [[ ! -f "$APP_BUNDLE/Contents/Resources/$f" ]]; then
      echo "Missing $APP_BUNDLE/Contents/Resources/$f (run prepare-suggest-models.sh & build-macos.sh --native-onnx --models dist/suggest)." >&2
      exit 1
    fi
  done
  if [[ ! -f "$APP_BUNDLE/Contents/Frameworks/libonnxruntime.dylib" ]]; then
    echo "Missing libonnxruntime.dylib inside VIMEK.app/Contents/Frameworks." >&2
    exit 1
  fi
fi

if [[ ! -f "$APP_BUNDLE/Contents/Helpers/VIMEK-IME.app/Contents/MacOS/VIMEK-IME" ]]; then
  echo "Missing bundled VIMEK-IME.app inside VIMEK.app/Contents/Helpers." >&2
  exit 1
fi

ZIP_OUT="$ROOT/$BINARY_ROOT/VIMEK-$VERSION-macOS-$ARCH.zip"
DMG_OUT="$ROOT/$BINARY_ROOT/VIMEK-$VERSION-macOS-$ARCH.dmg"
rm -f "$ZIP_OUT" "$DMG_OUT"

# 1. Create .zip using Apple's ditto (preserves bundle metadata, permissions, and signatures).
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP_BUNDLE" "$ZIP_OUT"

# 2. Create drag-to-Applications .dmg.
DMG_STAGE="$ROOT/target/dmg-stage-$ARCH"
rm -rf "$DMG_STAGE"
mkdir -p "$DMG_STAGE"
/usr/bin/ditto "$APP_BUNDLE" "$DMG_STAGE/VIMEK.app"
ln -s /Applications "$DMG_STAGE/Applications"
cp "$ROOT/LICENSE.md" "$DMG_STAGE/LICENSE.md"
cp "$ROOT/NOTICE.md" "$DMG_STAGE/NOTICE.md"
cp "$ROOT/README.vi.md" "$DMG_STAGE/README.vi.md"

hdiutil create \
  -volname "VIMEK $VERSION" \
  -srcfolder "$DMG_STAGE" \
  -ov \
  -format UDZO \
  "$DMG_OUT"

rm -rf "$DMG_STAGE"

(
  cd "$ROOT/$BINARY_ROOT"
  shasum -a 256 "VIMEK-$VERSION-macOS-$ARCH.zip" "VIMEK-$VERSION-macOS-$ARCH.dmg" > "SHA256-macOS-$ARCH.txt"
)

echo "Packaged $ZIP_OUT and $DMG_OUT."

