# Copyright (c) 2026 Torviello.
"""The event tables of the runbook and the plan list the names the program writes."""

import re
from pathlib import Path

UNIT = Path(__file__).resolve().parents[2]


def written():
    """Every event name in the log's own source."""
    source = (UNIT / "src" / "infrastructure" / "log.rs").read_text()
    calls = r'(?:self\.write|self::line)\(\s*"(?:info|warn|error|debug)",\s*"([a-z_]+)"'
    return set(re.findall(calls, source))


def listed(path, heading):
    """The names in the first column of the first table under `heading`."""
    section = (UNIT / path).read_text().split(f"\n{heading}\n", 1)[1]
    rows = re.search(r"(?:^\|.*\n)+", section, re.MULTILINE).group().splitlines()[2:]
    return {name for row in rows for name in re.findall(r"`([a-z_]+)`", row.split("|")[1])}


def test_the_runbook_lists_every_event_the_program_writes():
    names = written()
    assert len(names) > 10
    assert listed("RUNBOOK.md", "### Log events") == names


def test_the_plan_lists_the_same_events():
    plan = "evaluations/2026-12-30-stage-1-plan.md"
    assert listed(plan, "## Logging and debugging") == written()
