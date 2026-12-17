# Spike 1: are E50, E51, E52, E60, E61, E63 slower at all?

Run 2026-12-17 10:29 to 11:20 on the rebuilt binaries (base `89114de5`, a byte copy of it as the control, final
`a5dccea0`), 8 rotated rounds, the six rows alone, n=3000 per row (no debug logging) and n=1000 for the stage pass
(debug logging). Gate refusals were waited out, no limit was raised. Driver: `spike1_driver.py`; data: `spike1/`.

## Answer 1: the rows are not shown slower

A row counts as separated only if every new run is beyond every old run and the copy is not. **No row separates, on
wall or on CPU.** Median new/old (wall): E50 1.36, E51 1.30, E52 0.93, E60 0.69, E61 0.62, E63 0.62; CPU: 1.41, 1.24,
0.95, 0.70, 0.67, 0.63. The identical-bytes copy moves as much: copy/old wall 1.47, 1.38, 1.12, 0.90, 0.84, 0.85. The
ranges inside one binary are 3x to 7x wide (E50 old 0.095 to 0.315 ms, new 0.095 to 0.742 ms). So the direction
is not stable: the +72% and +102% of chart 04 came from comparing run 1 of each side. **Settled: no slowdown can be
claimed on these rows; no fix target comes from this evidence.** Rows E60, E61, E63 point faster, E50 and E51 point
slower, and none of it is proof.

## Answer 2: where the time goes

Median over the eight runs per binary of the stage pass (microseconds; outside = client wall minus the logged stages):

| Row | binary | wall | prepare | wait | run | outside logged stages |
|---|---|---|---|---|---|---|
| E50 | old / new | 216 / 126 | 7 / 4 | 4 / 2 | 22 / 15 | 182 / 105 (84%) |
| E51 | old / new | 305 / 173 | 52 / 32 | 5 / 2 | 32 / 20 | 216 / 119 (71% / 69%) |
| E52 | old / new | 14327 / 10821 | 862 / 670 | 8 / 4 | 12680 / 9596 | 778 / 549 (5%) |
| E60 | old / new | 179 / 134 | 0 / 0 | 6 / 4 | 17 / 14 | 156 / 116 (87%) |
| E61 | old / new | 352 / 242 | 0 / 0 | 8 / 4 | 120 / 82 | 224 / 156 (64%) |
| E63 | old / new | 218 / 155 | 0 / 0 | 6 / 4 | 68 / 48 | 145 / 104 (67%) |

On the small demo rows 64% to 87% of the time is outside the logged stages (HTTP, auth, parse, respond), which is the
same for both binaries; E52 is 88% model forward. The wall times in this table are also unsettled (the copy differs from
base by up to 40%), so the shares are the finding, not the absolute numbers.
