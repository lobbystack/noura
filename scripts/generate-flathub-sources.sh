#!/usr/bin/env bash
# Generate Flathub's offline `cargo-sources.json` from Cargo.lock using
# flatpak/flatpak-builder-tools pinned to a verified commit.
#
# Usage: scripts/generate-flathub-sources.sh [output-path]
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$repo_root/apps/desktop/packaging/flathub/cargo-sources.json}"
tools_commit="9d86d336a39b9af38b86f114b6ce5820fe260f91"
generator_url="https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/${tools_commit}/cargo/flatpak-cargo-generator.py"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

generator="$work/flatpak-cargo-generator.py"
curl -fsSL "$generator_url" -o "$generator"
mkdir -p "$(dirname "$out")"

if command -v uv >/dev/null 2>&1; then
  uv run --no-project --with aiohttp --with tomlkit python3 "$generator" \
    "$repo_root/Cargo.lock" -o "$out"
else
  python3 "$generator" "$repo_root/Cargo.lock" -o "$out"
fi
