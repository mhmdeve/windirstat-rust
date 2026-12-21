#!/usr/bin/env bash
# Build a .deb without cargo-deb: cargo build --release first, then run this.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
ARCH=$(dpkg --print-architecture)
PKG="windirstat-rust_${VERSION}_${ARCH}"
ROOT="target/debian/${PKG}"
rm -rf "$ROOT"
mkdir -p "$ROOT/DEBIAN" "$ROOT/usr/bin" \
  "$ROOT/usr/share/applications" \
  "$ROOT/usr/share/icons/hicolor/512x512/apps" \
  "$ROOT/usr/share/icons/hicolor/256x256/apps" \
  "$ROOT/usr/share/icons/hicolor/128x128/apps" \
  "$ROOT/usr/share/doc/windirstat-rust"
install -m755 target/release/windirstat target/release/windirstat-gui "$ROOT/usr/bin/"
install -m644 assets/windirstat.desktop "$ROOT/usr/share/applications/"
install -m644 assets/icon-512.png "$ROOT/usr/share/icons/hicolor/512x512/apps/windirstat.png"
install -m644 assets/icon-256.png "$ROOT/usr/share/icons/hicolor/256x256/apps/windirstat.png"
install -m644 assets/icon-128.png "$ROOT/usr/share/icons/hicolor/128x128/apps/windirstat.png"
install -m644 README.md CHANGELOG.md BUILDING.md LICENSE NOTICE "$ROOT/usr/share/doc/windirstat-rust/"
cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: windirstat-rust
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Maintainer: Muhammad Hamza Mushtaq (mhmdeve)
Homepage: https://github.com/mhmdeve/windirstat-rust
Description: Disk usage analyzer with treemap view (GUI + CLI, Rust)
 Parallel scanner, folder tree, treemap coloured by file type,
 file-type statistics. Clean-room rewrite inspired by WinDirStat.
CONTROL
find "$ROOT" -type d -exec chmod 755 {} +
dpkg-deb --build --root-owner-group "$ROOT" "target/debian/${PKG}.deb"
echo "Built target/debian/${PKG}.deb"
