> **Warnings, read before any number below.**
>
> 1. **Almost no row is separated in these tables.** In six interleaved runs per binary, 125 of 126 rows overlap, one
>    (E30 CPU, ratio 0.62) is marked faster, none SLOWER. Sequential runs on a shared Mac cannot separate effects of
>    5% to 15%: two byte-identical binaries moved 0.84 to 1.47 against each other in iteration 3's spike 1. The
>    claims for this change therefore rest on the **paired measurement** (next section), not on the tables below.
> 2. **77 metrics moved by more than 10% in their medians** (`moved-over-10pct.json`). All overlap here, so each is
>    **not settled** by this table.
> 3. **"No regression" is shown only for the request rows in the paired run** (nine rows, two blocks, none slower).
>    The lifecycle rows, E01 (start-up) and scaling were not rerun for this change (it does not touch them).
>    Charts 05 to 09 (scaling) are not produced.
> 4. Old is `a5dccea0` (iteration 2's engine), new is `fix1` (iteration 3's `450fb71e`). Both are rebuilt binaries
>    (same source as the iteration 2 originals, different bytes), measured against each other on the same day.

## Weak points: old, new, result

Paired measurement: both engines live at once, every request sent to both in random order, 2000 pairs per row per
block, two blocks; "faster" only if the 95% interval of the median paired ratio excludes 1 in both blocks. Checked
first: identical binaries differ by at most 0.5% (interval half-width at most 1.1%), and known slowdowns of 6% to 13%
are caught. Data: `../2026-12-17-engine-iteration-3-proofs/paired/`.

| Weak point | Old (`a5dccea0`) | New (fix 1) | Result | Commits |
|---|---|---|---|---|
| W11: the shared state was deep-copied (config and access rules) on every request | E30 `/health/live`, E31 `/health`, E41 401, E50 and E51 classify demo, E60 and E61 stt, E63 tts | the same rows | ratio new/old, both blocks: E30 **0.87**, E31 **0.87**, E41 **0.90 to 0.91**, E50 **0.92 to 0.94**, E51 **0.94 to 0.95**, E60 **0.92 to 0.93**, E61 **0.98**, E63 **0.93 to 0.94**: every interval excludes 1, **faster**; E52 (ResNet-18, model bound) 1.00 to 1.00, overlap | `450fb71e`, `8c37ef0c` |
| The six rows of iteration 3's question (E50, E51, E52, E60, E61, E63), base `89114de5` against iteration 2's final | — | — | **not slower**: every row within 0.5% (paired, `paired/verdict/`); the +72% / +102% once drawn on chart 04 came from one run each | — |
| W3, W4 (iteration 2) | — | — | unchanged by this iteration | — |
| W5, W6 | — | — | **blocked**: dependency approvals from the owner (turbojpeg, a JSON parser) | — |
| W8 to W10 | — | — | **out of scope**: tickets 0072, the lifecycle plan, 0061 | — |

## Notes

- The cost was found with a symbolised stack sample of E50 (`spikes/spike2.md`): up to 20% of on-CPU samples in cloning and
  dropping state. The sample overestimated: the measured gain is 2% to 13%, which is why only the paired run counts.
  Chart 04 now draws the median of all runs and colours a change only when separated.
- Gates for the fix: fmt, clippy (default, `torchscript`, all features), 331 tests, line coverage 99.31%.
- Per-process correlation ids (`Uuid::new_v4()`, about 4% of E50's CPU) and clock reads (about 5%) were below the plan's
  10% floor and are not changed.
