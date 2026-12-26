#!/usr/bin/env bash
# Check the .deb, the .rpm and the Arch package scripts/package-linux.sh made:
# they hold the same files, the app needs only what each distribution has
# (scripts/check-linux-binary.sh), the .deb says who maintains it, and Noura's
# repository goes in only with its public key. Then sign copies of them with a
# throwaway key and check the repositories a release would publish.
#
# scripts/check-desktop-packages.sh runs this after it installs the .deb.
# scripts/test-linux-repositories.sh tries the updates themselves.
#
# Usage: scripts/check-linux-packages.sh <folder> <version>
# Needs what scripts/linux-repository.sh does.
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "Usage: $0 <folder> <version>" >&2
  exit 2
fi
folder="$(cd "$1" && pwd)"
version="$2"
cd "$(dirname "$0")/.."

fail() {
  echo "::error::$1" >&2
  exit 1
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
deb="$folder/noura_${version}_amd64.deb"
rpm="$folder/noura-$version-1.x86_64.rpm"
arch="$folder/noura-$version-1-x86_64.pkg.tar.zst"
mkdir "$work"/{deb,rpm,arch,repository}
dpkg-deb --extract "$deb" "$work/deb"
bsdtar -xf "$rpm" -C "$work/rpm"
bsdtar -xf "$arch" -C "$work/arch" usr
for other in rpm arch; do
  diff -r "$work/deb" "$work/$other" || fail "The .deb and the $other package hold different files."
done

scripts/check-linux-binary.sh "$work/deb/usr/bin/noura"

maintainer="$(dpkg-deb --field "$deb" Maintainer)"
[ "$maintainer" = 'Noura <hello@noura.app>' ] || fail "The .deb has the maintainer '$maintainer'."
if [ "$(dpkg-deb --field "$deb" Description | wc -l)" -lt 2 ]; then
  fail "The .deb has no long description."
fi

public_key=apps/desktop/packaging/linux/repository.asc
entry=/etc/apt/sources.list.d/noura.sources
if [ -f "$public_key" ]; then
  cmp "$public_key" "$work/deb/usr/lib/noura/repository.asc" ||
    fail "The packages don't hold the repository's public key."
  [ -f "$entry" ] || fail "The installed .deb didn't add its repository."
else
  [ ! -e "$work/deb/usr/lib/noura/repository.asc" ] || fail "The packages hold an unknown key."
  [ ! -e "$entry" ] || fail "The .deb added a repository without a key."
fi

scripts/create-linux-repository-key.sh "$work/key" > /dev/null
cp "$deb" "$rpm" "$arch" "$work/repository/"
NOURA_LINUX_REPO_PUBLIC_KEY="$work/key/repository.asc" \
  NOURA_LINUX_REPO_PRIVATE_KEY="$(cat "$work/key/private.asc")" \
  NOURA_LINUX_REPO_PASSPHRASE="$(cat "$work/key/passphrase")" \
  scripts/linux-repository.sh build "$work/repository" "$version"
