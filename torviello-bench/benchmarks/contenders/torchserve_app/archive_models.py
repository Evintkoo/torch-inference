# Copyright (c) 2026 Torviello.
"""Build one .mar per route into a model store: `archive_models.py STORE route [route ...]`.

Each archive holds only the shared handler: the model files are loaded by the shared pipelines
from the same paths every other contender reads, so no weights are copied or changed.
"""

import sys
from pathlib import Path

from model_archiver.model_packaging import generate_model_archive

HANDLER = Path(__file__).resolve().parent / "torchserve_handler.py"


def main(store: str, routes: list[str]) -> None:
    for route in routes:
        sys.argv = [
            "torch-model-archiver", "--model-name", route, "--version", "1.0",
            "--handler", str(HANDLER), "--export-path", store, "--force",
        ]  # fmt: skip
        generate_model_archive()


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
