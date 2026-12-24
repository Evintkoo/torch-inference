# Iteration 5: ResNet-18 on CoreML (LOCAL-ONLY)

One Apple M4 Mac, 2026-12-24, CoreML with the Neural Engine requested, fp16. Ticket 0087, plan
`../../plans/2026-12-23-engine-iteration-5-coreml.md`. New engine: sha256 `6d89cc3d…` (built from the CoreML change now in commit `d5722212`, before its docs and contract edits, features
`engine,onnx`). Old engine: `0031d30b…`, the one in the 2026-12-17 report. Four servers interleaved, 3 rounds, AC power.

## Result (`after/accel-6d89cc3d.json`, median req/s)

| Server | 1 client | 2 clients | New engine is |
|---|---|---|---|
| **New engine, CoreML** | **370.9** | **673.2** | |
| Old engine, CPU | 36.3 | 57.6 | 10.2x and 11.7x |
| FastAPI + torch, CPU | 37.8 | 51.3 | 9.8x and 13.1x |
| FastAPI + ONNX Runtime, same CoreML options | 201.7 | 345.8 | 1.8x and 1.9x |

Every run of the new engine beat every run of the others. No errors.

**The Mac was busy** (load 7 to 10, CPU 37% to 60% used by other work). That slows the CPU servers far more than the
Neural Engine: on 2026-12-17 the old engine reached 148 and 155 req/s on a quiet host. Expect a clearly smaller ratio on a
quiet Mac. It has not been measured. These rows are not a CPU comparison.

## Verdicts

| Id | Verdict | Evidence |
|---|---|---|
| H1 at least 2.5x and 2.0x the old engine | **holds** on this busy host | table above |
| H2 parity | **holds** | 64 of 64 top classes through the HTTP API, worst log-score difference 0.0037, limit 0.01 (`after_check.py`) |
| H3 feature off changes nothing | **not settled** | 450 engine tests pass with the key off; the old-against-new process evaluation was not run |
| H4 at least 1.20x FastAPI on the same CoreML options | **holds** | 1.8x and 1.9x |
| H5 cached reload at most 1.0 s | **holds** | median 0.046 s, 10 reloads |

Deviation from the plan: no `coreml` Cargo feature. The macOS build with `onnx` already links the provider, so the key alone
turns it on.

## Where the time goes now (1 client, median)

Model 1.67 ms, decode 0.58 ms, resize and normalise 0.17 ms. Other CoreML options and batches up to 8 gain at most about 20%
per image (`spikes/s3_coreml_options.py`), so the model step is close to its floor of about 1 ms on this machine.

## Not done

LitServe did not start in this worktree and is missing. Reports A and B in the standard layout, coverage, and the
`torchscript` and all-features gates were not run (2 GB of free disk). The benchmark model has random weights, so parity
shows numeric closeness, not accuracy on real photos.
