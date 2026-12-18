# Copyright (c) 2026 Torviello.
"""Which measured operation (Eval ID) covers each inventory process, and how.

A process the engine exposes as its own route or lifecycle step is measured "Direct".
A step inside a request (multipart parse, decode, forward, NMS) is a "Stage" of the row
that drives it: its cost is inside that row's totals. Where the engine reports the step
itself (debug `inference_timing` / `prepare_done`), the Stages sheet splits it out.
"""

from __future__ import annotations

DIRECT = "Direct"
STAGE = "Stage of the Eval row (cost inside its totals)"
LOGGED = "Split out on the Stages sheet (engine debug log)"
NOT_BUILT = "Not in this build (feature off)"
UNWIRED = "Unwired: no runtime path calls it"
NOT_MEASURED = "Not measured (needs network, OIDC issuer or config change)"


def _range(first: int, last: int) -> list[str]:
    return [f"P{index:03d}" for index in range(first, last + 1)]


MAP: dict[str, tuple[str, str]] = {}


def _set(ids: list[str], eval_id: str, kind: str) -> None:
    for pid in ids:
        MAP[pid] = (eval_id, kind)


_set(["P001"], "E01", DIRECT)
_set(_range(2, 8) + _range(10, 20), "E01", STAGE)
_set(["P009"], "", NOT_BUILT)
_set(["P021"], "E49", DIRECT)
_set(["P022", "P027", "P028"], "E33", STAGE)
_set(["P023"], "E42", DIRECT)
_set(["P024", "P025", "P026"], "", NOT_MEASURED)
_set(["P029", "P030", "P033", "P036", "P037", "P040", "P041"], "E31", STAGE)
_set(["P031"], "E75", DIRECT)
_set(["P032"], "E46", DIRECT)
_set(["P034"], "E43", DIRECT)
_set(["P035"], "E45", DIRECT)
_set(["P038", "P039"], "E66", DIRECT)
_set(["P042"], "E31", DIRECT)
_set(["P043"], "E30", DIRECT)
_set(["P044"], "E32", DIRECT)
_set(["P045"], "E32", STAGE)
_set(["P046"], "E33", DIRECT)
_set(["P047"], "E34", DIRECT)
_set(["P048"], "E37", DIRECT)
_set(["P049"], "E36", DIRECT)
_set(["P050"], "E39", DIRECT)
_set(["P051"], "E27", DIRECT)
_set(["P052", "P053", "P056", "P057", "P058", "P060"], "E27", STAGE)
_set(["P054", "P055", "P059", "P062"], "", NOT_MEASURED)
_set(["P061"], "E35", DIRECT)
_set(["P063"], "E16", DIRECT)
_set(["P064", "P065", "P066", "P068", "P069"], "E16", STAGE)
_set(["P067", "P071"], "", NOT_BUILT)
_set(["P070"], "E15", STAGE)
_set(["P072"], "E26", DIRECT)
_set(["P073", "P074"], "E52", STAGE)
_set(["P075", "P076", "P079"], "E52", LOGGED)
_set(["P077"], "E58", STAGE)
_set(["P078"], "", NOT_MEASURED)
_set(["P080", "P081", "P082"], "E68", STAGE)
_set(["P083"], "E52", DIRECT)
_set(_range(84, 89) + ["P097"], "E52", STAGE)
_set(["P086"], "E67", STAGE)
_set(_range(90, 96), "E52", LOGGED)
_set(["P098"], "E57", DIRECT)
_set(_range(99, 105), "E57", STAGE)
_set(["P101", "P102"], "E57", LOGGED)
_set(["P106"], "E58", DIRECT)
_set(_range(107, 110), "E58", STAGE)
_set(["P109"], "E58", LOGGED)
_set(["P111"], "E60", DIRECT)
_set(["P112", "P113", "P116", "P117"], "E60", STAGE)
_set(["P115"], "E60", LOGGED)
_set(["P114"], "E62", STAGE)
_set(["P118"], "E63", DIRECT)
_set(["P119", "P120", "P122", "P123"], "E63", STAGE)
_set(["P121"], "E63", LOGGED)
_set(["P124"], "E64", STAGE)
_set(["P125"], "E65", DIRECT)
_set(["P126"], "E70", DIRECT)
_set(["P127", "P132", "P138"], "E70", STAGE)
_set(["P128"], "E74", DIRECT)
_set(["P129", "P130", "P131", "P133", "P135", "P137"], "E71", STAGE)
_set(["P133"], "E71", DIRECT)
_set(["P134"], "E73", STAGE)
_set(["P136"], "E72", STAGE)
_set(_range(139, 142), "E52", LOGGED)
_set(["P143"], "", NOT_MEASURED)
_set(["P144"], "E01", STAGE)
_set(["P145", "P146"], "E50", STAGE)
_set(_range(147, 156), "", NOT_BUILT)
_set(["P157", "P158"], "E03", DIRECT)
_set(["P159"], "", NOT_BUILT)
_set(_range(160, 168), "", UNWIRED)


def annotate(inventory: list[dict[str, object]]) -> list[dict[str, object]]:
    """Add `eval_id` and `measurement` to each row; every inventory id must be mapped."""
    missing = [row["id"] for row in inventory if row["id"] not in MAP]
    if missing:
        raise KeyError(f"inventory rows without a mapping: {missing}")
    for row in inventory:
        eval_id, kind = MAP[str(row["id"])]
        row["eval_id"], row["measurement"] = eval_id, kind
    return inventory
