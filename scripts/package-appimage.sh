#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
cd "$ROOT"
for tool in mksquashfs curl; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required" >&2; exit 1; }
done
APPDIR="$ROOT/dist/AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/scalable/apps"
cp target/release/vexelyn target/release/vexelyn-server target/release/vexelyn-desktop "$APPDIR/usr/bin/"
cp packaging/vexelyn.desktop "$APPDIR/vexelyn.desktop"
cp web/assets/logo.svg "$APPDIR/vexelyn.svg"
cp packaging/vexelyn.desktop "$APPDIR/usr/share/applications/"
cp web/assets/logo.svg "$APPDIR/usr/share/icons/hicolor/scalable/apps/vexelyn.svg"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
exec "$HERE/usr/bin/vexelyn-desktop" "$@"
RUN
chmod +x "$APPDIR/AppRun" "$APPDIR/usr/bin/"*
RUNTIME="${APPIMAGE_RUNTIME:-/tmp/appimage-runtime}"
if [ ! -f "$RUNTIME" ]; then
  RUNTIME="$ROOT/dist/appimage-runtime-x86_64"
  curl -L --fail --max-time 120 -o "$RUNTIME" \
    https://github.com/AppImage/AppImageKit/releases/download/continuous/runtime-x86_64
  chmod +x "$RUNTIME"
fi
mksquashfs "$APPDIR" "$ROOT/dist/appdir.squashfs" -root-owned -noappend -quiet
cat "$RUNTIME" "$ROOT/dist/appdir.squashfs" > "$ROOT/dist/vexelyn-${VERSION}-x86_64.AppImage"
chmod +x "$ROOT/dist/vexelyn-${VERSION}-x86_64.AppImage"
rm -f "$ROOT/dist/appdir.squashfs"
echo "Built $ROOT/dist/vexelyn-${VERSION}-x86_64.AppImage"
