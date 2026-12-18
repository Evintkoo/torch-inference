+++
id = "0079"
title = "Settle whether /classify, /stt and /tts request rows E50 E51 E52 E60 E61 E63 are slower, find where their time goes, and fix any cost that survives the recheck"
status = "done"
priority = "P1"
owner = "engineer"
created = "2026-12-17"
updated = "2026-12-18"
requirements = []
controls = []
depends_on = []
labels = []
+++
## Outcome

Not recorded yet.

## Acceptance

- [ ] Not recorded yet.

## Log

- 2026-12-17 — created
- 2026-12-17 — started
- 2026-12-17 — 2026-12-17 owner approved starting iteration 3 on E50 E51 E52 E60 E61 E63 after reading chart 04 of the iteration 2 comparison. Chart 04 draws run 1 of each side only; across six runs the median stage ratios are 1.36-1.52 on E50 E52 E61 E63 with no run separation, so the first spike settles whether these rows are slower at all. Chart 04 also to draw six-run medians. Branch iteration-3 (from iteration-2), worktree .claude/worktrees/iteration-3.
- 2026-12-17 — 2026-12-17 spike 1 (24 runs: base, byte copy, final x 8, six rows alone): no row separated on wall or CPU; the identical-bytes copy moves as much as the final binary (copy/old wall 0.84-1.47), so the chart-04 +72%/+102% came from comparing run 1 of each side. Shares: 64-87% of the small rows is outside the logged stages, E52 is 88% model forward. Chart 04 now draws medians. See spikes/spike1.md.
- 2026-12-17 — 2026-12-17 owner chose to fix the instrument first; plan torviello-bench/evaluations/plans/2026-12-17-engine-iteration-3.md written (paired request-level comparison of two live engines), awaiting owner approval.
- 2026-12-17 — 2026-12-17 paired instrument built and proven: A/A bias <= 0.5%, CI half-width <= 1.1%, positive controls detected at 6-13%; base vs final on the six rows: none slower, all within 0.5%. Spike 2 (sample of E50): malloc/free 32.9%, getentropy 4.3% (correlation_id uuid v4 per request); symbolised build next. See proof-log.md in 2026-12-17-engine-iteration-3-proofs.
- 2026-12-17 — 2026-12-17 fix 1 (AppState.config: Arc<Config>, 450fb71e): gates green (331 tests, coverage 99.31%); paired fix1 vs base and vs final, 2 blocks x 2000 pairs: health 13% faster, auth reject 8-22%, classify demo 6-8%, stt/tts 6-9%, E61 2-3%, E52 unchanged, no row slower. Details in proof-log.md.
- 2026-12-17 — 2026-12-17 reports built: evaluation 3 (2026-12-17-engine-process-eval-3), comparison against iteration 2 (2026-12-17-iteration-3-vs-iteration-2-proofs), proofs README with H0-H4 verdicts. Sequential table: 125 overlap, 1 faster, 0 SLOWER; paired run shows eight rows faster, none slower. Scaling, lifecycle, E01 not rerun.
- 2026-12-18 — 2026-12-18 competitive run finished (2026-12-17-competitive-cpu, LOCAL-ONLY, committed 7375a2be): engine ahead of the fastest rival in 11 of 12 tests, level on classify-resnet18 at concurrency 2; one fault check (F3) failed once under load and passed on an unchanged rerun, cause unproven; landing benchmark data synced, 228 tests pass, build ok; not pushed or deployed.
- 2026-12-18 — evidence: PR #32 merged into main at a5c1c4e1, CI 12 of 12 green and main CI success. Instrument built and proven, fix 1 (Arc<Config>) paired fix1 vs base shows eight rows faster and none slower, reports 2026-12-17-engine-process-eval-3 and 2026-12-17-iteration-3-vs-iteration-2-proofs, competitive run 2026-12-17-competitive-cpu (LOCAL-ONLY). Not measured: scaling, lifecycle rows, E01; F3 cause unproven.
