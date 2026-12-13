#!/usr/bin/env bash
# Prepares a Linux runner for orb-runtime's sandbox tests, as a Linux
# desktop that can sandbox commands would be: bubblewrap, and slirp4netns
# with iptables for the proxy-only network. Ubuntu 24.04 refuses
# unprivileged user namespaces to programs without an AppArmor profile that
# allows them; this lifts that restriction, as the sandbox's setup guide
# tells people to.
set -euo pipefail

sudo apt-get update
sudo apt-get install -y bubblewrap slirp4netns iptables iproute2 uidmap
if [ -e /proc/sys/kernel/apparmor_restrict_unprivileged_userns ]; then
  sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0
fi
sudo modprobe nf_conntrack || true
bwrap --version
bwrap --unshare-user --ro-bind / / true
