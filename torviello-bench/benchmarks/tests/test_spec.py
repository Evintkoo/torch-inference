# Copyright (c) 2026 Torviello.
"""T-SPEC-1 / T-DOC-1: the competitive-ranking checks exist, trace to RP-016, and are documented."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = ROOT / "specifications"


def test_ac_bench_08_and_09_exist_and_trace_to_rp_016() -> None:
    table = (SPEC / "acceptance-criteria.md").read_text(encoding="utf-8")
    for number in ("08", "09"):
        check = (SPEC / "checks" / f"AC-BENCH-{number}.md").read_text(encoding="utf-8")
        assert "RP-016" in check and f"AC-BENCH-{number}" in table


def test_feature_has_the_ranking_and_beat_scenarios() -> None:
    feature = next((SPEC / "features").glob("*.feature")).read_text(encoding="utf-8")
    assert "Rank on one host only as a qualified relative result" in feature
    assert "Call a beat only under the beat rule" in feature


def test_benchmarks_doc_carries_the_amended_local_rule() -> None:
    text = (ROOT.parent / "torviello-docs/docs/BENCHMARKS.md").read_text(encoding="utf-8")
    assert "Local results do not establish cross-hardware or competitor claims" not in text
    assert "AC-BENCH-08" in text and "AC-BENCH-09" in text
