#!/usr/bin/env bash
# Check that a .zsync file describes an AppImage: its size, its SHA-1, and
# the stable name both files have in a release, Noura-Linux.AppImage.
#
# Usage: scripts/check-appimage-zsync.sh <AppImage> <.zsync file>
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "Usage: $0 <AppImage> <.zsync file>" >&2
  exit 2
fi
appimage="$1"
zsync="$2"

for file in "$appimage" "$zsync"; do
  if [ ! -s "$file" ]; then
    echo "::error::$file is missing or empty." >&2
    exit 1
  fi
done

# Text lines come first, then an empty line and the binary block checksums.
header="$(LC_ALL=C sed -n -e '/^$/q' -e p "$zsync" | tr -d '\0')"
expect() {
  local actual
  actual="$(sed -n "s/^$1: //p" <<<"$header")"
  if [ "$actual" != "$2" ]; then
    echo "::error::$(basename "$zsync") has $1 '$actual' instead of '$2'." >&2
    exit 1
  fi
}
expect Filename Noura-Linux.AppImage
expect URL Noura-Linux.AppImage
expect Length "$(wc -c < "$appimage" | tr -d ' ')"
expect SHA-1 "$(sha1sum "$appimage" | cut -d ' ' -f 1)"
echo "$(basename "$zsync") matches $(basename "$appimage")."
