# Catalog check

The run is in [check.md](check.md) and [results.json](results.json).

## Outcome

All three models answer as the preparation published with each file does on all 24 photos (H4): no score differs at the
five digits kept, and no object is missing. All three are marked `passed`.

The speeds are engine 1.4.0's, taken at a load under 5, but on a computer that was running other work (and on
battery). Two runs gave 10 and 13 ms (MobileNetV4), 38.5 and 39 ms (ResNet-50) and 61 ms (D-FINE); single short
series outside the check ranged from 8 to 29 ms and from 19 to 53 ms. Read them as an order of size, and measure
again on an idle computer on mains power before quoting them.

The two classifiers were asked a second time with the Neural Engine on, and CoreML answered. Scores differ from the
reference by at most 0.011 (MobileNetV4) and 0.022 (ResNet-50), under the proposed `T_SCORE_NE` of 0.03, which the
owner has still to confirm. On one photo MobileNetV4 names another class first: the reference's leading scores there
are within 0.001 of each other. The first load costs more than on the processor, because CoreML compiles the model;
the comparison at load is a small part of it (engine log `check_ms`).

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
