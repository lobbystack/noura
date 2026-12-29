#!/usr/bin/env python3
"""Write a pacman database for one package: <name>.db and <name>.files.

pacman's own repo-add isn't packaged for Ubuntu 22.04, where releases are
built. Both files are gzipped tar archives that hold a folder for the package,
with a `desc` file and, in <name>.files, the list of its files.

Usage: scripts/pacman-database.py <name> <package.pkg.tar.zst> <output folder>
Needs bsdtar, which reads the package.
"""

import gzip
import hashlib
import io
import os
import subprocess
import sys
import tarfile

FIELDS = [
    ("pkgname", "NAME"),
    ("pkgbase", "BASE"),
    ("pkgver", "VERSION"),
    ("pkgdesc", "DESC"),
    ("size", "ISIZE"),
    ("url", "URL"),
    ("license", "LICENSE"),
    ("arch", "ARCH"),
    ("builddate", "BUILDDATE"),
    ("packager", "PACKAGER"),
    ("replaces", "REPLACES"),
    ("conflict", "CONFLICTS"),
    ("provides", "PROVIDES"),
    ("depend", "DEPENDS"),
    ("optdepend", "OPTDEPENDS"),
]


def bsdtar(*arguments):
    return subprocess.run(
        ["bsdtar", *arguments], check=True, stdout=subprocess.PIPE
    ).stdout.decode()


def section(name, values):
    return f"%{name}%\n" + "".join(f"{value}\n" for value in values) + "\n"


def main():
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    name, package, output = sys.argv[1:]

    info = {}
    for line in bsdtar("-xOf", package, ".PKGINFO").splitlines():
        if line and not line.startswith("#"):
            key, _, value = line.partition(" = ")
            info.setdefault(key.strip(), []).append(value.strip())
    for key in ("pkgname", "pkgver", "arch", "size"):
        if key not in info:
            sys.exit(f"{package} has no {key} in its .PKGINFO.")

    with open(package, "rb") as file:
        digest = hashlib.file_digest(file, "sha256") if hasattr(
            hashlib, "file_digest"
        ) else hashlib.sha256(file.read())
    desc = section("FILENAME", [os.path.basename(package)])
    desc += section("CSIZE", [os.path.getsize(package)])
    desc += section("SHA256SUM", [digest.hexdigest()])
    for key, field in FIELDS:
        if key in info:
            desc += section(field, info[key])
    listing = sorted(
        path.removeprefix("./")
        for path in bsdtar("-tf", package).splitlines()
        if not path.removeprefix("./").startswith(".")
    )

    folder = f"{info['pkgname'][0]}-{info['pkgver'][0]}"
    for suffix, entries in (
        ("db", {"desc": desc}),
        ("files", {"desc": desc, "files": section("FILES", listing)}),
    ):
        with open(os.path.join(output, f"{name}.{suffix}"), "wb") as raw, gzip.GzipFile(
            filename="", mode="wb", fileobj=raw, mtime=0
        ) as zipped, tarfile.open(
            fileobj=zipped, mode="w", format=tarfile.USTAR_FORMAT
        ) as archive:
            member = tarfile.TarInfo(folder)
            member.type = tarfile.DIRTYPE
            member.mode = 0o755
            archive.addfile(member)
            for file_name, text in entries.items():
                data = text.encode()
                member = tarfile.TarInfo(f"{folder}/{file_name}")
                member.mode = 0o644
                member.size = len(data)
                archive.addfile(member, io.BytesIO(data))


main()
