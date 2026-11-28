#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
cd "$ROOT"
if ! command -v rpmbuild >/dev/null 2>&1; then
  echo "rpmbuild is required (Debian/Ubuntu: install rpm, librpmbuild10, librpm10, rpm-common)" >&2
  exit 1
fi
TOPDIR="$ROOT/dist/rpmbuild"
rm -rf "$TOPDIR"
mkdir -p "$TOPDIR"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
rpmbuild -bb \
  --define "_topdir $TOPDIR" \
  --define "_repo $ROOT" \
  "$ROOT/packaging/syntara.spec"
RPM=$(find "$TOPDIR/RPMS" -name 'syntara-*.rpm' -type f | head -1)
[ -n "$RPM" ] || { echo "rpmbuild produced no package" >&2; exit 1; }
cp "$RPM" "$ROOT/dist/"
sha256sum "$ROOT/dist/$(basename "$RPM")" >> "$ROOT/dist/SHA256SUMS"
echo "Built $ROOT/dist/$(basename "$RPM") (version $VERSION)"
