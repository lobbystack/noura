#!/usr/bin/env bash
# Turn a folder that holds Noura's .deb, .rpm and Arch package into the files
# a GitHub release needs to serve as an apt, a dnf and zypper, and a pacman
# repository. It signs the .rpm in place and writes the signed indexes and the
# public key beside it. apps/website/static/_redirects maps the addresses
# under noura.app/linux to these files.
#
# Usage: scripts/linux-repository.sh check-key
#        scripts/linux-repository.sh build <folder> <version>
#
# Both read NOURA_LINUX_REPO_PRIVATE_KEY, the armored private key, and
# NOURA_LINUX_REPO_PASSPHRASE. check-key signs a scratch file with them and
# fails unless apps/desktop/packaging/linux/repository.asc verifies it.
# NOURA_LINUX_REPO_PUBLIC_KEY names another public key file, for tests.
#
# check-key needs gpg and gpgv. build also needs apt-ftparchive, createrepo_c,
# rpmsign, bsdtar and python3.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
public_key="${NOURA_LINUX_REPO_PUBLIC_KEY:-$root/apps/desktop/packaging/linux/repository.asc}"

fail() {
  echo "::error::$1 docs/releasing.md explains the Linux repository key." >&2
  exit 1
}

command="${1:-}"
case "$command:$#" in
  check-key:1) ;;
  build:3)
    folder="$(cd "$2" && pwd)"
    version="$3"
    ;;
  *)
    sed -n 's/^# \(Usage:\)/\1/p; s/^#  \( *scripts\)/ \1/p' "$0" >&2
    exit 2
    ;;
esac

[ -f "$public_key" ] || fail "There's no public key at $public_key."
missing=()
for name in NOURA_LINUX_REPO_PRIVATE_KEY NOURA_LINUX_REPO_PASSPHRASE; do
  [ -n "${!name:-}" ] || missing+=("$name")
done
[ "${#missing[@]}" -eq 0 ] ||
  fail "The repository holds a Linux repository key, but these secrets are missing: ${missing[*]}."

umask 077
GNUPGHOME="$(mktemp -d /tmp/noura-repository.XXXXXX)"
export GNUPGHOME
trap 'gpgconf --kill all; rm -rf "$GNUPGHOME"' EXIT
passphrase="$GNUPGHOME/passphrase"
printf '%s' "$NOURA_LINUX_REPO_PASSPHRASE" > "$passphrase"
loopback=(--pinentry-mode loopback --passphrase-file "$passphrase")

gpg --batch --quiet "${loopback[@]}" --import <<<"$NOURA_LINUX_REPO_PRIVATE_KEY" ||
  fail "gpg can't read NOURA_LINUX_REPO_PRIVATE_KEY."
unset NOURA_LINUX_REPO_PRIVATE_KEY NOURA_LINUX_REPO_PASSPHRASE
fingerprint="$(gpg --batch --with-colons --list-secret-keys |
  awk -F: '$1 == "fpr" { print $10; exit }')"
sign=(gpg --batch --yes --quiet "${loopback[@]}" --local-user "$fingerprint" --digest-algo SHA512)

# Check the way a computer will: with the committed public key alone.
gpg --batch --yes --dearmor --output "$GNUPGHOME/public.gpg" < "$public_key" ||
  fail "gpg can't read $public_key."
echo noura > "$GNUPGHOME/probe"
"${sign[@]}" --detach-sign --output "$GNUPGHOME/probe.sig" "$GNUPGHOME/probe" ||
  fail "NOURA_LINUX_REPO_PRIVATE_KEY can't sign: NOURA_LINUX_REPO_PASSPHRASE is wrong, or the key has expired."
gpgv --quiet --keyring "$GNUPGHOME/public.gpg" "$GNUPGHOME/probe.sig" "$GNUPGHOME/probe" ||
  fail "NOURA_LINUX_REPO_PRIVATE_KEY ($fingerprint) isn't the key in $(basename "$public_key"), or that key has expired."
echo "The Linux repository key $fingerprint signs."
[ "$command" = build ] || exit 0

umask 022
cd "$folder"
one() {
  local matches=("$@")
  if [ "${#matches[@]}" -ne 1 ] || [ ! -f "${matches[0]}" ]; then
    echo "::error::Expected one package in $folder, found: ${matches[*]}" >&2
    exit 1
  fi
  printf '%s' "${matches[0]}"
}
deb="$(one ./*.deb)"
rpm="$(one ./*.rpm)"
arch="$(one ./*.pkg.tar.zst)"

# apt and dnf keep an index for hours, so theirs name the package's own
# release. The package they ask for stays there after the next release.
release="v$version"

echo "Writing the apt index."
work="$GNUPGHOME/apt"
mkdir "$work"
apt-ftparchive -o APT::FTPArchive::MD5=false -o APT::FTPArchive::SHA1=false packages "$deb" |
  sed "s|^Filename: \(\./\)*|Filename: deb/$release/|" > "$work/Packages"
gzip -9n --keep "$work/Packages"
# apt warns unless the code name matches the packages' "Suites: deb/", and asks
# people to confirm when one of these values changes. Leave them as they are.
apt-ftparchive -o APT::FTPArchive::Release::Origin=Noura \
  -o APT::FTPArchive::Release::Label=Noura \
  -o APT::FTPArchive::Release::Suite=stable \
  -o APT::FTPArchive::Release::Codename=deb \
  -o APT::FTPArchive::Release::Architectures="$(sed -n 's/^Architecture: //p' "$work/Packages")" \
  -o APT::FTPArchive::MD5=false -o APT::FTPArchive::SHA1=false \
  release "$work" > "$GNUPGHOME/Release"
cp "$work/Packages" "$work/Packages.gz" "$GNUPGHOME/Release" .
"${sign[@]}" --clearsign --output InRelease Release
"${sign[@]}" --armor --detach-sign --output Release.gpg Release

echo "Signing the .rpm and writing its index."
# Ubuntu's rpm looks for a gpg2 it doesn't ship.
rpmsign --define "__gpg $(command -v gpg)" \
  --define "_gpg_name $fingerprint" --define "_gpg_digest_algo sha512" \
  --define "_gpg_sign_cmd_extra_args ${loopback[*]}" --addsign "$rpm" > /dev/null
rpm --dbpath "$GNUPGHOME/rpmdb" --import "$public_key"
rpm --dbpath "$GNUPGHOME/rpmdb" --checksig --verbose "$rpm"
work="$GNUPGHOME/rpm"
mkdir "$work"
cp "$rpm" "$work/"
createrepo_c --quiet --no-database --simple-md-filenames --checksum sha256 \
  --location-prefix "$release" "$work"
cp "$work"/repodata/* .
"${sign[@]}" --armor --detach-sign --output repomd.xml.asc repomd.xml
# zypper looks for the key here.
install -m 0644 "$public_key" repomd.xml.key

echo "Writing the pacman database."
"$root/scripts/pacman-database.py" noura "$arch" .
for file in "$arch" noura.db noura.files; do
  "${sign[@]}" --detach-sign --output "$file.sig" "$file"
done
# People add this key to pacman's keyring.
install -m 0644 "$public_key" noura.asc

"$root/scripts/check-linux-repository.sh" . "$version"
