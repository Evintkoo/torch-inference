# CPU inference benchmarks

Copyright (c) 2026 Torviello.

`classify_bench.py` runs the shipping `POST /classify` path against the
`engine-demo-torchscript` fixture. It starts the release binary with the checked-in
configuration, loads the digest-verified model, applies a fixed warmup, and records
p50/p95/p99 latency, throughput at concurrency 1 and 8, process start and model
load time, idle and peak RSS, idle CPU, artifact and runtime-library size,
dependency count, and a five-case quality check.

## Run

Build the TorchScript profile and run the versioned budget gate:

```sh
just bench
```

The equivalent commands are:

```sh
(cd torviello-engine && cargo build --release --locked --no-default-features --features torchscript)
uv run python benchmarks/classify_bench.py \
  --requests 1000 \
  --warmup 30 \
  --idle-seconds 3 \
  --budget benchmarks/budgets/classify-cpu.json
```

`just bench` runs one gate. For an evaluation report, run the harness three
times on the same clean revision and report the median and spread.

Set `LIBTORCH` and, when using a libtorch patch version different from the one
expected by `tch`, `LIBTORCH_BYPASS_VERSION_CHECK=1`. The harness records the
binary and model digests, revision, dirty state, environment, command, and the
rate-limit override in `results.json`.

## Accelerator profiles

`--device {cpu,metal,vulkan}` selects the profile (default `cpu`). An accelerator
run:

- refuses to start unless the runner exports `ACCEL_ISOLATED=1`; dev machines
  never produce accelerator evidence (NFR1, owner rule 2026-11-12);
- starts the engine with `accelerator_fallback = "fail"` and aborts unless
  `GET /health/ready` reports the requested device as selected, so a CPU
  fallback can never be benchmarked as a GPU result;
- records the device memory peak with its source (`process_rss_unified_memory`
  for Metal, DRM `mem_info_vram_used` for Vulkan; a Vulkan host with no source
  aborts instead of skipping the metric);
- compares the five quality images with `fixtures/cpu-reference.json` and fails
  (exit 1) when the maximum absolute log-score difference exceeds
  `T_PARITY = 1e-2` (`benchlib/parity.py`; the constant is frozen).

Build the accelerator binary first, for example
`cargo build --release --locked --no-default-features --features metal` (run inside `torviello-engine/`), then
pass it with `--binary`. The CPU reference is rewritten only with
`--device cpu --write-parity-reference <path>` after an approved model change.

## Budgets for accelerator profiles

`budgets/classify-metal.json` and `budgets/classify-vulkan.json` start with
`"frozen": false` and `null` measured thresholds (latency, throughput, idle and
peak memory, device memory). Only quality (1.0) and CPU parity (`T_PARITY`) carry
numbers. The gate refuses an unfrozen budget outside a bootstrap run
(`benchlib.budget.BudgetUnfrozenError`, exit 2). The first accepted run on an
isolated runner, started with `--bootstrap`, writes the thresholds once (measured
value plus or minus `regression_tolerance_percent`); a frozen budget is never
rewritten (`BudgetFrozenError`). `python benchlib/budget.py --result r.json
--budget b.json` re-checks a stored result: exit 0 pass, 1 fail, 2 refused.

## Evidence

Budgets live in `benchmarks/budgets/` and carry an owner and review date. Dated
raw results and the rendered report are stored under
`torviello-bench/evaluations/reports/`. A run exits non-zero when any budget
check fails. Performance claims must cite that evidence rather than the target
in `docs/SLO.md`.

The process-start measurement runs with a warm OS file cache on the local
machine. It is not a post-reboot cold-start measurement; that limitation is
recorded in the budget and the dated report.

## Competitive CPU benchmark (LOCAL-ONLY)

`just bench-compete` ranks the engine against FastAPI (torch and ONNX Runtime),
LitServe, BentoML and TorchServe, plus raw runtime floors, on one quiet host.
`benchlib/compete.py` has the steps (`manifest`, `tune`, `campaign`, `runtimes`,
`faults`, `report`); the plan is `evaluations/plans/2026-12-03-competitive-cpu-benchmark.md`.
Results are same-host relative rankings under AC-BENCH-08 and AC-BENCH-09.


The campaign runs one discarded burn-in round before the five measured runs
(`Protocol.burn_in`, plan `evaluations/plans/2026-12-04-benchmark-burn-in-and-auth-row.md`);
burn-in rows are stored in `state.json` and never reach a verdict.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
