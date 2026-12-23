#!/usr/bin/env bash
# Run scripts/linux-repository.sh in a container that has no network and holds
# only the pinned tools in scripts/linux-signing.Dockerfile. The release's
# sign-linux job runs this on a computer where nothing was compiled, so only
# those tools and the scripts below ever see the repository key.
#
# Usage: scripts/sign-linux-release.sh build-image
#        scripts/sign-linux-release.sh check-key
#        scripts/sign-linux-release.sh build <folder> <version>
#
# The last two read the key as scripts/linux-repository.sh does. Needs Docker.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
image=noura-linux-signing

if [ "${1:-}" = build-image ]; then
  exec docker build --platform linux/amd64 --tag "$image" - < "$root/scripts/linux-signing.Dockerfile"
fi

options=(--rm --network none --cap-drop ALL --security-opt no-new-privileges
  --platform linux/amd64 --user "$(id -u):$(id -g)" --env HOME=/tmp
  --env NOURA_LINUX_REPO_PRIVATE_KEY --env NOURA_LINUX_REPO_PASSPHRASE
  --volume "$root:/noura:ro")
if [ -n "${NOURA_LINUX_REPO_PUBLIC_KEY:-}" ]; then
  options+=(--volume "$NOURA_LINUX_REPO_PUBLIC_KEY:/repository.asc:ro"
    --env NOURA_LINUX_REPO_PUBLIC_KEY=/repository.asc)
fi
case "${1:-}:$#" in
  check-key:1) docker run "${options[@]}" "$image" /noura/scripts/linux-repository.sh check-key ;;
  build:3)
    docker run "${options[@]}" --volume "$(cd "$2" && pwd):/packages" "$image" \
      /noura/scripts/linux-repository.sh build /packages "$3"
    ;;
  *)
    sed -n 's/^# \(Usage:\)/\1/p; s/^#  \( *scripts\)/ \1/p' "$0" >&2
    exit 2
    ;;
esac
