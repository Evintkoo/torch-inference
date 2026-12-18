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

## 2026-12-17 fix 1: share the configuration across state clones (H4)

- **Spike 2 symbolised** (`spikes/spike2.md`): `AppState.config` was a plain `Config`, so every extractor and middleware
  layer deep-copied it per request (up to about 20% of E50's on-CPU samples, an upper bound). `getentropy` (4%) and
  clock reads (5%) are below the 10% floor and were left alone.
- **Test first**: T-REQ-6 (`tests/unit/request_path.rs`, budget `BUDGET_STATE_CLONE = 0` appended to the frozen
  budgets file, existing values untouched) failed with **18 allocations / 440 bytes** per state clone; the old code is
  the mutant. Fix `450fb71e`: `config: Arc<Config>`. Test follow-ups `8c37ef0c` (one test mutates the config through
  `Arc::make_mut`; clippy's `absurd_extreme_comparisons` rejected `<= 0`, now `assert_eq`).
- **Gates** (rc read from the logs): fmt 0; clippy default, torchscript, all-features 0; `cargo test --workspace
  --locked` 331 passed, 0 failed (first run failed on the two test issues above, fixed at the cause, not retried);
  coverage `cargo +1.96.1 llvm-cov --workspace --all-features --fail-under-lines 99`: rc 0, **lines 99.31%**
  (10,719 lines, 74 missed).
- **Paired, 2 blocks x 2000 pairs, host gate waited out** (`paired/fix1-vs-final/`, `paired/fix1-vs-base/`); the fix1
  binary `torviello-engine-fix1` is the iteration 3 HEAD source (iteration 2 final plus fix 1); median ratio fix1/reference,
  both blocks agree and no interval touches 1 except E52:

  | Row | vs final `a5dccea0` | vs base `89114de5` |
  |---|---|---|
  | E30 GET /health/live | 0.869, 0.867 faster | 0.865, 0.866 faster |
  | E31 GET /health | 0.866, 0.870 faster | 0.869, 0.873 faster |
  | E41 auth reject 401 | 0.912, 0.900 faster | 0.771, 0.779 faster |
  | E50 classify demo 1 image | 0.936, 0.918 faster | 0.918, 0.918 faster |
  | E51 classify demo 8 images | 0.945, 0.944 faster | 0.944, 0.943 faster |
  | E52 classify ResNet-18 | 1.000, 1.002 overlap | 0.998, 0.998 overlap |
  | E60 stt 1 s | 0.930, 0.917 faster | 0.932, 0.911 faster |
  | E61 stt 10 s | 0.980, 0.986 faster | 0.971, 0.971 faster |
  | E63 tts | 0.930, 0.939 faster | 0.934, 0.935 faster |

  **H4 holds for fix 1**: the target row E50 is 6% to 8% faster in both blocks with the interval excluding 1, no row is
  SLOWER, and the model-bound E52 is unchanged as expected (A/A bias at most 0.5%, detection floor 6%). The sample
  estimate (up to 20%) overstated the gain (6% to 13% measured); the paired run is the result. Not rerun: the lifecycle
  rows and E01 (the change does not touch start-up or load), and the scaling sweeps.

## 2026-12-17 reports

- **13:54 to 14:03** six rotated process-evaluation runs, old `a5dccea0` against fix 1 (`eval_driver.py`, no gate
  refusal). `interleaved.json`: 125 overlap, 1 faster (E30 CPU 0.62), 0 SLOWER; 77 metrics moved more than 10%.
- **Report B** `../2026-12-17-iteration-3-vs-iteration-2-proofs/`: head, charts 01 to 04 and 10 (chart 04 now medians; the
  first render cut its subtitle on the right, wrapped and rerendered), `results.md`, README.
- **Report A** `../2026-12-17-engine-process-eval-3/`: presented run `new-4`, inventory unchanged, workbook recalculated
  (1,145 formulas, 0 errors; E16, E33, E34 match `results.json`), no scaling sheets or charts.
