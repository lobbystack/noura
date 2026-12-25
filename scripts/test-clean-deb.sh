#!/usr/bin/env bash
# Install the .deb in clean x86_64 containers, with nothing but the packages
# it requires, and open it there with --smoke. Everything a test usually adds,
# such as a display server, could bring a library the .deb forgot to name, so
# the display runs outside the container.
#
# Usage: scripts/test-clean-deb.sh <file.deb> <plugin files> [name...]
#   plugin files  The folder scripts/build-shipped-plugins.sh wrote,
#                 apps/desktop/packaging/plugin-downloads.
#   name          debian-12 debian-13 ubuntu-22.04 ubuntu-24.04
#
# Needs Linux, Docker and Xvfb.
set -euo pipefail

deb="$(realpath "${1:?usage: test-clean-deb.sh <file.deb> <plugin files> [name...]}")"
plugins="$(realpath "${2:?usage: test-clean-deb.sh <file.deb> <plugin files> [name...]}")"
shift 2
names=("$@")
[ "${#names[@]}" -gt 0 ] || names=(debian-12 debian-13 ubuntu-22.04 ubuntu-24.04)

display=:97
Xvfb "$display" -screen 0 1280x800x24 -ac > /dev/null 2>&1 &
server=$!
trap 'kill "$server" 2> /dev/null || true' EXIT
for _ in $(seq 20); do
  if [ -S "/tmp/.X11-unix/X${display#:}" ]; then break; fi
  sleep 0.5
done
[ -S "/tmp/.X11-unix/X${display#:}" ] || { echo "Xvfb didn't start." >&2; exit 1; }

failed=()
for name in "${names[@]}"; do
  echo "Opening the .deb on a clean $name."
  # X11 shares memory with its clients, which needs the display's IPC.
  if report="$(docker run --rm --pull always --quiet --platform linux/amd64 --ipc host \
    -v "$deb:/noura.deb:ro" -v "$plugins:/plugin-files:ro" -v /tmp/.X11-unix:/tmp/.X11-unix \
    -e DISPLAY="$display" -e DEBIAN_FRONTEND=noninteractive "${name/-/:}" bash -c '
      set -e
      apt-get update -qq
      apt-get install -y -qq --no-install-recommends /noura.deb > /tmp/install.log 2>&1 ||
        { cat /tmp/install.log; exit 1; }
      RUST_LOG=info timeout 180 noura --smoke --plugin-files /plugin-files
    ' 2>&1)" && grep -q "drew its first window\." <<< "$report"; then
    echo "PASS $name opened Noura's window"
  else
    failed+=("$name")
    tail -n 60 <<< "$report"
    echo "FAIL $name didn't open Noura's window"
  fi
done
if [ "${#failed[@]}" -gt 0 ]; then
  echo "::error::The .deb doesn't open on: ${failed[*]}"
  exit 1
fi
