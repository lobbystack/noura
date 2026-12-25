#!/usr/bin/env bash
# Prove that an installed Noura updates with the system, in a clean x86_64
# container for each distribution. The containers reach an imitation of
# noura.app and GitHub, with a throwaway key, so this publishes nothing.
#
# It relabels one published .deb as versions 9.0.1 and 9.0.2 and compiles
# nothing. Run it by hand after a change to the Linux packages, the
# repositories or apps/website/static/_redirects.
#
# Usage: scripts/test-linux-repositories.sh [--deb <file>] [--work <folder>] [name...]
#   --deb   A .deb that cargo-packager or a release made. Without it, the
#           latest release's Noura-Linux.deb is downloaded.
#   --work  Keep the packages and each distribution's log here. A later run
#           with the same folder reuses the packages.
#   name    ubuntu-22.04 ubuntu-24.04 debian-12 debian-13 fedora opensuse arch
#
# Needs Docker, openssl, gpg and curl, about 2 GB for the packages, and up to
# 2 GB for each distribution while it runs.
set -euo pipefail

cd "$(dirname "$0")/.."
root="$PWD"
deb=''
work=''
names=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --deb) deb="$2"; shift 2 ;;
    --work) work="$2"; shift 2 ;;
    -*) echo "Unknown option: $1" >&2; exit 2 ;;
    *) names+=("$1"); shift ;;
  esac
done
[ "${#names[@]}" -gt 0 ] ||
  names=(ubuntu-22.04 ubuntu-24.04 debian-12 debian-13 fedora opensuse arch)

prefix="noura-repository-test-$$"
# The server's state and certificate belong to this run alone.
temporary="$(mktemp -d)"
cleanup() {
  docker rm -f "$prefix-server" "$prefix-client" > /dev/null 2>&1 || true
  docker network rm "$prefix" > /dev/null 2>&1 || true
  docker image ls -q "$prefix" | sort -u | while read -r image; do
    docker image rm -f "$image" > /dev/null 2>&1 || true
  done
  rm -rf "$temporary"
}
trap cleanup EXIT
temporary="$(cd "$temporary" && pwd -P)"
mkdir -p "$temporary/state" "$temporary/tls" "${work:=$temporary/work}/logs" "$work/cache"
work="$(cd "$work" && pwd -P)"

# `docker build` pulls by platform without changing the tags this computer
# already has, which `docker run --platform` does.
image() {
  docker build --quiet --platform "$2" --tag "$prefix:$1" "${@:4}" - <<< "$3" > /dev/null
}

if [ ! -f "$work/releases/ready" ]; then
  echo "Making the packages."
  rm -rf "$work/releases" "$work/keys"
  mkdir -p "$work/releases" "$work/keys"
  if [ -z "$deb" ]; then
    deb="$work/Noura-Linux.deb"
    curl -fsSL --retry 3 -o "$deb" \
      https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.deb
  fi
  deb="$(cd "$(dirname "$deb")" && pwd -P)/$(basename "$deb")"
  for name in ours other; do
    scripts/create-linux-repository-key.sh "$work/keys/$name" > /dev/null
  done
  # The release signs with this image's tools too. curl fetches nfpm.
  scripts/sign-linux-release.sh build-image
  image tools linux/amd64 'FROM noura-linux-signing
RUN apt-get -qq -o Acquire::https::Verify-Peer=false update && \
  apt-get -qq -o Acquire::https::Verify-Peer=false install -y --no-install-recommends ca-certificates curl'
  docker run --rm --platform linux/amd64 -v "$root:/noura:ro" -v "$deb:/noura.deb:ro" \
    -v "$work/releases:/releases" -v "$work/keys:/keys:ro" -v "$work/cache:/cache" \
    -e XDG_CACHE_HOME=/cache "$prefix:tools" \
    bash /noura/scripts/linux-repository-test/make-releases.sh
  touch "$work/releases/ready"
fi

openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj '/CN=Noura repository test' \
  -addext 'subjectAltName=DNS:noura.app,DNS:github.com,DNS:release-assets.githubusercontent.com' \
  -keyout "$temporary/tls/key.pem" -out "$temporary/tls/cert.pem" 2> /dev/null

docker network create "$prefix" > /dev/null
docker run -d --name "$prefix-server" --network "$prefix" -p 127.0.0.1::443 \
  --network-alias noura.app --network-alias github.com \
  --network-alias release-assets.githubusercontent.com \
  -v "$root/scripts/linux-repository-test/server.py:/server.py:ro" \
  -v "$root/apps/website/static/_redirects:/redirects:ro" \
  -v "$temporary/tls:/tls:ro" -v "$work/releases:/releases:ro" -v "$temporary/state:/state:ro" \
  python:3.14-alpine python3 /server.py > /dev/null
port="$(docker port "$prefix-server" 443/tcp | head -n 1)"
echo "Checking the addresses, as a release does."
.github/scripts/check-linux-redirects.sh --retry-connrefused --cacert "$temporary/tls/cert.pem" \
  --connect-to "noura.app:443:$port"

failed=()
for name in "${names[@]}"; do
  # Debian and Ubuntu images come without certificates, and a slim image
  # leaves out nothing else the test needs.
  trust='COPY --from=certificate /cert.pem'
  case "$name" in
    ubuntu-* | debian-*)
      dockerfile="FROM ${name/-/:}
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends ca-certificates
$trust /usr/local/share/ca-certificates/test.crt
RUN update-ca-certificates"
      ;;
    fedora)
      dockerfile="FROM fedora:latest
$trust /etc/pki/ca-trust/source/anchors/test.pem
RUN update-ca-trust"
      ;;
    opensuse)
      dockerfile="FROM opensuse/tumbleweed:latest
$trust /etc/pki/trust/anchors/test.pem
RUN update-ca-certificates"
      ;;
    arch)
      dockerfile="FROM archlinux:latest
$trust /etc/ca-certificates/trust-source/anchors/test.crt
RUN update-ca-trust"
      ;;
    *)
      echo "Unknown distribution: $name" >&2
      exit 2
      ;;
  esac
  echo "Testing $name."
  log="$work/logs/$name.log"
  docker build --quiet --pull --platform linux/amd64 --tag "$prefix:$name" \
    --build-context "certificate=$temporary/tls" -f - "$root/scripts/linux-repository-test" \
    <<< "$dockerfile" > /dev/null
  if docker run --rm --name "$prefix-client" --platform linux/amd64 --network "$prefix" \
    -v "$work/releases:/files:ro" -v "$temporary/state:/state" \
    -v "$root/scripts/linux-repository-test/client.sh:/client.sh:ro" \
    -v "$root/apps/website/src/content/docs/getting-started/quickstart.md:/quickstart.md:ro" \
    "$prefix:$name" bash /client.sh > "$log" 2>&1; then
    grep '^PASS' "$log" | sed "s/^/  /"
  else
    failed+=("$name")
    tail -n 40 "$log"
    echo "::error::$name failed. $log has the whole run."
  fi
  docker image rm -f "$prefix:$name" > /dev/null
done
docker logs "$prefix-server" > "$work/logs/server.log" 2>&1

if [ "${#failed[@]}" -gt 0 ]; then
  echo "Failed: ${failed[*]}"
  exit 1
fi
echo "Passed: ${names[*]}"
