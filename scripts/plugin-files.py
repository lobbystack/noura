#!/usr/bin/env python3
"""Write the plugin files a release carries, or check them.

plugin-files.py write <folders> <out> <id>...
    Zip each folder <folders>/<id> to <out>/<id>.noura-plugin.zip and list
    the files in <out>/plugin-files.txt, as `<id> <size> <sha256>`. The same
    input makes the same bytes.

plugin-files.py check <folder>
    Fail unless <folder>/plugin-files.txt lists all six plugins and
    <folder> holds exactly the files it lists.
"""

import hashlib
import sys
import zipfile
from pathlib import Path

LIST = "plugin-files.txt"
SUFFIX = ".noura-plugin.zip"
# app_core::DOWNLOADED_PLUGINS.
PLUGINS = ["chat", "dictation", "graph", "orbs", "projects", "transcription"]
# plugin_host::MAX_ARCHIVE_BYTES, past which Noura stops a download.
MOST_BYTES = 10 * 1024 * 1024


def describe(plugin, data):
    return f"{plugin} {len(data)} {hashlib.sha256(data).hexdigest()}"


def write(folders, out, plugins):
    if sorted(plugins) != PLUGINS:
        sys.exit(f"Expected the plugins {' '.join(PLUGINS)}.")
    out.mkdir(parents=True)
    lines = []
    for plugin in plugins:
        path = out / f"{plugin}{SUFFIX}"
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
            for file in sorted((folders / plugin).iterdir()):
                entry = zipfile.ZipInfo(file.name, (1980, 1, 1, 0, 0, 0))
                entry.create_system = 3
                entry.external_attr = 0o644 << 16
                entry.compress_type = zipfile.ZIP_DEFLATED
                archive.writestr(entry, file.read_bytes(), compresslevel=9)
        data = path.read_bytes()
        if len(data) > MOST_BYTES:
            sys.exit(f"{path.name} is {len(data)} bytes. Noura downloads {MOST_BYTES} at most.")
        lines.append(describe(plugin, data))
    (out / LIST).write_bytes(("\n".join(lines) + "\n").encode())
    print("\n".join(lines))


def check(folder):
    listed = folder / LIST
    if not listed.is_file():
        sys.exit(f"::error::{LIST} is missing.")
    lines = listed.read_text().splitlines()
    if sorted(line.split(" ")[0] for line in lines) != PLUGINS:
        sys.exit(f"::error::{LIST} doesn't list each of {', '.join(PLUGINS)} once.")
    problems = []
    for line in lines:
        plugin = line.split(" ")[0]
        file = folder / f"{plugin}{SUFFIX}"
        if not file.is_file():
            problems.append(f"{file.name} is missing.")
        elif describe(plugin, file.read_bytes()) != line:
            problems.append(f"{file.name} isn't the file {LIST} names.")
    for problem in problems:
        print(f"::error::{problem}")
    if problems:
        sys.exit(1)
    print(f"{LIST} matches all {len(lines)} plugin files.")


if sys.argv[1:2] == ["write"] and len(sys.argv) > 3:
    write(Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4:])
elif sys.argv[1:2] == ["check"] and len(sys.argv) == 3:
    check(Path(sys.argv[2]))
else:
    sys.exit(__doc__)
