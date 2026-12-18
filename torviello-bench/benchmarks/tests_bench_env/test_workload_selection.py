# Copyright (c) 2026 Torviello.
"""T-SEL-*: a focused campaign runs only the named workloads and refuses unknown names."""

import pytest
from benchlib import compete


def test_t_sel_1_no_filter_runs_every_workload() -> None:
    assert compete.select_workloads(None) == compete.WORKLOADS


def test_t_sel_2_a_named_workload_is_the_only_one_selected() -> None:
    chosen = compete.select_workloads(["w2-classify-resnet18"])
    assert [w.id for w in chosen] == ["w2-classify-resnet18"]


def test_t_sel_3_an_unknown_workload_is_refused() -> None:
    with pytest.raises(SystemExit, match="w9-nope"):
        compete.select_workloads(["w2-classify-resnet18", "w9-nope"])
