#!/usr/bin/env bash
# Isolated OpenSSH test environment for the VEXELYN SSH connector.
# Requires sshd, ssh-keygen, ssh-keyscan and a free high port. Nothing is
# installed and no system service is modified. Exits 2 when sshd is absent.
set -euo pipefail

if ! command -v sshd >/dev/null 2>&1; then
  echo "sshd is not available on this host; SSH E2E cannot run here." >&2
  exit 2
fi
if ! command -v ssh-keygen >/dev/null 2>&1; then
  echo "ssh-keygen is required." >&2
  exit 2
fi

WORKDIR="$(mktemp -d /tmp/vexelyn-ssh-test.XXXXXX)"
PORT="${SSH_TEST_PORT:-2222}"
cleanup() {
  if [[ -f "$WORKDIR/sshd.pid" ]]; then
    kill "$(cat "$WORKDIR/sshd.pid")" 2>/dev/null || true
  fi
  rm -rf "$WORKDIR"
}
trap cleanup EXIT INT TERM

ssh-keygen -q -t ed25519 -N '' -f "$WORKDIR/host_key"
ssh-keygen -q -t ed25519 -N '' -f "$WORKDIR/client_key"
cp "$WORKDIR/client_key.pub" "$WORKDIR/authorized_keys"
chmod 600 "$WORKDIR/authorized_keys" "$WORKDIR/client_key" "$WORKDIR/host_key"

cat > "$WORKDIR/sshd_config" <<CONFIG
Port $PORT
ListenAddress 127.0.0.1
HostKey $WORKDIR/host_key
AuthorizedKeysFile $WORKDIR/authorized_keys
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
UsePAM no
PidFile $WORKDIR/sshd.pid
StrictModes no
LogLevel ERROR
CONFIG
chmod 600 "$WORKDIR/sshd_config"

/usr/sbin/sshd -f "$WORKDIR/sshd_config" -E "$WORKDIR/sshd.log"
sleep 0.5
ssh-keyscan -p "$PORT" 127.0.0.1 > "$WORKDIR/known_hosts" 2>/dev/null

cat <<VARS
SSH_TEST_HOST=127.0.0.1
SSH_TEST_PORT=$PORT
SSH_TEST_USER=$(id -un)
SSH_TEST_KEY=$WORKDIR/client_key
SSH_TEST_KNOWN_HOSTS=$WORKDIR/known_hosts
SSH_TEST_WORKDIR=$WORKDIR
VARS
echo "SSH test environment is running; press Ctrl-C to stop."
wait
