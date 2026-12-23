#!/usr/bin/env bash
# Put the files of a built .msi into an MSIX package for the Microsoft
# Store. It compiles nothing: noura.exe, the plugins and the licenses are
# the .msi's own. The Store signs the package, so this leaves it unsigned.
#
# Runs in Git Bash on Windows, and needs the Windows SDK and the Visual
# Studio C++ tools, which GitHub's runners have.
#
# Usage: scripts/package-msix.sh --msi <file> --version <x.y.z> --out <file>
#          [--test-app <file.exe>]...
#   --test-app  Also ship this program, with a command of the same name.
#               The Windows Store test workflow uses it.
#
# Environment, from Partner Center under Product identity:
#   STORE_IDENTITY_NAME           Package/Identity/Name
#   STORE_PUBLISHER               Package/Identity/Publisher, CN=...
#   STORE_PUBLISHER_DISPLAY_NAME  Package/Properties/PublisherDisplayName
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
source_dir="$root/apps/desktop/packaging/windows"

fail() {
  echo "::error::$*" >&2
  exit 1
}

msi='' version='' out='' test_apps=()
while [ $# -gt 0 ]; do
  [ $# -ge 2 ] || fail "$1 needs a value."
  case "$1" in
    --msi) msi="$2" ;;
    --version) version="$2" ;;
    --out) out="$2" ;;
    --test-app) test_apps+=("$2") ;;
    *) fail "Unknown option: $1" ;;
  esac
  shift 2
done
[ -f "$msi" ] || fail "--msi must name an .msi file."
[ -n "$out" ] || fail "--out must name the package to write."

[[ "$version" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] ||
  fail "The Store takes versions such as 0.7.0, not '$version'."
# The Store refuses a version that starts with 0 and keeps the fourth
# number for itself. Adding one to the first number keeps 0.7.0 below
# 1.0.0, as 1.7.0.0 and 2.0.0.0.
package_version="$((BASH_REMATCH[1] + 1)).${BASH_REMATCH[2]}.${BASH_REMATCH[3]}.0"

[[ "${STORE_IDENTITY_NAME:-}" =~ ^[A-Za-z0-9.-]{3,50}$ ]] ||
  fail "STORE_IDENTITY_NAME must be Partner Center's Package/Identity/Name."
[[ "${STORE_PUBLISHER:-}" == CN=?* ]] ||
  fail "STORE_PUBLISHER must be Partner Center's Package/Identity/Publisher, which starts with CN=."
[[ -n "${STORE_PUBLISHER_DISPLAY_NAME:-}" && "$STORE_PUBLISHER_DISPLAY_NAME" != your_* ]] ||
  fail "STORE_PUBLISHER_DISPLAY_NAME must be Partner Center's Package/Properties/PublisherDisplayName."

# The newest Windows SDK's copy of a tool, unless it's on PATH.
sdk_tool() {
  local found
  if command -v "$1" > /dev/null; then
    command -v "$1"
    return
  fi
  found="$(find '/c/Program Files (x86)/Windows Kits/10/bin' -path "*/x64/$1" 2> /dev/null | sort -V | tail -n 1)"
  [ -n "$found" ] || fail "The Windows SDK has no $1."
  echo "$found"
}
makeappx="$(sdk_tool makeappx.exe)"
makepri="$(sdk_tool makepri.exe)"

# These tools read a leading slash as an option, and Git Bash would turn it
# into a path.
export MSYS2_ARG_CONV_EXCL='*'
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
package="$work/package"
mkdir -p "$work/msi" "$package/Images"

# An administrative install copies the .msi's files out and installs
# nothing. msiexec returns before it finishes unless something waits.
# shellcheck disable=SC2016 # PowerShell expands these variables.
MSI="$(cygpath -w "$(cd "$(dirname "$msi")" && pwd)/$(basename "$msi")")" \
  TARGET="$(cygpath -w "$work/msi")" powershell.exe -NoProfile -Command '
    $arguments = "/a `"$env:MSI`" /qn TARGETDIR=`"$env:TARGET`""
    exit (Start-Process msiexec.exe -ArgumentList $arguments -Wait -PassThru).ExitCode' ||
  fail "Couldn't read the files of $(basename "$msi")."
executable="$(find "$work/msi" -name noura.exe -type f)"
[ -f "$executable" ] || fail "$(basename "$msi") must hold one noura.exe."
files="$(dirname "$executable")"
for item in noura.exe plugins LICENSE THIRD_PARTY_LICENSES.html; do
  [ -e "$files/$item" ] || fail "$(basename "$msi") holds no $item."
  cp -R "$files/$item" "$package/"
done

# noura.exe loads the Visual C++ runtime, which a new Windows lacks and a
# package can't install. Ship the copy the build tools came with.
vswhere='/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe'
studio="${VSINSTALLDIR:-$("$vswhere" -latest -products '*' -property installationPath | tr -d '\r')}"
runtime="$(find "$(cygpath -u "$studio")/VC/Redist/MSVC" -type f \
  -path '*/x64/Microsoft.VC*.CRT/vcruntime140.dll' -not -path '*onecore*' 2> /dev/null |
  sort -V | tail -n 1)"
[ -n "$runtime" ] || fail "Visual Studio has no x64 C++ runtime to ship."
for library in vcruntime140.dll vcruntime140_1.dll msvcp140.dll; do
  cp "$(dirname "$runtime")/$library" "$package/"
done

cp "$source_dir"/Images/*.png "$package/Images/"

# Text for an XML attribute or element, and then for awk's replacement.
xml() {
  local text="$1"
  text="${text//&/&amp;}"
  text="${text//</&lt;}"
  text="${text//>/&gt;}"
  printf '%s' "${text//\"/&quot;}"
}

applications=''
number=0
for app in ${test_apps[@]+"${test_apps[@]}"}; do
  [ -f "$app" ] || fail "--test-app must name a program: $app"
  number=$((number + 1))
  name="$(basename "$app")"
  # A folder of its own keeps an ARM program away from the x64 runtime.
  mkdir "$package/Test$number"
  cp "$app" "$package/Test$number/$name"
  applications+="<Application Id=\"Test$number\" Executable=\"Test$number\\$(xml "$name")\" EntryPoint=\"Windows.FullTrustApplication\">
      <uap:VisualElements AppListEntry=\"none\" DisplayName=\"Noura test $number\" Description=\"Noura test $number\" BackgroundColor=\"transparent\" Square150x150Logo=\"Images\\Square150x150Logo.png\" Square44x44Logo=\"Images\\Square44x44Logo.png\" />
      <Extensions>
        <uap3:Extension Category=\"windows.appExecutionAlias\" Executable=\"Test$number\\$(xml "$name")\" EntryPoint=\"Windows.FullTrustApplication\">
          <uap3:AppExecutionAlias><desktop:ExecutionAlias Alias=\"$(xml "$name")\" /></uap3:AppExecutionAlias>
        </uap3:Extension>
      </Extensions>
    </Application>
    "
done

NAME="$(xml "$STORE_IDENTITY_NAME")" PUBLISHER="$(xml "$STORE_PUBLISHER")" \
  DISPLAY_NAME="$(xml "$STORE_PUBLISHER_DISPLAY_NAME")" VERSION="$package_version" \
  APPLICATIONS="$applications" perl -pe '
    s/\@IDENTITY_NAME\@/$ENV{NAME}/g;
    s/\@PUBLISHER\@/$ENV{PUBLISHER}/g;
    s/\@PUBLISHER_DISPLAY_NAME\@/$ENV{DISPLAY_NAME}/g;
    s/\@VERSION\@/$ENV{VERSION}/g;
    s/\@ARCHITECTURE\@/x64/g;
    s/<!-- \@TEST_APPLICATIONS\@ -->/$ENV{APPLICATIONS}/g;
  ' "$source_dir/AppxManifest.xml" > "$package/AppxManifest.xml"
if grep -n '@[A-Z_]*@' "$package/AppxManifest.xml" >&2; then
  fail "The manifest still has a placeholder."
fi

# Index only the images: a plugin's folder name must not read as a language.
mkdir -p "$work/index"
cp -R "$package/Images" "$work/index/"
"$makepri" new /pr "$(cygpath -w "$work/index")" /cf "$(cygpath -w "$source_dir/priconfig.xml")" \
  /in "$STORE_IDENTITY_NAME" /of "$(cygpath -w "$package/resources.pri")" /o

mkdir -p "$(dirname "$out")"
"$makeappx" pack /d "$(cygpath -w "$package")" /p "$(cygpath -w "$out")" /o
echo "Packaged Noura $version as $package_version: $out"
