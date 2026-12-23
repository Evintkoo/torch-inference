# Iteration 3 against iteration 2: the marked comparison

Old = `a5dccea0` (iteration 2's engine), new = fix 1 (`torviello-engine-fix1`, commit `450fb71e`). Both are binaries
rebuilt on 2026-12-17. Six interleaved runs per binary on the same host (`after/old-*`, `after/new-*`, alternating the
start, `eval_driver.py`).

| File | Contents |
|---|---|
| `results.md` | the marked comparison: warnings and the weak-point table first, then every process with faster / SLOWER / overlap |
| `media/01..04`, `media/10` | the charts with old and new overlaid and every process marked; chart 04 draws the median of all runs |
| `interleaved.json` | old vs new for every row and metric |
| `moved-over-10pct.json` | the 77 metrics whose medians moved more than 10% (all overlap: not settled) |

**Result in this table: 125 of 126 rows overlap, 1 faster (E30 CPU), none SLOWER.** Sequential runs cannot separate
effects of 5% to 15%, so the finding rests on the paired measurement (E30, E31 13% faster; E41 9% to 10%; E50 6% to 8%;
E51, E60, E63 5% to 8%; E61 2%; E52 unchanged; none slower):
[`../2026-12-17-engine-iteration-3-proofs/README.md`](../2026-12-17-engine-iteration-3-proofs/README.md).
No scaling data, so no charts 05..09.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
