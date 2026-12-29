#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
BIN="${ROOT_DIR}/target/release/lelo-stream"

if [[ ! -f "${BIN}" ]]; then
  echo "Building Lelo Stream release binary..."
  (cd "${ROOT_DIR}" && cargo build --release)
fi

install -Dm755 "${BIN}" "${HOME}/.local/bin/lelo-stream"
install -Dm644 "${SCRIPT_DIR}/com.altdevzm.LeloStream.desktop" "${HOME}/.local/share/applications/com.altdevzm.LeloStream.desktop"
install -Dm644 "${SCRIPT_DIR}/com.altdevzm.LeloStream.metainfo.xml" "${HOME}/.local/share/metainfo/com.altdevzm.LeloStream.metainfo.xml"
install -Dm644 "${SCRIPT_DIR}/com.altdevzm.LeloStream.svg" "${HOME}/.local/share/icons/hicolor/scalable/apps/com.altdevzm.LeloStream.svg"
install -Dm644 "${ROOT_DIR}/crates/wc-app/assets/lelo_logo.png" "${HOME}/.local/share/icons/hicolor/256x256/apps/com.altdevzm.LeloStream.png"

update-desktop-database "${HOME}/.local/share/applications" 2>/dev/null || true
echo "Installed Lelo Stream to ~/.local/bin/lelo-stream"
