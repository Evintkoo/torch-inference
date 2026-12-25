# ResNet-18 on a quiet Mac (LOCAL-ONLY)

One Apple M4 Mac, 2026-12-25, on battery. 3 interleaved rounds, load1 3.53 to 4.95, CPU busy 8% to 39%, 0 errors. New engine:
`torviello-engine-6d89cc3d` (iteration 5, built with CoreML). Old engine: `torviello-engine-fix1`. Raw data: `accel.json`.

| Server | Requests/s, 1 client (median, range) | 2 clients (median, range) |
|---|---|---|
| New engine, CoreML | 849.7 (828.6 to 849.8) | 1561.2 (1552.2 to 1602.8) |
| FastAPI + ONNX Runtime, same CoreML model | 438.1 (410.4 to 481.8) | 808.5 (749.6 to 876.7) |
| Old engine, CPU | 119.5 (100.4 to 145.4) | 165.3 (152.9 to 167.5) |
| FastAPI + PyTorch, CPU | 101.4 (95.8 to 108.6) | 133.4 (128.6 to 140.7) |

| New engine against | 1 client | 2 clients | Slowest new run against fastest other run |
|---|---|---|---|
| FastAPI + ONNX Runtime, same CoreML model | 1.94x | 1.93x | 1.7x and 1.7x |
| Old engine, CPU | 7.11x | 9.44x | 5.6x and 9.2x |
| FastAPI + PyTorch, CPU | 8.38x | 11.7x | 7.6x and 11.0x |

Every new run beat every other run. On the quiet host of 2026-12-17 the old engine reached 148 requests/s with 1 client and 155 with 2.
Here it is back at that level with 2 clients. With 1 client only the third round (145.4) is; the other two were slower, so the 7.11x may
be too high and 5.6x is the safe figure. This run replaces the ratios measured on busier hosts on 2026-12-23 and 2026-12-24.

## How to quote it

- Same model, same chip: **1.9x the requests of FastAPI with ONNX Runtime and CoreML**.
- Neural Engine against CPU: **8.4x (1 client) and 11.7x (2 clients) FastAPI with PyTorch on the CPU**. Always say that the two sides
  use different hardware. It is not a like-for-like server comparison.
- Always say: one Apple M4 Mac, image classification with ResNet-18, CoreML turned on (`coreml = true`; it is off by default).

## Not measured

Other Macs, AC power, other models, more than 2 clients.
