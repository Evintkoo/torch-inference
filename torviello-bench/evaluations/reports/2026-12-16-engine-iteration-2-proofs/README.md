# Engine iteration 2: proofs

Plan: [`2026-12-16-engine-iteration-2.md`](../../plans/2026-12-16-engine-iteration-2.md). Ticket 0078. Branch
`iteration-2`, local commits only; nothing is pushed or merged. Chronological record: [`proof-log.md`](proof-log.md).

**Binaries.** old `ec57b66a` (iteration 1's baseline), mid `49df9ea1`, base `89114de5` (the engine iteration 1 produced),
final `a5dccea0` (built from `e61f918e`; `9b2c5d96` followed with lint fixes and no behaviour change).
Marked comparison of final against base: [`../2026-12-17-iteration-2-vs-iteration-1-proofs/results.md`](../2026-12-17-iteration-2-vs-iteration-1-proofs/results.md).
New evaluation: [`../2026-12-17-engine-process-eval-2/README.md`](../2026-12-17-engine-process-eval-2/README.md).

## Verdicts

| ID | Hypothesis | Verdict | Deciding evidence |
|---|---|---|---|
| H0 | The instrument separates nothing when nothing changed | **partly falsified**: 125 of 126 rows pass; **E68 falsified** | `h0.json`: the byte-identical copy was separated on E68 (concurrent clients with dynamic batching), median ratio 1.45, all three runs. The plan says stop; the decision to continue collecting and treat E68 as not judgeable was logged before any H1 data was read |
| H1 | Iteration 1 did not slow untouched request paths | **holds on the rechecked rows; "no regression" not claimed** | First batch: 11 SLOWER rows (new vs old), 14 (mid vs old), 0 (new vs mid). Recheck (`recheck/`, 8 runs per binary, byte copy as control, n=3000): 20 of 20 metrics overlap for the copy, mid and new. The 11 were three-run noise. E01 was SLOWER by 3% in one later batch and its recheck did not run (host over the gate) |
| H2 | One change set explains a slowdown | **not needed** | no slowdown survived the recheck |
| H3 | The input-size direction is host load, not the binary | **not settled; no binary effect shown** | pair 1: new lower at 21 of 21 steps; pair 2: new higher at 18 of 21. The sign follows the pair. Direction only; concurrency levels were almost all invalid (0 to 2 of 56) |
| H4 | Reusing the digest cuts E16 CPU by at least `T_DCACHE` (80%) | **met on a settled reload; not visible in E16** | `reload/`: 26.37 to 5.17 ms CPU per load, **−80.4%**, 8 rotated runs, every new run below every old run, control not separated. E16 itself: ratios 0.93 and 1.01, overlap (the harness loads a fresh copy inside the 2 s settle window). First load per process always hashes |
| H5 | Any change to the asset forces a re-hash | **holds** | F3, F4 end to end (`faults.py`): 409 and `asset_digest` after a one-byte in-place flip, with and without the mtime restored. F5 mutation: T-DCACHE-03 fails when ctime is dropped from the stamp |
| H6 | The catalog meets `T_CATALOG` (E33 CPU / E34 CPU at most 1.5) | **holds** | new 1.22–1.33 in six runs, old 1.47–1.62 in six runs, every new below every old |

Frozen thresholds (`T_*`) were not edited. `T_DCACHE` is met by 0.4 points, on a different measurement than the E16 row it
was written for; the difference is stated above and in the logs.

## Fault matrix

| ID | Result |
|---|---|
| F1 (host gate) | covered by real refusals: exit 3, nothing measured, rerun; no limit raised |
| F2 (old vs byte copy) | 125 of 126 overlap; E68 separated (H0) |
| F3 | load answers 409 and logs `asset_digest` (a re-hash) |
| F4 | same with the mtime restored |
| F5 | mutation: one failing test, the intended one; file restored, `git diff` empty |
| F6 | catalog rule pinned by T-CACHE-05 (unit); not rerun end to end |

## Commits (branch `iteration-2`)

| Commit | Content |
|---|---|
| `8995b543` | owner approval and D1 to D3 |
| `ac0dd119` | tests first: T-DCACHE-01..06, T-CACHE-05, config flag test |
| `e61f918e` | W3 digest reuse under the asset stamp; W4 catalog revalidation at most every 250 ms |
| `9b2c5d96` | fmt and clippy fixes (type alias, bool allowance as in `config/access.rs`, duration units) |
| later `docs(bench)` commits | proof record, drivers, comparison folder, reports |

Deviation from the plan text: the digest is recorded at the first load, not at commit. A just-committed asset is under
2 s old and would not be reused anyway.

## Gates (commit `9b2c5d96`)

| Gate | Result |
|---|---|
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets` default, `--no-default-features --features torchscript`, `--all-features`, `-D warnings` | rc 0 each |
| `cargo test --workspace --locked -j 2` | 424 passed, 0 failed (includes T-DCACHE-04) |
| `cargo +1.96.1 llvm-cov --workspace --all-features --fail-under-lines 99` | rc 0, lines 99.31%; `asset.rs` 98.67% |
| bench pytest | 26 passed |

The first gate run looked green only because a wrapper misread exit codes; it was not. See the proof log (03:38 to 03:44).

## Open items and decisions for the owner

1. **Scaling for the final binary was not measured** (host over the gate when the reports were requested). The E01
   start-up recheck ran later on rebuilt binaries (same source, different bytes) and **did not separate** (final/base
   wall 1.42, CPU 1.13, copy 0.97; rounds 1 to 4 high on a loaded host, rounds 5 and 6 equal): E01 stays not settled. Rerun with a quiet host (`driver.py`,
   `startup_driver.py` and the comparison folder's `scaling_driver.py` rebuild the batches).
2. **E68** separates identical binaries; the harness needs a better instrument for concurrent rows before it can be judged.
3. **E16 cannot show W3.** Either add a settled-asset reload row to the harness (what `reload.py` does) or accept the
   dedicated measurement as the proof.
4. **Harness fix made on this branch:** `compare_charts` had `ec57b66a` and `89114de5` and "3 runs" hard-coded in its
   legends and subtitles; it now reads the binary sha and run counts from each run's metadata. Without it, the charts
   for this comparison were mislabelled.
5. W5 (decode, `turbojpeg`) and W6 (a faster JSON number parser) stay **blocked** on dependency approval.
6. Merge, push and the next recurring run need the owner's go-ahead.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
