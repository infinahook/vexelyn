#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
VERSION="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["packages"][0]["version"])')"
ARCH="$(dpkg --print-architecture)"
PKG="vexelyn_${VERSION}_${ARCH}"
DIST="$ROOT/dist"
STAGE="$DIST/$PKG"
cargo build --release -p vexelyn-server -p vexelyn-cli -p vexelyn-desktop
rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/scalable/apps" "$STAGE/usr/lib/systemd/user"
install -m 0755 target/release/vexelyn "$STAGE/usr/bin/vexelyn"
install -m 0755 target/release/vexelyn-server "$STAGE/usr/bin/vexelyn-server"
install -m 0755 target/release/vexelyn-desktop "$STAGE/usr/bin/vexelyn-desktop"
install -m 0644 packaging/vexelyn.desktop "$STAGE/usr/share/applications/vexelyn.desktop"
install -m 0644 web/assets/logo.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/vexelyn.svg"
install -m 0644 packaging/vexelyn-package.service "$STAGE/usr/lib/systemd/user/vexelyn.service"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: vexelyn
Version: $VERSION
Section: utils
Priority: optional
Architecture: $ARCH
Maintainer: ArbiGenix <arbigenix@users.noreply.github.com>
Depends: libc6, libssl3 | libssl3t64, libsqlite3-0, bubblewrap
Recommends: chromium | chromium-browser, xvfb, openbox, xdotool, imagemagick, xterm
Description: VEXELYN local-first autonomous AI agent workspace
 Rust server, CLI and desktop shell for agents, missions, workflows,
 policy, approvals, encrypted Vault and audit.
EOF
dpkg-deb --build --root-owner-group "$STAGE" "$DIST/$PKG.deb"
sha256sum "$DIST/$PKG.deb" > "$DIST/$PKG.deb.sha256"
echo "Built $DIST/$PKG.deb"
