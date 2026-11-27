#!/usr/bin/env bash
# Install Sparrow Launcher on Linux (binary, icon, and .desktop entry).
set -euo pipefail

PREFIX="${PREFIX:-/usr/local}"
BIN="$PREFIX/bin/sparrow-launcher"
ICON_DIR="$PREFIX/share/icons/hicolor/256x256/apps"
DESKTOP_DIR="$PREFIX/share/applications"

install -Dm755 target/release/sparrow-launcher "$BIN"
install -Dm644 assets/sparrow-launcher.png "$ICON_DIR/sparrow-launcher.png"
install -Dm644 assets/linux/sparrow-launcher.desktop "$DESKTOP_DIR/sparrow-launcher.desktop"

echo "Installed Sparrow Launcher to $BIN"
