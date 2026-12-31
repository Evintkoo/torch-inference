#!/usr/bin/env -S uv run --script
# Copyright (c) 2026 Torviello.
# /// script
# requires-python = ">=3.11,<3.15"
# dependencies = ["pillow==13.0.0"]
# ///
"""Writes the pictures and the answers of Pillow 13.0.0 that the engine must match.

Run it beside the files it writes: `make.py`. The pictures are made from a fixed
seed, so a run changes nothing unless Pillow or this file changed.
"""

import random
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
FILTERS = {"bilinear": Image.Resampling.BILINEAR, "bicubic": Image.Resampling.BICUBIC}
# name: (mode, source size, target size)
RESIZES = {
    "down": ("RGB", (61, 43), (23, 17)),
    "up": ("RGB", (13, 9), (40, 31)),
    # The height shrinks by more than twice the width does: vertical pass first.
    "portrait": ("RGB", (17, 90), (14, 20)),
    # By exactly twice as much: horizontal pass first. One row more: vertical first.
    "level": ("RGB", (30, 40), (20, 20)),
    "tipped": ("RGB", (30, 41), (20, 20)),
    "edges": ("RGB", (48, 32), (31, 45)),
    "grey": ("L", (37, 53), (16, 24)),
    "grey_up": ("L", (11, 7), (29, 19)),
    "column": ("RGB", (1, 50), (5, 7)),
    "row": ("RGB", (50, 1), (7, 5)),
    "tall": ("RGB", (3, 200), (3, 40)),
    "wide": ("RGB", (200, 3), (40, 3)),
    # The shorter side to 24 and the longer rounded down, as a crop model asks.
    "crop": ("RGB", (40, 29), (33, 24)),
}


def noise(mode, size, name):
    bands = len(mode)
    return Image.frombytes(mode, size, random.Random(name).randbytes(size[0] * size[1] * bands))


def blocks(size):
    """Black and full colours side by side, where bicubic overshoots both ends."""
    picture = Image.new("RGB", size)
    colours = [(0, 0, 0), (255, 255, 255), (255, 0, 0), (0, 255, 255)]
    draw = ImageDraw.Draw(picture)
    for x in range(0, size[0], 5):
        for y in range(0, size[1], 4):
            draw.rectangle((x, y, x + 4, y + 3), fill=colours[(x // 5 + y // 4) % len(colours)])
    return picture


def photo(size):
    """Smooth ramps, hard shapes and grain, so that JPEG decoders disagree."""
    ramps = Image.merge("RGB", [
        Image.linear_gradient("L").resize(size),
        Image.radial_gradient("L").resize(size),
        Image.linear_gradient("L").rotate(90).resize(size),
    ])
    draw = ImageDraw.Draw(ramps)
    draw.ellipse((8, 6, 40, 38), fill=(230, 40, 20))
    draw.line((0, 47, 63, 2), fill=(10, 240, 250), width=2)
    return Image.blend(ramps, noise("RGB", size, "grain"), 0.15)


def main():
    for name, (mode, source, target) in RESIZES.items():
        picture = blocks(source) if name == "edges" else noise(mode, source, name)
        picture.save(HERE / f"{name}.png", optimize=True)
        for filter_name, how in FILTERS.items():
            picture.resize(target, how).save(HERE / f"{name}.{filter_name}.png", optimize=True)
    colour = photo((64, 48))
    exif = Image.Exif()
    exif[0x0112] = 6  # shown turned a quarter to the right
    jpegs = {
        "photo": (colour, {}),
        "progressive": (colour, {"progressive": True}),
        "grey_photo": (colour.convert("L"), {}),
        "rotated": (colour, {"exif": exif}),
    }
    for name, (picture, options) in jpegs.items():
        path = HERE / f"{name}.jpg"
        picture.save(path, quality=85, **options)
        with Image.open(path) as saved:
            saved.convert("RGB").save(HERE / f"{name}.decoded.png", optimize=True)
    colour.convert("CMYK").save(HERE / "cmyk.jpg", quality=85)
    # A colour picture for a one channel model, as `convert("L")` makes it.
    noise("RGB", (23, 19), "luma").save(HERE / "luma.png")
    noise("RGB", (23, 19), "luma").convert("L").save(HERE / "luma.grey.png")


if __name__ == "__main__":
    main()
