# Engine per-process evaluation 3 — 2026-12-17 (after iteration 3)

Ticket 0079. This repeats the [iteration 2 evaluation](../2026-12-17-engine-process-eval-2/README.md) on the engine built
after iteration 3: the same 168-process inventory and the same 63 measured operations, **without the scaling sweeps**
(see Scaling). The marked comparison against the last loop's engine is a separate proof folder,
[`../2026-12-17-iteration-3-vs-iteration-2-proofs/`](../2026-12-17-iteration-3-vs-iteration-2-proofs/results.md); the
instrument and the paired measurements are in [`../2026-12-17-engine-iteration-3-proofs/`](../2026-12-17-engine-iteration-3-proofs/README.md).
This is local evidence from one host; it is not a release decision and not a competitive claim.

**Read this first.** In six interleaved runs per binary against iteration 2's engine `a5dccea0`, 125 of 126 rows overlap
and one (E30 CPU, 0.62) is marked faster; **none is SLOWER**. 77 metrics moved by more than 10% in their medians; all
overlap, so all are **not settled** by this table: sequential runs on a shared Mac cannot separate 5% to 15% effects
(two identical binaries moved 0.84 to 1.47 against each other). The gain of this iteration is shown by the **paired**
measurement instead (both engines live, every request sent to both): E30, E31 13% faster, E41 9% to 10%, E50 6% to 8%,
E51 5% to 6%, E60 and E63 6% to 8%, E61 2%, E52 unchanged, none slower. Do not compare this report's absolute numbers with
earlier reports: they come from different days.

## Files

| File | Contents |
|---|---|
| `media/` | Charts 01–04 as PNG and SVG. Charts 05–09 are the scaling charts and are **not produced**: there is no scaling data for this binary |
| `engine-process-evaluation.xlsx` | Sheets Summary, Charts, Inventory, Evaluation, Stages (no scaling sheets). Recalculated: 1,145 formulas, 0 errors; E16, E33 and E34 wall p50 and CPU match `results.json` |
| `engine-process-evaluation.md` | The same tables in Markdown, generated from the same JSON |
| `inventory.json` | The 168-process inventory (unchanged from iteration 2: this iteration changes no documented behaviour) |
| `results.json` | Raw measurements and run metadata for the presented run |
| `engine-phase-a.log` | Engine log of the presented run (info level) |

## Subject and conditions

**Binary.** sha256 `0031d30b…66f099e9` (`torviello-engine-fix1`), built with
`cargo build --release --locked --no-default-features --features torchscript -j 2` against libtorch 2.15.0 from the iteration 3 source (iteration 2's final plus commit `450fb71e`,
`AppState.config: Arc<Config>`). It was rebuilt on 2026-12-17, so it is not byte-comparable with earlier binaries.
`meta.git_commit` (`c80a99ba`) is the repository HEAD at the run, a documentation commit.

**What changed in the engine since the last loop (`a5dccea0`).** The shared state is no longer deep-copied (config and
access rules) on every extractor and middleware layer of a request.

**Host.** Apple M4, 10 logical CPUs, 24 GiB, macOS 26.6.2, AC power, thermal nominal. The presented run is `new-4` of the
six runs (`compare typical`). At its start load1 was 6.35 and CPU busy 23.2% (gate: 20 and 60%).

## Before and after (interleaved, 6 runs each; old = `a5dccea0`, new = fix 1)

| Outcome | Rows |
|---|---|
| faster (every new run beyond every old run) | 1 (E30 CPU per op) |
| SLOWER | 0 |
| overlap: no claim | 125 |
| overlap with the median moved by more than 10%: **not settled** | 77 (list in [`moved-over-10pct.json`](../2026-12-17-iteration-3-vs-iteration-2-proofs/moved-over-10pct.json)) |

Paired measurement (two blocks of 2000 pairs per row, identical binaries differ by at most 0.5%, a 6% to 13% slowdown is
detected), ratio new/old: E30 0.87, E31 0.87, E41 0.90 to 0.91, E50 0.92 to 0.94, E51 0.94 to 0.95, E60 0.92 to 0.93,
E61 0.98, E63 0.93 to 0.94, E52 1.00: **faster in both blocks on eight rows, E52 overlap, none slower** (table in
`../2026-12-17-engine-iteration-3-proofs/proof-log.md`).

## Results (presented run `new-4`)

The full tables are in `engine-process-evaluation.md`. Rows this iteration touches (this single run is context, not a
comparison):

| Row | Wall p50 | CPU per op |
|---|---|---|
| E30 GET /health/live (liveness) | 0.071 ms | 0.018 ms |
| E31 GET /health (status) | 0.051 ms | 0.017 ms |
| E41 Auth reject: no bearer token (401) | 0.050 ms | 0.014 ms |
| E50 POST /classify demo 32x32, 1 image | 0.115 ms | 0.071 ms |
| E51 POST /classify demo 32x32, 8 images | 0.156 ms | 0.121 ms |
| E52 POST /classify ResNet-18 224x224 JPEG, 1 image | 10.352 ms | 14.636 ms |
| E60 POST /stt demo, 1 s 16 kHz WAV | 0.157 ms | 0.085 ms |
| E63 POST /tts demo, PCM (audio/L16) | 0.179 ms | 0.129 ms |
| E16 Model load: bench-resnet18 | 29.435 ms | 29.480 ms |
| E33 GET /models (catalog list) | 0.099 ms | 0.059 ms |
| E34 GET /models/{id} (catalog entry) | 0.083 ms | 0.043 ms |

## Scaling

**Not measured for this binary.** The sweeps take about 25 minutes each and were not queued for this iteration. Earlier
sweeps measured other binaries on other days and are not comparable. Charts 05–09 and the scaling sheets are not produced.

## Targets from the performance review

| Weak point | Target | Outcome |
|---|---|---|
| W1 body limit | bodies up to the limit accepted; 413 beyond | **met** (iteration 1); the tests pass in the 331-test default run |
| W2 preflight | 204 with CORS headers; no handler runs | **met** (iteration 1) |
| W3 load hashing | E16 CPU drop of at least 80% | **partly met** (iteration 2): −80.4% on a reload of an asset older than 2 s; the E16 row cannot show it (fresh copy within 2 s) |
| W4 catalog | E33 CPU / E34 CPU at most 1.5 | **met** (iteration 2): in this run 0.059 / 0.043 = 1.37 on the presented run; iteration 2 measured 1.22 to 1.33 |
| W5 decode | E54 decode at most 0.5× | **blocked**: needs the `turbojpeg` C dependency and an image corpus |
| W6 JSON tensors | E59 CPU at most 0.8× | **blocked**: a faster JSON parser needs a new dependency |
| W7 small requests | E50 CPU at most 0.8× | **partly met** (iteration 3): the per-request state clone is gone; E50 paired wall 0.92 to 0.94 (6% to 8% faster); the 0.8× target is not reached |
| W8 concurrency and batching | n/a | **out of scope**: ticket 0072 |
| W9 admission | n/a | **out of scope**: the model lifecycle and admission plan |
| W10 allocator | n/a | **out of scope**: ticket 0061 |
| W11 per-request state copy (found in iteration 3) | request rows measurably faster | **met**: eight rows faster in both paired blocks, none slower (`450fb71e`) |
| All | no row regresses | **shown for the nine request rows in the paired run**; not rerun for lifecycle rows, E01 and scaling (the change does not touch them) |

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

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
