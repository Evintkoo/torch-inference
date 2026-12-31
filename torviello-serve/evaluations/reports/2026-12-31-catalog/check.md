# Catalog check, as run

Written by `check.py`; what people add belongs in README.md, which a run leaves alone.

Command: `catalog/check.py measure`. Computer: Apple M4, 24 GB, macOS 26.6.2. Engine build: release.
Reference: ONNX Runtime 1.32.0, Pillow 13.0.0. `T_SCORE` 0.02.
Engine: 1.4.0.
With the Neural Engine on: `T_SCORE_NE` 0.03; another top class passes only when the reference
has it less than that behind its first.
Per-photo differences and licences: [results.json](results.json).

| Model | Outcome | Photos | Worst score difference | Memory (bytes) | Speed (ms) |
| --- | --- | --- | --- | --- | --- |
| mobilenetv4-small | passed | 24 | 0.0 | 59572224 | 5.0, kept from 2026-12-31 (engine 1.3.0): load stayed above 5.0 (now 6.5) |
| resnet-50 | passed | 24 | 0.0 | 169082880 | 15.0, kept from 2026-12-31 (engine 1.3.0): load stayed above 5.0 (now 5.5) |
| dfine-small | passed | 24 | 0.0 | 226672640 | 81.5, kept from 2026-12-31 (engine 1.3.0): load rose to 9.3 while measuring |

With the Neural Engine on:

| Model | Outcome | Answered by | Worst score difference | First load (ms) | Next load (ms) |
| --- | --- | --- | --- | --- | --- |
| mobilenetv4-small | passed | coreml | 0.01019 | 769 (processor 138) | 199 |
| resnet-50 | passed | coreml | 0.02182 | 3959 (processor 308) | 299 |

## mobilenetv4-small

Every check held.

## resnet-50

Every check held.

## dfine-small

Every check held.
