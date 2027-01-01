# ADR 0010: libjpeg-turbo opens large photos at a reduced size

## Status

Accepted. Date: 2026-12-24. Owner: runtime owner. Ticket 0087, iteration 6.

## Context

Once a classifier runs on the Neural Engine, reading a large photo takes longer than the model. The Rust decoder in use has no
reduced-size decoding. A pure Rust alternative, `jpeg-decoder`, was as slow at a reduced size as today's decoder at full size.

## Decision

- `inference_scaled_jpeg` lets `/classify` open a JPEG at 1/2, 1/4 or 1/8 of its size through libjpeg-turbo.
- It is off twice: the `turbojpeg` build feature and the setting both have to be turned on. Releases and the container do not include it.
- The build uses the library source bundled with `turbojpeg-sys`, never a copy found on the host.

Amended 2026-12-31: a model whose registry entry says `resample = "pillow"` has every JPEG read by the same library at full
size, because its scores only match its maker's on Pillow's pixels. The key is the model's opt-in; the build feature is still
needed. The engine that Torviello Serve runs is built with it; the engine's releases and container are not.

## Security

libjpeg-turbo is C code that reads bytes sent by clients. A memory bug there could be exploitable, which the Rust decoder
largely rules out. To limit the exposure:

- only JPEGs that will actually shrink, and those of a model that asks for Pillow's pixels, reach the pixel decoder, though the
  library also parses the header of every JPEG when the setting is on;
- the declared size is checked against the shared limits before any pixels are decoded;
- the library's own memory use and the number of progressive scans are capped;
- for a reduced decode a warning counts as an error, so damaged files are refused;
- for a model that asks for Pillow's pixels four warnings pass, because cameras cause them in whole pictures and Pillow reads
  those files: stray bytes before a marker, invalid SOS parameters for a sequential JPEG, an unknown JFIF version, and
  a bad ICC marker (given while the header is read; the pixel decode reports its own first warning). Any other
  refuses the file. A missing end marker refuses it too, checked by the engine: the library reports only its first warning, which
  a harmless one would fill. Damage that warns after a harmless flaw is therefore read, as Pillow reads it;
- the library may hold at most 512 MiB, enough for any picture the engine's own size limits let through.

`cargo audit` covers the Rust crates, not the bundled C source. Whoever ships this feature has to follow libjpeg-turbo's own
security releases and update `turbojpeg-sys`.

## Consequences

- Scores shift slightly: at most 0.016 on a log scale over 71 images, with the same top class every time. That model has random weights.
- Building the feature needs cmake, and nasm on x86.
- The `unsafe` code stays in the wrapper crate; the engine still forbids it.
