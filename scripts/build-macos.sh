#!/usr/bin/env bash
# Builds and tests VIMEK for macOS (arm64 Apple Silicon or x64 Intel), producing:
#   dist/macos-<arch>/VIMEK.app (including bundled VIMEK-IME.app InputMethodKit component)
#
#   ./scripts/build-macos.sh --arch arm64 --native-onnx --onnx-runtime-package .build/ort --models dist/suggest
#   ./scripts/build-macos.sh --arch x64
#   ./scripts/build-macos.sh --arch arm64 --tests-only
set -euo pipefail

ARCH="arm64"
OUTPUT_ROOT="dist"
TESTS_ONLY=0
NATIVE_ONNX=0
ORT_PACKAGE=""
MODELS_DIR=""
SIGN_IDENTITY="${APPLE_SIGN_IDENTITY:--}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --arch) ARCH="$2"; shift 2 ;;
    --output-root) OUTPUT_ROOT="$2"; shift 2 ;;
    --tests-only) TESTS_ONLY=1; shift ;;
    --native-onnx) NATIVE_ONNX=1; shift ;;
    --onnx-runtime-package) ORT_PACKAGE="$2"; shift 2 ;;
    --models) MODELS_DIR="$2"; shift 2 ;;
    --sign-identity) SIGN_IDENTITY="$2"; shift 2 ;;
    *) echo "Unknown argument: $1" >&2; exit 2 ;;
  esac
done

case "$ARCH" in
  arm64)
    RUST_TARGET="aarch64-apple-darwin"
    CLANG_ARCH="arm64"
    ORT_RID="osx-arm64"
    ;;
  x64)
    RUST_TARGET="x86_64-apple-darwin"
    CLANG_ARCH="x86_64"
    ORT_RID="osx-x64"
    ;;
  *)
    echo "Invalid --arch '$ARCH' (expected arm64 or x64)." >&2
    exit 2
    ;;
esac

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

FEATURES=()
if [[ "$NATIVE_ONNX" -eq 1 ]]; then
  FEATURES=(--features vimek-macos/native-onnx)
  if [[ "$TESTS_ONLY" -eq 0 ]]; then
    if [[ -z "$ORT_PACKAGE" ]]; then
      echo "Pass --onnx-runtime-package <extracted Microsoft.ML.OnnxRuntime directory>." >&2
      exit 1
    fi
    ORT_DYLIB="$ORT_PACKAGE/runtimes/$ORT_RID/native/libonnxruntime.dylib"
    if [[ ! -f "$ORT_DYLIB" ]]; then
      echo "Missing $ORT_DYLIB in $ORT_PACKAGE." >&2
      exit 1
    fi
    if [[ ! -f "$ORT_PACKAGE/LICENSE" ]]; then
      echo "ONNX Runtime package must include LICENSE." >&2
      exit 1
    fi
  fi
fi

# Run tests on macOS crates and all cross-platform workspace crates.
TEST_PKGS=(-p vimek-core -p vimek-desktop -p vimek-insights -p vimek-onnx -p vimek-ime-proto -p vimek-macos-ime -p vimek-macos)
HOST_ARCH="$(uname -m)"
if [[ ("$ARCH" == "arm64" && "$HOST_ARCH" == "arm64") || ("$ARCH" == "x64" && "$HOST_ARCH" == "x86_64") ]]; then
  cargo test "${TEST_PKGS[@]}" --target "$RUST_TARGET" ${FEATURES[@]+"${FEATURES[@]}"}
else
  # Cross-compilation host: compile all test targets to verify type & link correctness.
  cargo test --no-run "${TEST_PKGS[@]}" --target "$RUST_TARGET" ${FEATURES[@]+"${FEATURES[@]}"}
fi

if [[ "$TESTS_ONLY" -eq 1 ]]; then
  exit 0
fi

# 1. Build VIMEK main binary and thin InputMethodKit static library.
cargo build --release -p vimek-macos --target "$RUST_TARGET" ${FEATURES[@]+"${FEATURES[@]}"}
cargo build --release -p vimek-macos-ime --target "$RUST_TARGET"

# 2. Generate app & IMK icons from shared Rust glyph geometry.
ICON_WORK="$ROOT/target/macos-icons-$ARCH"
rm -rf "$ICON_WORK"
mkdir -p "$ICON_WORK"
cargo run --release -p vimek-desktop --bin vimek-render-icons -- "$ICON_WORK"
iconutil -c icns "$ICON_WORK/VIMEK.iconset" -o "$ICON_WORK/VIMEK.icns"

# 3. Assemble VIMEK-IME.app (InputMethodKit helper bundle placed under Contents/Helpers for proper signing/notarization).
OUT_DIR="$ROOT/$OUTPUT_ROOT/macos-$ARCH"
APP_BUNDLE="$OUT_DIR/VIMEK.app"
IME_BUNDLE="$APP_BUNDLE/Contents/Helpers/VIMEK-IME.app"

rm -rf "$OUT_DIR"
mkdir -p \
  "$APP_BUNDLE/Contents/MacOS" \
  "$APP_BUNDLE/Contents/Frameworks" \
  "$APP_BUNDLE/Contents/Helpers" \
  "$APP_BUNDLE/Contents/Resources" \
  "$IME_BUNDLE/Contents/MacOS" \
  "$IME_BUNDLE/Contents/Resources"

xcrun clang \
  -arch "$CLANG_ARCH" \
  -mmacosx-version-min=12.0 \
  -fobjc-arc \
  -O2 \
  -I "$ROOT/crates/vimek-macos-ime/objc" \
  "$ROOT/crates/vimek-macos-ime/objc/VimekIMKMain.m" \
  "$ROOT/target/$RUST_TARGET/release/libvimek_macos_ime.a" \
  -framework Cocoa \
  -framework Carbon \
  -framework InputMethodKit \
  -o "$IME_BUNDLE/Contents/MacOS/VIMEK-IME"

cp "$ROOT/crates/vimek-macos-ime/objc/Info.plist.template" "$IME_BUNDLE/Contents/Info.plist"
cp "$ICON_WORK/VIMEK.icns" "$IME_BUNDLE/Contents/Resources/VIMEK.icns"
cp "$ICON_WORK/VIMEK-imk.png" "$IME_BUNDLE/Contents/Resources/VIMEK-imk.png"

# 4. Assemble VIMEK.app.
cp "$ROOT/target/$RUST_TARGET/release/VIMEK" "$APP_BUNDLE/Contents/MacOS/VIMEK"
chmod +x "$APP_BUNDLE/Contents/MacOS/VIMEK" "$IME_BUNDLE/Contents/MacOS/VIMEK-IME"
cp "$ROOT/crates/vimek-macos/res/Info.plist.template" "$APP_BUNDLE/Contents/Info.plist"
cp "$ICON_WORK/VIMEK.icns" "$APP_BUNDLE/Contents/Resources/VIMEK.icns"
cp "$ROOT/LICENSE.md" "$OUT_DIR/LICENSE.md"
cp "$ROOT/NOTICE.md" "$OUT_DIR/NOTICE.md"

if [[ "$NATIVE_ONNX" -eq 1 ]]; then
  cp "$ORT_DYLIB" "$APP_BUNDLE/Contents/Frameworks/libonnxruntime.dylib"
  install_name_tool -id "@rpath/libonnxruntime.dylib" "$APP_BUNDLE/Contents/Frameworks/libonnxruntime.dylib" 2>/dev/null || true

  LIC_DIR="$APP_BUNDLE/Contents/Resources/native-licenses"
  mkdir -p "$LIC_DIR"
  cp "$ORT_PACKAGE/LICENSE" "$LIC_DIR/ONNX-Runtime.txt"
  cp "$ROOT/crates/vimek-onnx/UNICODE-LICENSE.txt" "$LIC_DIR/Unicode.txt"
  if [[ -f "$ORT_PACKAGE/ThirdPartyNotices.txt" ]]; then
    cp "$ORT_PACKAGE/ThirdPartyNotices.txt" "$LIC_DIR/ThirdPartyNotices.txt"
  fi

  if [[ -n "$MODELS_DIR" && -d "$MODELS_DIR" ]]; then
    cp -R "$MODELS_DIR" "$APP_BUNDLE/Contents/Resources/suggest"
  fi
fi

# 5. Sign inside-out without --deep (Hardened Runtime + timestamp when using a Developer ID).
SIGN_ARGS=(--force --sign "$SIGN_IDENTITY")
if [[ "$SIGN_IDENTITY" != "-" ]]; then
  SIGN_ARGS+=(--options runtime --timestamp)
fi
if [[ -f "$APP_BUNDLE/Contents/Frameworks/libonnxruntime.dylib" ]]; then
  codesign "${SIGN_ARGS[@]}" "$APP_BUNDLE/Contents/Frameworks/libonnxruntime.dylib"
fi
codesign "${SIGN_ARGS[@]}" "$IME_BUNDLE/Contents/MacOS/VIMEK-IME"
codesign "${SIGN_ARGS[@]}" "$IME_BUNDLE"
codesign "${SIGN_ARGS[@]}" "$APP_BUNDLE/Contents/MacOS/VIMEK"
codesign "${SIGN_ARGS[@]}" "$APP_BUNDLE"

echo "Built $APP_BUNDLE"

