# Copyright (c) 2026 Torviello.
"""What release.yml must hold to for Serve's downloads."""

import json
import re
import subprocess
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[3]
RELEASE = yaml.safe_load((ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8"))
JOBS = RELEASE["jobs"]


def steps(*jobs):
    return [step for job in jobs for step in JOBS[job]["steps"]]


def ignored(path: str) -> bool:
    check = ["git", "check-ignore", "-q", "--no-index", path]
    return subprocess.run(check, cwd=ROOT, check=False).returncode == 0


def test_serve_jobs_leave_the_checkout_clean():
    """A file that git does not ignore makes every manifest say `dirty`."""
    written = []
    for step in steps("serve-page", "build-serve"):
        run = step.get("run", "")
        written += re.findall(r"(?:--out|--dest)[ =]+(\S+)", run)
        written += re.findall(r"-m zipfile -e \S+ (\S+)", run)
    assert written
    for path in written:
        path = path.strip("\"'")
        assert path.startswith("$RUNNER_TEMP") or ignored(path), path


def test_only_a_pushed_tag_publishes():
    """A run started by hand on a tag must build and publish nothing."""
    conditions = [JOBS["release"]["if"]]
    for step in steps("container"):
        conditions += [str(step[key]) for key in ("if",) if key in step]
        conditions += [str(step["with"]["push"])] if "push" in step.get("with", {}) else []
    publishing = [c for c in conditions if "refs/tags/v" in c]
    assert len(publishing) == 5
    for condition in publishing:
        assert "github.event_name == 'push'" in condition, condition


def test_the_browser_test_has_a_time_limit_of_its_own():
    (step,) = [s for s in steps("build-serve") if "test:package" in s.get("run", "")]
    assert step["timeout-minutes"] <= 20


def test_the_packaging_notes_name_scripts_that_exist():
    notes = (ROOT / "torviello-serve/packaging/README.md").read_text(encoding="utf-8")
    scripts = json.loads((ROOT / "torviello-serve/web/package.json").read_text(encoding="utf-8"))["scripts"]
    named = re.findall(r"bun run ([\w:]+)", notes)
    assert named and set(named) <= set(scripts), named
