#!/usr/bin/env bash
# Make the .deb, the .rpm and the Arch package from the files cargo-packager
# staged in its own .deb, so all three hold the same binary. The .deb this
# writes has the same name as cargo-packager's and may replace it.
#
# When apps/desktop/packaging/linux/repository.asc exists, the packages hold
# that public key, and the .deb and the .rpm add Noura's repository when they
# are first installed. Without it they add nothing.
#
# Usage: scripts/package-linux.sh <cargo-packager .deb> <version> <output folder>
#
# NOURA_LINUX_REPO_PUBLIC_KEY names another public key file, for tests.
# Needs bsdtar, from Ubuntu's libarchive-tools package.
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "Usage: $0 <cargo-packager .deb> <version> <output folder>" >&2
  exit 2
fi
staged_deb="$(realpath "$1")"
version="$2"
mkdir -p "$3"
output="$(realpath "$3")"

cd "$(dirname "$0")/.."
packaging="$PWD/apps/desktop/packaging/linux"
public_key="${NOURA_LINUX_REPO_PUBLIC_KEY:-$packaging/repository.asc}"

# GitHub renames an asset whose name holds "~" or "+", and the package
# managers each sort a version with a suffix differently.
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "::error::Linux packages need a version such as 1.2.3, not '$version'." >&2
  exit 1
fi

nfpm_version=2.49.2
case "$(uname -m)" in
  x86_64)
    arch=amd64
    nfpm_arch=x86_64
    nfpm_sum=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
    ;;
  aarch64)
    arch=arm64
    nfpm_arch=arm64
    nfpm_sum=c8fbda66464c76d0dff238ac6edbca5d818c14b333a10611f7dd9a492b7cefde
    ;;
  *)
    echo "No nfpm for $(uname -m)." >&2
    exit 1
    ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Check the archive every time, so a changed copy in the cache never runs.
cache="${XDG_CACHE_HOME:-$HOME/.cache}/noura-packaging"
archive="$cache/nfpm_${nfpm_version}_$nfpm_arch.tar.gz"
mkdir -p "$cache" "$work/nfpm" "$work/deb" "$work/stage" "$work/out"
if ! echo "$nfpm_sum  $archive" | sha256sum --check --status 2> /dev/null; then
  curl -fsSL --retry 3 -o "$archive.part" \
    "https://github.com/goreleaser/nfpm/releases/download/v$nfpm_version/nfpm_${nfpm_version}_Linux_$nfpm_arch.tar.gz"
  echo "$nfpm_sum  $archive.part" | sha256sum --check --quiet
  mv "$archive.part" "$archive"
fi
tar -xzf "$archive" -C "$work/nfpm" nfpm

bsdtar -xf "$staged_deb" -C "$work/deb"
bsdtar -xf "$work"/deb/data.tar.* -C "$work/stage"

# nfpm.yaml lists what the packages hold. Stop when cargo-packager stages
# something it doesn't know, which would otherwise go missing.
unknown="$(cd "$work/stage" && find . -type f \
  ! -path ./usr/bin/noura ! -path './usr/lib/noura/*' \
  ! -path ./usr/share/applications/noura.desktop \
  ! -path './usr/share/icons/hicolor/*/apps/noura.png')"
if [ -n "$unknown" ]; then
  echo "::error::apps/desktop/packaging/linux/nfpm.yaml doesn't list these files: $unknown" >&2
  exit 1
fi

if [ -f "$public_key" ]; then
  if grep -q 'PRIVATE KEY' "$public_key"; then
    echo "::error::$public_key holds a private key." >&2
    exit 1
  fi
  install -m 0644 "$public_key" "$work/stage/usr/lib/noura/repository.asc"
else
  echo "There's no Linux repository key, so the packages add no repository."
fi

# nfpm.yaml names the packages' scripts from here, the repository's root.
export NOURA_PACKAGE_ARCH="$arch" NOURA_PACKAGE_VERSION="$version" \
  NOURA_PACKAGE_STAGE="$work/stage"
for packager in deb rpm archlinux; do
  "$work/nfpm/nfpm" package --config "$packaging/nfpm.yaml" \
    --packager "$packager" --target "$work/out/"
done
mv -f "$work"/out/* "$output/"
