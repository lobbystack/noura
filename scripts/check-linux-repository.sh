#!/usr/bin/env bash
# Check the Linux repository files of a release with the public key alone:
# every signature, and that each index names the package beside it by its
# checksum. The release's other files may sit in the same folder.
#
# Usage: scripts/check-linux-repository.sh <folder> <version>
#
# NOURA_LINUX_REPO_PUBLIC_KEY names another public key file, for tests.
# Needs gpg and gpgv.
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "Usage: $0 <folder> <version>" >&2
  exit 2
fi
root="$(cd "$(dirname "$0")/.." && pwd)"
public_key="${NOURA_LINUX_REPO_PUBLIC_KEY:-$root/apps/desktop/packaging/linux/repository.asc}"
version="$2"
cd "$1"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
gpg --batch --homedir "$work" --quiet --dearmor --output "$work/public.gpg" < "$public_key"

fail() {
  echo "::error::$1" >&2
  exit 1
}
signed() {
  gpgv --quiet --keyring "$work/public.gpg" "$@" 2> "$work/gpgv" || {
    cat "$work/gpgv" >&2
    fail "The Linux repository's ${*: -1} is missing or isn't signed by $(basename "$public_key")."
  }
}
sum() { sha256sum "$1" | cut -d ' ' -f 1; }

deb="noura_${version}_amd64.deb"
rpm="noura-$version-1.x86_64.rpm"
arch="noura-$version-1-x86_64.pkg.tar.zst"
files=(InRelease Release Release.gpg Packages Packages.gz
  repomd.xml repomd.xml.asc repomd.xml.key primary.xml.gz filelists.xml.gz other.xml.gz
  noura.db noura.db.sig noura.files noura.files.sig "$arch.sig" noura.asc
  "$deb" "$rpm" "$arch")
for file in "${files[@]}"; do
  [ -s "$file" ] || fail "The Linux repository lacks $file."
  # GitHub renames an asset with any other character, and the indexes would
  # then name a file that isn't there.
  [[ "$file" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || fail "GitHub would rename $file."
done

# People import these two by hand.
for file in noura.asc repomd.xml.key; do
  cmp -s "$public_key" "$file" || fail "$file isn't $(basename "$public_key")."
done

signed --output "$work/Release" InRelease
diff "$work/Release" Release || fail "InRelease and Release differ."
signed Release.gpg Release
for index in Packages Packages.gz; do
  grep -Eq "^ $(sum "$index") +[0-9]+ $index\$" Release || fail "Release doesn't match $index."
done
grep -qx "Filename: deb/v$version/$deb" Packages || fail "Packages doesn't name $deb."
grep -qx "SHA256: $(sum "$deb")" Packages || fail "Packages doesn't match $deb."

signed repomd.xml.asc repomd.xml
for index in primary.xml.gz filelists.xml.gz other.xml.gz; do
  grep -q ">$(sum "$index")<" repomd.xml || fail "repomd.xml doesn't match $index."
done
gzip -dc primary.xml.gz > "$work/primary.xml"
grep -q "href=\"$rpm\"\|href=\"v$version/$rpm\"" "$work/primary.xml" || fail "primary.xml.gz doesn't name $rpm."
grep -q ">$(sum "$rpm")<" "$work/primary.xml" || fail "primary.xml.gz doesn't match $rpm."

for file in noura.db noura.files "$arch"; do signed "$file.sig" "$file"; done
tar -xzOf noura.db "noura-$version-1/desc" > "$work/desc"
grep -qx "$arch" "$work/desc" || fail "noura.db doesn't name $arch."
grep -qx "$(sum "$arch")" "$work/desc" || fail "noura.db doesn't match $arch."
tar -xzOf noura.files "noura-$version-1/desc" | cmp -s - "$work/desc" || fail "noura.files doesn't match noura.db."

echo "The Linux repository files for $version match and are signed."
