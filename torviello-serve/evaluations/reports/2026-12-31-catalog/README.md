# Catalog check

The run is in [check.md](check.md) and [results.json](results.json).

## Outcome

All three models answer as the preparation published with each file does on all 24 photos (H4): no score differs at the
five digits kept, and no object is missing. All three are marked `passed` in the catalog and Serve offers them. The
speeds (5.0, 15.0 and 81.5 ms for one photo) were measured earlier the same day with engine 1.3.0 and kept, because this
computer was not calm during the last run; `check.md` says so per model.

The two classifiers were asked a second time with the Neural Engine on, and CoreML answered. Scores differ from the
reference by at most 0.011 (MobileNetV4) and 0.022 (ResNet-50), under the proposed `T_SCORE_NE` of 0.03, which the
owner has still to confirm. On one photo MobileNetV4 names another class first: the reference's leading scores there
are within 0.001 of each other. The first load costs more than on the processor, because CoreML compiles the model;
the comparison at load is 15 to 60 ms of it (engine log `check_ms`, measured apart from this run).

To run it again, on a calm computer (load under 5) for new speeds, with a release engine built with
`--features onnx,turbojpeg` and a debug build of Serve:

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
