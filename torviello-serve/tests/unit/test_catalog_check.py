# Copyright (c) 2026 Torviello.
"""The rules of catalog/check.py that need no model."""

import hashlib
import sys
from pathlib import Path

import pytest

CATALOG = Path(__file__).resolve().parents[2] / "catalog"
sys.path.insert(0, str(CATALOG))
import rules  # noqa: E402

ENTRY = 'id = "a"\nmemory_bytes = 1\nspeed_ms = 2.0\nmeasured_on = "x"\npassed = true\nname = "n"\n\n'


def test_the_digest_leaves_out_what_was_measured():
    digest = rules.entry_digest(ENTRY, b"alpha\n")
    # The same value is asked of the Rust reading of an entry.
    assert digest == "77e749103ae587649efe9b466db9a41c24450bdedd2e18c299fefc1282c9e005"
    assert rules.entry_digest('id = "a"\nname = "n"\n', b"alpha\n") == digest
    assert rules.entry_digest(ENTRY.replace('"n"', '"m"'), b"alpha\n") != digest
    assert rules.entry_digest(ENTRY, b"beta\n") != digest


def test_the_photo_digest_ignores_comments():
    assert rules.photos_digest("# a\none\ttwo\n\nthree\tfour\n") == (
        "29d1f66f38b175c408949a6d3743e9f5429261315f5cabe29768fd1a3cea4169")


def test_every_returned_score_is_judged():
    reference = {"cat": 0.6, "dog": 0.2, "eel": 0.1}
    said = [{"label": "cat", "score": 0.6}, {"label": "dog", "score": 0.2}]
    assert rules.judge_scores(said, reference)[1] is None
    said[1]["score"] = 0.2 + rules.T_SCORE + 0.0001
    worst, wrong = rules.judge_scores(said, reference)
    assert worst > rules.T_SCORE and "dog" in wrong
    said[1] = {"label": "dog", "score": 0.2}
    said[0]["label"] = "eel"
    assert "top class" in rules.judge_scores(said, reference)[1]


def box(x, confidence=0.9):
    return {"label": "cup", "confidence": confidence, "box": {"x": x, "y": 0, "width": 10, "height": 10}}


def test_each_object_is_matched_once():
    worst, unmatched, off = rules.judge_boxes([box(0), box(50)], [box(50), box(0)])
    assert (worst, unmatched, off) == (0.0, [], [])
    assert rules.judge_boxes([box(0), box(0)], [box(0)])[1] == ["cup 0.900 is in the reference only"]
    assert rules.judge_boxes([box(0)], [box(0), box(0)])[1] == ["cup 0.900 is in the engine only"]
    near = rules.CONFIDENCE + rules.T_SCORE / 2
    assert rules.judge_boxes([box(0, near)], [])[1] == []
    # Two boxes on one spot are paired so that as many as can be agree.
    assert rules.judge_boxes([box(0, 0.9), box(0, 0.5)], [box(0, 0.5), box(0, 0.9)])[2] == []


def test_scores_are_compared_for_one_box_only():
    """Two objects of one kind apart from each other are not one object whose
    score differs."""
    worst, unmatched, off = rules.judge_boxes([box(0, 0.9)], [box(50, 0.36)])
    assert (worst, off) == (0.0, [])
    assert len(unmatched) == 2
    worst, unmatched, off = rules.judge_boxes([box(0, 0.9)], [box(0, 0.9 - rules.T_SCORE - 0.001)])
    assert worst > rules.T_SCORE and unmatched == [] and "cup" in off[0]


MEAN, STD = [0.485, 0.456, 0.406], [0.229, 0.224, 0.225]


@pytest.mark.parametrize("config, wanted", [
    ({"do_resize": True, "do_center_crop": True, "crop_size": {"height": 224, "width": 224},
      "size": {"shortest_edge": 256}, "resample": 3, "do_normalize": True, "image_mean": MEAN, "image_std": STD},
     (224, 256, "bicubic", MEAN, STD)),
    ({"crop_pct": 0.875, "size": 224, "resample": 3, "do_normalize": True, "image_mean": MEAN, "image_std": STD},
     (224, 256, "bicubic", MEAN, STD)),
    ({"do_resize": True, "size": {"height": 640, "width": 640}, "resample": 2, "do_normalize": False,
      "image_mean": MEAN, "image_std": STD},
     (640, 0, "triangle", [], [])),
])
def test_the_makers_preparation_is_read(config, wanted):
    size, shorter, resize_filter, mean, std = wanted
    read = rules.maker(config)
    assert read == {"size": size, "resize_shorter": shorter, "resize_filter": resize_filter,
                    "image_mean": mean, "image_std": std}
    assert rules.differences(read, read) is None
    for name, other in [("size", size + 1), ("resize_shorter", shorter + 1), ("resize_filter", "nearest"),
                        ("image_mean", [0.5] * 3), ("image_std", [0.5] * 3)]:
        assert name in rules.differences({**read, name: other}, read)
    left_out = {name: value for name, value in read.items() if value not in (0, [])}
    assert rules.differences(left_out, read) is None


def test_a_missing_or_changed_photo_stops_the_check(tmp_path):
    (tmp_path / "root/sub").mkdir(parents=True)
    (tmp_path / "root/sub/a.jpg").write_bytes(b"a")
    folder = tmp_path / "photos"
    folder.mkdir()
    (folder / "b.jpg").write_bytes(b"b")
    sha = lambda text: hashlib.sha256(text).hexdigest()
    listed = f"sub/a.jpg\thttps://x\tCC0-1.0\t{sha(b'a')}\nb.jpg\thttps://y\tCC0-1.0\t{sha(b'b')}\n"
    found = rules.photo_files(listed, tmp_path / "root", folder)
    assert [(path.name, licence) for path, licence in found] == [("a.jpg", "CC0-1.0"), ("b.jpg", "CC0-1.0")]
    (folder / "b.jpg").write_bytes(b"c")
    with pytest.raises(ValueError, match="b.jpg"):
        rules.photo_files(listed, tmp_path / "root", folder)
    (folder / "b.jpg").unlink()
    with pytest.raises(ValueError, match="b.jpg"):
        rules.photo_files(listed, tmp_path / "root", folder)


def test_a_release_asks_for_a_check_of_this_entry_and_these_photos():
    block = ('id = "a"\npassed = true\nmemory_bytes = 1\nspeed_ms = 2.0\nmeasured_on = "x"\nlabels = "l"\n'
             f'[model.licence]\nurl = "https://x"\n[[model.files]]\nsha256 = "{"0" * 64}"\n')
    catalog = "# head\n[[model]]\n" + block
    photos = "a\tb\tc\td\n"
    result = {"id": "a", "passed": True, "entry_sha256": rules.entry_digest(block, b"one\n"), "photos": [{}] * 20,
              "memory_bytes": 1, "speed_ms": 2.0}
    facts = {"t_score": rules.T_SCORE, "photos_sha256": rules.photos_digest(photos), "results": [result]}
    labels = {"l": b"one\n"}
    assert rules.release_gaps(catalog, facts, photos, labels) == []
    for changed_catalog, changed_facts, changed_photos in [
        (catalog.replace("0" * 64, "1" * 64), facts, photos),
        (catalog, facts, photos + "e\tf\tg\th\n"),
        (catalog, None, photos),
        (catalog, {**facts, "results": [{**result, "passed": False}]}, photos),
        (catalog, {**facts, "results": [{**result, "photos": [{}] * 19}]}, photos),
        (catalog.replace("speed_ms = 2.0\n", ""), facts, photos),
        (catalog.replace("https://x", "http://x"), facts, photos),
        # A looser threshold, or none written, and figures that no run wrote.
        (catalog, {**facts, "t_score": 0.5}, photos),
        (catalog, {name: value for name, value in facts.items() if name != "t_score"}, photos),
        (catalog.replace("speed_ms = 2.0\n", "speed_ms = 1.0\n"), facts, photos),
        (catalog.replace("memory_bytes = 1\n", "memory_bytes = 2\n"), facts, photos),
        (catalog.replace("speed_ms = 2.0\n", "speed_ms = 1.0 # as it was\n"), facts, photos),
    ]:
        assert rules.release_gaps(changed_catalog, changed_facts, changed_photos, labels)


def test_a_release_offers_at_least_one_model_and_every_entry():
    """Serve lists only entries marked passed: an empty list must not ship."""
    assert rules.release_gaps("# nothing\n", None, "", {}) == ["the catalog has no entry"]
    block = ('id = "a"\nmemory_bytes = 1\nspeed_ms = 2.0\nmeasured_on = "x"\nlabels = "l"\n'
             f'[model.licence]\nurl = "https://x"\n[[model.files]]\nsha256 = "{"0" * 64}"\n')
    facts = {"t_score": rules.T_SCORE, "photos_sha256": rules.photos_digest(""), "results": [
        {"id": "a", "passed": True, "entry_sha256": rules.entry_digest(block, b"one\n"), "photos": [{}] * 20,
         "memory_bytes": 1, "speed_ms": 2.0}]}
    assert rules.release_gaps("[[model]]\n" + block, facts, "", {"l": b"one\n"}) == ["a: passed = true"]
    assert rules.release_gaps("[[model]]\npassed = true\n" + block, facts, "", {"l": b"one\n"}) == []
