#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"
VERSION="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["packages"][0]["version"])')"
ARCH="$(dpkg --print-architecture)"
PKG="syntara_${VERSION}_${ARCH}"
DIST="$ROOT/dist"
STAGE="$DIST/$PKG"
cargo build --release -p syntara-server -p syntara-cli -p syntara-desktop
rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/scalable/apps" "$STAGE/usr/lib/systemd/user"
install -m 0755 target/release/syntara "$STAGE/usr/bin/syntara"
install -m 0755 target/release/syntara-server "$STAGE/usr/bin/syntara-server"
install -m 0755 target/release/syntara-desktop "$STAGE/usr/bin/syntara-desktop"
install -m 0644 packaging/syntara.desktop "$STAGE/usr/share/applications/syntara.desktop"
install -m 0644 web/assets/logo.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/syntara.svg"
install -m 0644 packaging/syntara-package.service "$STAGE/usr/lib/systemd/user/syntara.service"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: syntara
Version: $VERSION
Section: utils
Priority: optional
Architecture: $ARCH
Maintainer: ArbiGenix <arbigenix@users.noreply.github.com>
Depends: libc6, libssl3 | libssl3t64, libsqlite3-0, bubblewrap
Recommends: chromium | chromium-browser, xvfb, openbox, xdotool, imagemagick, xterm
Description: SYNTARA local-first autonomous AI agent workspace
 Rust server, CLI and desktop shell for agents, missions, workflows,
 policy, approvals, encrypted Vault and audit.
EOF
dpkg-deb --build --root-owner-group "$STAGE" "$DIST/$PKG.deb"
sha256sum "$DIST/$PKG.deb" > "$DIST/$PKG.deb.sha256"
echo "Built $DIST/$PKG.deb"
