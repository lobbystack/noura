#!/usr/bin/env bash
# Builds the plugins that support the mobile platform as optimized WebAssembly
# components for the iOS app bundle. The iOS app carries all of them, even
# those a computer downloads when you add them, because App Review doesn't
# let an app download code. Output goes to
# apps/ios/Noura/Resources/KernelPlugins/<id>/ with plugin.toml and the component.
# Run apps/ios/scripts/sync-mobile-ffi.sh or `xcodegen` in apps/ios after
# changing the bundled plugins so the Xcode project includes the folders.
set -euo pipefail

cd "$(dirname "$0")/.."

plugins=(calendar chat orbs projects tasks)
out=apps/ios/Noura/Resources/KernelPlugins

packages=()
for id in "${plugins[@]}"; do packages+=(--package "$id-plugin"); done
# Shipped code names no folder of this computer.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$PWD=/noura --remap-path-prefix=$HOME=/home"
CARGO_PROFILE_RELEASE_STRIP=debuginfo \
  cargo build --release --locked --target wasm32-wasip2 "${packages[@]}"

# A plugin that is no longer in the list leaves the bundle too.
mkdir -p "$out"
rm -rf "${out:?}"/*/
for id in "${plugins[@]}"; do
  mkdir -p "$out/$id"
  cp "crates/plugins/$id/plugin.toml" "$out/$id/"
  cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/${id}_plugin.wasm" "$out/$id/"
done
touch "$out/.gitkeep"
echo "Bundled mobile plugins in $out"
