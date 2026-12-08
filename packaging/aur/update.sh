#!/usr/bin/env bash
# Point packaging/aur/PKGBUILD at a version and its source archive: sets the version and checksum,
# writes .SRCINFO and leaves the archive where `makepkg` looks for it.
#
#   packaging/aur/update.sh X.Y.Z varbdawn-X.Y.Z.tar.gz
#
# Run as a normal user (makepkg refuses root).
set -euo pipefail

version="${1:?usage: $0 X.Y.Z ARCHIVE}"
archive="$(realpath "${2:?usage: $0 X.Y.Z ARCHIVE}")"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || { echo "not a version: $version" >&2; exit 1; }
pkgver="${version//-/}" # 1.2.0-rc.1 -> 1.2.0rc.1, which pacman sorts before 1.2.0

cd "$(dirname "$0")"
here="$PWD/varbdawn-$version.tar.gz"
[[ "$archive" == "$here" ]] || cp "$archive" "$here"
sum="$(sha256sum "$here" | cut -d' ' -f1)"
# shellcheck disable=SC2016 # a literal $pkgver
[[ "$version" == "$pkgver" ]] && _version='$pkgver' || _version="$version"
sed -i \
  -e "s/^pkgver=.*/pkgver=$pkgver/" \
  -e "s/^pkgrel=.*/pkgrel=1/" \
  -e "s/^_version=[^ ]*/_version=$_version/" \
  -e "s/^sha256sums=.*/sha256sums=('$sum')/" \
  PKGBUILD
makepkg --printsrcinfo >.SRCINFO
echo "PKGBUILD -> $version (pkgver $pkgver, sha256 $sum)"
