Ticket 0076. This report gives the result of every weak point found by the [2026-12-15 performance review](../2026-12-15-engine-process-eval/performance-review.md) and compares every evaluated process on the old and the new engine binary.

> **Warning: possible slowdown, not settled.** Several request paths the fixes did not change measured slower on the new binary: E30, E50, E52, E58 and E59 by +10% to +28% (overlapping runs), and most input-size sweep steps by +20% to +50% (single runs, a busier host for the new one). None of it is proven, and none of it is ruled out. See *Every process, old vs new* and *Scaling with input size* below. A controlled interleaved rerun on a quiet host is needed before merge.

## Weak points: result

| ID | Weak point | Old | New | Result | Commits |
|---|---|---|---|---|---|
| W1 | Body limit stuck at 2 MiB | 3.1 MB `/infer` JSON → 413 (plain text); 3.1 MB PNG on `/classify` → 400 | both → **200** with a 16 MiB limit; limit + 1 byte → 413 with the JSON envelope | **Fixed** | 21983166, 0f44af2f |
| W2 | CORS preflight refused | E75: 401 ×500 | E75: **204 ×500**, with CORS headers, no handler run | **Fixed** | 21983166 |
| W3 | Model load and download spend most CPU hashing | E16 load 94.5 ms, CPU 92.8 ms; E27 download 130 ms, CPU 120 ms | E16 **34.1 ms**, CPU 33.2 ms (-64%); E27 **49.2 ms**, CPU 40.7 ms (-66%). Digest 94.9 → 29.5 ms (3.2×) | **Improved**; target partly met (CPU −64% against a −76% bar) | 20506286 |
| W4 | `GET /models` costs far more than one entry | E33 CPU 0.128 ms/request; reads manifests from disk every request | E33 CPU **0.077 ms** (-40%); no file read on a cache hit; E33/E34 = 1.72 | **Improved**; target partly met (ratio above 1.5) | 08b8ca38 |
| W5 | Large images spend most prepare time in decode | E54 20.4 ms; decode is 84–90% of prepare | E54 21.7 ms (overlap) | **Blocked**: needs turbojpeg (not approved) and an image corpus (not supplied) | — |
| W6 | JSON tensor requests dominated by JSON work | E59 CPU 4.62 ms | E59 CPU 5.89 ms (overlap). Q3: parse 1.77 ms + encode 0.99 ms vs forward 0.055 ms | **Not fixed**: needs a new JSON number parser; one duplicate scan removed | 6380791c |
| W7 | Small requests mostly overhead | E50 CPU 0.061 ms | E50 CPU 0.068 ms (overlap). Q4: no frame outside the forward above 10% | **Not fixed**: no single cost worth cutting | — |
| W8 | More CPU per image with several images or clients | — | — | Out of this plan: ticket 0072 (batching, threads) | — |
| W9 | Overload shed at once instead of queued | — | — | Out of this plan: model lifecycle and admission plan | — |
| W10 | Memory stays high after a burst | — | — | Out of this plan: ticket 0061 (blocked on runner access) | — |
| W11 | Scaling instrument does not guard itself | started at load 75 without refusing; non-2xx codes lost | refuses a busy host (exit 3); keeps every status code; judges each level by other processes' CPU | **Fixed** | aa98783a, a0302998, add727bf |

**Summary:** 3 fixed (W1, W2, W11); 2 improved but short of their frozen targets (W3, W4); 2 not fixed (W6, W7); 1 blocked on your approval (W5); 3 out of this plan's scope (W8–W10).

## Notes on the outcomes

**About the "slower" rows(E10, E12, E20, E22, E23: small-model load and unload).** Each has only 5 cycles per run. A dedicated recheck ran 8 runs per binary with 30 cycles each, in rotated order. It gave the same median load time for every binary: old 316 µs, a fresh copy of old 308 µs, new 310 µs. Both binaries fall into a slower mode under background load. These rows are host contention, not the change (`lifecycle-recheck.txt`).

**Open: overlap rows whose new medians are higher** (E30, E50, E52, E58, E59: +10% to +28%). The changes did not touch these paths, and no run separates them. A second interleaved batch on a quiet host would settle them; it has not been run.
