# The tools that sign Noura's Linux repositories, each at one fixed version:
# the base image by its digest, and Ubuntu's packages as they were on one day.
# scripts/sign-linux-release.sh builds this image. To move to newer tools,
# change both and run scripts/test-linux-repositories.sh.
FROM ubuntu:24.04@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09
# The base has no certificates, so apt can't check the snapshot server's.
# It checks Ubuntu's signature on the index and each package's checksum.
RUN printf 'Types: deb\nURIs: https://snapshot.ubuntu.com/ubuntu/20261215T000000Z/\nSuites: noble noble-updates noble-security\nComponents: main universe\nSigned-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n' \
    > /etc/apt/sources.list.d/ubuntu.sources \
  && apt-get -o Acquire::https::Verify-Peer=false -o APT::Update::Error-Mode=any update \
  && DEBIAN_FRONTEND=noninteractive apt-get -o Acquire::https::Verify-Peer=false \
    install -y --no-install-recommends \
    apt-utils createrepo-c gnupg gpgv libarchive-tools python3 rpm \
  && rm -rf /var/lib/apt/lists/*
