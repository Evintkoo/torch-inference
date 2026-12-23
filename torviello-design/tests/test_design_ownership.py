# Copyright (c) 2026 Torviello.
"""GOV-12.09: reusable design lives in torviello-design, not in a consumer."""

import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# The React console predates the rule; its move needs its own ticket.
LEGACY = ("torviello-landing/web/console/",)
DESIGN_HOMES = ("/components/ui/", "/components/layout/", "/styles/", "/typography/")


def test_no_consumer_unit_holds_reusable_design() -> None:
    git = shutil.which("git")
    assert git, "git is required to list the tracked files"
    command = [git, "ls-files"]
    listing = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True)  # noqa: S603
    tracked = listing.stdout.split()
    strays = [
        path
        for path in tracked
        if not path.startswith(("torviello-design/", *LEGACY))
        and path.endswith((".svelte", ".tsx", ".css"))
        and any(home in f"/{path}" for home in DESIGN_HOMES)
    ]
    assert strays == [], f"move these into torviello-design (GOV-12.09): {strays}"
