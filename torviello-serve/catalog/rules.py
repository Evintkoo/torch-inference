# Copyright (c) 2026 Torviello.
"""What check.py decides by, apart from running models. The Rust test of the
catalog (tests/unit/catalog.rs) holds the release to the same digests."""

import hashlib
import re
import tomllib

T_SCORE = 0.02  # absolute, on probabilities
# With the Neural Engine on, which computes in fp16 (proposed, frozen once the
# owner confirms it): the scores, and how near the reference's first two classes
# must be for the other one to lead.
T_SCORE_NE = 0.03
PHOTOS_NEEDED = 20
CONFIDENCE = 0.25  # the engine's default for detections
SAME_BOX = 0.9  # intersection over union of two boxes of one object
MEASURED = re.compile(r"^(memory_bytes|speed_ms|measured_on|passed) *=")


def blocks(catalog_text):
    """Each entry's own text, by id."""
    found = catalog_text.split("[[model]]\n")[1:]
    return {re.search(r'^id = "([^"]+)"', block, re.M)[1]: block for block in found}


def entry_digest(block, labels):
    """Of an entry as written, without what a run writes into it, and its labels."""
    kept = [line for line in block.splitlines() if not MEASURED.match(line)]
    return hashlib.sha256(("\n".join(kept).rstrip() + "\n").encode() + labels).hexdigest()


def photo_lines(photos_text):
    return [line for line in photos_text.splitlines() if line and not line.startswith("#")]


def photos_digest(photos_text):
    return hashlib.sha256("\n".join(photo_lines(photos_text)).encode()).hexdigest()


def photo_files(photos_text, root, folder):
    """(path, licence) of every listed photo, each there and unchanged."""
    found, digests = [], set()
    for line in photo_lines(photos_text):
        name, _source, licence, digest = line.split("\t")
        path = root / name if "/" in name else folder / name
        if not path.is_file():
            raise ValueError(f"the photo {name} is missing")
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(f"the photo {name} has changed")
        if digest in digests:
            raise ValueError(f"the photo {name} is listed twice")
        digests.add(digest)
        found.append((path, licence))
    return found


def judge_scores(said, reference, limit=T_SCORE, near=0.0):
    """(worst difference, what is wrong or None) over every returned score. Another
    top class passes only when the reference has it less than `near` behind."""
    differences = {one["label"]: abs(one["score"] - reference[one["label"]]) for one in said}
    worst = max(differences.values())
    top = max(reference, key=reference.get)
    first = said[0]["label"]
    if first != top and not reference[top] - reference[first] < near:
        return worst, f"top class {said[0]['label']!r}, reference {top!r}"
    off = [f"{label} off by {value:.4f}" for label, value in differences.items() if value > limit]
    return worst, ", ".join(off) or None


def judge_neural(said, reference):
    """[`judge_scores`] for answers from the Neural Engine."""
    return judge_scores(said, reference, T_SCORE_NE, T_SCORE_NE)


def neural_gap(written, facts, result):
    """Why a classifier's run with the Neural Engine on does not count, or None."""
    if written.get("task") != "classification":
        return None
    run = result.get("neural_engine") or {}
    checked = (
        run.get("passed")
        and run.get("backend") == "coreml"
        and len(run.get("photos", [])) >= PHOTOS_NEEDED
        and facts.get("t_score_ne") == T_SCORE_NE
    )
    return None if checked else "passed check with the Neural Engine on"


def overlap(a, b):
    width = min(a["x"] + a["width"], b["x"] + b["width"]) - max(a["x"], b["x"])
    height = min(a["y"] + a["height"], b["y"] + b["height"]) - max(a["y"], b["y"])
    both = max(width, 0) * max(height, 0)
    either = a["width"] * a["height"] + b["width"] * b["height"] - both
    return both / either if either > 0 else 0.0


def judge_boxes(expected, said):
    """(worst score difference, objects one side lacks, scores that are off).

    Two objects are one when they are of a kind and their boxes overlap; each
    answers for one of the other side only, those with like scores first. A
    score is compared within such a pair and nowhere else."""
    pairs = sorted(
        (
            (abs(one["confidence"] - other["confidence"]) <= T_SCORE, shared, i, j)
            for i, one in enumerate(expected)
            for j, other in enumerate(said)
            if one["label"] == other["label"]
            and (shared := overlap(one["box"], other["box"])) >= SAME_BOX
        ),
        reverse=True,
    )
    used, worst, off = [set(), set()], 0.0, []
    for _, _, i, j in pairs:
        if i in used[0] or j in used[1]:
            continue
        used[0].add(i)
        used[1].add(j)
        difference = abs(expected[i]["confidence"] - said[j]["confidence"])
        worst = max(worst, difference)
        if difference > T_SCORE:
            off.append(
                f"{expected[i]['label']} {expected[i]['confidence']:.3f} off by {difference:.4f}"
            )
    unmatched = [
        f"{one['label']} {one['confidence']:.3f} is in the {where} only"
        for side, objects, where in [(0, expected, "reference"), (1, said, "engine")]
        for index, one in enumerate(objects)
        if index not in used[side] and one["confidence"] >= CONFIDENCE + T_SCORE
    ]
    return worst, unmatched, off


def maker(config):
    """The preparation the maker's own preprocessor_config.json asks for."""
    size, shorter = config.get("size"), 0
    if config.get("do_center_crop"):
        side = config["crop_size"]["height"]
        shorter = size["shortest_edge"]
    elif isinstance(size, int):
        side = size
        # ConvNeXt's way: resize, then cut the middle out, for sides below 384.
        if config.get("crop_pct") and size < 384:
            shorter = int(size / config["crop_pct"])
    else:
        side = size["height"]
    normalize = config.get("do_normalize", True)
    return {
        "size": side,
        "resize_shorter": shorter,
        "resize_filter": {2: "triangle", 3: "bicubic"}[config["resample"]],
        "image_mean": config["image_mean"] if normalize else [],
        "image_std": config["image_std"] if normalize else [],
    }


def differences(written, read):
    """Where the catalog's preparation is not the maker's, or None."""
    absent = {"resize_shorter": 0, "image_mean": [], "image_std": []}
    wrong = [
        f"{name}: catalog {written.get(name, absent.get(name))}, maker {value}"
        for name, value in read.items()
        if written.get(name, absent.get(name)) != value
    ]
    return "; ".join(wrong) or None


def earlier_speed(facts, computer, entry, digest):
    """(speed in ms, when it was measured) from an earlier run of this very entry
    on this computer, or (None, None)."""
    if not facts or facts.get("computer") != computer:
        return None, None
    for result in facts.get("results", []):
        if (
            result["id"] == entry
            and result.get("entry_sha256") == digest
            and result.get("speed_ms") is not None
        ):
            when = {"date": facts.get("date"), "engine_version": facts.get("engine_version")}
            return result["speed_ms"], result.get("speed_from", when)
    return None, None


def release_gaps(catalog_text, facts, photos_text, labels):
    """What keeps each entry from a release; `labels` holds the files by name."""
    facts = facts or {}
    checked = {result["id"]: result for result in facts.get("results", [])}
    same_photos = facts.get("photos_sha256") == photos_digest(photos_text)
    same_threshold = facts.get("t_score") == T_SCORE
    entries = {one["id"]: one for one in tomllib.loads(catalog_text).get("model", [])}
    gaps = [] if entries else ["the catalog has no entry"]
    for entry, block in blocks(catalog_text).items():
        written = entries[entry]
        missing = [
            name for name in ("memory_bytes", "speed_ms", "measured_on") if name not in written
        ]
        if not written.get("licence", {}).get("url", "").startswith("https://"):
            missing.append("licence link")
        if written.get("passed") is not True:
            missing.append("passed = true")
        if not all(
            re.fullmatch("[0-9a-f]{64}", one.get("sha256", ""))
            for one in written.get("files", [{}])
        ):
            missing.append("sha256")
        result = checked.get(entry, {})
        if any(
            written[name] != result.get(name)
            for name in ("memory_bytes", "speed_ms")
            if name in written
        ):
            missing.append("measures as the run wrote them")
        digest = entry_digest(block, labels[written["labels"]])
        if not (
            result.get("passed")
            and len(result.get("photos", [])) >= PHOTOS_NEEDED
            and result.get("entry_sha256") == digest
            and same_photos
            and same_threshold
        ):
            missing.append("passed check of this entry and these photos")
        if gap := neural_gap(written, facts, result):
            missing.append(gap)
        if missing:
            gaps.append(f"{entry}: {', '.join(missing)}")
    return gaps
