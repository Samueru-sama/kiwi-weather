#!/bin/sh
# Install Kiwi Weather for the current user (or under PREFIX).
#   ./install.sh                 app only, into ~/.local
#   PREFIX=/some/dir ./install.sh
# Cargo lives in the toolbox here: toolbox run ./install.sh
set -eu
PREFIX="${PREFIX:-$HOME/.local}"
cd "$(dirname "$0")"

cargo build --release
install -Dm755 target/release/kiwi-weather "$PREFIX/bin/kiwi-weather"
# An absolute Exec path: GLib hides launchers whose program isn't on PATH, and ~/.local/bin often isn't.
mkdir -p "$PREFIX/share/applications"
sed "s|^Exec=kiwi-weather|Exec=$PREFIX/bin/kiwi-weather|" data/com.github.KiwiWeather.desktop \
  > "$PREFIX/share/applications/com.github.KiwiWeather.desktop"
install -Dm644 data/com.github.KiwiWeather.metainfo.xml "$PREFIX/share/metainfo/com.github.KiwiWeather.metainfo.xml"
install -Dm644 data/icons/hicolor/scalable/apps/com.github.KiwiWeather.svg \
  "$PREFIX/share/icons/hicolor/scalable/apps/com.github.KiwiWeather.svg"
install -Dm644 data/icons/hicolor/symbolic/apps/com.github.KiwiWeather-symbolic.svg \
  "$PREFIX/share/icons/hicolor/symbolic/apps/com.github.KiwiWeather-symbolic.svg"
gtk4-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" 2>/dev/null || true
update-desktop-database -q "$PREFIX/share/applications" 2>/dev/null || true

echo "Kiwi Weather installed under $PREFIX."
