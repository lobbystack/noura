#!/usr/bin/env python3
"""Check that the packaged app can start on the oldest macOS Noura supports.

check-macos-target.py objects <version> < <cargo's JSON messages>
    Fail when a library that a build script compiled is built for a newer
    macOS. Such code skips its own version checks.

check-macos-target.py app <version> <app>
    Fail unless every Mach-O file in <app>, on each architecture, is built
    for exactly <version> and can start there: each library and symbol it can't
    start without must be in macos-imports.txt. Weak imports don't count,
    since the app starts without them.

check-macos-target.py add <version> <SDK> <app>
    Add to macos-imports.txt what <app> imports and the SDK of that macOS
    has, then check <app>. docs/releasing.md says where to get the SDK.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

LIST = Path(__file__).with_name("macos-imports.txt")
MAGIC = {b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf"}


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def number(version):
    parts = [int(part) for part in version.split(".")]
    return tuple(parts + [0] * (3 - len(parts)))


def load_commands(path, *options):
    """The macOS versions `path` is built for, and the libraries it needs."""
    versions, libraries, command = set(), set(), ""
    for line in run("otool", *options, "-l", str(path)).splitlines():
        words = line.split()
        if words[:1] == ["cmd"]:
            command = words[1]
        elif words[:1] == ["minos"] or (
            words[:1] == ["version"] and command == "LC_VERSION_MIN_MACOSX"
        ):
            versions.add(words[1])
        elif words[:1] == ["name"] and command == "LC_LOAD_DYLIB":
            libraries.add(words[1])
    return versions, libraries


def programs(app):
    """Each Mach-O file in `app` with each of its architectures."""
    for path in sorted(app.rglob("*")):
        if path.is_symlink() or not path.is_file():
            continue
        with path.open("rb") as file:
            if file.read(4) not in MAGIC:
                continue
        for arch in run("lipo", "-archs", str(path)).split():
            yield path, arch


def imports(path, arch):
    """The libraries and symbols `path` can't start without."""
    _, libraries = load_commands(path, "-arch", arch)
    symbols = re.findall(
        r"\(undefined\) external (\S+)", run("nm", "-arch", arch, "-m", "-u", str(path))
    )
    return libraries | set(symbols)


def listed():
    lines = LIST.read_text().splitlines()
    return {line for line in lines if line and not line.startswith("#")}


def check_app(target, app):
    known, found, errors = listed(), 0, []
    for path, arch in programs(app):
        found += 1
        name = f"{path.relative_to(app)} ({arch})"
        versions, _ = load_commands(path, "-arch", arch)
        if {number(version) for version in versions} != {number(target)}:
            built = ", ".join(sorted(versions)) or "no version"
            errors.append(f"{name} is built for macOS {built} instead of {target}.")
        for item in sorted(imports(path, arch) - known):
            errors.append(f"{name} can't start without {item}, which isn't in {LIST.name}.")
    if not found:
        errors.append(f"{app} holds no program.")
    if errors:
        print("\n".join(errors), file=sys.stderr)
        sys.exit(
            f"The app may not start on macOS {target}. docs/releasing.md says what to do."
        )
    print(f"{app.name} needs nothing newer than macOS {target} to start.")


def check_objects(target):
    found, errors = 0, []
    for line in sys.stdin:
        message = json.loads(line)
        if message["reason"] != "build-script-executed":
            continue
        for library in sorted(Path(message["out_dir"]).rglob("*.a")):
            found += 1
            versions, _ = load_commands(library)
            newer = [version for version in versions if number(version) > number(target)]
            if newer:
                errors.append(f"{library} is built for macOS {', '.join(sorted(newer))}.")
    if not found:
        errors.append("Cargo named no library that a build script compiled.")
    if errors:
        print("\n".join(errors), file=sys.stderr)
        sys.exit(f"The app's native code must be built for macOS {target}.")
    print(f"{found} native libraries are built for macOS {target} or earlier.")


def exports(sdk):
    """Every library in `sdk`, and every symbol they export."""
    names = set()
    prefixes = {
        "objc-classes": ["_OBJC_CLASS_$_", "_OBJC_METACLASS_$_"],
        "objc-eh-types": ["_OBJC_EHTYPE_$_"],
        "objc-ivars": ["_OBJC_IVAR_$_"],
        "symbols": [""],
        "weak-symbols": [""],
        "thread-local-symbols": [""],
    }
    for folder in ["usr/lib", "System/Library/Frameworks"]:
        for stub in (sdk / folder).rglob("*.tbd"):
            text = stub.read_text()
            names.update(re.findall(r"^install-name:\s*'?([^'\s]+)", text, re.M))
            for kind, values in re.findall(r"([a-z-]+):\s*\[([^\]]*)\]", text):
                for value in re.findall(r"[^\s,'\"]+", values):
                    names.update(prefix + value for prefix in prefixes.get(kind, []))
    return names


def add(target, sdk, app):
    version = json.loads((sdk / "SDKSettings.json").read_text())["Version"]
    if number(version)[:2] != number(target)[:2]:
        sys.exit(f"{sdk} is the SDK of macOS {version}, not {target}.")
    needed = set().union(*(imports(path, arch) for path, arch in programs(app)))
    head = [line for line in LIST.read_text().splitlines() if line.startswith("#")]
    items = sorted(listed() | (needed & exports(sdk)))
    LIST.write_text("\n".join(head + items) + "\n")
    check_app(target, app)


def main(arguments):
    if arguments[:1] == ["objects"] and len(arguments) == 2:
        check_objects(arguments[1])
    elif arguments[:1] == ["app"] and len(arguments) == 3:
        check_app(arguments[1], Path(arguments[2]))
    elif arguments[:1] == ["add"] and len(arguments) == 4:
        add(arguments[1], Path(arguments[2]), Path(arguments[3]))
    else:
        sys.exit(__doc__)


main(sys.argv[1:])
