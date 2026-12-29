#!/usr/bin/env bash
# Build the desktop app in release mode and package it with cargo-packager
# for this operating system: an app bundle and a .dmg on macOS, an .msi on
# Windows, and an AppImage, a .deb, a .rpm and an Arch package on Linux.
# scripts/package-linux.sh makes the last three from the files cargo-packager
# staged. Packages land in target/<triple>/release or target/release.
#
# Needs cargo-packager and cargo-about on PATH, and the wasm32-wasip2 Rust
# target. cargo-about writes the third-party license list every package
# ships, and scripts/build-shipped-plugins.sh builds the plugins: the ones
# each package holds, and the ones the app downloads, whose hashes go into
# the app. Linux needs bsdtar, from Ubuntu's libarchive-tools package. On
# x86_64 it also needs zsyncmake, from Ubuntu's zsync package,
# and gets Noura-Linux.AppImage.zsync, which AppImage managers use to update
# the AppImage.
#
# Usage: scripts/package-desktop.sh [--universal] [--built-plugins]
#   --universal      On macOS, build one app for Apple silicon and Intel.
#   --built-plugins  Use the plugins already in apps/desktop/packaging, as a
#                    release does, so every platform gets the same files.
#
# The app downloads its plugins from the release of its own version. Set
# NOURA_PLUGIN_DOWNLOADS to another address on GitHub that holds the files,
# without a / at its end, to build a package that tests them.
#
# Set CARGO_PACKAGER_SIGN_PRIVATE_KEY (and its _PASSWORD) to sign each
# package for the updater; cargo-packager writes a .sig beside each one.
set -euo pipefail

cd "$(dirname "$0")/.."

universal=false
built_plugins=false
for argument in "$@"; do
  case "$argument" in
    --universal) universal=true ;;
    --built-plugins) built_plugins=true ;;
    *)
      echo "Unknown option: $argument" >&2
      exit 2
      ;;
  esac
done

# cargo-packager downloads the AppRun launcher into its cache with mode
# 0764 and copies it into the AppImage, and appimagetool refuses an AppRun
# that other users can't run. cargo-packager skips a tool its cache already
# holds, so put the same file there first with mode 0755.
prepare_apprun() {
  local arch="$1" sum
  case "$arch" in
    x86_64) sum=f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f ;;
    aarch64) sum=072f17c0895a85c490282fe5395c5007e5fc75da727e553b3b8fb680feb11578 ;;
    *) return 0 ;;
  esac
  local tools="${XDG_CACHE_HOME:-$HOME/.cache}/.cargo-packager/AppImage"
  local apprun="$tools/AppRun-$arch"
  mkdir -p "$tools"
  if ! echo "$sum  $apprun" | sha256sum --check --status 2>/dev/null; then
    curl -fsSL --retry 3 -o "$apprun.part" \
      "https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-$arch"
    echo "$sum  $apprun.part" | sha256sum --check --quiet
    mv "$apprun.part" "$apprun"
  fi
  chmod 0755 "$apprun"
}

# Put the version and the update information in the AppImage while
# cargo-packager builds it. Its updater signature covers both, so nothing may
# change the file afterwards. appimagetool writes the version into the desktop
# entry as X-AppImage-Version. The update information names the release's copy
# with the stable name, which the website links to, so an update keeps the
# file's path. Releases have no AppImage for other processors to update to.
version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
stable_appimage=Noura-Linux.AppImage
describe_appimage() {
  export LINUXDEPLOY_OUTPUT_VERSION="$version"
  if [ "$1" = x86_64 ]; then
    if ! command -v zsyncmake > /dev/null; then
      echo "zsyncmake is missing. Install Ubuntu's zsync package." >&2
      exit 1
    fi
    export LDAI_UPDATE_INFORMATION="gh-releases-zsync|lobbystack|noura|latest|$stable_appimage.zsync"
  fi
}

# Write the .zsync file the update information names. The release publishes
# the AppImage as $stable_appimage too, beside this file.
write_zsync() {
  zsyncmake -f "$stable_appimage" -u "$stable_appimage" \
    -o "target/release/$stable_appimage.zsync" \
    "target/release/noura_${version}_x86_64.AppImage"
}

host="$(rustc -vV | sed -n 's/^host: //p')"
packager=(cargo packager)
case "$host" in
  *-apple-darwin)
    formats=app,dmg
    # cargo-packager has Finder lay out the disk image's window, with the
    # background, icon positions and size from apps/desktop/Cargo.toml, but
    # skips that when CI is "true", as GitHub Actions sets it. Without it the
    # image opens as a plain window. GitHub's macOS runners have a desktop
    # session that runs Finder, so let it run there too.
    packager=(env -u CI cargo packager)
    ;;
  *-windows-msvc) formats=wix ;;
  *-linux-gnu)
    if ! command -v bsdtar > /dev/null; then
      echo "bsdtar is missing. Install Ubuntu's libarchive-tools package." >&2
      exit 1
    fi
    formats=deb,appimage
    prepare_apprun "${host%%-*}"
    describe_appimage "${host%%-*}"
    ;;
  *)
    echo "No packages for $host." >&2
    exit 1
    ;;
esac

licenses=apps/desktop/packaging/THIRD_PARTY_LICENSES.html
generate_licenses() {
  local targets=()
  for target in "$@"; do targets+=(--target "$target"); done
  cargo about generate --locked --fail \
    --manifest-path apps/desktop/Cargo.toml \
    --config apps/desktop/packaging/about.toml \
    "${targets[@]}" \
    --output-file "$licenses" \
    apps/desktop/packaging/about.hbs
}

if [ "$universal" = true ] && [[ "$host" != *-apple-darwin ]]; then
  echo "--universal works only on macOS." >&2
  exit 2
fi

if [ "$built_plugins" = false ]; then scripts/build-shipped-plugins.sh --licenses; fi
plugin_files=apps/desktop/packaging/plugin-downloads
python="$(command -v python3 || command -v python)"
"$python" scripts/plugin-files.py check "$plugin_files"
# apps/desktop/src/plugin_files.rs compiles the list in.
NOURA_PLUGIN_FILES="$(tr -d '\r' < "$plugin_files/plugin-files.txt" | tr '\n' ',')"
export NOURA_PLUGIN_FILES

# The oldest macOS the app starts on. Left unset, the C, C++ and Objective-C
# in the app is built for the macOS of the computer that builds it, and the
# app then needs that system's newest symbols to start, even where the code
# checks the version first (#207). cidre and Core Audio's process tap need
# 12.0, so a lower number wouldn't start on an older Mac.
#
# transcribe.cpp's build script notices a change of its CMake arguments, but
# not of MACOSX_DEPLOYMENT_TARGET, so the arguments name the version too. They
# replace the ones in .cargo/config.toml, whose option stays here.
macos_target=12.0
if [[ "$host" = *-apple-darwin ]]; then
  export MACOSX_DEPLOYMENT_TARGET="$macos_target"
  export TRANSCRIBE_CMAKE_ARGS="-DTRANSCRIBE_USE_SYSTEM_BLAS=OFF -DCMAKE_OSX_DEPLOYMENT_TARGET=$macos_target"
fi

# Building again compiles nothing, and names the folders the build used.
check_native_libraries() {
  cargo build --release --locked -p desktop "$@" --message-format json |
    "$python" scripts/check-macos-target.py objects "$macos_target"
}

if [ "$universal" = true ]; then
  targets=(aarch64-apple-darwin x86_64-apple-darwin)
  generate_licenses "${targets[@]}"
  for target in "${targets[@]}"; do
    cargo build --release --locked -p desktop --target "$target"
    check_native_libraries --target "$target"
  done
  mkdir -p target/universal-apple-darwin/release
  lipo -create -output target/universal-apple-darwin/release/noura \
    target/aarch64-apple-darwin/release/noura \
    target/x86_64-apple-darwin/release/noura
  "${packager[@]}" --release -p desktop --formats "$formats" --target universal-apple-darwin
  "$python" scripts/check-macos-target.py app "$macos_target" target/universal-apple-darwin/release/Noura.app
else
  generate_licenses "$host"
  cargo build --release --locked -p desktop
  if [[ "$host" = *-apple-darwin ]]; then check_native_libraries; fi
  "${packager[@]}" --release -p desktop --formats "$formats"
  case "$host" in
    *-apple-darwin)
      "$python" scripts/check-macos-target.py app "$macos_target" target/release/Noura.app
      ;;
    x86_64-*-linux-gnu)
      write_zsync
      scripts/package-linux.sh "target/release/noura_${version}_amd64.deb" "$version" target/release
      ;;
    aarch64-*-linux-gnu)
      scripts/package-linux.sh "target/release/noura_${version}_arm64.deb" "$version" target/release
      ;;
  esac
fi
