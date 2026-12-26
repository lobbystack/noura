#!/usr/bin/env bash
# Build the plugins Noura makes, as optimized WebAssembly components, into
# apps/desktop/packaging:
#
#   plugins/<id>/                       Calendar and Tasks, which every
#                                       package holds. cargo-packager copies
#                                       the folder into the app's resources.
#   plugin-downloads/<id>.noura-plugin.zip  Each of the others, which people
#                                       download from the release when they
#                                       add it.
#   plugin-downloads/plugin-files.txt   The size and SHA-256 of each of those
#                                       files. The app is built with this list
#                                       and takes no other file.
#
# A release runs this once and gives the same files to every platform's
# build, so the hashes in each app match the files people download.
#
# Needs the wasm32-wasip2 Rust target and Python 3.
# app_core::SHIPPED_PLUGINS and app_core::DOWNLOADED_PLUGINS list the same
# plugins, and the app's --smoke run fails when one is missing.
#
# Usage: scripts/build-shipped-plugins.sh [--licenses]
#   --licenses  Put the third-party licenses in each download, which a
#               release needs. Needs cargo-about.
set -euo pipefail

cd "$(dirname "$0")/.."

licenses=false
for argument in "$@"; do
  case "$argument" in
    --licenses) licenses=true ;;
    *)
      echo "Unknown option: $argument" >&2
      exit 2
      ;;
  esac
done

shipped=(calendar tasks)
downloaded=(chat dictation graph orbs projects transcription)
packaging=apps/desktop/packaging

packages=()
for id in "${shipped[@]}" "${downloaded[@]}"; do packages+=(--package "$id-plugin"); done
# Debug info would make each component far larger.
CARGO_PROFILE_RELEASE_STRIP=debuginfo \
  cargo build --release --locked --target wasm32-wasip2 "${packages[@]}"

# Put the plugin $1 in the folder $2, in the form Noura installs from.
lay_out() {
  mkdir -p "$2"
  cp "crates/plugins/$1/plugin.toml" "$2/"
  cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/${1}_plugin.wasm" "$2/"
}

rm -rf "$packaging/plugins" "$packaging/plugin-downloads"
for id in "${shipped[@]}"; do lay_out "$id" "$packaging/plugins/$id"; done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
for id in "${downloaded[@]}"; do
  lay_out "$id" "$work/$id"
  cp LICENSE "$work/$id/LICENSE"
  if [ "$licenses" = true ]; then
    cargo about generate --locked --fail \
      --manifest-path "crates/plugins/$id/Cargo.toml" \
      --config "$packaging/about.toml" \
      --target wasm32-wasip2 \
      --output-file "$work/$id/THIRD_PARTY_LICENSES.txt" \
      "$packaging/about-plugin.hbs"
  fi
done

python="$(command -v python3 || command -v python)"
"$python" scripts/plugin-files.py write "$work" "$packaging/plugin-downloads" "${downloaded[@]}"
