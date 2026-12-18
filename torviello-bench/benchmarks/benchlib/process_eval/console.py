# Copyright (c) 2026 Torviello.
"""Command-line output for the evaluation tools: results go to stdout, as in `benchlib.compete.emit`."""

import sys


def emit(*parts: object, flush: bool = False) -> None:
    """CLI output: one line on stdout (these are command-line tools, not services)."""
    sys.stdout.write(" ".join(str(part) for part in parts) + "\n")
    if flush:
        sys.stdout.flush()
