# Iteration 2 against iteration 1: the marked comparison

Old = `89114de5` (the engine iteration 1 produced), new = `a5dccea0`. Six interleaved runs per binary, taken on the same
host in two batches of three rounds (`after/old-*`, `after/new-*`; they are copies of
`../2026-12-16-engine-iteration-2-proofs/after-final/`).

| File | Contents |
|---|---|
| `results.md` | the marked comparison: warnings and the weak-point table first, then every process with faster / SLOWER / overlap |
| `media/01..04`, `media/10` | the charts with old and new overlaid and every process marked; `10-change-per-process` |
| `interleaved.json` | old vs new for every row and metric: the values, the medians, the ratio and the outcome |
| `moved-over-10pct.json` | the 44 metrics whose medians moved more than 10% (all overlap: not settled) |
| `scaling_driver.py` | the sweep driver; it was stopped before running because the host stayed over the gate, so there are no `scaling-*` folders and no charts 05..09 |

**Result: 126 of 126 rows overlap. No faster, no SLOWER.** The gains are in dedicated measurements: reload CPU −80.4%
(`../2026-12-16-engine-iteration-2-proofs/reload/`) and the catalog E33/E34 ratio 1.54 to 1.28. Verdicts for every
hypothesis: [`../2026-12-16-engine-iteration-2-proofs/README.md`](../2026-12-16-engine-iteration-2-proofs/README.md).

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
