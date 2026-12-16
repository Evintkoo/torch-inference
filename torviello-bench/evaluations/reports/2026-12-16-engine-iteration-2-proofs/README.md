# Engine iteration 2: proofs (not settled)

Plan: [`2026-12-16-engine-iteration-2.md`](../../plans/2026-12-16-engine-iteration-2.md). Ticket 0078. Written on
2026-12-17 at the owner's instruction "generate it now", after the host gate refused every check for about 6 hours.
**No benchmark run passed the gate, so no old-vs-new claim is made anywhere in this iteration.**

## Verdicts

| ID | Hypothesis | Verdict | Evidence |
|---|---|---|---|
| H0 | The instrument separates nothing when nothing changed | **not settled** | no run; `after-h0/` is empty |
| H1 | Iteration 1 did not slow untouched request paths | **not settled** | no run. The 2026-12-15 overlap on E30, E50, E52, E58, E59 remains "overlap: no claim" and its rows stay "not settled" |
| H2 | One change set explains a slowdown, if H1 fails | **not settled** | depends on H1; no profile taken |
| H3 | Input-size direction is host load, not the binary | **not settled** | no sweep. The earlier single-run sweep still "points to", not proof |
| H4 | Reusing the digest cuts E16 CPU by at least `T_DCACHE` (80%) | **not settled** | code and unit tests exist; no E16 measurement |
| H5 | Any change to the asset forces a re-hash | **partly shown, not settled** | unit tests T-DCACHE-02/03 (flip, mtime restored) pass in `asset::`; the end-to-end faults F3 and F4 were not run |
| H6 | The catalog meets `T_CATALOG` (1.5) | **not settled** | code and T-CACHE-05 pass; no E33/E34 measurement |

W3 and W4 targets: both implemented, neither measured, so neither is "met". Both stay **partly met** (iteration 1's
result) until H4 and H6 are measured.

## Commits (branch `iteration-2`, local only, not pushed)

| Commit | Content |
|---|---|
| 8995b543 | owner approval and D1 to D3 |
| ac0dd119 | tests first: T-DCACHE-01..06, T-CACHE-05, config flag test |
| e61f918e | W3 digest reuse under the asset stamp (length, mtime, inode, ctime; `TORCH_DIGEST_CACHE=0` disables) and W4 catalog revalidation at most every 250 ms |

Deviation from the plan text: the digest is recorded at the first load, not at commit (a just-committed asset is under
2 s old and is never reused, so recording at commit changes nothing).

## Test evidence

| Check | Result |
|---|---|
| Red run at ac0dd119 (tests only) | compile failure, 19 errors, all for the missing API (proof-log 17:44) |
| Green run at e61f918e: `cargo test --locked -j 2 --lib -- asset:: config::` | 60 passed, 0 failed |
| Mutation F5 (drop ctime from the stamp comparison) | **not run**; T-DCACHE-03 is not yet shown to fail on it |
| Integration test T-DCACHE-04 | **not run** |
| fmt, clippy (default, `torchscript`, all features), full `cargo test`, coverage ≥ 99%, bench pytest | **not run**: load1 was 29 and the CPU rule forbids a build above 20 |

Do not read the 60 passing tests as the gate: the rest of the suite has not been run against e61f918e.

## Decisions needed from the owner

1. Quiet the host (pause Docker, close busy apps) so load1 stays under 20 and CPU busy under 60%, on AC power. The
   Docker VM process (about 100% of a core) was the largest steady load. Then rerun Tasks 0 to 7. The binaries are in
   `~/.cache/torviello/`; the old binary is `ec57b66a`, the current engine `89114de5`. The measurement driver was
   not committed and is gone with the scratchpad; the plan's task list is the spec for rebuilding it.
2. Say whether the branch `iteration-2` may stay as is until then. Nothing is merged or pushed.

## Not produced, and why

`band.json`, `interleaved*.json`, `verdict*.json`, `media/01..10`, `results-head.md` and the `compare_report` file
all need at least one interleaved old/new run. None exists, so none was written. A hand-written results table
without runs would be a claim without evidence.
