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

For the engine: models can be added and deleted while it runs, a download can be cancelled, a model can ask for Pillow's
preparation of pictures, and detectors of the D-FINE and RT-DETR kind are read.
