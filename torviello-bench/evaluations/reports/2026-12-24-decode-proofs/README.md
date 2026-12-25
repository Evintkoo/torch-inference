# Iteration 6: large JPEGs opened at a reduced size (LOCAL-ONLY)

One Apple M4 Mac, 2026-12-24, AC power, CoreML model. One binary (`dee76021`, features `engine,onnx,turbojpeg`) with
`inference_scaled_jpeg` off and on, in rotation, 3 rounds. The host passed the gate before every cell (load1 6.7 to 19.8, CPU busy
13% to 60%) but was not quiet. Ticket 0087, plan `../../plans/2026-12-24-engine-iteration-6-scaled-jpeg.md`.

## Result (`after/timing.json`, medians)

| Image | Prepare off, ms | on, ms | Faster | Requests/s, 1 client | 2 clients |
|---|---|---|---|---|---|
| noise-224 | 0.479 | 0.275 | 1.74x (overlap) | 0.87x (overlap) | 0.91x (overlap) |
| noise-1024 | 5.836 | 4.492 | 1.3x (overlap) | 1.04x (overlap) | 1.18x (overlap) |
| photo-0 | 5.943 | 4.252 | 1.4x | 1.78x | 1.71x |
| photo-1 | 7.883 | 4.621 | 1.71x | 1.92x (overlap) | 1.95x |
| photo-12mp | 41.213 | 11.408 | 3.61x | 5.88x | 5.07x |
| photo-2 | 6.781 | 2.109 | 3.22x | 1.51x | 2.93x |
| photo-3 | 6.202 | 1.415 | 4.38x | 3.37x | 3.68x |
| photo-4 | 5.732 | 0.939 | 6.1x | 1.44x (overlap) | 1.09x (overlap) |
| photo-5 | 5.871 | 1.967 | 2.98x | 1.92x (overlap) | 3.28x |

"Overlap" means the runs with the setting on and off overlapped, so no claim is made for that cell. `photo-0` to `photo-5` have a short
side of 1024 pixels; `photo-12mp` is 4032x3024, enlarged from a smaller photo. `noise-224` is not reduced, so it takes the old path.

## Verdicts

| Id | Verdict | Evidence |
|---|---|---|
| H1 prepare at least 1.8x faster on every photo | **falsified as written** | 5 of 7 photos reach 3.0x to 6.1x; `photo-0` (1.4x) and `photo-1` (1.71x), the most detailed ones, do not |
| H2 scores within 0.02, same top class | **holds** | 71 of 71 images, worst 0.0154 (`after/parity.json`) |
| H3 224-pixel requests do not slow down | **not settled** | runs overlap; the medians moved by 9% to 13%. The only added work is reading the JPEG header |
| H4 setting off changes nothing | **holds** | the prepared floats are equal bit for bit (T-JPG-3) |
| H5 at least 1.5x the requests at 1024 pixels | **falsified as written** | separated and above 1.5x at both client counts on `photo-0`, `photo-2` and `photo-3`; `photo-4` (1.44x and 1.09x) and noise are below |

The thresholds were not changed. Detailed images gain less because most of their time goes to unpacking the compressed data, which a
reduced size cannot skip.

## ResNet-18 again, at a lower load (`quiet/accel-quiet.json`)

The iteration 5 comparison, repeated: 3 interleaved rounds, load1 4.5 to 5.0, CPU busy 26% to 40%, **on battery**, no errors. The new
engine is `torviello-engine-6d89cc3d`, which does not contain the change above. "New engine is faster by" compares medians; every new
run beat every other run.

| Server | Requests/s, 1 client | 2 clients | New engine is faster by |
|---|---|---|---|
| New engine, CoreML | 354.8 | 613.1 |  |
| Old engine, CPU | 29.2 | 39.8 | 12.15x and 15.4x |
| FastAPI + PyTorch, CPU | 31.5 | 48.7 | 11.26x and 12.59x |
| FastAPI + ONNX Runtime, CoreML | 187.6 | 304.9 | 1.89x and 2.01x |

**Replaced by the quiet run in `../2026-12-25-resnet18-quiet/`.** **Do not publish the 11x to 15x.** The old engine reached 148 and 155 requests/s on a quiet host on 2026-12-17, and only 29 and 40
here, so something still held the CPU arms back. Battery power and background work are both possible causes; neither was isolated. The
comparison with FastAPI on the same CoreML model (1.9x and 2.0x) matches iteration 5 (1.8x and 1.9x). A run on AC power with the
background work stopped is still needed for the ratio against the CPU arms.

## Not done

A quiet run on AC power, Linux and Windows timing, photos straight from a camera, and accuracy with a trained model.
