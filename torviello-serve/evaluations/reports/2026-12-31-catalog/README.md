# Catalog check

The run is in [check.md](check.md) and [results.json](results.json). It was made before `check.py` judged every
returned score, compared the makers' configs and wrote digests, so `check.py release` does not accept it.

## Outcome

No entry passed, so none is released. H4 is not met and speed (part of FR-8) is open.

Only 8 distinct photos with a clear licence are in the repository; 20 are needed. None was downloaded or counted twice.

A side experiment, not part of the check: the same photos given as PNG, and a reference that resizes in floating point
instead of Pillow's 8-bit steps. PNG input did not remove the differences, so reading JPEG is not their main cause. The
floating-point reference came much closer for several D-FINE and MobileNetV4 pictures (D-FINE on `city.jpg`: worst
difference 0.534 with Pillow, 0.003 in floating point), but farther for some ResNet-50 pictures. The likely cause is that
the engine and Pillow round differently while resizing and that these scores move with it. This is not proven.
