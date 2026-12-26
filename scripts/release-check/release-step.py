#!/usr/bin/env python3
"""Run release.yml's own steps outside a release.

release-step.py run <job> <step name> [<expression>=<value>]...
    Run the step's script with bash, as GitHub does. Each ${{ expression }}
    in it needs a value here. Nothing else about the step runs, so the caller
    sets its environment.

release-step.py same <workflow file>
    Fail unless that workflow hands the plugins from job to job with the same
    artifact steps as release.yml.

Needs PyYAML.
"""

import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / ".github/workflows"
ARTIFACT = re.compile(r"actions/(upload|download)-artifact@")


def steps(file, job):
    workflow = yaml.safe_load((WORKFLOWS / file).read_text(encoding="utf-8"))
    return workflow["jobs"][job]["steps"]


def run(job, name, values):
    found = [step for step in steps("release.yml", job) if step.get("name") == name]
    if len(found) != 1:
        sys.exit(f"release.yml's job {job} has {len(found)} steps named {name!r}.")
    script = found[0]["run"]
    for expression, value in values.items():
        script = re.sub(r"\$\{\{\s*" + re.escape(expression) + r"\s*\}\}", lambda _: value, script)
    if "${{" in script:
        sys.exit(f"The step {name!r} has an expression without a value:\n{script}")
    print(f"release.yml, {job}: {name}\n{script}", flush=True)
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder) / "step.sh"
        file.write_bytes(script.encode())
        # Windows would start WSL's bash by name. PATH finds Git's first.
        bash = shutil.which("bash")
        sys.exit(subprocess.run([bash, "-eo", "pipefail", file.as_posix()]).returncode)


def plugin_artifacts(file, job):
    return [
        (step["uses"], step["with"])
        for step in steps(file, job)
        if ARTIFACT.match(step.get("uses", "")) and step["with"].get("name") == "plugins"
    ]


def same(file):
    for job in ["plugins", "build", "publish"]:
        ours, theirs = plugin_artifacts(file, job), plugin_artifacts("release.yml", job)
        if not theirs or ours != theirs:
            sys.exit(f"::error::{file} passes the plugins to {job} as {ours}, release.yml as {theirs}.")
    print(f"{file} passes the plugins between jobs as release.yml does.")


if sys.argv[1:2] == ["run"] and len(sys.argv) >= 4:
    run(sys.argv[2], sys.argv[3], dict(value.split("=", 1) for value in sys.argv[4:]))
elif sys.argv[1:2] == ["same"] and len(sys.argv) == 3:
    same(sys.argv[2])
else:
    sys.exit(__doc__)
