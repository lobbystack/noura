#!/usr/bin/env bash
# Runs in scripts/linux-signing.Dockerfile's container. Makes
# the releases the imitation server publishes, and folders of files that
# replace a release's own, as someone who changed them would.
set -euo pipefail

# From 0.8.0 on, a release's .deb holds Noura's own key. Leave it out, so each
# package below has the test's key or none.
dpkg-deb -R /noura.deb /tmp/staged
rm -f /tmp/staged/usr/lib/noura/repository.asc
dpkg-deb --root-owner-group -b /tmp/staged /tmp/staged.deb > /dev/null

package() { /noura/scripts/package-linux.sh /tmp/staged.deb "$@"; }
sign() {
  NOURA_LINUX_REPO_PUBLIC_KEY="/keys/$1/repository.asc" \
    NOURA_LINUX_REPO_PRIVATE_KEY="$(cat "/keys/$1/private.asc")" \
    NOURA_LINUX_REPO_PASSPHRASE="$(cat "/keys/$1/passphrase")" \
    /noura/scripts/linux-repository.sh build "$2" "$3"
}
# Change one byte in the middle, so the size stays the same.
damage() {
  python3 - "$1" "$2" << 'EOF'
import sys
data = bytearray(open(sys.argv[1], "rb").read())
data[len(data) // 2] ^= 1
open(sys.argv[2], "wb").write(data)
EOF
}

NOURA_LINUX_REPO_PUBLIC_KEY=/none package 9.0.0 /releases/no-key
# The next version brings a new build of a plugin inside the app, so the test
# can tell which one a running Noura uses.
cp -a /tmp/staged /tmp/next
sed -i 's/^version = .*/version = "9.0.2"/' /tmp/next/usr/lib/noura/plugins/tasks/plugin.toml
dpkg-deb --root-owner-group -b /tmp/next /tmp/next.deb > /dev/null
for version in 9.0.1 9.0.2; do
  if [ "$version" = 9.0.2 ]; then package() { /noura/scripts/package-linux.sh /tmp/next.deb "$@"; }; fi
  NOURA_LINUX_REPO_PUBLIC_KEY=/keys/ours/repository.asc package "$version" "/releases/v$version"
  sign ours "/releases/v$version" "$version"
done

cd /releases
mkdir changed-index changed-list changed-package other-key
for file in InRelease Release repomd.xml noura.db; do
  damage "v9.0.2/$file" "changed-index/$file"
done
for file in Packages Packages.gz primary.xml.gz; do
  damage "v9.0.2/$file" "changed-list/$file"
done
for file in v9.0.2/*.deb v9.0.2/*.rpm v9.0.2/*.pkg.tar.zst; do
  damage "$file" "changed-package/${file##*/}"
done
# The same packages and valid indexes, signed by a key nobody trusts.
cp v9.0.2/*.deb v9.0.2/*.rpm v9.0.2/*.pkg.tar.zst other-key/
sign other other-key 9.0.2

# A release after the key was replaced: both keys are public, and the new one
# signs.
mkdir new-key
cp v9.0.2/*.deb v9.0.2/*.rpm v9.0.2/*.pkg.tar.zst new-key/
cat /keys/ours/repository.asc /keys/other/repository.asc > /tmp/both.asc
NOURA_LINUX_REPO_PUBLIC_KEY=/tmp/both.asc \
  NOURA_LINUX_REPO_PRIVATE_KEY="$(cat /keys/other/private.asc)" \
  NOURA_LINUX_REPO_PASSPHRASE="$(cat /keys/other/passphrase)" \
  /noura/scripts/linux-repository.sh build new-key 9.0.2
for name in ours other; do
  gpg --batch --quiet --with-colons --show-keys "/keys/$name/repository.asc" |
    awk -F: '$1 == "fpr" { print $10; exit }' > "fingerprint-$name"
done
# The name the release workflow gives the file people download.
for version in 9.0.1 9.0.2; do
  cp "v$version/noura-$version-1.x86_64.rpm" "v$version/Noura-Linux.rpm"
done
chmod -R a+rX /releases
