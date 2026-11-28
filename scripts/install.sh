#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"
UNIT_DIR="${HOME}/.config/systemd/user"
cd "$ROOT"
echo "==> Build release"
export PATH="${HOME}/.cargo/bin:${PATH}"
cargo build --release -p syntara-server -p syntara-cli -p syntara-desktop
mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR" "$UNIT_DIR" "${XDG_DATA_HOME:-$HOME/.local/share}/syntara/marketplace"
install -m 0755 target/release/syntara "$BIN_DIR/syntara"
install -m 0755 target/release/syntara-server "$BIN_DIR/syntara-server"
install -m 0755 target/release/syntara-desktop "$BIN_DIR/syntara-desktop"
install -m 0644 packaging/syntara.desktop "$APP_DIR/syntara.desktop"
sed -i "s|^Exec=.*|Exec=${BIN_DIR}/syntara-desktop|" "$APP_DIR/syntara.desktop"
install -m 0644 web/assets/logo.svg "$ICON_DIR/syntara.svg"
install -m 0644 packaging/syntara.service "$UNIT_DIR/syntara.service"
if [ "${1:-}" = "--enable-service" ]; then
  systemctl --user daemon-reload
  systemctl --user enable --now syntara.service
fi
echo
echo "VEXELYN installed."
echo "  binaries : $BIN_DIR/syntara, syntara-server, syntara-desktop"
echo "  desktop  : $APP_DIR/syntara.desktop"
echo "  service  : $UNIT_DIR/syntara.service"
echo
case ":$PATH:" in *":$BIN_DIR:"*) ;; *) echo "Add $BIN_DIR to PATH, then run: syntara start";; esac
