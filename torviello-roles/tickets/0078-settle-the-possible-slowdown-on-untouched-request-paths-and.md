+++
id = "0078"
title = "Settle the possible slowdown on untouched request paths and close the partly met engine weak points"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-12-16"
updated = "2026-12-16"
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

- 2026-12-16 — created
- 2026-12-16 — started
- 2026-12-16 — Owner direction 2026-12-16: run the next engine improvement iteration with the engine-improvement-iteration skill (design, plan, execute, test, benchmark, report against the current engine). Host load 87/73/73 at start (limit 20): no spike or run is possible now; phases 0-2 done from on-disk evidence, plan stops at the owner-approval gate.
- 2026-12-16 — Design and plan written: torviello-bench/evaluations/plans/2026-12-16-engine-iteration-2.md. R1 (unsettled slowdown) is settled first by interleaving the three saved binaries old ec57b66a, mid 49df9ea1, new 89114de5, after an instrument check old vs a byte-identical copy (H0). W3 (digest reuse under the asset stamp) and W4 (cheaper catalog freshness rule) change what the engine re-verifies, so they wait for owner decisions D2 and D3; D1 is the quiet window. Status: waiting for plan approval (phase 2 gate).
- 2026-12-16 — Owner approved the plan and the execution approach (inline, one writer, worktree .claude/worktrees/iteration-2, local commits only). D1: owner pauses Docker, start when the gate passes. D2: yes, reuse the commit digest while length, mtime, inode and ctime are unchanged (Task 5). D3: (b) revalidate the catalog at most every 250 ms (Task 6).
