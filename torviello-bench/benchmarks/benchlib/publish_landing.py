# Copyright (c) 2026 Torviello.
"""Publish a competitive-benchmark report to the landing page (spec LP-23).

After a benchmark run produces ``results.json``, this validates it through the
landing's own sync script, puts it on a branch cut from ``origin/main`` in a
throw-away worktree under ``.claude/worktrees/``, pushes that branch and opens a
pull request. It never merges: the repository's gates (rules-check, web tests,
the build's sha check) decide whether the landing page changes.

    python -m benchlib.publish_landing <results.json> [--dry-run]

``--dry-run`` prints the plan and runs nothing.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
WEB = Path("torviello-landing/web")
CONTENT = WEB / "src" / "content"


@dataclass(frozen=True)
class Plan:
    """Every command the publish runs, in order, as argument lists."""

    branch: str
    worktree: Path
    commands: tuple[tuple[str, ...], ...]
    title: str
    body: str


def branch_name(date: str, sha: str) -> str:
    """``bench-sync-2026-12-17-1a2b3c4d``: stable for one report, safe for git."""
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", date) or not re.fullmatch(r"[0-9a-f]{8,64}", sha):
        raise ValueError(f"bad date or sha: {date!r} {sha!r}")
    return f"bench-sync-{date}-{sha[:8]}"


def describe(results: dict) -> tuple[str, str, str]:
    """Date, label and one-sentence headline of a results document."""
    summary = results["summary"]
    return results["date"], results["label"], summary["headline_plain"]


def pr_body(results: dict, sha: str, source: Path) -> str:
    date, label, headline = describe(results)
    return (
        f"Resync of the landing page's benchmark data with `{source}`.\n\n"
        f"- Run: {label}, {date}, sha256 `{sha}`\n"
        f"- Report headline: {headline}\n\n"
        "The file is validated against the torviello.bench.compete/1 contract by "
        "`scripts/sync-benchmark.ts` and the build re-checks its sha256. Nothing here is "
        "edited by hand; every figure on the landing and benchmark pages is derived from the file."
    )


def plan(source: Path, results: dict, sha: str, worktree_root: Path) -> Plan:
    date, label, _ = describe(results)
    branch = branch_name(date, sha)
    tree = worktree_root / branch
    commands = (
        ("git", "fetch", "-q", "origin", "main"),
        ("git", "worktree", "add", "-q", "-b", branch, str(tree), "origin/main"),
        ("bun", "install", "--frozen-lockfile", "--cwd", str(tree / WEB)),
        ("bun", "run", "--cwd", str(tree / WEB), "scripts/sync-benchmark.ts", str(source)),
        ("git", "-C", str(tree), "add", str(CONTENT / "benchmark-results.json"), str(CONTENT / "benchmark-results.sha256")),
        ("git", "-C", str(tree), "commit", "-q", "-m", f"data(landing): resync the benchmark page with the {date} run"),
        ("git", "-C", str(tree), "push", "-q", "-u", "origin", branch),
    )
    return Plan(
        branch=branch,
        worktree=tree,
        commands=commands,
        title=f"data(landing): resync benchmark page with the {date} run ({label})",
        body=pr_body(results, sha, source),
    )


def main_checkout() -> Path:
    """The primary checkout, even when run from inside a worktree: worktrees live only at ``<repo>/.claude/worktrees``."""
    command = ("git", "rev-parse", "--path-format=absolute", "--git-common-dir")  # noqa: S607 - git from PATH
    out = subprocess.run(command, cwd=REPO, check=True, capture_output=True, text=True).stdout.strip()  # noqa: S603
    return Path(out).parent


def run(args: tuple[str, ...], cwd: Path = REPO) -> None:
    subprocess.run(args, cwd=cwd, check=True)  # noqa: S603


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="benchlib.publish_landing")
    parser.add_argument("results", type=Path)
    parser.add_argument("--dry-run", action="store_true")
    ns = parser.parse_args(argv)
    source = ns.results.resolve()
    raw = source.read_bytes()
    sha = hashlib.sha256(raw).hexdigest()
    p = plan(source, json.loads(raw), sha, main_checkout() / ".claude" / "worktrees")
    if ns.dry_run:
        for cmd in p.commands:
            sys.stdout.write(" ".join(cmd) + "\n")
        sys.stdout.write(f"gh pr create --base main --head {p.branch} --title {p.title!r}\n")
        return 0
    for cmd in p.commands:
        run(cmd)
    run(("gh", "pr", "create", "--base", "main", "--head", p.branch, "--title", p.title, "--body", p.body))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
