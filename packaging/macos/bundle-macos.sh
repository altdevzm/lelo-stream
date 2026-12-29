#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-1.0.3}"
ARCH_LABEL="${2:-$(uname -m)}"
BIN_PATH="${3:-target/release/lelo-stream}"
OUT_DIR="${4:-dist}"

APP_DIR="${OUT_DIR}/Lelo Stream.app"
rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

cp "${BIN_PATH}" "${APP_DIR}/Contents/MacOS/lelo-stream"
chmod +x "${APP_DIR}/Contents/MacOS/lelo-stream"
sed "s|<string>1.0.3</string>|<string>${VERSION}</string>|g" packaging/macos/Info.plist > "${APP_DIR}/Contents/Info.plist"

# Build macOS .icns from 256x256 PNG if iconutil/sips are available
if command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
  ICONSET="${OUT_DIR}/AppIcon.iconset"
  rm -rf "${ICONSET}"
  mkdir -p "${ICONSET}"
  SRC_PNG="crates/wc-app/assets/lelo_logo.png"
  for sz in 16 32 64 128 256; do
    sips -z "${sz}" "${sz}" "${SRC_PNG}" --out "${ICONSET}/icon_${sz}x${sz}.png" >/dev/null
  done
  sips -z 32 32 "${SRC_PNG}" --out "${ICONSET}/icon_16x16@2x.png" >/dev/null
  sips -z 64 64 "${SRC_PNG}" --out "${ICONSET}/icon_32x32@2x.png" >/dev/null
  sips -z 256 256 "${SRC_PNG}" --out "${ICONSET}/icon_128x128@2x.png" >/dev/null
  iconutil -c icns "${ICONSET}" -o "${APP_DIR}/Contents/Resources/AppIcon.icns" || true
  rm -rf "${ICONSET}"
fi

mkdir -p "${OUT_DIR}"
DMG_PATH="${OUT_DIR}/Lelo-Stream-${VERSION}-macos-${ARCH_LABEL}.dmg"
rm -f "${DMG_PATH}"
hdiutil create -volname "Lelo Stream ${VERSION}" -srcfolder "${APP_DIR}" -ov -format UDZO "${DMG_PATH}"
echo "Created ${DMG_PATH}"
