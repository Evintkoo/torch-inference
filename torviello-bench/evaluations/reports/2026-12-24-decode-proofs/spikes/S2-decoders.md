# S2: would another JPEG decoder make large photos faster?

2026-12-24, one M4 Mac, **very busy (load 38 to 62)**, arms rotated in one process. The figures are the fastest tenth of the runs
(p10, ms), because medians mostly show the load. They give a direction, not a result. LOCAL-ONLY.
Code: `s2_jpeg_decoders.rs.txt`. libjpeg-turbo 3.2.0 was measured through Pillow.

| Image | Today (zune-jpeg, full) | jpeg-decoder 0.3.2, scaled | libjpeg-turbo, scaled |
|---|---|---|---|
| Synthetic noise 1024x1024 | 8.6 | 11.6 | 9.0 |
| Synthetic noise 2048x2048 | 40.8 | 48.8 | 33.2 |
| Photo A 1820x1024 | 8.4 | 9.4 (to 228x128, too small) | 5.8 |
| Photo B 1820x1024 | 10.0 | 10.6 (to 228x128, too small) | 8.6 |
| Photo C 1638x1024 | 5.1 | 4.8 | 2.8 |
| Photo D 1365x1024 | 5.7 | 6.1 | 3.5 |

- **jpeg-decoder: rejected.** Its scaled decode is about as slow as today's full decode, and asking for 224x224 can return an
  image smaller than the model needs.
- **libjpeg-turbo: 1.2 to 1.8 times faster on photos**, no clear gain on noise. A smaller image also makes the resize cheaper.
  It is C code and would need a build on all three platforms.
- Scaled decoding changes pixels: jpeg-decoder's mean difference was 0.2 to 4.7 of 255. Model scores were not compared.

Not measured: the engine's own resize on these photos, a quiet host, libjpeg-turbo called from Rust.
