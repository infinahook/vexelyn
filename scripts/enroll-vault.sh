#!/usr/bin/env bash
# One-time enrolment: store the Vault passphrase in a user-only file and let
# the service read it at startup. This is the local-single-user mode: the file
# is mode 0600, but it is not protected by a hardware key.
set -euo pipefail

CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/syntara"
PASSFILE="$CONFIG_DIR/vault.pass"
DROPIN_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/syntara.service.d"

command -v systemctl >/dev/null || { echo "systemd user service required" >&2; exit 1; }
mkdir -p "$CONFIG_DIR" "$DROPIN_DIR"
printf 'Vault passphrase: ' >&2
IFS= read -r -s PASSPHRASE
printf '\n' >&2
if [ "${#PASSPHRASE}" -lt 8 ]; then
  echo "The Vault passphrase must contain at least 8 characters." >&2
  exit 1
fi
umask 077
printf '%s' "$PASSPHRASE" > "$PASSFILE"
chmod 600 "$PASSFILE"
cat > "$DROPIN_DIR/vault.conf" <<EOF
[Service]
Environment=VEXELYN_VAULT_PASSPHRASE_FILE=$PASSFILE
EOF
systemctl --user daemon-reload
systemctl --user restart syntara.service
echo "Vault auto-unlock enrolled (mode 0600 file)."
