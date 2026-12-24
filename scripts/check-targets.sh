#!/usr/bin/env bash
# Type-check and lint the workspace for Linux and Windows from any
# computer, macOS included, with no cross toolchain installed.
#
# `cargo check` and `cargo clippy` never link, so the C and C++ that
# build scripts compile for the other target don't need to exist. This
# script points those build scripts at stand-ins: a pkg-config that
# finds every library, a compiler, archiver, nasm and resource compiler
# that write empty files, and empty transcribe.cpp and OpenSSL installs. Rust code gets checked in
# full; C code gets checked by nobody, so the real CI builds stay
# authoritative.
#
# Usage: scripts/check-targets.sh [cargo-subcommand] [targets...]
#   scripts/check-targets.sh                 # clippy, Linux and Windows
#   scripts/check-targets.sh check x86_64-unknown-linux-gnu
set -euo pipefail

subcommand="${1:-clippy}"
shift || true
targets=("$@")
if [ "${#targets[@]}" -eq 0 ]; then
  targets=(x86_64-unknown-linux-gnu x86_64-pc-windows-msvc)
fi

stubs="$(mktemp -d)"
trap 'rm -rf "$stubs"' EXIT

cat > "$stubs/pkg-config" <<'EOF'
#!/bin/sh
for arg in "$@"; do
  case "$arg" in
    --modversion) echo 99.0; exit 0 ;;
    --variable*) echo /usr; exit 0 ;;
  esac
done
echo ""
EOF

cat > "$stubs/clang" <<'EOF'
#!/bin/sh
out=""
prev=""
for arg in "$@"; do
  if [ "$prev" = "-o" ]; then out="$arg"; fi
  case "$arg" in
    -o?*) out="${arg#-o}" ;;
    -Fo*) out="${arg#-Fo}" ;;
    --version|-v|-dumpversion) echo "clang version 99.0.0"; exit 0 ;;
    # The last line is what openssl-sys reads the version from.
    -E) echo "clang"; echo "__clang__ __GNUC__"; echo RUST_VERSION_NEW_OPENSSL_3_6_3; exit 0 ;;
  esac
  prev="$arg"
done
[ -n "$out" ] && : > "$out"
exit 0
EOF

cat > "$stubs/ar" <<'EOF'
#!/bin/sh
for arg in "$@"; do
  case "$arg" in
    -out:*|-OUT:*|/out:*|/OUT:*) : > "${arg#*:}"; exit 0 ;;
    *.a|*.lib) : > "$arg"; exit 0 ;;
  esac
done
exit 0
EOF

# Embeds the icon in noura.exe.
cat > "$stubs/llvm-rc" <<'EOF'
#!/bin/sh
for arg in "$@"; do
  case "$arg" in
    /fo*) : > "${arg#/fo}"; exit 0 ;;
  esac
done
exit 0
EOF

# Only nasm is looked up by name. The others would also replace this
# computer's own, which build scripts and proc macros need.
mkdir "$stubs/bin"
cp "$stubs/clang" "$stubs/bin/nasm"
chmod +x "$stubs/pkg-config" "$stubs/clang" "$stubs/ar" "$stubs/bin/nasm" "$stubs/llvm-rc"
mkdir -p "$stubs/openssl/lib" "$stubs/openssl/include/openssl"
touch "$stubs/openssl/lib/"{ssl.lib,crypto.lib,libssl.lib,libcrypto.lib,libssl.so,libcrypto.so}
mkdir -p "$stubs/transcribe/lib"
echo '{"shared":false,"libraries":[]}' > "$stubs/transcribe/lib/transcribe-link.json"

export PATH="$stubs/bin:$PATH"
export PKG_CONFIG="$stubs/pkg-config" PKG_CONFIG_ALLOW_CROSS=1
export TRANSCRIBE_DIR="$stubs/transcribe"
export RC_PATH="$stubs/llvm-rc"
export OPENSSL_NO_VENDOR=1 OPENSSL_STATIC=0
# sccache doesn't know the stand-in compiler.
export RUSTC_WRAPPER=
export CARGO_INCREMENTAL=0

lint=()
if [ "$subcommand" = "clippy" ]; then
  lint=(-- -D warnings)
fi

for target in "${targets[@]}"; do
  key="${target//-/_}"
  export "CC_$key=$stubs/clang" "CXX_$key=$stubs/clang" "AR_$key=$stubs/ar"
  upper="$(echo "$key" | tr '[:lower:]' '[:upper:]')"
  export "${upper}_OPENSSL_DIR=$stubs/openssl"
  echo "== $target"
  # What the CI lints, tests included.
  cargo "$subcommand" --workspace --all-targets --all-features --locked \
    --keep-going --target "$target" ${lint[@]+"${lint[@]}"}
done
