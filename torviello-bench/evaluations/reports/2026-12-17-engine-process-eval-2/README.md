# Engine per-process evaluation 2 — 2026-12-17 (after iteration 2)

Ticket 0078. This repeats the [2026-12-16 evaluation](../2026-12-16-engine-process-eval/README.md) on the engine built
after iteration 2: the same 168-process inventory and the same 63 measured operations, **without the scaling
sweeps** (see Scaling). The comparison against the last loop's engine is a separate proof folder,
[`../2026-12-17-iteration-2-vs-iteration-1-proofs/`](../2026-12-17-iteration-2-vs-iteration-1-proofs/results.md). This is
local evidence from one host; it is not a release decision and not a competitive claim.

**Read this first.** In six interleaved runs per binary, against the last loop's engine `89114de5`, **no row is
separated as faster or slower** (126 of 126 overlap). 44 metrics moved by more than 10% in their medians; all overlap,
so all are **not settled**. The two gains this iteration claims rest on dedicated measurements, not on this table (see
Targets). Do not compare this report's absolute numbers with the 2026-12-16 report: they come from different days.

## Files

| File | Contents |
|---|---|
| `media/` | Charts 01–04 as PNG and SVG. Charts 05–09 are the scaling charts and are **not produced**: there is no scaling data for this binary |
| `engine-process-evaluation.xlsx` | Sheets **Summary**, **Charts**, **Inventory**, **Evaluation**, **Stages** (no scaling sheets). Recalculated: 1,145 formulas, 0 errors; E16, E33 and E34 wall p50 and CPU spot-checked against `results.json` |
| `engine-process-evaluation.md` | The same tables in Markdown, generated from the same JSON |
| `inventory.json` | The 168-process inventory. Two rows are re-described for this build: P046 (catalog, 250 ms window) and P066 (load digest reuse) |
| `results.json` | Raw measurements and run metadata for the presented run |
| `engine-phase-a.log` | Engine log of the presented run (info level) |

## Subject and conditions

**Binary.**

- sha256 `a5dccea0…c910e4093`, built from the source of commit `e61f918e` with
  `cargo build --release --locked --no-default-features --features torchscript -j 2` against libtorch 2.15.0.
- Saved at `~/.cache/torviello/candidate/torviello-engine-a5dccea0`.
- Commit `9b2c5d96` came after this build. It adds a type alias, one lint allowance and test-only changes, and no
  behaviour; the benchmarked binary does not include it.
- `meta.git_commit` in `results.json` (`3c2e3adf`) is the repository HEAD at the time of the run, a documentation commit.

**What changed in the engine since the last loop (`89114de5`).**

| Change | Effect |
|---|---|
| Load digest reuse (W3) | a load reuses the digest computed earlier in the same process while the asset's length, mtime, inode and ctime are unchanged and the file is older than 2 s; `TORCH_DIGEST_CACHE=false` disables it |
| Catalog window (W4) | a checked catalog entry is served without a stat call for 250 ms |

**Host.** Apple M4, 10 logical CPUs, 24 GiB, macOS 26.6.2, AC power, thermal nominal. The presented run is `new-4` of
the six final-build runs (`compare typical`). At its start load1 was 8.4 and CPU busy 43.9% (gate: 20 and 60%); at its
end load was 8.2.

## Before and after (interleaved, 6 runs each; old = `89114de5`, new = `a5dccea0`)

Runs alternated in two batches of three rounds (`new, final`, `final, new`, `new, final`), same host, same session.

| Outcome | Rows |
|---|---|
| faster (every new run beyond every old run) | 0 |
| SLOWER | 0 |
| overlap: no claim | 126 |
| overlap with the median moved by more than 10%: **not settled** | 44 (list in [`moved-over-10pct.json`](../2026-12-17-iteration-2-vs-iteration-1-proofs/moved-over-10pct.json)) |

The largest moves, all overlapping: E33 CPU 0.72, E37 CPU 0.73, E53 CPU 0.76, E40 CPU 0.80 (lower in the new build);
unload rows E22 CPU 1.36, E25 wall 1.33 (higher). An eight-run recheck of the unload rows found no separation
(final/base 0.87–1.03, the byte-identical control not separated either), so the higher unload medians are not a finding.

The `89114de5`-against-`ec57b66a` slowdown question iteration 1 left open is in
[`../2026-12-16-engine-iteration-2-proofs/README.md`](../2026-12-16-engine-iteration-2-proofs/README.md).

## Results (presented run `new-4`)

The full tables are in `engine-process-evaluation.md`. Rows this iteration touches:

| Row | Wall p50 | CPU per op | Note |
|---|---|---|---|
| E16 model load, ResNet-18 | 28.5 ms | 28.8 ms | the harness loads a fresh copy inside 2 s, where reuse is excluded by design; unchanged by W3 |
| E33 `GET /models` | 0.095 ms | 0.060 ms | |
| E34 `GET /models/{id}` | 0.084 ms | 0.048 ms | E33 / E34 CPU = 1.25 in this run |

## Scaling

**Not measured for this binary.** The sweeps were queued behind the start-up recheck. When the owner asked to
generate the reports, the host was still over the gate (load 23 to 29, CPU busy 99%), so they were not started and the
harness limits were not raised. The two sweeps taken earlier
(`2026-12-16-engine-iteration-2-proofs/after/scaling-*`) measured `ec57b66a` and `89114de5`, not this binary. For those,
the input-size direction flipped between the two alternated pairs (new lower at all 21 steps in pair 1, higher at 18
of 21 in pair 2), so it points to host load, not a binary effect; direction only, no percentage. Concurrency levels were
almost all invalid (0 to 2 of 56 valid) because other processes used more than 2 cores.

## Targets from the performance review

| Weak point | Target | Outcome |
|---|---|---|
| W1 body limit | bodies up to the limit accepted; 413 beyond | **met** (iteration 1); T-BODY-01..03 pass in the 424-test run |
| W2 preflight | 204 with CORS headers; no handler runs | **met** (iteration 1); T-CORS-01..04 pass |
| W3 load hashing | E16 CPU drop of at least 80% (`T_DCACHE`, frozen) | **partly met**: on reload of an asset older than 2 s, CPU per load fell from 26.37 to 5.17 ms (−80.4%; eight rotated runs, all below all old runs, the byte-identical control not separated). **E16 itself did not move** (ratio 0.93 and 1.01, overlap) because the harness loads a fresh copy; the first load of each asset in a process always hashes, so only reloads gain |
| W4 catalog | E33 CPU / E34 CPU at most 1.5 (`T_CATALOG`) | **met**: 1.22–1.33 in all six new runs against 1.47–1.62 in the six old runs. The price: an out-of-band change is seen up to 250 ms late (T-CACHE-05) |
| W5 decode | E54 decode at most 0.5× | **blocked**: needs the `turbojpeg` C dependency and an image corpus; neither approved or supplied |
| W6 JSON tensors | E59 CPU at most 0.8× | **blocked**: 82% of the handler is `serde_json` number parse and format; a faster parser needs a new dependency |
| W7 small requests | E50 CPU at most 0.8× | **not met**: no frame outside the forward exceeds 10% in the Q4 profile; nothing to cut |
| W8 concurrency and batching | n/a | **out of scope**: ticket 0072 |
| W9 admission | n/a | **out of scope**: the model lifecycle and admission plan |
| W10 allocator | n/a | **out of scope**: ticket 0061 |
| All | no row regresses | **not settled**: no SLOWER row in six interleaved runs, but E01 was SLOWER by 3% in the second batch (below the 5% `T_REGRESS`) and its later recheck (rebuilt binaries, six rounds) did not separate, so it stays unsettled; the eight-run rechecks of the 10 request rows and 24 lifecycle metrics found no separation; scaling is unmeasured; E68 cannot be judged (see the proof README) |

## Charts

![Wall time per process](media/01-wall-time-per-process.png)

![Engine CPU per process](media/02-engine-cpu-per-process.png)

![Lifecycle wall vs CPU](media/03-lifecycle-wall-vs-cpu.png)

![Inference stage shares](media/04-inference-stage-shares.png)

Charts 05–09 (scaling) are not produced; see Scaling.

## Not measured

- Scaling for this binary (above).
- The same gaps as the earlier reports: OIDC verification, https and Hugging Face acquisition, the SSE progress stream,
  adaptive intra-op threads, persistence and telemetry (not compiled into this build), the metal, vulkan, onnx and
  freeze-shim paths.
- E01 start-up: rechecked on rebuilt binaries (same source, different bytes) in six rounds; not separated, not settled.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
