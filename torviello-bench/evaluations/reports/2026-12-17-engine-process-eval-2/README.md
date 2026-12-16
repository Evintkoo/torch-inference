# Engine per-process evaluation 2: not produced

Ticket 0078, plan [`2026-12-16-engine-iteration-2.md`](../../plans/2026-12-16-engine-iteration-2.md).

No new evaluation exists. The host gate (load1 ≤ 20, CPU busy ≤ 60%, AC power) refused every run from 2026-12-16
09:48 until the owner asked on 2026-12-17 to generate the reports now. A `results.json` and `scaling.json` need runs
that passed the gate, and the gate is never raised to get one through.

The current engine's evaluation is still
[`2026-12-16-engine-process-eval`](../2026-12-16-engine-process-eval/README.md) (binary `89114de5`). It does not
include the digest reuse (W3) or the 250 ms catalog window (W4) from commit e61f918e.

| Section the report needs | Status |
|---|---|
| Results, Scaling, Charts, workbook | not produced: no run |
| Before and after | not produced: no interleaved run |
| Targets from the performance review | in [`../2026-12-16-engine-iteration-2-proofs/README.md`](../2026-12-16-engine-iteration-2-proofs/README.md): W3 and W4 implemented, not measured; W5, W6 blocked; W7 nothing to cut; W8 to W10 out of scope (tickets 0072, lifecycle plan, 0061) |
