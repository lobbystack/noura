#!/usr/bin/env bash
# Installs Ubuntu packages from the Ubuntu archive alone. The hosted
# runners' images also list other vendors' repositories, such as
# packages.microsoft.com, and `apt-get update` fails when one of them
# refuses, as one did with a 403 on 2026-12-12. Nothing CI installs comes
# from them, so the update and the install read the Ubuntu sources only,
# and they install what they did before.
#
# Usage: scripts/apt-install.sh <package>...
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "usage: $0 <package>..." >&2
  exit 2
fi

parts="$(mktemp -d)"
trap 'rm -rf "$parts"' EXIT
# Ubuntu 24.04 and later list the archive in ubuntu.sources, and 22.04 in
# sources.list.
if [ -f /etc/apt/sources.list.d/ubuntu.sources ]; then
  cp /etc/apt/sources.list.d/ubuntu.sources "$parts/"
fi
list=/dev/null
if grep -qsE '^[[:space:]]*deb[[:space:]]' /etc/apt/sources.list; then
  list=/etc/apt/sources.list
fi
if [ "$list" = /dev/null ] && [ ! -e "$parts/ubuntu.sources" ]; then
  echo "No Ubuntu archive is listed in /etc/apt." >&2
  exit 1
fi

options=(-o "Dir::Etc::SourceList=$list" -o "Dir::Etc::SourceParts=$parts")
sudo apt-get "${options[@]}" update
sudo apt-get "${options[@]}" install -y "$@"
