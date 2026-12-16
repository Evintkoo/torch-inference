# Engine Iteration 2 Implementation Plan

Part 1 is the plan; Part 2 is the test specification. It is the second iteration of the engine improvement loop
(skill [`engine-improvement-iteration`](../../../torviello-skills/engine-improvement-iteration/SKILL.md)). It
starts from what iteration 1 (ticket 0076, plan
[`2026-12-15-engine-weak-point-improvements.md`](2026-12-15-engine-weak-point-improvements.md)) left open in
[`../reports/2026-12-15-weak-point-proofs/README.md`](../reports/2026-12-15-weak-point-proofs/README.md) and
[`../reports/2026-12-16-engine-process-eval/README.md`](../reports/2026-12-16-engine-process-eval/README.md).
Concurrency and batching (W8) stay with ticket 0072, admission (W9) with the lifecycle plan, the allocator (W10)
with ticket 0061.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or
> `superpowers:executing-plans`), and the project skill `engine-improvement-iteration`. Steps use `- [ ]`.

**Goal:** Settle whether iteration 1 slowed request paths it never touched, and if it did, find and remove the
cause; then close the two partly met weak points (W3 load hashing, W4 catalog freshness checks) where the owner
accepts the trade, all proven by interleaved old-vs-new runs on a host that passes the gate.

**Architecture:** Measurement first. Three saved binaries already bracket iteration 1's changes: `ec57b66a`
(before, built at 3ff20016), `49df9ea1` (after the body-limit, preflight, manifest-cache and timing changes, built
at 6380791c) and `89114de5` (after sha2 0.11, built at 20506286). Interleaving all three on the same rows locates
any slowdown to one change set without a rebuild. The two levers reuse iteration 1's stamp idea: a digest cached
under the asset's file stamp so an unchanged asset is not re-hashed at load (W3), and a cheaper freshness check for
the catalog (W4). Both change what the engine re-verifies, so both wait for an owner decision (D2, D3).

**Tech Stack** (read locally on 2026-12-16; nothing fetched): Rust 1.96.1 local; axum 0.8.9; sha2 0.11.1; tch 0.27
/ libtorch 2.15.0 at `~/.cache/torviello/libtorch/torch`; bench venv `contenders/_shared` (Python 3.12, psutil,
openpyxl, matplotlib); oha 1.17.0; macOS `sample` for profiles.

**Spec:** none; derived from this conversation (owner: "now we need another iteration of designing, planning,
executing, testing, benchmarking", then `/engine-improvement-iteration`) and the reports above.

**Status:** 🚧 WIP (ticket 0078; plan approved and D1–D3 answered 2026-12-16). Nothing here has been run. Host load was 87 / 73 / 73 when this plan was
written, so no spike could run; every number below comes from iteration 1's evidence on disk.

## What the operator does

1. Approve this plan and answer D1–D3 (Preflight gate) — 5 minutes.
2. Give a quiet window: host load under 20 for the whole run, Docker paused or stopped if you choose (D1) — about
   4 hours for Tasks 0–2, plus 3 hours for Tasks 5–6 if D2 or D3 is approved.
3. Read the two report sets at the end (A: `reports/<date>-engine-process-eval-2/`, B:
   `reports/<date>-engine-iteration-2-proofs/`) — 15 minutes.

## Logging and debugging

Production stays at info and every failure stays diagnosable from info; nothing here adds an info event on the
request path.

| Event | Level | Emitter | Fields | Rate | Test |
|---|---|---|---|---|---|
| `asset_digest` (exists) | debug | `asset::digest_asset` | `model_id`, `phase`, `bytes`, `micros` | per load/commit | existing T-LOG test |
| `asset_digest_reused` (new, Task 5 only) | debug | `asset::digest_asset` | `model_id`, `phase`, `bytes` | per load when the stamp matches | T-DCACHE-04 |
| `digest_mismatch` (exists) | info | `variant::verify` | `model_id`, `expected`, `actual` (digests only) | per failed load | T-HASH-03 |

Redaction: digests and ids only; never file contents, paths outside the model id, or raw OS errors. Debug runs use
`RUST_LOG=torviello_engine=debug`; the evaluation's phase A never runs at debug. Runbook: a load that reports
`asset_digest_reused` and then fails inference points at storage corruption that kept the file stamp; rerun the load
with the cache disabled (Task 5 flag) to re-hash.

## Scope

In scope: R1 (the unsettled slowdown on E30, E50, E52, E58, E59 and the input-size sweeps), W3 remainder, W4
remainder, and the iteration 2 reports. Out of scope: W5 (blocked: `turbojpeg` approval and an image corpus), W6
(blocked: a faster JSON number parser needs a new dependency), W7 (no frame above 10% in Q4; nothing to cut), W8–W10
(owned elsewhere, see the header).

### Stack and versions

| Component | Version | Source |
|---|---|---|
| Engine binaries | `ec57b66a`, `49df9ea1`, `89114de5` (+ byte copy `oldcopy`) | `~/.cache/torviello/{baseline,candidate}/` |
| Harness | `benchlib.process_eval` at HEAD (`run`, `scaling`, `compare` incl. `typical`, `report`, `compare_charts`, `compare_report`) | repo |
| Profiler | macOS `sample` | OS |

### Gaps this plan closes

| Gap | Evidence | Closed by |
|---|---|---|
| R1: untouched rows +10–28% (overlap), input-size sweeps +20–50% (single run, busier host) | `2026-12-15-weak-point-proofs/weak-point-results.md` | Tasks 1–3 |
| W3: E16 CPU −64% against the −76% bar; hardware SHA-256 still 29.5 ms per load | proof log, H4 | Task 5 (if D2) |
| W4: E33/E34 CPU 1.72 against `T_CATALOG` 1.5; two `stat` calls per model are 38% of E33 samples | proof log, Q4 | Task 6 (if D3) |

## Alternatives considered

| For | Option | Verdict |
|---|---|---|
| R1 | rerun only new vs old | rejected: a confirmed slowdown would still need a bisect; the mid binary costs one more run per round |
| R1 | rebuild per commit and bisect | rejected for now: the three saved binaries already split the change sets; rebuild only if Task 2 lands on `49df9ea1` and the set must be split further |
| W3 | skip the load digest entirely | rejected: drops the integrity check (T-HASH-03) |
| W3 | cache the digest under the asset stamp (length, mtime, inode, ctime) | chosen, pending D2: an in-place write changes ctime, which a non-root process cannot reset |
| W4 | stat only the manifest, drop the asset stat | candidate, pending D3: a truncated asset shows `ready` until the next load |
| W4 | revalidate at most every 250 ms | candidate, pending D3: an out-of-band change is seen up to 250 ms late |
| W4 | OS file watcher (`notify` crate) | rejected: new dependency and a background thread for a 0.03 ms saving |

## Risks

| Risk | Impact | Mitigation | Pinned by |
|---|---|---|---|
| The host never passes the gate | no evidence, iteration stalls | D1; stop and report after one hour refused | preflight |
| R1 is real and comes from a change that also fixed a defect (body limit, preflight) | removing it reopens W1/W2 | fix the cost, not the feature; T-BODY and T-CORS stay green | T-BODY-01..03, T-CORS-01..04 |
| Digest cache hides corruption that keeps the stamp | a bad model loads | opt-out flag; inference failure runbook; D2 decides | T-DCACHE-02, T-DCACHE-03 |
| Cheaper catalog check shows a stale state | wrong `/models` answer | bounded window or manifest-only, as D3 picks; contract test pins it | T-CACHE-05 |

### Risks pinned by tests

Each risk row above names its test; Part 2 specifies them.

## Requirements

- **FR-1** The comparison MUST include the mid binary `49df9ea1` on every interleaved round (old, mid, new).
- **FR-2** A slowdown attributed to a change MUST be shown by an interleaved run where every run of the later binary
  is beyond every run of the earlier one, and by a `sample` profile that names the added frames.
- **FR-3** (if D2) A load MUST reuse a committed digest only when the asset's length, mtime, inode and ctime all
  equal those recorded with the digest; any difference MUST re-hash.
- **FR-4** (if D2) `TORCH_DIGEST_CACHE=0` MUST force a re-hash on every load.
- **FR-5** (if D3) The catalog freshness rule chosen in D3 MUST be pinned by a contract test.
- **NFR-1** No row may be SLOWER after rechecks in two interleaved batches (`T_REGRESS` rule below).
- **NFR-2** Builds and runs follow the CPU rule: load < 20 before each, `nice -n 10`, `-j 2`, no overlapping Cargo.

## Acceptance: hypotheses and proofs

Principle: do not trust the instrument. The interleaved comparison is first run old vs `oldcopy` (byte-identical):
it must report no faster and no slower row, or the host is too noisy and the run stops.

| ID | Hypothesis | Experiment | Deciding observable | Falsified if |
|---|---|---|---|---|
| H0 | The instrument separates nothing when nothing changed | 3 × (old, oldcopy) interleaved | `interleaved.json` outcomes | any row faster or slower |
| H1 | Iteration 1 did not slow untouched request paths | 3 rounds × (old, mid, new) interleaved, full evaluation | outcomes for E30, E50, E52, E58, E59, and every other row | any row SLOWER for new vs old after the T-REQ recheck |
| H2 | If H1 is falsified, one change set explains it | the same rounds, mid vs old and new vs mid; `sample` of the SLOWER row on both sides | which pair is separated; added frames ≥ `T_STEP` of samples | both pairs separated, or no frame accounts for it |
| H3 | The input-size direction is host load, not the binary | two alternated sweeps per binary (old, new, old, new) | per-step CPU ratio | new higher at every step in both pairs |
| H4 | (D2) Reusing the committed digest cuts E16 CPU | E16 interleaved old vs new | E16 CPU per load | drop < `T_DCACHE` |
| H5 | (D2) Any change to the asset still forces a re-hash | in-place byte flip, truncate, replace by rename, touch -m to the old mtime | digest phase in the debug log; load result | any of them loads without re-hashing |
| H6 | (D3) The catalog meets `T_CATALOG` | E33 and E34 interleaved | E33 CPU / E34 CPU | ratio > `T_CATALOG` |

### Named thresholds

| Name | Value | Origin |
|---|---|---|
| `T_LOAD` | 20 | repo CPU rule; `run` default |
| `T_STEP` | 5% | iteration 1 |
| `T_CATALOG` | 1.5 | iteration 1, unchanged |
| `T_DCACHE` | 80% E16 CPU drop | the hash was 95% of E16 CPU before iteration 1 and is ~89% of what is left (29.5 of 33.2 ms); 80% leaves room for the stat and the rest of load; set before measuring |
| `T_REGRESS` | a row is a regression only if SLOWER (every run separated) and the median ratio > 1.05, in two batches | iteration 1 `compare.interleaved` |

### Fault-injection matrix

| ID | Single edit | Expected phase | Status | Exit code |
|---|---|---|---|---|
| F1 | start 12 `yes > /dev/null` spinners, then `run` | host gate | refused, nothing measured | 3 |
| F2 | interleave old with `oldcopy` | compare | every row overlap | 0 |
| F3 | (D2) flip one byte of `model.pt` after commit, keep its length | load digest | re-hash, 409 `model.digest_mismatch` | n/a |
| F4 | (D2) `touch -m` the flipped file back to its old mtime | load digest | re-hash (ctime changed), 409 | n/a |
| F5 | (D2) mutation: compare the stamp without ctime (scratch copy) | T-DCACHE-03 | test fails | non-zero |
| F6 | (D3) rewrite a ready model's manifest with a different size | catalog | rule from D3 holds (seen at once, or within the window) | n/a |

### Given / When / Then

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| old and oldcopy | interleaved 3 × 2 | no row separated | H0 | P-H0 (proof run) |
| old, mid, new | interleaved 3 × 3 | each SLOWER row named with its pair | FR-1, FR-2 | P-H1, P-H2 |
| committed asset, unchanged | load | digest reused, `asset_digest_reused` at debug | FR-3 | T-DCACHE-01, T-DCACHE-04 |
| committed asset, one byte flipped, length kept | load | re-hash, 409 | FR-3 | T-DCACHE-02 |
| as above, mtime restored | load | re-hash, 409 | FR-3 | T-DCACHE-03 |
| `TORCH_DIGEST_CACHE=0` | load | re-hash | FR-4 | T-DCACHE-05 |
| ready model, manifest rewritten | `GET /models` | D3's rule | FR-5 | T-CACHE-05 |

## Execution contract: one shot, nothing left open

### Preflight gate (print the list and stop if anything is missing)

1. Owner approval of this plan and of the execution approach (inline, one writer, worktree at
   `<repo>/.claude/worktrees/iteration-2`).
2. **D1** — the quiet window: a time when the host can stay under load 20 for 4–7 hours, and whether Docker may be
   paused for it (the agent never stops Docker itself).
3. **D2** — W3: may a load reuse the digest recorded at commit when the asset's length, mtime, inode and ctime are
   unchanged? Trade: −80% or more on model load CPU, against not catching corruption that leaves the file stamp
   unchanged (bit rot without a write). Answer yes, or no (Task 5 is skipped, W3 ends "partly met, by decision").
4. **D3** — W4: which freshness rule for `GET /models`? (a) manifest stat only: a truncated asset shows `ready`
   until its next load; (b) revalidate at most every 250 ms: any change is seen up to 250 ms late; (c) keep today's
   two stats (Task 6 is skipped, W4 ends "partly met, by decision").
5. Binaries present: `~/.cache/torviello/baseline/torviello-engine-ec57b66a`,
   `~/.cache/torviello/candidate/torviello-engine-{49df9ea1,89114de5,oldcopy}` (present 2026-12-16).

### Rules

- No stub, TODO, skip, xfail or placeholder. A task that cannot finish stops the run and is reported.
- Thresholds are frozen above; none is edited after a run.
- Done means proven: every hypothesis has a verdict with run ids in the proof log; fmt, clippy (default,
  `torchscript`, all features), `cargo test --workspace --locked`, coverage ≥ 99%, bench pytest, all green.
- If a run is refused by the host gate, wait and rerun it; after one hour refused, stop and ask (D1).
- If it fails partway: stop at the failing task, leave the tree clean, stop every engine process started, report the
  failing proof with its log.
- Out of scope for the run: push, merge, production runs, rival benchmarks.

## Global Constraints

The repo `AGENTS.md` (CPU rule, root rule, tickets, no committed shell scripts) and the skill's claim rules.

## Review Focus

1. H0 must pass before any H1 verdict counts: an instrument that separates two identical binaries proves nothing.
2. D2's stamp: confirm ctime cannot be set by a non-root process on macOS and Linux, and that rename-replace changes
   the inode.
3. That an R1 fix keeps W1 and W2 fixed (T-BODY, T-CORS) and the allocation budget (T-REQ-4/5).

## Decisions (all settled)

| Decision | Settled as |
|---|---|
| Bisect method | the three saved binaries interleaved; rebuild only to split `49df9ea1`'s change set further |
| Report location | A: `reports/<date>-engine-process-eval-2/`; B: `reports/<date>-engine-iteration-2-proofs/` |
| Baseline binary | `ec57b66a`, the binary the 2026-12-15 evaluation measured; "current engine" is `89114de5` |
| D1 | owner pauses Docker; the run starts when the host gate passes (owner, 2026-12-16) |
| D2 | yes: reuse the commit digest while the asset stamp is unchanged; Task 5 runs (owner, 2026-12-16) |
| D3 | (b): revalidate the catalog at most every 250 ms; Task 6 runs (owner, 2026-12-16) |

## File Structure

| Source | Test |
|---|---|
| `torviello-engine/services/engine/src/asset.rs` (Task 5: digest stamp cache; Task 6: freshness rule) | `src/asset/unit.rs` (T-DCACHE-01..05, T-CACHE-05) |
| `torviello-engine/services/engine/src/runtime.rs` (Task 5: call site) | `tests/contract/test_model_lifecycle.rs` (T-DCACHE-02/03 end to end) |
| any file Task 3 names | its existing test file, plus the regression test Task 3 writes |
| proofs and reports | `reports/<date>-engine-iteration-2-proofs/`, `reports/<date>-engine-process-eval-2/` |

## Tasks

### Task 0: Preflight and the instrument check (H0)

**Tests:** P-H0. **Creates:** `<P>/after-h0/{old,oldcopy}-{1,2,3}`, `<P>/h0.json`, `<P>/proof-log.md`.

- [ ] Print the preflight list; stop if D1–D3 or a binary is missing.
- [ ] `uptime`; wait for load < 20. Run old, oldcopy alternately three times each with `run`.
- [ ] `compare interleaved <P>/h0.json --old <old runs> --new <oldcopy runs>`. Expect exit 0 and no row separated.
- [ ] If any row is separated, record it and stop: the host cannot support a verdict.
- [ ] Commit: `docs(bench): record the iteration 2 instrument check`.

**Acceptance:** H0, F1, F2.

### Task 1: Interleave old, mid and new (H1)

**Creates:** `<P>/after/{old,mid,new}-{1,2,3}`, `<P>/interleaved-new-old.json`, `-mid-old.json`, `-new-mid.json`.

- [ ] Rounds in rotated order: (old, mid, new), (mid, new, old), (new, old, mid).
- [ ] Three `compare interleaved` outputs. Exit 1 is a finding.
- [ ] For each SLOWER row of new vs old: the recheck (row alone, 30+ cycles, 8 runs per binary rotated, oldcopy as
  control). Record which survive.
- [ ] Commit: `docs(bench): record the old, mid and new interleaved runs`.

**Acceptance:** H1 (verdict), FR-1.

### Task 2: Locate and profile any surviving slowdown (H2)

- [ ] If no row survives Task 1: H1 holds, H2 is not needed; go to Task 4.
- [ ] Otherwise: from the mid comparisons, name the change set (`49df9ea1` = body limit + preflight + manifest cache +
  step timing; `89114de5` = sha2 0.11 only).
- [ ] `sample` the surviving row on both binaries of the separated pair (`/usr/bin/sample <pid> 10`), 3 profiles
  each; diff self time; name the added frames.
- [ ] Commit the profiles and the answer (Q5) to the proof log.

**Acceptance:** H2, FR-2.

### Task 3: Remove the cause (only if Task 2 named one)

**Tests:** a regression test that fails on the current code for the named cost (allocation count, call count or
timing-independent observable), written first.

- [ ] Write the test; run it, expect FAIL.
- [ ] Fix the cost at its source; T-BODY-01..03, T-CORS-01..04, T-REQ-4/5 stay green.
- [ ] Mutation: revert the fix in a scratch copy, the test fails; restore.
- [ ] Commit: `perf(engine): <what the profile named>`.

**Acceptance:** H1 after the rerun in Task 7.

### Task 4: Settle the input-size direction (H3)

- [ ] `scaling` four times: old, new, old, new (each refused run waits and reruns).
- [ ] Compare each pair per step; record whether the direction holds in both pairs.
- [ ] Commit: `docs(bench): record the alternated input-size sweeps`.

**Acceptance:** H3.

### Task 5: Reuse the committed digest when the asset stamp is unchanged (only if D2 = yes)

**Tests:** T-DCACHE-01..05 (Part 2). **Modifies:** `src/asset.rs`, `src/runtime.rs`, `src/asset/unit.rs`,
`tests/contract/test_model_lifecycle.rs`.

**Interfaces:**
```rust
// asset.rs
pub(crate) struct AssetStamp { len: u64, mtime: SystemTime, ino: u64, ctime: (i64, i64) }
impl AssetStamp { pub(crate) fn of(path: &Path) -> Option<Self> }
pub fn digest_asset(path: &Path, model_id: &str, phase: &'static str) -> AppResult<(String, u64)>  // unchanged
pub(crate) fn digest_asset_cached(path: &Path, model_id: &str, recorded: Option<&(AssetStamp, String)>)
    -> AppResult<(String, u64)>
```

- [ ] Write T-DCACHE-01..05; run, expect FAIL (no `AssetStamp`).
- [ ] Record `(AssetStamp, digest)` at commit; at load use `digest_asset_cached`; `TORCH_DIGEST_CACHE=0` disables it.
- [ ] Run, expect PASS; T-HASH-02, T-HASH-03 still pass.
- [ ] Mutation F5 (drop ctime from the comparison): T-DCACHE-03 fails; restore.
- [ ] Commit: `perf(engine): reuse the commit digest at load while the asset stamp is unchanged`.

**Acceptance:** H4 (after Task 7), H5, F3–F5.

### Task 6: Cheaper catalog freshness check (only if D3 = a or b)

**Tests:** T-CACHE-05 (pins D3's rule); T-CACHE-01 updated to the new call count. **Modifies:** `src/asset.rs`,
`src/asset/unit.rs`.

- [ ] Update T-CACHE-01 and add T-CACHE-05; run, expect FAIL.
- [ ] Implement D3's rule in `Stamp::of` / the lookup; run, expect PASS.
- [ ] Mutation: restore the old rule in a scratch copy; T-CACHE-05 fails; restore.
- [ ] Commit: `perf(engine): check catalog freshness with <D3 rule>`.

**Acceptance:** H6 (after Task 7), F6.

### Task 7: Gates, final interleaved batch, reports

- [ ] Gates (commands in the skill's `commands.md`), all green.
- [ ] Build the final binary, save it by sha. Two interleaved batches, old (`89114de5`, the current engine) vs final;
  rechecks for SLOWER rows.
- [ ] Report A and report B exactly as the skill's deliverable section lists; send them.
- [ ] Ticket 0078 log with run ids; move to review.
- [ ] Commit: `docs(bench): add the iteration 2 evaluation and proof record`.

**Acceptance:** H1–H6 verdicts, NFR-1.

## Rollout and rollback

Task 5 ships behind `TORCH_DIGEST_CACHE` (default on only if D2 = yes; `0` re-hashes every load). Rollback trigger:
any `digest_mismatch` report after a load that logged `asset_digest_reused`. Task 6 has no flag; rollback is a revert
of its single commit. No hand-off outside the repo.

# Part 2: test specification

## `src/asset/unit.rs`

- **T-DCACHE-01** `an_unchanged_asset_reuses_its_commit_digest`: commit a 1 KiB asset; load twice; assert the second
  load returns the commit digest and the hash function ran once (counter on the digest path).
- **T-DCACHE-02** `a_byte_flip_with_the_same_length_forces_a_rehash`: commit; overwrite one byte in place; load;
  assert re-hash and `DigestMismatch`.
- **T-DCACHE-03** `restoring_the_mtime_after_a_write_still_forces_a_rehash`: as T-DCACHE-02, then set mtime back with
  `filetime`-free `File::set_modified`; assert re-hash (ctime differs).
- **T-DCACHE-04** `a_reused_digest_logs_asset_digest_reused_at_debug`: capture logs; assert the event with
  `model_id`, `phase="load"`, `bytes`, and no path field.
- **T-DCACHE-05** `the_cache_flag_off_rehashes_every_load`: `TORCH_DIGEST_CACHE=0`; two loads; hash ran twice.
- **T-CACHE-05** `the_catalog_follows_the_chosen_freshness_rule`: D3 (a): truncate the asset, assert `ready` until
  load and `failed` after; D3 (b): rewrite the manifest, assert the old state for < 250 ms and the new state after.

## `tests/contract/test_model_lifecycle.rs`

- **T-DCACHE-02e** end to end: download, flip a byte, `POST /models/{id}/load` → 409 `model.digest_mismatch`.

## Proof runs (no code; recorded in the proof log)

- **P-H0** old vs oldcopy, 3 × 2 interleaved: no separated row.
- **P-H1 / P-H2** old, mid, new, 3 rounds rotated; rechecks; profiles.
- **P-H3** four alternated input-size sweeps.
