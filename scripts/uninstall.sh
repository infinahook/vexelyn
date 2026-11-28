#!/usr/bin/env bash
set -euo pipefail
systemctl --user disable --now vexelyn.service 2>/dev/null || true
rm -f "${HOME}/.local/bin/vexelyn" "${HOME}/.local/bin/vexelyn-server" "${HOME}/.local/bin/vexelyn-desktop"
rm -f "${HOME}/.local/share/applications/vexelyn.desktop"
rm -f "${HOME}/.local/share/icons/hicolor/scalable/apps/vexelyn.svg"
rm -f "${HOME}/.config/systemd/user/vexelyn.service"
echo "VEXELYN binaries removed. Your data remains in ~/.local/share/vexelyn and ~/.config/vexelyn."
