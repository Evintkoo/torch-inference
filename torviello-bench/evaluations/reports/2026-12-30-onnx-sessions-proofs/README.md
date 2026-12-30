# Iteration 7: several ONNX sessions per model (LOCAL-ONLY)

One Apple M4 Mac, 2026-12-30, ResNet-18 over HTTP, one 224x224 image per request. Ticket 0091, plan
`../../plans/2026-12-30-engine-iteration-7-onnx-sessions.md`. Old engine `c20c96a3…`, new engine `c5414535…`, same features
(`engine,onnx`), interleaved in 5 rounds. Every cell started at load1 2.7 to 5.0 and at most 40% CPU busy. No request failed.

## Result (`after/speed.json`, requests/s, median and range)

| Test | Clients | Old | New | Ratio | Every new run faster |
|---|---|---|---|---|---|
| CoreML, 2 sessions by default | 1 | 833 (759 to 913) | 886 (752 to 893) | 1.06 | no, overlap |
| CoreML | 2 | 1582 (770 to 1628) | 1816 (1731 to 1853) | 1.15 | yes |
| CoreML | 4 | 1601 (892 to 1622) | 2082 (1728 to 2310) | 1.30 | yes |
| CoreML | 8 | 1583 (1159 to 1609) | 2295 (1851 to 2309) | 1.45 | yes |
| CPU, default settings (1 session) | 1 | 110 (78 to 117) | 109 (68 to 121) | 0.99 | no, overlap |

New engine only, 2 CPU cores, one session of 2 threads against two sessions of 1 thread:

| Clients | 1 session | 2 sessions | Ratio | Every 2-session run faster |
|---|---|---|---|---|
| 1 | 77 (50 to 92) | 61 (35 to 62) | 0.79 | no, overlap |
| 2 | 86 (68 to 98) | 103 (101 to 105) | 1.19 | yes |

## Verdicts (thresholds not changed)

| Id | Verdict | Evidence |
|---|---|---|
| H1 CoreML at least 1.3x at 4 clients | **holds, with no margin** | 1.3004, runs separated. Another batch could land below 1.3. Quote "about 1.15 to 1.45 times at 2 to 8 clients" |
| H2 CPU at least 1.3x at 2 clients on the same 2 cores | **falsified** | 1.19, runs separated |
| H3 one client not slower by default | **no slowdown found** | both rows overlap; one batch, so this does not prove there is none |
| H4 answers do not change | **holds** | 1536 of 1536 top-5 answers equal to the old engine, with 1 and 2 sessions, CPU and CoreML, 8 clients (`after/answers.json`) |
| H5 a second session adds at most 120 MB | **holds** | +45 MB on the CPU, +0 MB on CoreML. This is the engine process only; memory that macOS holds for the Neural Engine elsewhere is not seen |

F1 (17 sessions refused) and F2 (a panic returns the session) are unit tests. F3 is covered for both fallback policies when the
first session cannot be built, not for a failure of the second one. Removing the return of a session made 3 tests fail.

Decision: the CoreML default stays 2, because H1 holds. The CPU default stays 1: two sessions help only when several clients
share few cores, and one client gets fewer cores.

## Deviations

- The plan asked for AC power. The owner allowed battery on 2026-12-30: rounds 1 to 3 and part of round 4 ran on battery, the
  rest on AC, 50 and 20 of 70 cells. In round 4 the old CoreML engine ran on battery and the new one on AC.
- The disk filled up before the last arm (old engine, CoreML, round 5). That arm ran about 8 minutes later; no other cell was repeated.
- The pool and its wiring are one commit, not two.

## Not done

Models other than ResNet-18, Linux and Windows, more than 8 clients, the `torchscript` and all-features gates and coverage
(they run in CI), and the per-process evaluation in the standard layout (reports A and B): the change touches the ONNX path
only, and that evaluation measures TorchScript.
