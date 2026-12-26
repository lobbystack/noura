#!/usr/bin/env bash
# Create the OpenPGP key that signs Noura's Linux repositories, in a new
# folder outside this repository. docs/releasing.md says where each file goes.
#
# It's one RSA 4096 key that only signs, without subkeys: every apt, rpm and
# pacman Noura supports accepts that. It never expires, because installed
# copies couldn't fetch its replacement once it had.
#
# Usage: scripts/create-linux-repository-key.sh <new folder>
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "Usage: $0 <new folder>" >&2
  exit 2
fi
folder="$1"
if [ -e "$folder" ]; then
  echo "$folder already exists. Name a new folder, so no key is overwritten." >&2
  exit 1
fi
umask 077
mkdir -p "$folder"
folder="$(cd "$folder" && pwd -P)"
root="$(cd "$(dirname "$0")/.." && pwd -P)"
case "$folder/" in
  "$root"/*)
    rmdir "$folder"
    echo "Name a folder outside this repository, so nobody commits the private key." >&2
    exit 1
    ;;
esac

# gpg-agent's socket needs a short path, which $TMPDIR on macOS isn't.
GNUPGHOME="$(mktemp -d /tmp/noura-key.XXXXXX)"
export GNUPGHOME
trap 'gpgconf --kill all; rm -rf "$GNUPGHOME"' EXIT

openssl rand -hex 32 | tr -d '\n' > "$folder/passphrase"
secret=(gpg --batch --quiet --pinentry-mode loopback --passphrase-file "$folder/passphrase")
"${secret[@]}" --quick-generate-key 'Noura Linux packages <hello@noura.app>' rsa4096 sign never
fingerprint="$(gpg --batch --with-colons --list-keys | awk -F: '$1 == "fpr" { print $10; exit }')"
gpg --batch --armor --export "$fingerprint" > "$folder/repository.asc"
"${secret[@]}" --armor --export-secret-keys "$fingerprint" > "$folder/private.asc"
cp "$GNUPGHOME/openpgp-revocs.d/$fingerprint.rev" "$folder/revocation.asc"

echo "Fingerprint: $fingerprint"
echo "$folder holds:"
echo "  repository.asc  The public key. Commit it as apps/desktop/packaging/linux/repository.asc."
echo "  private.asc     The private key, for the NOURA_LINUX_REPO_PRIVATE_KEY secret."
echo "  passphrase      Its passphrase, for the NOURA_LINUX_REPO_PASSPHRASE secret."
echo "  revocation.asc  A certificate that withdraws the key if someone else gets it."
echo "docs/releasing.md has the commands. Back up the folder before you use the key."
