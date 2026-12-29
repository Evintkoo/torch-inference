# Competitive CPU benchmark, 2026-12-28 to 2026-12-30 (LOCAL-ONLY)

Engine: 1.3.0 (sha256 `d669bc34…365d`). Rivals: FastAPI (torch and ONNX Runtime), LitServe, BentoML, TorchServe.
One Apple M4 Mac, 10 cores, 24 GB. Schema `torviello.bench.compete/1`. `results.json` carries the date the run was
started, 2026-12-28; the five measured rounds ran in the night of 2026-12-29 to 2026-12-30.

## Result (`results.json`)

Against the fastest rival per workload and concurrency, the engine beat it in 11 of 12 tests, the same count as on
2026-12-17 (engine 1.0.0). Requests per second, median of five rounds:

| Test | Clients | Engine | Fastest rival | Ratio |
|---|---|---|---|---|
| classify, demo model | 1 | 12,493 | 1,091 (FastAPI + torch) | 11.45 |
| classify, demo model | 2 | 20,980 | 1,657 (FastAPI + torch) | 12.66 |
| classify, ResNet-18 | 1 | 113.1 | 100.0 (FastAPI + torch) | 1.13 |
| classify, ResNet-18 | 2 | 123.3 | 105.3 (LitServe) | 1.17, not a win (p = 0.15) |
| infer, affine model | 1 | 14,222 | 1,840 (FastAPI + ONNX Runtime) | 7.73 |
| infer, affine model | 2 | 20,659 | 3,003 (FastAPI + ONNX Runtime) | 6.88 |
| detect | 1 | 10,416 | 1,036 (FastAPI + ONNX Runtime) | 10.05 |
| detect | 2 | 16,580 | 1,564 (FastAPI + ONNX Runtime) | 10.60 |
| speech to text | 1 | 14,809 | 1,147 (FastAPI + ONNX Runtime) | 12.91 |
| speech to text | 2 | 21,404 | 1,780 (FastAPI + torch) | 12.02 |
| text to speech | 1 | 10,231 | 1,034 (FastAPI + torch) | 9.89 |
| text to speech | 2 | 14,473 | 1,519 (FastAPI + torch) | 9.53 |

The large ratios are on the tiny demo models, where per-request overhead dominates. ResNet-18 is the realistic model.
Soak (60 s, ResNet-18): engine 128 req/s, 0 errors, 205 MB peak; LitServe 106 req/s, 0 errors, 795 MB peak.
This is the CPU lane. The Neural Engine results of 1.3.0 are measured elsewhere and are not in this file.

**Do not read this as 1.3.0 against 1.0.0.** The two runs were made on different days, and rivals moved too.

## Conditions

- The host gate (load1 < 5, CPU busy < 40%) and the 15% tuning limit were never loosened. All five measured rounds
  started on charger power, at load1 4.12 to 4.87.
- 18 rounds were discarded and repeated because load passed 5. At least one was caused by a video render on the Mac.
- Rounds vary more than on 2026-12-17. The typical difference between the fastest and slowest round is 3% with one
  client but 30% with two clients (up to 59%, on ResNet-18); over all cells it is 8.9%, against 2.5% then. **Treat the
  ratios at two clients as approximate.** The wins do not depend on it: in all ten tests on the small models the
  engine's slowest round is faster than the fastest round of the fastest rival.
- 24 of the 36 settings were tuned on 2026-12-28, partly on battery power; the other 12 on 2026-12-29 on the charger.
- 16 other containers on the Mac were paused or stopped during the rounds.
- A separate run on 2026-12-29 with the limits lifted was not used. Its rounds differed by 29%.

## Harness defects found and fixed in this run

- **Resume measured finished rounds again.** `run_group` overwrote its own "done" key. An earlier, incomplete campaign
  state was set aside, and this campaign started again from zero with the fix.
- **F3 could report `accepted`.** Its spinner processes needed about 2 s to start and the check waited 1 s; once running,
  they mostly waited on a shared lock instead of using CPU (19 to 44% busy, against 86 to 96% now). This settles the
  cause left open in the 2026-12-17 report. The failed run is kept in `faults.failed-0141.json`. After the fix, F3
  refused 12 of 12 times and all 11 checks tripped (`faults.json`).

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
