#!/usr/bin/env bash
# Builds the iOS static library for crates/mobile-ffi and generates the
# Swift bindings, C header and modulemap from its UniFFI metadata.
#
# Usage: scripts/build-ios-ffi.sh [sim|device] [debug|release] [out-dir]
# Defaults: sim release target/ios-ffi/<sim|device>
#
# Outputs in <out-dir>:
#   libmobile_ffi.a
#   mobile_ffi.swift
#   mobile_ffiFFI.h
#   mobile_ffiFFI.modulemap
#   include/mobile_ffiFFI/module.modulemap
#   include/mobile_ffiFFI/mobile_ffiFFI.h
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
cd "$repo"

platform="${1:-sim}"
profile="${2:-release}"
out="${3:-target/ios-ffi/$platform}"

case "$platform" in
  sim) target="aarch64-apple-ios-sim" ;;
  device) target="aarch64-apple-ios" ;;
  *)
    echo "usage: $0 [sim|device] [debug|release] [out-dir]" >&2
    exit 2
    ;;
esac

case "$profile" in
  debug)
    profile_flag=()
    profile_dir="debug"
    ;;
  release)
    profile_flag=(--release)
    profile_dir="release"
    ;;
  *)
    echo "profile must be debug or release" >&2
    exit 2
    ;;
esac

target_dir="${CARGO_TARGET_DIR:-$repo/target}"
# C dependencies compiled through the cc crate need the iOS SDK for the target.
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-16.0}"

# Shipped code names no folder of this computer.
if [ "$profile" = release ]; then
  export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$repo=/noura --remap-path-prefix=$HOME=/home"
  export CFLAGS_${target//-/_}="-ffile-prefix-map=$repo=/noura -ffile-prefix-map=$HOME=/home"
fi

echo "Building mobile-ffi for $target ($profile)..." >&2
cargo build -p mobile-ffi --lib --target "$target" ${profile_flag[@]+"${profile_flag[@]}"}

lib="$target_dir/$target/$profile_dir/libmobile_ffi.a"
if [ ! -f "$lib" ]; then
  echo "missing static library: $lib" >&2
  exit 1
fi

echo "Building host uniffi-bindgen..." >&2
env -u RUSTFLAGS cargo build -p mobile-ffi --features cli --bin uniffi-bindgen
bindgen="$target_dir/debug/uniffi-bindgen"

mkdir -p "$out/include/mobile_ffiFFI"
echo "Generating Swift bindings from $lib..." >&2
"$bindgen" generate --library "$lib" --language swift --out-dir "$out"

cp "$lib" "$out/libmobile_ffi.a"
cp "$out/mobile_ffiFFI.h" "$out/include/mobile_ffiFFI/mobile_ffiFFI.h"
cp "$out/mobile_ffiFFI.modulemap" "$out/include/mobile_ffiFFI/module.modulemap"

echo "Done:" >&2
echo "  $out/libmobile_ffi.a" >&2
echo "  $out/mobile_ffi.swift" >&2
echo "  $out/include/mobile_ffiFFI/module.modulemap" >&2
echo "Add $out/include to SWIFT_INCLUDE_PATHS and link $out/libmobile_ffi.a." >&2
