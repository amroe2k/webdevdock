#!/usr/bin/env bash
set -euo pipefail

# Installs WebDevDock desktop launcher icon for the current Linux user
APP_EXEC="${1:-$(command -v webdevdock || echo '/usr/bin/webdevdock')}"
ICON_SRC="${2:-/usr/share/icons/hicolor/128x128/apps/webdevdock.png}"

APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICONS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/128x128/apps"
DESKTOP_DIR="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"

mkdir -p "$APPS_DIR" "$ICONS_DIR"

if [[ -f "$ICON_SRC" ]]; then
  cp -f "$ICON_SRC" "$ICONS_DIR/webdevdock.png"
fi

DESKTOP_CONTENT="[Desktop Entry]
Type=Application
Name=WebDevDock
GenericName=Local Web Server Control Panel
Comment=Portable Nginx, Multi-PHP, Node, Rust, Go & Database Control Panel
Exec=${APP_EXEC} %U
Icon=webdevdock
Terminal=false
Categories=Development;WebDevelopment;Utility;
StartupNotify=true
StartupWMClass=WebDevDock
"

printf '%s' "$DESKTOP_CONTENT" > "$APPS_DIR/webdevdock.desktop"
chmod +x "$APPS_DIR/webdevdock.desktop"

if [[ -d "$DESKTOP_DIR" ]]; then
  printf '%s' "$DESKTOP_CONTENT" > "$DESKTOP_DIR/WebDevDock.desktop"
  chmod +x "$DESKTOP_DIR/WebDevDock.desktop"
  # Mark trusted on GNOME desktops when gio is available
  if command -v gio >/dev/null 2>&1; then
    gio set "$DESKTOP_DIR/WebDevDock.desktop" metadata::trusted true 2>/dev/null || true
  fi
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APPS_DIR" 2>/dev/null || true
fi

echo "[OK] WebDevDock Desktop Launcher installed at: $DESKTOP_DIR/WebDevDock.desktop"
