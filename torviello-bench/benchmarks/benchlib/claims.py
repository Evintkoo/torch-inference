# Copyright (c) 2026 Torviello.
"""Claim lint: a speed claim must be backed by a verdict and carry its scope (AC-BENCH-07, F7)."""

from __future__ import annotations

import re
from typing import Any

CLAIM = re.compile(r"\b(fastest|faster|beats?|outperforms?|lightest|lighter)\b", re.IGNORECASE)
SCOPE_WORDS = ("local-only", "this host", "apple m4", "one computer", "same-host")


def lint(text: str, results: dict[str, Any]) -> list[str]:
    """Return one finding per sentence that claims speed without support."""
    beats = [v for v in results.get("verdicts", []) if v.get("beat")]
    scoped = any(word in text.lower() for word in SCOPE_WORDS)
    findings = []
    for sentence in re.split(r"(?<=[.!?])\s+|\n+", text):
        if not CLAIM.search(sentence):
            continue
        if re.search(r"\b(not|never|no|n't)\b", sentence, re.IGNORECASE):
            continue  # a negated or qualified statement is not a claim
        if not beats:
            findings.append(f"claim without any beat verdict: {sentence.strip()[:100]}")
        elif not scoped:
            findings.append(
                f"claim without its scope (hardware, date, label): {sentence.strip()[:100]}"
            )
    return findings
