#!/bin/sh
# Copies the iOS static library, headers/modulemap, and UniFFI Swift bindings
# produced by scripts/build-ios-ffi.sh into apps/ios and switches
# Config/MobileFFI.xcconfig to compile FFINouraStore.
#
# Usage:
#   scripts/build-ios-ffi.sh sim            # from the repo root (outputs target/ios-ffi/sim)
#   apps/ios/scripts/sync-mobile-ffi.sh     # copies target/ios-ffi/sim into apps/ios/.build
#   xcodebuild ... -scheme Noura build
#
# Pass another output directory as the first argument to sync a custom build,
# or --reset to return to the demo store and native editor.

set -eu

IOS_DIR="$(cd "$(dirname "$0")/.." && pwd)"
REPO_ROOT="$(cd "${IOS_DIR}/../.." && pwd)"
OUT_DIR="${1:-${REPO_ROOT}/target/ios-ffi/sim}"

if [ "${1:-}" = "--reset" ]; then
  cat > "${IOS_DIR}/Config/MobileFFI.xcconfig" <<'EOF'
// Mobile FFI build settings.
//
// The checked-in values keep the app on the in-memory DemoNouraStore and the
// native Markdown editor. When crates/mobile-ffi has been built for iOS, run
// apps/ios/scripts/sync-mobile-ffi.sh to copy the generated bindings and
// rewrite this file with the linker flags and MOBILE_FFI_ENABLED condition.

MOBILE_FFI_LDFLAGS =
MOBILE_FFI_ENABLED =
EOF
  rm -rf "${IOS_DIR}/.build/libmobile_ffi.a" "${IOS_DIR}/.build/include"
  cat > "${IOS_DIR}/Generated/MobileFFI/MobileFFI.swift" <<'EOF'
// Placeholder for the UniFFI-generated Swift bindings from crates/mobile-ffi.
//
// `scripts/sync-mobile-ffi.sh` replaces this file with the generated bindings
// and writes the matching flags into Config/MobileFFI.xcconfig. Keeping a
// checked-in placeholder lets XcodeGen include the file from the start, so no
// project regeneration is needed after syncing.

#if MOBILE_FFI_ENABLED
// The generated bindings define the client and record types used by
// FFINouraStore.swift.
#endif
EOF
  echo "Reset apps/ios to the demo store and native editor."
  exit 0
fi

LIB_PATH="${OUT_DIR}/libmobile_ffi.a"
SWIFT_BINDINGS="${OUT_DIR}/mobile_ffi.swift"
INCLUDE_DIR="${OUT_DIR}/include"

if [ ! -f "${LIB_PATH}" ]; then
  echo "error: ${LIB_PATH} not found. Run scripts/build-ios-ffi.sh sim first or pass its output directory." >&2
  exit 1
fi
if [ ! -f "${SWIFT_BINDINGS}" ]; then
  echo "error: ${SWIFT_BINDINGS} not found. Run scripts/build-ios-ffi.sh sim first." >&2
  exit 1
fi
if [ ! -d "${INCLUDE_DIR}/mobile_ffiFFI" ]; then
  echo "error: ${INCLUDE_DIR}/mobile_ffiFFI/module.modulemap not found." >&2
  exit 1
fi

mkdir -p "${IOS_DIR}/.build"
rm -rf "${IOS_DIR}/.build/include"
cp "${LIB_PATH}" "${IOS_DIR}/.build/libmobile_ffi.a"
cp -R "${INCLUDE_DIR}" "${IOS_DIR}/.build/include"
cp "${SWIFT_BINDINGS}" "${IOS_DIR}/Generated/MobileFFI/MobileFFI.swift"

cat > "${IOS_DIR}/Config/MobileFFI.xcconfig" <<'EOF'
// Written by scripts/sync-mobile-ffi.sh. Re-run with --reset to use the demo store.
MOBILE_FFI_LDFLAGS = -force_load "$(SRCROOT)/.build/libmobile_ffi.a" -framework Security -framework SystemConfiguration
MOBILE_FFI_ENABLED = MOBILE_FFI_ENABLED
SWIFT_INCLUDE_PATHS = $(inherited) "$(SRCROOT)/.build/include"
LIBRARY_SEARCH_PATHS = $(inherited) "$(SRCROOT)/.build"
EOF

echo "Synced mobile-ffi from ${OUT_DIR} into apps/ios."
echo "The generated bindings replace Generated/MobileFFI/MobileFFI.swift;"
echo "FFINouraStore.swift compiles under MOBILE_FFI_ENABLED. Frameworks other"
echo "than Security may be added to MOBILE_FFI_LDFLAGS if the kernel needs them."
