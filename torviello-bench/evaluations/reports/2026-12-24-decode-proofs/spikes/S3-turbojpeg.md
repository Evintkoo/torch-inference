# S3: libjpeg-turbo from Rust, with the engine's own resize

2026-12-24, one M4 Mac, busy (load 30 to 38), arms rotated in one process, 60 rounds. `turbojpeg` 1.6.0 with its bundled C source,
built with cmake. Times are p10 in ms for decode plus resize to 224x224. LOCAL-ONLY. Code: `s3_turbojpeg.rs.txt`.

| Image | Today | Turbo, full size | Turbo, scaled | Today / scaled | Largest log-score change, scaled |
|---|---|---|---|---|---|
| 224x224 noise | 0.51 | 0.45 | 0.45 (not scaled) | 1.1 | 0.0032 |
| 1024x1024 noise | 11.95 | 10.14 | 7.61 | 1.6 | 0.0024 |
| Photo 1820x1024 | 9.53 | 7.55 | 4.38 | 2.2 | 0.0044 |
| Photo 1820x1024 | 11.35 | 9.17 | 5.82 | 2.0 | 0.0101 |
| Photo 1638x1024 | 6.46 | 5.05 | 2.32 | 2.8 | 0.0006 |
| Photo 1365x1024 | 5.91 | 5.32 | 2.75 | 2.1 | 0.0006 |
| Photo 1638x1024 | 7.69 | 5.53 | 2.56 | 3.0 | 0.0004 |
| Photo 1638x1024 | 6.50 | 4.69 | 2.05 | 3.2 | 0.0006 |
| Photo 4032x3024 | 49.12 | 36.97 | 16.91 | 2.9 | 0.0020 |

The top class was the same on all nine. The 4032x3024 image is an enlarged photo, so it holds less detail than a camera's.
The scores come from the benchmark ResNet-18, which has random weights. The library adds a 1.0 MB static archive.
On x86 the build needs `nasm`; without it the crate's default settings fail the build.
