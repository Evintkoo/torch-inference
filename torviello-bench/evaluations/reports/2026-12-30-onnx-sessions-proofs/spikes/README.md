# Spikes: does one locked ONNX session limit the engine? (ticket 0091, LOCAL-ONLY)

One Apple M4 Mac, 2026-12-30, AC power, ResNet-18, 3 rounds each, median [slowest..fastest]. The Mac was not quiet:
load1 was up to 12 when a gated cell started, and the user's other work ran in between. Exploration, not results.

| Images/s in ONNX Runtime, no HTTP | Clients | One locked session | Two sessions |
|---|---|---|---|
| Neural Engine, first run (`s1-first-run.json`) | 2 | 1485 [1094..1639] | 2269 [2265..2273] |
| Neural Engine, first run | 4 | 1135 [657..1292] | 2262 [2234..2278] |
| Neural Engine, repeat (`s1b-gated.json`) | 2 | 1452 [1287..1590] | 1392 [929..2265] |
| Neural Engine, repeat | 4 | 1178 [1122..1626] | 1405 [1085..2269] |
| CPU, 2 cores in both arms, repeat | 2 | 51 [47..61] | 84 [63..86] |

- **Neural Engine: the first gain did not repeat.** The runs of the repeat overlap. In no round did one session pass 1639;
  two sessions passed 2200 in some rounds of both runs. The gain is possible, not shown.
- **CPU, same 2 cores: two sessions of one thread beat one session of two threads** in every round of the repeat. The first
  run did not show it: 61 [42..105] against 88 [31..90], overlapping. One client gets slower that way (one thread).
- Two CPU sessions that each keep the default thread count do not help (68 against 62): they compete for the same cores.
- Three or four sessions on the Neural Engine were not better than two.
- Over HTTP (`s2-http-gated.json`) the engine with one session stops gaining after 2 clients: 1277, 1119 and 883 requests/s
  at 2, 4 and 8. FastAPI with two worker processes gave 467, 518 and 506 on the same CoreML options.
- `s2-http-discarded.json` is not used: load1 rose from 17 to 21 while it ran.
- Memory per session was read inside one long process and is not reliable (3 to 159 MB). The plan measures it again.

ort 2.0.0-rc.15 documents that one session must not run two requests at once (crashes and memory corruption were seen) and
recommends one session per thread. Removing the lock is therefore not an option.

The scripts are kept as they ran, saved as `.py.txt` (throwaway code; drop `.txt` to run them).
