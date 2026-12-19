# Copyright (c) 2026 Torviello.
"""Spec LP-23: publishing a benchmark report to the landing page. Pure planning, real files."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from benchlib import publish_landing as pub

REPORT = Path(__file__).resolve().parents[2] / "evaluations/reports/2026-12-17-competitive-cpu/results.json"
SHA = "1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b"


def test_branch_name_is_stable_and_git_safe() -> None:
    assert pub.branch_name("2026-12-17", SHA) == "bench-sync-2026-12-17-1a2b3c4d"


@pytest.mark.parametrize(("date", "sha"), [("17-12-2026", SHA), ("2026-12-17", "xyz"), ("2026-12-17; rm", SHA)])
def test_a_bad_date_or_sha_is_refused(date: str, sha: str) -> None:
    with pytest.raises(ValueError):
        pub.branch_name(date, sha)


def test_the_plan_for_the_real_report_cuts_from_main_in_a_claude_worktree_and_never_merges() -> None:
    results = json.loads(REPORT.read_text())
    plan = pub.plan(REPORT, results, SHA, Path("/repo/.claude/worktrees"))
    flat = [" ".join(c) for c in plan.commands]
    assert flat[0] == "git fetch -q origin main"
    assert "worktree add -q -b bench-sync-2026-12-17-1a2b3c4d /repo/.claude/worktrees/bench-sync-2026-12-17-1a2b3c4d origin/main" in flat[1]
    assert any("scripts/sync-benchmark.ts" in c for c in flat)
    assert any(c.endswith("-u origin bench-sync-2026-12-17-1a2b3c4d") for c in flat)
    assert not any("merge" in c.split() for c in flat)
    assert "push" in flat[-1] and "main" not in flat[-1].split()[-1]


def test_the_pull_request_body_quotes_the_report_and_its_hash() -> None:
    results = json.loads(REPORT.read_text())
    body = pub.pr_body(results, SHA, REPORT)
    assert SHA in body
    assert results["summary"]["headline_plain"] in body
    assert "LOCAL-ONLY" in results["label"] or results["label"] in body
