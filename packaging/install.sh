#!/usr/bin/env bash
# Install a built varbdawn below DESTDIR: binary, menu entry, man page and icons.
# Used by every package (PKGBUILDs and deb/build.sh), so they can't differ.
#
#   packaging/install.sh DESTDIR [BINARY]      (default: target/release/varbdawn)
#
# Needs rsvg-convert (librsvg).
set -euo pipefail

dest="$(realpath -m "${1:?usage: $0 DESTDIR [BINARY]}")"
cd "$(dirname "$0")/.."
bin="${2:-target/release/varbdawn}"

install -Dm755 "$bin" "$dest/usr/bin/varbdawn"
install -Dm644 packaging/varbdawn.desktop "$dest/usr/share/applications/varbdawn.desktop"
install -Dm644 packaging/varbdawn.1 "$dest/usr/share/man/man1/varbdawn.1"
hicolor="$dest/usr/share/icons/hicolor"
install -Dm644 assets/icons/varbdawn.svg "$hicolor/scalable/apps/varbdawn.svg"
# Up to 32 px a simplified drawing, the full one above.
for size in 16 22 24 32 48 64 128 256 512; do
  src=assets/icons/varbdawn.svg
  ((size <= 32)) && src=assets/icons/varbdawn-small.svg
  install -d "$hicolor/${size}x${size}/apps"
  rsvg-convert -w "$size" -h "$size" "$src" -o "$hicolor/${size}x${size}/apps/varbdawn.png"
  chmod 644 "$hicolor/${size}x${size}/apps/varbdawn.png"
done
