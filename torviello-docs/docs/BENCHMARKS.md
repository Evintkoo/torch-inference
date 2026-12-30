# Benchmark Method

Copyright (c) 2026 Torviello.

## Method

`benchmarks/classify_bench.py` runs the shipping `POST /classify` path against
the `engine-demo-torchscript` fixture. It starts the release binary with the
checked-in configuration, applies 30 warmup requests, and measures 1,000
requests at concurrency 1 and 1,000 at concurrency 8. Each run records p50,
p95, p99, maximum latency, throughput, process start and model load time, idle
and peak RSS, idle CPU, artifact and runtime-library size, dependency count,
and output quality.

Run the harness with `just bench`, or run the equivalent commands in
`benchmarks/README.md`. The harness records the commit, binary and model
digests, dirty state, environment, command, input shape, batch size, top-k, and
rate-limit override. Report the median of at least three independent runs, and
keep the spread. A single best-case run is not evidence.

## Profiling

Profile before changing an algorithm or adding concurrency (PERF-01.05). The
`profiling` build profile is the release profile (LTO, one codegen unit, `panic
= "unwind"`) with debug info and symbols kept: `cargo build --profile profiling
--locked --features torchscript` writes
`torviello-engine/target/profiling/torviello-engine`, which `perf`, `samply`,
or Instruments can attribute to source lines (on macOS run `dsymutil` on the
binary first). Release builds strip symbols, so don't profile them. Timings
from a profiling run on a shared or developer host help you find a bottleneck,
but they are not benchmark evidence.

## Reporting

Results are recorded in `torviello-bench/evaluations/reports/<date>-<scope>/`
as raw `results.json` (or `run-*.json`), a rendered summary, and the analysis.
The current CPU report is
`torviello-bench/evaluations/reports/2026-12-28-competitive-cpu/`, the one the
website shows.

Performance budgets live in `benchmarks/budgets/`, each with an owner and
review date. A run exits non-zero when a budget fails. The CI `performance-cpu`
job and `just bench` call the same gate. A performance claim is rejected when
the method, hardware, model revision, workload, or measurement window is
missing.

A competitor claim is allowed only as a dated same-host relative ranking under
AC-BENCH-08 and AC-BENCH-09; it never establishes a cross-hardware or runner
claim. A competitive campaign runs one burn-in round first (every contender,
same order and budget). That round is recorded and reported but never enters a
verdict, because campaign 1 (2026-12-03) showed a depressed first round in 27
of 72 cells. The beat rule and the five measured runs are unchanged. A true
cold start requires a fresh page cache. If the local run uses a warm cache,
record that limitation. Compare for regressions only on the same hardware and
runtime, using `--baseline` with a recorded tolerance.
