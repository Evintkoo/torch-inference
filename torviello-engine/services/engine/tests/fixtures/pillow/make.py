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
    noise = random.Random(name)  # noqa: S311 (the same test pixels every run, not a secret)
    return Image.frombytes(mode, size, noise.randbytes(size[0] * size[1] * bands))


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
    ramps = Image.merge(
        "RGB",
        [
            Image.linear_gradient("L").resize(size),
            Image.radial_gradient("L").resize(size),
            Image.linear_gradient("L").rotate(90).resize(size),
        ],
    )
    draw = ImageDraw.Draw(ramps)
    draw.ellipse((8, 6, 40, 38), fill=(230, 40, 20))
    draw.line((0, 47, 63, 2), fill=(10, 240, 250), width=2)
    return Image.blend(ramps, noise("RGB", size, "grain"), 0.15)


def flaws(data):
    """Files as some cameras write them, which Pillow reads all the same."""
    jfif = data.index(b"JFIF\0") + 5
    scan = data.index(b"\xff\xda")
    spectral_end = scan + 2 + int.from_bytes(data[scan + 2 : scan + 4]) - 2
    second = 4 + int.from_bytes(data[4:6])  # the marker after the first segment
    assert data[spectral_end] == 63 and data[second] == 0xFF and data.endswith(b"\xff\xd9")

    def changed(at, byte):
        return data[:at] + bytes([byte]) + data[at + 1 :]

    def profile(*chunks):
        """The file with colour profile segments, each (its number, how many there are)."""
        segments = b""
        for number, count in chunks:
            body = b"ICC_PROFILE\0" + bytes([number, count]) + bytes(32)
            segments += b"\xff\xe2" + (len(body) + 2).to_bytes(2) + body
        return data[:second] + segments + data[second:]

    return {
        "jfif_2": changed(jfif, 2),
        # Samsung phones write 0 where the last coefficient, 63, belongs.
        "sos_se_0": changed(spectral_end, 0),
        "stray_before_end": data[:-2] + bytes(range(1, 9)) + data[-2:],
        "stray_in_header": data[:second] + b"\x00\x01" + data[second:],
        "trailer": data + b"trailer\xff\xd9\xff" + data[:64],
        "icc_missing": profile((1, 2)),
        "icc_number": profile((3, 2), (1, 2)),
        "icc_twice": profile((1, 2), (1, 2)),
    }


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
    for name, data in flaws((HERE / "photo.jpg").read_bytes()).items():
        path = HERE / f"{name}.jpg"
        path.write_bytes(data)
        with Image.open(path) as flawed, Image.open(HERE / "photo.decoded.png") as whole:
            assert flawed.convert("RGB").tobytes() == whole.tobytes(), name
    colour.convert("CMYK").save(HERE / "cmyk.jpg", quality=85)
    # A colour picture for a one channel model, as `convert("L")` makes it.
    noise("RGB", (23, 19), "luma").save(HERE / "luma.png")
    grey = noise("RGB", (23, 19), "luma").convert("L")
    grey.save(HERE / "luma.grey.png")
    grey.resize((11, 9), Image.Resampling.BILINEAR).save(HERE / "luma.small.png")


if __name__ == "__main__":
    main()
