# Catalog check

The run is in [check.md](check.md) and [results.json](results.json).

## Outcome

All three models answer as their makers' preparation does on all 24 photos (H4): no score differs at the five digits
kept, and no object is missing. **None is released yet:** the committed run has no speed (part of FR-8), so no entry
is marked `passed` and Serve offers none. A later run on a calm computer measured speed, but its values are not
committed: with entries offered, tests of the server that expect an empty model list fail and have to change first.

To close it, once those tests allow for offered entries, on a calm computer (load under 5), with a release engine
built with `--features onnx,turbojpeg` and a debug build of Serve:

```sh
torviello-serve/catalog/check.py measure --record
torviello-serve/catalog/check.py release
```

## What made the difference

The engine read JPEGs and resized with other arithmetic than Pillow. Every entry now asks for
`resample = "pillow"`; the run before this change failed H4 for all three models.

## Limits

One computer (Apple M4, macOS). Linux, Windows and x86 were not checked: libjpeg-turbo and ONNX Runtime take other
paths there. The crop offset is rounded down, as in the preprocessor of each ONNX repository.
