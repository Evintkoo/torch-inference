# Catalog check, as run

Written by `check.py`; what people add belongs in README.md, which a run leaves alone.

Command: `catalog/check.py measure`. Computer: Apple M4, 24 GB, macOS 26.6.2. Engine build: release.
Reference: ONNX Runtime 1.32.0, Pillow 13.0.0. `T_SCORE` 0.02.
Engine: 1.3.0.
Per-photo differences and licences: [results.json](results.json).

| Model | Outcome | Photos | Worst score difference | Memory (bytes) | Speed (ms) |
| --- | --- | --- | --- | --- | --- |
| mobilenetv4-small | passed | 24 | 0.0 | 58769408 | open: load stayed above 5.0 (now 10.7) |
| resnet-50 | passed | 24 | 0.0 | 172818432 | open: load stayed above 5.0 (now 11.9) |
| dfine-small | passed | 24 | 0.0 | 225640448 | open: load stayed above 5.0 (now 6.1) |

## mobilenetv4-small

Every check held.

## resnet-50

Every check held.

## dfine-small

Every check held.
