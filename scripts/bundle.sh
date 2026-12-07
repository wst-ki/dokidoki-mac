#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="DokiDoki"
APP_VERSION="0.1.0"
BUNDLE_ID="${DOKIDOKI_BUNDLE_ID:-dev.wstki.DokiDoki}"
PROFILE="release"
DO_INSTALL=false
DO_RUN=false
DO_DMG=false
DO_ZIP=false

for arg in "$@"; do
  case "$arg" in
    release|debug) PROFILE="$arg" ;;
    --install) DO_INSTALL=true ;;
    --run) DO_RUN=true ;;
    --dmg) DO_DMG=true ;;
    --zip) DO_ZIP=true ;;
    -h|--help)
      echo "Usage: $0 [release|debug] [--install] [--run] [--dmg] [--zip]"
      echo "  release|debug  Build profile (default: release)"
      echo "  --install      Install ${APP_NAME}.app to /Applications/${APP_NAME}.app"
      echo "  --run          Launch built (or installed) ${APP_NAME}.app"
      echo "  --dmg          Package target/bundle/${APP_NAME}-${APP_VERSION}-arm64.dmg"
      echo "  --zip          Package target/bundle/${APP_NAME}-${APP_VERSION}-arm64.zip"
      exit 0
      ;;
    *)
      echo "Unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done

cd "$ROOT"

ICON_ICNS="$ROOT/assets/AppIcon.icns"
if [[ ! -f "$ICON_ICNS" ]]; then
  TMP_ICONSET="$ROOT/target/icon_tmp/AppIcon.iconset"
  mkdir -p "$ROOT/assets" "$ROOT/target/icon_tmp"
  swift "$ROOT/scripts/make-icon.swift" "$TMP_ICONSET"
  iconutil -c icns "$TMP_ICONSET" -o "$ICON_ICNS"
  rm -rf "$ROOT/target/icon_tmp"
fi

MANIFEST="$ROOT/rust/dokidoki-core/Cargo.toml"
if [[ "$PROFILE" == "release" ]]; then
  cargo build --release --manifest-path "$MANIFEST"
  RUST_LIB_DIR="$ROOT/rust/dokidoki-core/target/release"
  SWIFT_OPT="-O"
else
  cargo build --manifest-path "$MANIFEST"
  RUST_LIB_DIR="$ROOT/rust/dokidoki-core/target/debug"
  SWIFT_OPT="-Onone -g"
fi

APP_DIR="$ROOT/target/bundle/${APP_NAME}.app"
CONTENTS="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS/MacOS"
RES_DIR="$CONTENTS/Resources"

rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$RES_DIR"

ARCH="$(uname -m)"
SDK_PATH="$(xcrun --show-sdk-path)"

# Compile Swift sources directly with CommandLineTools swiftc (no Xcode.app required).
swiftc $SWIFT_OPT -swift-version 5 \
  -target "${ARCH}-apple-macosx15.0" \
  -sdk "$SDK_PATH" \
  -import-objc-header "$ROOT/swift/bridge/dokidoki_core.h" \
  "$ROOT"/swift/Sources/*.swift \
  -L "$RUST_LIB_DIR" -ldokidoki_core \
  -framework AppKit \
  -framework SwiftUI \
  -framework AVFoundation \
  -framework Foundation \
  -o "$MACOS_DIR/$APP_NAME"

chmod +x "$MACOS_DIR/$APP_NAME"

cp "$ICON_ICNS" "$RES_DIR/AppIcon.icns"

cat > "$CONTENTS/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>zh_CN</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>${APP_NAME}</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${APP_VERSION}</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>15.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

codesign --force --deep --sign - --identifier "$BUNDLE_ID" "$APP_DIR"

BIN_SIZE="$(du -sh "$MACOS_DIR/$APP_NAME" | awk '{print $1}')"
APP_SIZE="$(du -sh "$APP_DIR" | awk '{print $1}')"
echo "Built $APP_DIR (binary: $BIN_SIZE, bundle: $APP_SIZE, id: $BUNDLE_ID)"

ARCHIVES=()
if [[ "$DO_DMG" == "true" ]]; then
  DMG_NAME="${APP_NAME}-${APP_VERSION}-${ARCH}.dmg"
  DMG_PATH="$ROOT/target/bundle/${DMG_NAME}"
  DMG_STAGE="$ROOT/target/dmg_stage"
  rm -rf "$DMG_STAGE" "$DMG_PATH"
  mkdir -p "$DMG_STAGE"
  ditto "$APP_DIR" "$DMG_STAGE/${APP_NAME}.app"
  ln -s /Applications "$DMG_STAGE/Applications"
  hdiutil create -volname "$APP_NAME" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_PATH" >/dev/null
  rm -rf "$DMG_STAGE"
  DMG_SIZE="$(du -sh "$DMG_PATH" | awk '{print $1}')"
  echo "Packaged DMG: $DMG_PATH ($DMG_SIZE)"
  ARCHIVES+=("$DMG_NAME")
fi

if [[ "$DO_ZIP" == "true" ]]; then
  ZIP_NAME="${APP_NAME}-${APP_VERSION}-${ARCH}.zip"
  ZIP_PATH="$ROOT/target/bundle/${ZIP_NAME}"
  rm -f "$ZIP_PATH"
  ditto -c -k --sequesterRsrc --keepParent "$APP_DIR" "$ZIP_PATH"
  ZIP_SIZE="$(du -sh "$ZIP_PATH" | awk '{print $1}')"
  echo "Packaged ZIP: $ZIP_PATH ($ZIP_SIZE)"
  ARCHIVES+=("$ZIP_NAME")
fi

if [[ ${#ARCHIVES[@]} -gt 0 ]]; then
  (
    cd "$ROOT/target/bundle"
    shasum -a 256 "${ARCHIVES[@]}" > SHA256SUMS.txt
  )
  echo "Wrote $ROOT/target/bundle/SHA256SUMS.txt"
fi

LAUNCH_TARGET="$APP_DIR"
if [[ "$DO_INSTALL" == "true" ]]; then
  DEST_APP="/Applications/${APP_NAME}.app"
  pkill -x "$APP_NAME" 2>/dev/null || true
  sleep 0.3
  rm -rf "$DEST_APP"
  ditto "$APP_DIR" "$DEST_APP"
  touch "$DEST_APP"
  LAUNCH_TARGET="$DEST_APP"
  echo "Installed to $DEST_APP"
fi

if [[ "$DO_RUN" == "true" ]]; then
  pkill -x "$APP_NAME" 2>/dev/null || true
  sleep 0.3
  open "$LAUNCH_TARGET"
  echo "Launched $LAUNCH_TARGET"
fi
