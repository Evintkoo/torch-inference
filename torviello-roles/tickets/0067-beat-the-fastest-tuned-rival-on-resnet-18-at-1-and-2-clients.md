+++
id = "0067"
title = "Beat the fastest tuned rival on ResNet-18 at 1 and 2 clients"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-12-04"
updated = "2026-12-06"
requirements = ["RP-016"]
controls = ["PERF-06"]
depends_on = ["0066"]
labels = ["benchmark"]
+++
## Outcome

Campaign 2 showed ResNet-18 losing to bentoml (0.86x at 1 client, 0.95x at 2). Cause: engine config frozen from one noisy 4s sample at 2 clients, and no compute lever. Fix: median-of-rounds tuning over both concurrencies for every contender, an optional frozen ResNet asset decided by parity and measured speedup, then campaign 3. Plan: torviello-bench/evaluations/plans/2026-12-04-resnet18-win-over-tuned-rivals.md

## Acceptance

- [ ] H1 tuning picks the same config twice
- [ ] H2 ResNet-18 beats the fastest rival at 1 and 2 clients under the unchanged rule
- [ ] H3 frozen asset passes parity
- [ ] H4 frozen asset at least 1.05x faster or stays off
- [ ] H5 the other 10 cells still beat

## Log

- 2026-12-04 — created
- 2026-12-04 — Task 1 done: median-of-3 interleaved tuning over c=1 and c=2 with spread abort (tests/test_tuning.py 5 green). Campaign 2 verdicts: ResNet-18 lost to bentoml 0.86x (c=1) and 0.95x (c=2); other 10 cells beat. Campaign 3 queued (runner7.log, report 2026-12-05-competitive-cpu) behind campaign 2 faults/report and a quiet host. Lever Task 2 pending quiet-host A/B.
- 2026-12-04 — Owner direction 2026-12-04: if the engine cannot beat the fastest rival, lower-level optimization is approved in order: frozen conv-bn-fused asset, channels_last asset, then a native freeze shim as a separate crate with a recorded unsafe exception (main crate keeps unsafe_code=forbid). Added to the plan as Task 2b and H6; runs only if campaign 3 leaves a ResNet-18 cell not won.
- 2026-12-04 — Task 2b step 1 done: build_resnet18(variant=plain|frozen|channels_last) with parity tests T-LEVER-1/2/3 green (3 passed). Indicative paired A/B in one process, host load 54 so NOT evidence: channels_last 1.26x (1 thread) and 1.33x (2 threads) vs plain, frozen 1.02x and 1.09x. The fixture default stays plain so campaign 3 is unaffected. Fairness: a lever asset must be given to every torch-based contender (FR-4); engine-only use would be an owner decision. Next: quiet-host A/B, then campaign 4 only if campaign 3 leaves ResNet-18 not won.
- 2026-12-04 — Tuning now resumes from tuned.partial.json (tuning.load_partial, T-resume test green): a host-busy abort no longer restarts finished workloads. Runner retries 'step tune failed' are HostBusy gate refusals (load1 above 5), not defects.
- 2026-12-05 — Campaign 3 (2026-12-05-competitive-cpu) measured: 11 of 12 cells beat, ResNet-18 c=1 beat (1.107x, p 0.004), ResNet-18 c=2 NOT beaten: engine 65.7 vs torchserve 70.5 rps, ratio 0.933, p99 31.4 vs 30.9 ms. All contenders tuned to 1x2 by the new median-of-3 method. Defect found and fixed: faults.py built its parity-fault handle without headers, so the faults step failed 48 times (also in campaign 2); regression test test_f1_a_flipped_logit_is_rejected_by_the_real_parity_gate added. Finding: at c=2 compute is the shared ceiling, so a shared channels_last asset will not flip the cell; the open gap is engine-side (about 7 percent). Next: one profile line (macOS sample on the engine under c=2 ResNet-18) per plan 0065 O1 before changing engine code.
- 2026-12-05 — Campaign 4 (2026-12-05-competitive-cpu-adaptive, adaptive intra-op threads in engine, flag default off): 10/12 beat, ResNet-18 c1 ratio 1.128 p=0.345, c2 ratio 1.009 p=0.42. NOT valid for ResNet-18: torch-raw floor steady at 66/70 rps while every interleaved contender swung 15-60 rps between rounds (host contaminated by user bun processes mid-run; host gate checks only at step start). Tuning chose 2x2a for w1/w2/w3 (w2 score 131.8 vs 1x2 123.4, 2x1 113.4). Engine best rounds ~60 rps at c1, near the torch-raw floor, so plain-model ResNet-18 has a shared ceiling; margin needs the model-level lever (Task 2b, channels_last asset for all torch contenders). Campaign 4 kept as record, not used for verdicts.
- 2026-12-06 — Focused ResNet-18 re-measure (2026-12-06-competitive-cpu-resnet18-focus; same tuned.json bytes as campaign 5, verified with cmp; burn-in + 5 interleaved runs; beat rule unchanged via stats.beat_verdict): c1 engine 82.8 vs fastapi-torch 60.5 rps, ratio 1.368, p=0.004, p99 12.6/17.1 ms, BEAT. c2 engine 115.8 vs 94.5 rps, ratio 1.225, p=0.004, p99 median 22.6/23.1 ms, BEAT (thin p99 margin: engine per-run p99 21.8-28.8, rival 22.9-23.6). Campaign 5 full run had c2 lose on p99 only (26.1 vs 22.7) with ratio 1.204, so the p99 clause is noise-sensitive for this cell; both records are kept, neither is edited. Levers used: channels_last TorchScript asset shared by ALL torch contenders (+23% forward, 14.6 to 11.3 ms) and engine adaptive intra-op threads (flag default off). Must be disclosed on the landing page. Composite: campaign 5 gives 11 of 12, focused run flips the remaining cell; the page must show both runs.
