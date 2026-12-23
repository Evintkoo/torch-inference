# Engine iteration 3: proofs (ticket 0079)

Plan: [`../../plans/2026-12-17-engine-iteration-3.md`](../../plans/2026-12-17-engine-iteration-3.md). Chronology and all
numbers: [`proof-log.md`](proof-log.md). Reports: [evaluation 3](../2026-12-17-engine-process-eval-3/README.md) and
[the marked comparison](../2026-12-17-iteration-3-vs-iteration-2-proofs/results.md).

Binaries (rebuilt 2026-12-17 from the iteration 2 sources, so same source, different bytes from the earlier runs): base
`89114de5`, its byte copy, final `a5dccea0`, fix 1 `torviello-engine-fix1`. The host gate was never raised.

## Verdicts

| Hypothesis | Verdict | Deciding evidence |
|---|---|---|
| H0 instrument is sound (A/A) | **partly falsified as worded, holds for its purpose** | base against its byte copy, two blocks x 2000 pairs: ratios 0.995 to 1.004, interval half-width 0.2% to 1.1% (`T_AA` frozen at 1.1%). One interval (E51, block 0) excluded 1 by 0.2%, so "every interval contains 1" is false; the two-block rule marks all six rows overlap and the bias is at most 0.5% |
| H1 instrument is tighter | **holds** | widest A/A interval 0.022 against the sequential spread 0.63 of the same pair in spike 1: 28 times tighter (needed 3 times) |
| H2 instrument detects | **holds** for 6% and up | `TORCH_INTRA_THREADS=1` on E52: 1.083 and 1.130, SLOWER in both blocks; `TORCH_PREPARE_SLOTS=1`: E50 1.083 / 1.069, E51 1.059 / 1.069 SLOWER, untouched rows within 0.5%. The plan's wording that the control slows all six rows was wrong (a config cannot slow rows it does not touch) and was corrected in the log |
| H3 the six rows (E50 E51 E52 E60 E61 E63) vs iteration 2 | **holds: none is slower** | base against final, paired: every row within 0.5%; E60 marked faster by 0.3%, the size of the A/A offset, so no claim. Sequential spike 1 could not separate anything |
| H4 other parts, fix only a separated cost | **holds for fix 1; no other cost passed the floor** | spike 2 sample of E50: state clone up to 20% (upper bound); fix `450fb71e`, test T-REQ-6 red (18 allocations per clone) then green; paired fix1 against base and against final: E30 0.87, E31 0.87, E41 0.77 to 0.91, E50 0.92 to 0.94, E51 0.94, E60 0.91 to 0.93, E63 0.93 to 0.94, E61 0.97 to 0.99, all faster in both blocks; E52 1.00 overlap; none slower. Correlation-id entropy (4%) and clock reads (5%) were below the 10% floor and left alone |

## Gates for fix 1

fmt, clippy (default, `torchscript`, all features) rc 0; `cargo test --workspace --locked` 331 passed; coverage 99.31%
lines (`--fail-under-lines 99`); bench pytest (`test_process_eval.py`, `test_paired.py`) 32 passed. The mutation check
for T-REQ-6 is the red run on the old code (18 allocations against the budget 0).

## Open items and decisions for the owner

1. **Not rerun for fix 1:** lifecycle rows, E01 start-up and scaling (the change does not touch them). Scaling stays
   "not measured" for the third report in a row; it needs a quiet host for about 100 minutes (two alternated sweeps per binary).
2. **Next candidates** (not done, below the 10% floor or blocked): per-request `Uuid::new_v4()` (about 4% of E50),
   remaining malloc/free (a new symbolised sample of fix 1 would name the next target); W5 and W6 need dependency approvals.
3. Ticket 0079 stays `in_progress`; merge and push need the owner's go-ahead.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
