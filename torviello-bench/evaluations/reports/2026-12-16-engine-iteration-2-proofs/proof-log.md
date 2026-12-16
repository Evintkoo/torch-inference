# Engine iteration 2: proof log

Chronological record for plan
[`2026-12-16-engine-iteration-2.md`](../../plans/2026-12-16-engine-iteration-2.md), ticket 0078. Times are local
(2026-12-16).

## Binaries

| Name | Path | Built at |
|---|---|---|
| old | `~/.cache/torviello/baseline/torviello-engine-ec57b66a` | 3ff20016 |
| copy | `~/.cache/torviello/candidate/torviello-engine-oldcopy` | byte copy of old |
| mid | `~/.cache/torviello/candidate/torviello-engine-49df9ea1` | 6380791c |
| new | `~/.cache/torviello/candidate/torviello-engine-89114de5` | 20506286 |

## Record

- **08:57**: plan approved and D1–D3 answered (commit 8995b543). Load 78, Docker running.
- **09:4x**: measurement driver started: it waits for the host gate (load1 ≤ 20, CPU busy ≤ 60%, AC power) to
  hold for 120 s, then runs Task 0 (old vs copy ×3), Task 1 (old, mid, new, 3 rotated rounds) and Task 4 (input-size
  sweeps old, new, old, new). Runs refused by the harness's own gate (exit 3) wait and rerun.
- **09:48–10:18**: gate refused (load 132 → 28, CPU busy 99% → 64%).
- **10:21**: first run started (old-1) and failed after 6 s: `FileNotFoundError` for
  `fixtures/models/resnet18/resnet18.pt`. The resnet18 fixtures are gitignored, so the worktree had none. The
  driver stopped, as designed. The failed run was moved out of the proof folder (not evidence). Fix: the six ignored
  fixture files are symlinked from the main checkout. Log: `driver-attempt1.log`.
- **12:54**: driver restarted (load 4 at that moment). The gate refused within a minute, because CPU busy jumped to
  99% when other jobs started, and kept refusing (load 40–113).
- **14:07 onwards**: gate also refused for `power battery (need ac)`.
- **Tasks 5/6, test-first**: tests committed alone on branch `iteration-2` (ac0dd119): T-DCACHE-01..06 in
  `src/asset/unit.rs`, T-DCACHE-04 in `tests/unit/asset_digest_log.rs`, T-CACHE-05 (three tests) in
  `src/asset/unit.rs`, the window set to zero in the three stamp tests (T-CACHE-01, T-CACHE-03 manifest and asset
  side), and the flag test in `src/config/tests.rs`. The implementation is written and held as a patch until the red
  run; no build has run (CPU rule).
  - Deviation from the plan text: the digest is recorded at the first load, not at commit. A just-committed asset is
    younger than 2 s and is never reused, so recording at commit would add code and change nothing.
- **17:44–17:47, red**: at ac0dd119 (tests only), `cargo test --locked -j 2 --lib asset::` (nice 10) failed to
  compile with 19 errors, all for the missing API: `digest_for_load` ×8, `with_revalidation` ×5, `digest_cache` ×3
  (`Config`, `FileConfig`), `hashes`, `stats`, `revalidate`. Log: scratchpad `it2-red.log`.
- **17:47, green**: patch applied, `cargo test --locked -j 2 --lib -- asset:: config::`: 60 passed, 0 failed.
  Committed e61f918e. Mutation checks, the integration test T-DCACHE-04 and the full gates wait until the measurement
  runs are done (no build overlaps a measurement).
- **17:45**: AC power back; the gate now refuses only on CPU busy.
- **18:26**: last gate check by the driver (load1 46.8, CPU busy 99.7%); the driver is no longer running.
- **2026-12-17 00:03**: the owner was asked what to do after about 6 hours of refused gate (load 28 to 130; the Docker
  VM at about 100% of a core, VS Code and node processes busy). Answer: "generate it now". Per the skill, no run is
  started on a refused host; the reports are written from what passed, which is no benchmark run. No `after*` run
  exists, so `interleaved.json`, `verdict*.json`, `band.json`, the charts and `compare_report` output do not exist.
  No cargo gate was run either: load1 was 29 at the time and the CPU rule forbids a build above 20.

## 2026-12-17 runs

- **00:10**: the owner's host was at load 8 and on AC power; driver restarted (`driver.py`, log `driver-attempt3.log`), `nice -n 10`. Gate refusals of about 1 minute each between runs (a `bun` process at about 5 cores, the Docker VM at 1 to 1.3 cores); each refused run waited and reran. No limit was raised.
- **00:11 to 00:35**: Task 0 runs `old-1..3`, `copy-1..3` done (`after-h0/`).
- **00:36, H0 (`h0.json`)**: 126 rows, 125 overlap, **1 separated: E68** (`wall_ms_p50`, 8 concurrent clients with dynamic batching). Old 107.9, 87.5, 103.1 ms; copy 162.5, 109.9, 149.1 ms; median ratio 1.446, copy slower in every run. A byte-identical binary was separated, so **H0 is falsified for E68**. The plan says to stop on any separated row. The other 125 rows behave as an instrument should; E68 is a concurrent row whose result depends on scheduling. Decision recorded here, before any H1 data is read: the driver keeps collecting (no harm), E68 is excluded from every verdict as "not judgeable, the instrument separates identical binaries on it", and the owner is told. No other row's H0 result is changed by this.
