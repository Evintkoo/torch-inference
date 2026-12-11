# Copyright (c) 2026 Torviello.
"""T-LANE-07: `frozen.json` is written once, hash-checked, and held to its ceilings (F13)."""

import pytest
from benchlib import frozen

FROZEN = {"cell_seconds": {"w1/c1": 12, "w2/c128": 120}, "T_RAW_LAT": 0.95, "S": 0.1}
FROZEN_PROFILE = {**FROZEN, "T_RAW_LAT": 0.925}  # min(0.95, max(0.85, 1 - 0.75 * 0.1))


def test_t_lane_07_frozen_json_is_written_once_and_hash_checked(tmp_path) -> None:
    path = tmp_path / "frozen.json"
    frozen.write_frozen(path, FROZEN_PROFILE)
    assert frozen.check_frozen(path) == FROZEN_PROFILE
    assert "T_LIMIT" not in path.read_text(encoding="utf-8")
    with pytest.raises(FileExistsError):
        frozen.write_frozen(path, FROZEN_PROFILE)  # a second write is refused
    # F13: a later run rewrites the file without the hash
    path.write_text(path.read_text(encoding="utf-8").replace("120", "121"), encoding="utf-8")
    with pytest.raises(ValueError, match="hash"):
        frozen.check_frozen(path)


@pytest.mark.parametrize(
    ("edit", "match"),
    [
        ({"cell_seconds": {"w1/c1": 121}}, "120 s"),
        ({"cell_seconds": {"w7/c1": 601}}, "600 s"),
        ({"cell_seconds": {"w7/c1": 59}}, "60 s"),  # FR-11: a real-model cell lasts at least 60 s
        ({"T_RAW_LAT": 0.96, "S": 0.0}, "0.95"),
        ({"T_RAW_LAT": 0.9}, "S"),  # not min(0.95, max(0.85, 1 - 0.75 S)) of the recorded S
        ({"T_LIMIT": []}, "T_LIMIT"),
    ],
)
def test_t_lane_07_a_value_over_its_ceiling_is_rejected(tmp_path, edit, match) -> None:
    with pytest.raises(ValueError, match=match):
        frozen.write_frozen(tmp_path / "frozen.json", {**FROZEN_PROFILE, **edit})
    assert not (tmp_path / "frozen.json").exists()
