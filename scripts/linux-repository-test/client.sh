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

# A code block from the quickstart people follow, without sudo and with the
# fingerprints the website fills in.
quickstart() {
  local line found='' code='' commands=''
  while IFS= read -r line; do
    if [ "$line" = "### Install on $1" ]; then
      found=1
    elif [ -n "$code" ]; then
      [ "$line" != '```' ] || break
      commands+="$line"$'\n'
    elif [ -n "$found" ] && [ "$line" = '```sh' ]; then
      code=1
    fi
  done < /quickstart.md
  [ -n "$commands" ] || fail "the quickstart has no commands for $1"
  commands="${commands//sudo /}"
  printf '%s' "${commands//\{\{linux-key-fingerprint\}\}/$2}"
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

own_rpm_entry() {
  printf '[%s]\nname=Own\nbaseurl=https://noura.app/linux/rpm/\nenabled=1\ngpgcheck=1\nrepo_gpgcheck=1\ngpgkey=file:///etc/own-noura.asc\n' \
    "$(basename "$1" .repo)" > "$1"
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
    refresh_all() { refresh; }
    update() { apt-get upgrade -y; }
    remove() { apt-get remove -y -qq noura > /dev/null; }
    disable() { sed -i 's/^Enabled: yes$/Enabled: no/' "$entry"; }
    # Ubuntu 22.04 people still write the one-line form.
    own_entry() {
      if [ "${1##*.}" = list ]; then
        echo 'deb [signed-by=/etc/own-noura.asc] https://noura.app/linux/ deb/' > "$1"
      else
        printf 'Types: deb\nURIs: https://noura.app/linux/\nSuites: deb/\nSigned-By: /etc/own-noura.asc\n' > "$1"
      fi
    }
    other_entry=/etc/apt/sources.list.d/own.sources
    if [ "$VERSION_ID" = 22.04 ]; then other_entry=/etc/apt/sources.list.d/own.list; fi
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
    refresh_all() { dnf clean metadata > /dev/null && dnf makecache -y; }
    update() { dnf upgrade -y noura; }
    remove() { dnf remove -y noura > /dev/null 2>&1; }
    disable() { sed -i 's/^enabled=1$/enabled=0/' "$entry"; }
    own_entry() { own_rpm_entry "$1"; }
    other_entry=/etc/yum.repos.d/own.repo
    ;;
  opensuse*)
    format=rpm
    file_name() { echo "/files/$1/noura-${1#v}-1.x86_64.rpm"; }
    entry=/etc/zypp/repos.d/noura.repo
    # The first command is the quickstart's. Without it, zypper stops at the
    # signature of a downloaded file, and asks before it takes the repository.
    prepare() {
      # So is this check, which stands in the text below the commands.
      bash -c "$(grep -o 'curl -fsSL [^`]* | gpg --show-keys' /quickstart.md)" 2> /dev/null |
        grep -q "$(cat /files/fingerprint-ours)" || fail "the quickstart's check shows another fingerprint"
      bash -c "$(quickstart openSUSE '' | grep '^rpm --import ')"
      zypper --non-interactive refresh > /dev/null
    }
    # The package made without a key has no signature.
    install_file() {
      zypper --non-interactive install --allow-unsigned-rpm --oldpackage --force "$1" > /tmp/log 2>&1 ||
        { cat /tmp/log; return 1; }
    }
    installed_version() { rpm -q --qf '%{VERSION}' noura; }
    refresh() { zypper --non-interactive refresh --force noura; }
    refresh_all() { zypper --non-interactive refresh --force; }
    update() { zypper --non-interactive update noura; }
    remove() { zypper --non-interactive remove noura > /dev/null; }
    # zypper writes the entry again, without its comments.
    disable() { zypper --non-interactive modifyrepo --disable noura > /dev/null; }
    own_entry() { own_rpm_entry "$1"; }
    other_entry=/etc/zypp/repos.d/own.repo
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
  quickstart 'Arch Linux' "$(cat /files/fingerprint-ours)" |
    sed 's/pacman -Syu noura/pacman -Syu --noconfirm noura/' > /tmp/commands.sh
  [ "$(wc -l < /tmp/commands.sh)" -eq 4 ] || fail "the quickstart has other commands for Arch"
  bash -euxo pipefail /tmp/commands.sh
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

  step "A new repository key"
  publish "$new" new-key
  if pacman -Syu --noconfirm; then fail "pacman took an index a new key signed"; fi
  # Both keys carry the same name and address, so only a fingerprint tells
  # pacman which one to trust. The website gives both while both are public.
  quickstart 'Arch Linux' "$(cat /files/fingerprint-ours) $(cat /files/fingerprint-other)" |
    head -n 2 > /tmp/commands.sh
  bash -euxo pipefail /tmp/commands.sh
  pacman -Syu --noconfirm
  pass "the quickstart's first two commands bring the new key"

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
[ ! -e "$entry" ] || fail "a disabled entry stays after removal"

step "A deleted entry"
install_file "$(file_name "v$old")"
rm "$entry"
install_file "$(file_name "v$new")"
[ ! -e "$entry" ] || fail "the upgrade put the entry back"
expect_version "$new" "the entry stays deleted after an upgrade"
remove
[ ! -e "$marker" ] || fail "the marker stays after removal"

# The same key as the package's, at the path someone chose for it.
cp "/files/v$old/noura.asc" /etc/own-noura.asc
chmod 0644 /etc/own-noura.asc

step "A repository someone already added under another name"
publish "$old"
own_entry "$other_entry"
prepare
before="$(cat "$other_entry")"
install_file "$(file_name "v$old")"
[ ! -e "$entry" ] || fail "the package added the repository a second time"
[ -e "$marker" ] && [ ! -s "$marker" ] || fail "the marker claims an entry the package didn't write"
publish "$new"
refresh_all
update
expect_version "$new" "their own entry brings $new"
remove
[ "$(cat "$other_entry")" = "$before" ] || fail "removal changed their entry"
refresh_all
pass "removal leaves their entry, and the system still updates"
rm "$other_entry"

step "A repository someone already added under the package's name"
publish "$old"
own_entry "$entry"
prepare
before="$(cat "$entry")"
install_file "$(file_name "v$old")"
remove
[ "$(cat "$entry")" = "$before" ] || fail "removal changed or deleted their entry"
pass "removal leaves an entry the package found"
rm "$entry"

step "A repository someone wrote in place of the package's"
prepare
install_file "$(file_name "v$old")"
rm "$entry"
own_entry "$entry"
before="$(cat "$entry")"
remove
[ "$(cat "$entry")" = "$before" ] || fail "removal changed or deleted their entry"
pass "removal leaves an entry that replaced the package's"
rm "$entry"

step "An install that stopped before it wrote the marker"
prepare
install_file "$(file_name "v$old")"
rm "$marker"
install_file "$(file_name "v$new")"
remove
[ ! -e "$entry" ] || fail "the package's own entry stays after removal"
pass "the package recognizes its own entry"

# openSUSE's rpm replaces files as Fedora's does.
case "$ID" in
  debian | ubuntu) display=(apt-get install -y -qq --no-install-recommends xvfb xauth mesa-vulkan-drivers procps) ;;
  fedora) display=(dnf install -y xorg-x11-server-Xvfb mesa-vulkan-drivers procps-ng) ;;
  *) exit 0 ;;
esac

# Every check above ran without these packages, which could bring a library
# Noura's own package forgot to name.
step "An update while Noura is open"
publish "$old"
prepare
install_file "$(file_name "v$old")"
"${display[@]}" > /tmp/log 2>&1 || { cat /tmp/log; fail "no display to open Noura on"; }
home="$(mktemp -d)"
data="$home/.local/share/noura"
plugin="$data/plugins/library/tasks/plugin.toml"
mkdir -p "$home/Notes/.noura" "$data"
cat > "$home/Notes/.noura/workspace.yaml" << EOF
id: workspace_01j00000000000000000000001
format_version: 1
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
enabled_plugins: [tasks]
ignore: []
EOF
printf '# Plan\n' > "$home/Notes/Plan.md"
printf '[{"workspaceId":"workspace_01j00000000000000000000001","path":"%s"}]' "$home/Notes" \
  > "$data/recent-workspaces.json"
Xvfb :99 -screen 0 1280x800x24 > /dev/null 2>&1 &
sleep 2
app=''
open_noura() {
  HOME="$home" DISPLAY=:99 RUST_LOG=info noura > "/tmp/noura-$1.out" 2>&1 &
  app=$!
}
still_open() {
  kill -0 "$app" 2> /dev/null && [ "$(ps -o stat= -p "$app" | cut -c 1)" != Z ] || {
    tail -n 40 /tmp/noura-*.out
    fail "Noura closed: $1"
  }
}
# Wait until the plugin Noura installed for itself has version $1.
uses_plugin() {
  local _
  for _ in $(seq 120); do
    grep -qx "version = \"$1\"" "$plugin" 2> /dev/null && return 0
    still_open "while it installed Tasks $1"
    sleep 1
  done
  cat "$plugin" 2> /dev/null || true
  tail -n 40 /tmp/noura-*.out
  return 1
}
first="$(sed -n 's/^version = "\(.*\)"$/\1/p' /usr/lib/noura/plugins/tasks/plugin.toml)"
open_noura first
uses_plugin "$first" || fail "Noura didn't install the Tasks plugin inside the app"
sleep 10
publish "$new"
refresh
update
expect_version "$new" "the update command brings $new while Noura is open"
grep -qx "version = \"$new\"" /usr/lib/noura/plugins/tasks/plugin.toml ||
  fail "the update brought no new Tasks plugin"
readlink "/proc/$app/exe" | grep -q '(deleted)$' || fail "the update didn't replace the running app"
sleep 60
still_open "after the update"
grep -qx "version = \"$first\"" "$plugin" || fail "the running Noura took the next version's plugin"
if grep -i 'panicked' /tmp/noura-first.out; then fail "Noura reported a crash"; fi
pass "Noura stays open with its own plugins after the update"
kill "$app"
wait "$app" || true
open_noura second
uses_plugin "$new" || fail "the next launch kept the earlier plugin"
sleep 10
still_open "after the next launch"
pass "the next launch uses the new plugins"
kill "$app"
wait "$app" || true
