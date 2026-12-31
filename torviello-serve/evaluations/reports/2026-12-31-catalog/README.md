# Catalog check

Command: `catalog/check.py measure`. Computer: Apple M4, 24 GB, macOS 26.6.2. Engine build: release.
Reference: ONNX Runtime 1.32.0, Pillow 13.0.0. `T_SCORE` 0.02.
Per-photo differences and licences: [results.json](results.json).

| Model | Outcome | Photos | Worst score difference | Memory (bytes) | Speed (ms) |
| --- | --- | --- | --- | --- | --- |
| mobilenetv4-small | NOT passed | 8 | 0.05126 | 58884096 | open: load stayed above 5.0 (now 18.0) |
| resnet-50 | NOT passed | 8 | 0.02827 | 168476672 | open: load stayed above 5.0 (now 19.7) |
| dfine-small | NOT passed | 8 | 0.5341 | 235323392 | open: load stayed above 5.0 (now 21.6) |

## mobilenetv4-small

Failed: torviello-media/assets/landing/lic-ledger.jpg: top score off by 0.0513.
Failed: torviello-media/assets/landing/lic-proof.jpg: top class 'computer keyboard', reference 'abacus'.
Failed: only 8 photos, 20 are needed.

## resnet-50

Failed: torviello-media/assets/landing/builders.jpg: top score off by 0.0222.
Failed: torviello-media/assets/landing/lic-proof.jpg: top score off by 0.0283.
Failed: only 8 photos, 20 are needed.

## dfine-small

Failed: torviello-media/assets/landing/builders.jpg: objects that differ: laptop 0.755, laptop 0.778, diningtable 0.305.
Failed: torviello-media/assets/landing/city.jpg: objects that differ: train 0.294.
Failed: torviello-media/assets/landing/lic-closing.jpg: objects that differ: hot dog 0.481, hot dog 0.348, hot dog 0.275, hot dog 0.505, hot dog 0.303, hot dog 0.298, hot dog 0.287.
Failed: torviello-media/assets/landing/lic-proof.jpg: objects that differ: tvmonitor 0.528, person 0.273, tvmonitor 0.500.
Failed: only 8 photos, 20 are needed.

## Outcome (added by hand after the run)

No entry passed, so none is released. H4 is not met and speed (part of FR-8) is open.

Only 8 distinct photos with a clear licence are in the repository; 20 are needed. None was downloaded or counted twice.

A side experiment, not part of the check: the same photos given as PNG, and a reference that resizes in floating point
instead of Pillow's 8-bit steps. PNG input did not remove the differences, so reading JPEG is not their main cause. The
floating-point reference came much closer for several D-FINE and MobileNetV4 pictures (D-FINE on `city.jpg`: worst
difference 0.534 with Pillow, 0.003 in floating point), but farther for some ResNet-50 pictures. The likely cause is that
the engine and Pillow round differently while resizing and that these scores move with it. This is not proven.
