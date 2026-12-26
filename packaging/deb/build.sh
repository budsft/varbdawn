#!/usr/bin/env bash
# Build a .deb for the Debian release this runs on:
#
#   packaging/deb/build.sh [out-dir]        (default: target/deb)
#
# It only installs on that release: the QML is compiled ahead of time against Qt's private API, so
# the package depends on the exact Qt version. Build once per release.
#
# Build deps (Debian 13), plus Rust from rustup (Debian's is too old):
#   build-essential dpkg-dev git librsvg2-bin qt6-base-dev qt6-base-dev-tools qt6-declarative-dev
#   qt6-declarative-dev-tools qt6-shader-baker
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
out="$(realpath -m "${1:-$root/target/deb}")"
cd "$root"

# shellcheck source=/dev/null
. /etc/os-release
arch="$(dpkg --print-architecture)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
# '~' sorts before anything, so 1.2.0~rc.1 < 1.2.0; the suffix tells the Debian releases apart.
debver="${version//-/\~}-1~${ID}${VERSION_ID}"
maintainer="${DEB_MAINTAINER:-budsft <budsft@users.noreply.github.com>}"

export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$root=/build"
export CXXFLAGS="${CXXFLAGS:-} -ffile-prefix-map=$root=/build"
cargo build --release --locked

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
pkg="$stage/varbdawn"
umask 022
packaging/install.sh "$pkg" "${CARGO_TARGET_DIR:-target}/release/varbdawn"
gzip -9n "$pkg/usr/share/man/man1/varbdawn.1"

doc="$pkg/usr/share/doc/varbdawn"
install -d "$doc"
paragraphs() { sed 's/^$/./; s/^/ /'; }
{
  echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
  echo "Upstream-Name: varbdawn"
  echo "Source: https://github.com/budsft/varbdawn"
  echo "Comment: The binary statically links Rust crates (MIT/Apache-2.0); see their own licenses."
  echo
  echo "Files: *"
  echo "Copyright: $(sed -n 's/^Copyright (c) //p' LICENSE | head -n1)"
  echo "License: MIT"
  sed -n '/^Permission is hereby granted/,$p' LICENSE | paragraphs
  echo
  echo "Files: assets/icons/callouts/* assets/icons/files/*"
  echo "Copyright: Lucide Icons and Contributors, Cole Bemis"
  echo "License: ISC-and-MIT"
  paragraphs <assets/icons/callouts/LICENSE
} >"$doc/copyright"
date="$(date -R -d "@$(git log -1 --format=%ct 2>/dev/null || date +%s)")"
printf 'varbdawn (%s) unstable; urgency=medium\n\n  * Release %s: https://github.com/budsft/varbdawn/releases/tag/v%s\n\n -- %s  %s\n' \
  "$debver" "$version" "$version" "$maintainer" "$date" | gzip -9n >"$doc/changelog.Debian.gz"

# Libraries, from the binary's symbols.
mkdir -p "$stage/shlibs/debian"
printf 'Source: varbdawn\n\nPackage: varbdawn\nArchitecture: any\n' >"$stage/shlibs/debian/control"
depends="$(cd "$stage/shlibs" && dpkg-shlibdeps -O -e"$pkg/usr/bin/varbdawn" | sed -n 's/^shlibs:Depends=//p')"
[[ -n "$depends" ]] || { echo "dpkg-shlibdeps found no dependencies" >&2; exit 1; }
# The compiled QML uses QQmlPrivate, which only works with the Qt it was built against. Qt exports
# that as public, so dpkg-shlibdeps can't tell; pin Qt the way Debian does for private API.
if [[ "$depends" != *qt6-declarative-private-abi* ]]; then
  abi="$(dpkg-query -W -f='${Provides}\n' 'libqt6qml6*' | grep -o 'qt6-declarative-private-abi (= [^)]*)' | head -n1)"
  [[ -n "$abi" ]] || { echo "no qt6-declarative-private-abi found" >&2; exit 1; }
  depends+=", $abi"
fi
# Loaded at run time (QML imports, the style, the SVG plugin).
for p in qtquick qtquick-controls qtquick-dialogs qtquick-layouts qtquick-window qtqml-workerscript org-kde-kirigami org-kde-desktop; do
  depends+=", qml6-module-$p"
done
depends+=", qt6-svg-plugins, hicolor-icon-theme"

install -d "$pkg/DEBIAN"
cat >"$pkg/DEBIAN/control" <<EOF
Package: varbdawn
Version: $debver
Architecture: $arch
Maintainer: $maintainer
Installed-Size: $(du -sk --exclude=DEBIAN "$pkg" | cut -f1)
Depends: $depends
Recommends: qt6-wayland, kf6-breeze-icon-theme, qt6-image-formats-plugins
Section: editors
Priority: optional
Homepage: https://github.com/budsft/varbdawn
Description: lightweight, Obsidian-compatible markdown editor
 Edits markdown notes, one per window, formatted as you type like Obsidian's
 Live Preview: headings, lists, tasks, callouts, footnotes, wikilinks and
 code blocks. Written in Rust with a Qt Quick UI.
EOF

mkdir -p "$out"
deb="$out/varbdawn_${debver}_${arch}.deb"
dpkg-deb --root-owner-group -Zxz --build "$pkg" "$deb" >/dev/null
echo "$deb"
