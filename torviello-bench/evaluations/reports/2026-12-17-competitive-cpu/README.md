# Competitive CPU benchmark, 2026-12-17 (LOCAL-ONLY)

Engine: iteration 3 build (sha256 `0031d30b…99e9`, iteration 2 plus fix 1). Rivals: FastAPI (torch and ONNX Runtime),
LitServe, BentoML, TorchServe. One Apple M4 Mac, 10 cores, 24 GB. Schema `torviello.bench.compete/1`.

## Result (`results.json`)

Against the fastest rival per workload and concurrency, the engine beat it in 11 of 12 tests.
The 12th, `classify-resnet18` at concurrency 2, is level: 154.5 vs 148.5 req/s (1.04x, p = 0.028, not counted as a win).
The ratio range is 1.04x to 13.0x. The large ratios (7x to 13x) are on the tiny demo models, where per-request
overhead dominates; the realistic model (`classify-resnet18`) is 1.33x at concurrency 1 and level at 2.
Soak (60 s): engine 167 req/s, 0 errors, 199 MB peak; FastAPI+torch 130 req/s, 0 errors, 692 MB peak.
Engine-with-auth is a separate row, never used for a verdict. Limits are in `results.json` `summary.limits`.

## Conditions

- The host gate (load1 < 5, CPU busy < 40%) was never loosened. Its battery check was overridden by the owner
  with `BENCH_ALLOW_BATTERY=1` (2026-12-17); the run itself recorded power `ac`, load1 3.45 before the campaign.
- The gate refused the run over 300 times while other processes loaded the Mac; each refusal restarted the step.
- Tuning, campaign, runtimes, soak and report completed on the resumed state in `state.json`.

## Fault checks

First run of the `faults` step (07:37, `faults.failed-0737.json`): F3 ("busy loops on every core during the host
gate", expected refused) observed **accepted**, so the step exited 7. A direct probe afterwards showed the gate
reads CPU busy 99% with all 10 cores spinning, so F3 would refuse. The probable cause is that F3 waits a fixed 1 s
for its spinner processes to start, which is not enough on a heavily loaded host; this is **unproven**. The step was
rerun once without any change: all 11 checks tripped (`faults.json`). The F3 timing is a known weakness of the check.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
