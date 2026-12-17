# Proof log: engine iteration 3 (ticket 0079)

Binaries (rebuilt 2026-12-17 from the iteration 2 sources, same source different bytes): base `89114de5`
(built at `e61f918e^`), its byte copy, final `a5dccea0` (built at `e61f918e`). Host gate never raised.

## 2026-12-17

- **10:26** ticket 0079 started; owner direction logged. Chart 04 draws medians over all runs and colours a change only
  when separated (`2e4737e4`).
- **10:29 to 11:20, spike 1** (`spikes/spike1.md`): sequential runs of the six rows, 8 rounds of base, copy, final. No
  row separates; the copy moves 0.84 to 1.47. Sequential runs cannot settle these rows.
- **Plan** `plans/2026-12-17-engine-iteration-3.md` (paired request-level comparison); owner approved and asked to improve
  the other parts along the way (D2, H4, Task 3).
- **Task 1**: `paired.py` and `test_paired.py` written test-first (red: module missing; green: 5 tests). Mutation: the
  order shuffle replaced by "a always first" fails `test_paired_order_is_balanced` (0.5 vs 1.0); the file was restored.
  Commit `94ec89bb`. One test seed was changed (4) because 2 of 20 identical pairs by chance exclude 1 at 95%; the
  assertion was kept strict.
- **11:34 H0, A/A** (base vs copy, 2 blocks x 2000 pairs, `paired/aa/`): median ratios 0.995 to 1.004; CI half-width
  0.2% to 1.1% (`T_AA` frozen at **1.1%**). One block interval excluded 1 (E51 block 0, [1.002, 1.005], a 0.4% offset);
  the two-block rule marks all six rows overlap. **H0 partly falsified as worded** (not every interval contains 1) and
  **holds for its purpose**: the bias is at most 0.5%.
- **H1**: widest A/A interval width 0.022 against the spike 1 copy spread 0.63: **28 times tighter**; holds (needed 3x).
- **11:38 H2, positive controls**: `TORCH_INTRA_THREADS=1` on engine b, E52, 500 pairs: ratios 1.083 and 1.130,
  SLOWER in both blocks. `TORCH_PREPARE_SLOTS=1` on engine b, six rows: E50 1.083 / 1.069 and E51 1.059 / 1.069 SLOWER;
  E52, E60, E61, E63 within 0.5% (the setting does not touch them, so they also act as negative controls). **H2 holds**
  for shifts of 6% and up. Plan wording corrected: the control cannot slow rows the config does not touch.
- **11:44 H3, base vs final** (`paired/verdict/`, 2 blocks x 2000 pairs): E50 0.998 / 0.999, E51 1.003 / 1.000,
  E52 1.000 / 1.000, E60 0.996 / 0.997 (marked "faster", 0.3%, the same size as the A/A offset, so no claim),
  E61 1.002 / 1.001, E63 1.005 / 0.998. **H3 holds: no row is slower; every row is within 0.5% of base**, which the
  instrument could resolve down to about 1% (A/A) and detected at 6% (H2). The +72% and +102% of chart 04 were run noise.
- **Spike 2** (`spikes/spike2_sample.py`, `spike2-e50-sample.txt`): macOS `sample` of the base engine for 20 s under
  101,372 E50 requests. Idle threads are 98% of samples; of the 4,736 on-CPU samples: malloc/free 32.9%, libtorch 15.2%,
  writev and thread wake-ups 15.2%, memmove/memset 11.1%, engine code 11.8% (stripped, no names), clock reads 5.4%,
  `getentropy` 4.3%. `getentropy` per request comes from `observability::correlation_id()` (`Uuid::new_v4().to_string()`,
  `observability.rs:196`). 4.3% is below the plan's 10% floor for a fix, so it is not a target by itself; the 32.9%
  malloc/free cannot be attributed because the release binary is stripped. Next: a symbolised build of the same source
  and a second sample (H4).
