#!/usr/bin/env bash
set -euo pipefail
systemctl --user disable --now syntara.service 2>/dev/null || true
rm -f "${HOME}/.local/bin/syntara" "${HOME}/.local/bin/syntara-server" "${HOME}/.local/bin/syntara-desktop"
rm -f "${HOME}/.local/share/applications/syntara.desktop"
rm -f "${HOME}/.local/share/icons/hicolor/scalable/apps/syntara.svg"
rm -f "${HOME}/.config/systemd/user/syntara.service"
echo "VEXELYN binaries removed. Your data remains in ~/.local/share/syntara and ~/.config/syntara."
