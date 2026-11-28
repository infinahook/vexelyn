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
cargo build --release -p vexelyn-server -p vexelyn-cli -p vexelyn-desktop
mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR" "$UNIT_DIR" "${XDG_DATA_HOME:-$HOME/.local/share}/vexelyn/marketplace"
install -m 0755 target/release/vexelyn "$BIN_DIR/vexelyn"
install -m 0755 target/release/vexelyn-server "$BIN_DIR/vexelyn-server"
install -m 0755 target/release/vexelyn-desktop "$BIN_DIR/vexelyn-desktop"
install -m 0644 packaging/vexelyn.desktop "$APP_DIR/vexelyn.desktop"
sed -i "s|^Exec=.*|Exec=${BIN_DIR}/vexelyn-desktop|" "$APP_DIR/vexelyn.desktop"
install -m 0644 web/assets/logo.svg "$ICON_DIR/vexelyn.svg"
install -m 0644 packaging/vexelyn.service "$UNIT_DIR/vexelyn.service"
if [ "${1:-}" = "--enable-service" ]; then
  systemctl --user daemon-reload
  systemctl --user enable --now vexelyn.service
fi
echo
echo "VEXELYN installed."
echo "  binaries : $BIN_DIR/vexelyn, vexelyn-server, vexelyn-desktop"
echo "  desktop  : $APP_DIR/vexelyn.desktop"
echo "  service  : $UNIT_DIR/vexelyn.service"
echo
case ":$PATH:" in *":$BIN_DIR:"*) ;; *) echo "Add $BIN_DIR to PATH, then run: vexelyn start";; esac
