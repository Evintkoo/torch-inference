# Release note for 1.4.0

Not published. Paste what follows the line above the generated list of changes. Before that, check it against the
[proof log](../../2026-12-30-stage-1-plan.md#proof-log): a sentence that the release run did not bear out is removed.

---

## Try image models on your own computer

Torviello Serve is a new download: a page in your browser that names what is in a photo and finds objects in it, on your
own computer. It runs on a Mac with Apple silicon, on Linux x86_64 and on Windows x86_64. The engine-only download is
still there.

Install it with one command from the [install guide](https://evintkoo.github.io/torch-inference/docs/INSTALL.html#torviello-serve).
This version works with images only, its programs are not signed, and no person has tried it on Linux or Windows yet.

## Warning for users of 1.3.0 with the Neural Engine

If you ran version 1.3.0 on macOS with `accelerators.coreml = true`, check what you did with its answers.

**What was wrong:** an ONNX image classifier whose input has an open height and width (as both classifiers that
Torviello Serve offers do) and that ends in a global average pool could answer from one pixel of its last layer instead
of all of them. The classes were wrong, with no error and no log line. Do not rely on answers given with that setting
for such a model.

**Not affected:** ResNet-18, whose sizes are fixed, answered correctly. Detection and speech models stayed on the
processor, and so did every model with `coreml` off, which is the default.

**Not tested:** models with open sizes and no global average pool. Treat their answers as unreliable too.

**What to do:** update to 1.4.0. Until then, set `coreml = false` under `[accelerators]`.

## Also in this release

For the engine: models can be added and deleted while it runs, a download can be cancelled, a model can ask for Pillow's
preparation of pictures, and it can use D-FINE and RT-DETR detectors.

What changes if you use the engine alone:

A model server that cannot be reached is now `model.source_unreachable`; `model.source_unavailable` is what you get when
the server answers with an error. A full disk is `model.storage_full` (status 507). The `device` of `GET /system` is what
the engine would choose, no longer that of a loaded model; `GET /models` gives the `backend` of each loaded one. At start
the engine deletes the unfinished downloads that an earlier run left in `<model_root>/.staging/`. Unload now waits
`timeout_ms` (30 seconds by default) for the requests on the model to end; before, it waited `download_timeout_ms`.
