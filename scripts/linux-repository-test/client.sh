#!/usr/bin/env bash
# Runs as root in a throwaway container and changes the system it runs on.
# scripts/test-linux-repositories.sh starts it in each distribution. It
# installs Noura 9.0.1 from a downloaded file, publishes 9.0.2 on the
# imitation server, and checks what the system's own update command does.
#
# /files holds the packages, and /state tells the server what to publish.
set -euo pipefail

old=9.0.1
new=9.0.2
key=/usr/lib/noura/repository.asc
marker=/var/lib/noura/repository-added

step() { printf '\n=== %s\n' "$*"; }
pass() { printf '\nPASS %s\n' "$*"; }
fail() {
  printf 'FAIL %s\n' "$*"
  exit 1
}
publish() {
  echo "v$1" > /state/latest
  echo "${2:-}" > /state/overlay
}
expect_version() {
  local installed
  installed="$(installed_version)"
  [ "$installed" = "$1" ] || fail "$2: $installed is installed instead of $1"
  pass "$2"
}

# The published binary has no --version. The MCP server answers with its name
# and loads everything the binary links.
starts() {
  local workspace answer
  if ldd /usr/bin/noura | grep 'not found'; then fail "the app lacks a library"; fi
  workspace="$(mktemp -d)"
  mkdir "$workspace/.noura"
  cat > "$workspace/.noura/workspace.yaml" << EOF
id: workspace_01j00000000000000000000001
format_version: 1
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
enabled_plugins: []
ignore: []
EOF
  answer="$({
    echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}'
    sleep 15
  } | HOME="$workspace" timeout 60 noura mcp --workspace "$workspace" 2> /tmp/noura.err | head -n 1 || true)"
  grep -q '"serverInfo"' <<<"$answer" || {
    cat /tmp/noura.err
    fail "noura mcp doesn't answer: $answer"
  }
  pass "the installed app runs noura mcp"
}

# shellcheck source=/dev/null
. /etc/os-release
case "$ID" in
  debian | ubuntu)
    export DEBIAN_FRONTEND=noninteractive
    format=deb
    file_name() { echo "/files/$1/noura_${1#v}_amd64.deb"; }
    entry=/etc/apt/sources.list.d/noura.sources
    prepare() { apt-get update -qq; }
    install_file() { apt-get install -y -qq "$1" > /tmp/log 2>&1 || { cat /tmp/log; return 1; }; }
    installed_version() { dpkg-query -W -f '${Version}' noura; }
    refresh() { apt-get update -o APT::Update::Error-Mode=any; }
    update() { apt-get upgrade -y; }
    remove() { apt-get remove -y -qq noura > /dev/null; }
    disable() { sed -i 's/^Enabled: yes$/Enabled: no/' "$entry"; }
    ;;
  fedora)
    format=rpm
    file_name() { echo "/files/$1/noura-${1#v}-1.x86_64.rpm"; }
    entry=/etc/yum.repos.d/noura.repo
    prepare() { :; }
    install_file() { dnf install -y "$1" > /tmp/log 2>&1 || { cat /tmp/log; return 1; }; }
    installed_version() { rpm -q --qf '%{VERSION}' noura; }
    # skip_if_unavailable turns a refused index into a warning.
    refresh() {
      dnf clean metadata > /dev/null
      dnf makecache -y --repo noura --setopt=noura.skip_if_unavailable=0
    }
    update() { dnf upgrade -y noura; }
    remove() { dnf remove -y noura > /dev/null 2>&1; }
    disable() { sed -i 's/^enabled=1$/enabled=0/' "$entry"; }
    ;;
  opensuse*)
    format=rpm
    file_name() { echo "/files/$1/noura-${1#v}-1.x86_64.rpm"; }
    entry=/etc/zypp/repos.d/noura.repo
    # The first command is the quickstart's. Without it, zypper stops at the
    # signature of a downloaded file, and asks before it takes the repository.
    prepare() {
      rpm --import https://noura.app/linux/rpm/repodata/repomd.xml.key
      zypper --non-interactive refresh > /dev/null
    }
    # The package made without a key has no signature.
    install_file() {
      zypper --non-interactive install --allow-unsigned-rpm --oldpackage --force "$1" > /tmp/log 2>&1 ||
        { cat /tmp/log; return 1; }
    }
    installed_version() { rpm -q --qf '%{VERSION}' noura; }
    refresh() { zypper --non-interactive refresh --force noura; }
    update() { zypper --non-interactive dist-upgrade --repo noura; }
    remove() { zypper --non-interactive remove noura > /dev/null; }
    disable() { sed -i 's/^enabled=1$/enabled=0/' "$entry"; }
    ;;
  arch)
    installed_version() { pacman -Q noura | sed 's/^noura \(.*\)-1$/\1/'; }
    ;;
  *) fail "no test for $ID" ;;
esac

if [ "$ID" = arch ]; then
  step "The commands from the quickstart install Noura"
  # pacman's download sandbox can't start in an emulated container.
  sed -i 's/^\[options\]$/&\nDisableSandbox/' /etc/pacman.conf
  pacman-key --init > /dev/null 2>&1
  pacman-key --populate archlinux > /dev/null 2>&1
  publish "$old"
  # Without the key, pacman refuses the repository.
  cp /etc/pacman.conf /tmp/pacman.conf
  printf '\n[noura]\nServer = https://noura.app/linux/arch\nSigLevel = Required\n' >> /tmp/pacman.conf
  if pacman --config /tmp/pacman.conf -Sy --noconfirm noura > /tmp/log 2>&1; then
    fail "pacman took a repository whose key nobody trusts"
  fi
  pass "without the key, pacman refuses the repository"
  # The lines people run, from the quickstart, without sudo.
  sed 's/sudo //g; s/pacman -Syu noura/pacman -Syu --noconfirm noura/' /arch-commands.sh > /tmp/arch-commands.sh
  bash -euxo pipefail /tmp/arch-commands.sh
  expect_version "$old" "the quickstart commands install $old"
  starts

  for overlay in changed-index other-key; do
    step "An index the key didn't sign: $overlay"
    publish "$new" "$overlay"
    if pacman -Syu --noconfirm; then fail "pacman took the index"; fi
    expect_version "$old" "pacman refuses the index ($overlay)"
  done
  step "A changed package"
  publish "$new" changed-package
  if pacman -Syu --noconfirm; then fail "pacman took the package"; fi
  expect_version "$old" "pacman refuses the changed package"

  step "An update"
  publish "$new"
  pacman -Syu --noconfirm
  expect_version "$new" "pacman -Syu brings $new"
  pacman -Fy > /dev/null
  pacman -Fl noura | grep -q usr/bin/noura || fail "pacman -F doesn't list Noura's files"
  pass "pacman -F lists the package's files"
  starts
  pacman -R --noconfirm noura > /dev/null
  [ ! -e /usr/lib/noura ] || fail "files stay after removal"
  pass "removal deletes the files"
  exit 0
fi

publish "$old"
prepare

if [ "$ID" = fedora ]; then
  step "The command from the quickstart installs Noura"
  dnf install -y https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.rpm
  expect_version "$old" "the quickstart command installs $old"
  [ -f "$entry" ] || fail "the repository is missing"
  publish "$new"
  update
  expect_version "$new" "dnf upgrade then brings $new"
  remove
  publish "$old"
fi

step "A package without a key adds no repository"
install_file "$(ls /files/no-key/*."$format")"
[ ! -e "$entry" ] && [ ! -e "$marker" ] || fail "the package added a repository without a key"
pass "no key, no repository"

step "The first version with a key adds the repository on upgrade"
install_file "$(file_name "v$new")"
[ -f "$entry" ] || fail "the upgrade added no repository"
pass "an upgrade from a version without a repository adds it"
remove

step "Install $old from the downloaded file"
install_file "$(file_name "v$old")"
expect_version "$old" "the file installs $old"
[ -f "$entry" ] && [ -f "$key" ] || fail "the repository or its key is missing"
cat "$entry"
starts

step "No new version"
refresh
update
expect_version "$old" "the update command has nothing to do"

for overlay in changed-index changed-list other-key; do
  step "An index the key didn't sign: $overlay"
  publish "$new" "$overlay"
  if refresh; then fail "the index was accepted"; fi
  update || true
  expect_version "$old" "the index is refused ($overlay)"
done

step "A changed package"
publish "$new" changed-package
refresh
if update; then fail "the changed package was accepted"; fi
expect_version "$old" "the changed package is refused"

step "An update"
publish "$new"
refresh
# The computer's index is now older than the latest release.
publish "$old"
update
expect_version "$new" "the update command brings $new"
starts

step "Removal"
remove
for path in "$entry" "$key" "$marker" /usr/lib/noura /var/lib/noura /usr/bin/noura; do
  [ ! -e "$path" ] || fail "$path stays after removal"
done
pass "removal deletes the repository entry and the key"

step "A disabled entry"
install_file "$(file_name "v$old")"
[ -f "$entry" ] || fail "installing again adds no repository"
disable
before="$(cat "$entry")"
publish "$new"
prepare
update || true
expect_version "$old" "a disabled repository brings no update"
install_file "$(file_name "v$new")"
[ "$(cat "$entry")" = "$before" ] || fail "the upgrade changed a disabled entry"
expect_version "$new" "the entry stays disabled after an upgrade"
remove

step "A deleted entry"
install_file "$(file_name "v$old")"
rm "$entry"
install_file "$(file_name "v$new")"
[ ! -e "$entry" ] || fail "the upgrade put the entry back"
expect_version "$new" "the entry stays deleted after an upgrade"
remove
[ ! -e "$marker" ] || fail "the marker stays after removal"
