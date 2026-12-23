#!/usr/bin/env bash
# Check that a Linux build of the app needs only libraries and symbols that
# Fedora, openSUSE and Arch have as well as Ubuntu, which builds it. Version
# 0.7.1 took cblas_sgemm from Ubuntu's libblas.so.3. The other distributions
# have a library with that name and without that symbol.
#
# Usage: scripts/check-linux-binary.sh <binary>
# Needs readelf, from binutils.
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "Usage: $0 <binary>" >&2
  exit 2
fi

fail() {
  echo "::error::$1" >&2
  exit 1
}

# Another library here also needs a dependency for each package format in
# apps/desktop/packaging/linux/nfpm.yaml.
known='libasound\.so\.2|libpulse\.so\.0|libstdc\+\+\.so\.6|libgcc_s\.so\.1|lib(m|c|dl|rt|pthread)\.so\.[0-9]|ld-linux-[a-z0-9-]+\.so\.[0-9]'
libraries="$(readelf --dynamic --wide "$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')"
[ -n "$libraries" ] || fail "readelf found no libraries in $1."
unknown="$(grep -Evx "$known" <<< "$libraries" || true)"
[ -z "$unknown" ] || fail "The app links libraries some distributions lack: ${unknown//$'\n'/ }"

# Each of those libraries gives its symbols a version, so a symbol without
# one comes from somewhere else. The oldest versions the packages accept are
# in nfpm.yaml: glibc 2.35, and libstdc++ from GCC 11.
symbols="$(readelf --dyn-syms --wide "$1" | awk '$5 == "GLOBAL" && $7 == "UND" { print $8 }')"
[ -n "$symbols" ] || fail "readelf found no symbols in $1."
foreign="$(grep -Ev '@(GLIBC|GLIBCXX|CXXABI|GCC|ALSA|PULSE)_[0-9.]+(rc[0-9]+)?$' <<< "$symbols" || true)"
[ -z "$foreign" ] || fail "The app needs symbols none of its libraries has everywhere: ${foreign//$'\n'/ }"
for newest in GLIBC_2.35 GLIBCXX_3.4.29 CXXABI_1.3.13; do
  used="$(sed -n "s/.*@\(${newest%%_*}_[0-9.]*\)$/\1/p" <<< "$symbols" | sort -V | tail -n 1)"
  if [ "$(printf '%s\n' "$newest" "$used" | sort -V | tail -n 1)" != "$newest" ]; then
    fail "The app needs $used, and the packages accept $newest."
  fi
done
echo "The app needs only libraries and symbols each distribution has."
