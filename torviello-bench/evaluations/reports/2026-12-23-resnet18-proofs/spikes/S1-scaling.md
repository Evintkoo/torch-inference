# S1: why ResNet-18 throughput is flat from 1 to 2 clients (ticket 0087)

Status: **not settled**. No complete round was measured. The host was refused (load1 up to 100+, other
processes) for most of the window.

## Answer: does the 2-thread budget by itself explain it?

**It explains why there is little to gain. It is not shown to be the whole cause.** Paths are from the repo root.

Code:
- Budget: `torviello-bench/benchmarks/benchlib/contenders/base.py:18` (`BUDGET_CORES = 2`), enforced at `:30-33`
  (adaptive: only `threads <= 2`).
- Tuned engine config: workers 2, threads 2, adaptive (`reports/2026-12-17-competitive-cpu/tuned.json`; the grid is
  `benchlib/tuning.py:20,31-33`, the adaptive point `contenders/engine.py:37`, the env `engine.py:85-87`).
- `torviello-engine/services/engine/src/runtime/pool.rs:73-77`: threads per request = budget / in flight.
  So a lone request gets 2 threads and two requests get 1 each (`:134-135`, set at `:317`). The share is fixed at
  admission (`:181,194,270`), so a request admitted alone keeps 2 threads while a second gets 1.
- No forward lock on the TorchScript path (`runtime/torchscript.rs:206,237`), and the tuned config has 2 permits.
  The ONNX path does serialize (`runtime/onnx.rs:24`, `Mutex<Session>`), but it is not the path measured.

Numbers inside the single 2026-12-17 report (its own session, not re-measured):

| contender | c=1 rps / p50 ms | c=2 rps / p50 ms | threads at c=1 -> c=2 |
|---|---|---|---|
| engine | 148.4 / 6.71 | 154.5 / 12.79 | 2 -> 1+1 |
| torch-raw (no server) | 152.5 / 6.36 | 162.5 / 12.10 | 2 -> 1+1 (`benchlib/runtimes.py:36-38`) |
| fastapi-torch | 111.6 / 8.93 | 148.5 / 13.58 | 1 -> 1+1 |
| litserve | 104.1 / 9.59 | 145.0 / 13.84 | 1 -> 1+1 |

- Raw torch is as flat as the engine, so the flatness is not from the HTTP server.
- Rivals "scale" because at c=1 they use one thread of the two. The engine already gives a lone request both.
- Not explained: two 1-thread forwards take about 12-13 ms each, while one rival 1-thread request takes about 9 ms.
  Two concurrent forwards slow each other, in separate processes too. A shared matrix unit on the M4 is a
  **hypothesis only** (not profiled).
- Lead against "the budget is used": in every `engine 1x2` row below the server used only 1.1-1.2 cores with
  2 threads. If that holds on a quiet host, the second intra-op thread does little.
- `torch.set_num_threads` in `runtimes.py` is called on the main thread while forwards run on other threads; whether
  those inherit it was not checked.

## Measurements in hand (one round, incomplete)

Binary `torviello-engine-fix1` (sha256 `0031d30b...`), `POST /classify`, one 224x224 PNG, 2 s warmup + 8 s.

**On battery, owner approved** (`s1-scaling.jsonl`, 1 round, no reference rival):

| arm | clients | rps | p50 ms | p99 ms | server cores | load1 before/after | busy % | battery % |
|---|---|---|---|---|---|---|---|---|
| 1x1 | 1 | 46.2 | 20.4 | 46.6 | 0.93 | 7.7 / 7.2 | 22 | 62 |
| 1x1 | 2 | 42.3 | 40.2 | 109.0 | 0.92 | 5.3 / 7.7 | 40 | 62 |
| 1x2 | 1 | 44.1 | 20.7 | 57.2 | 1.10 | 11.4 / 11.2 | 50 | 60 |
| 1x2 | 2 | 37.6 | 44.5 | 146.0 | 0.94 | 7.7 / 7.2 | 56 | 61 |

**On battery, before the owner's approval: diagnostic only, not evidence** (`s1-scaling.battery-diagnostic.jsonl`):

| arm | clients | rps | p50 ms | p99 ms | server cores | load1 before | busy % |
|---|---|---|---|---|---|---|---|
| 1x1 | 1 | 78.9 | 12.4 | 15.9 | 0.98 | 12.2 | 45 |
| 1x1 | 2 | 76.8 | 25.4 | 39.4 | 1.00 | 13.7 | 53 |
| 1x2 | 1 | 56.3 | 13.2 | 46.6 | 1.10 | 9.2 | 42 |
| 1x2 | 2 | 82.7 | 22.0 | 62.4 | 1.22 | 10.1 | 34 |
| 2x2 fixed (4 threads, over budget) | 1 | 42.1 | 17.7 | 83.9 | 1.01 | 12.4 | 57 |
| 2x2 fixed (4 threads, over budget) | 2 | 49.2 | 34.6 | 144.2 | 1.74 | 9.7 | 29 |

The same arm differs by 1.7x between the two tables, with the gate passed both times. **None of these rows support a
ranking.** The gate checks only the moment before a run.

## Fix options, ranked

1. Make the forward cheaper (S2). This is the only lever the numbers point to.
2. First measure 1x1 against 1x2 at 1 client on a quiet host. If the second thread adds little, revisit the thread
   split (`tuned.json` still scored 2x2 adaptive above 2x1: 216.2 vs 202.7).
3. No admission or locking change in the engine: no cost was found there by reading; not measured.

Already tried, not proposed again: frozen, channels_last, adaptive threads, batching.

## Not measured

Tuned 2x2 adaptive, 2x1, fastapi-torch, litserve (no rows at all); rounds 2 and 3; per-stage time (decode/resize vs
forward); forward overlap vs queueing. `s1_stages.py` **has never run**: its log parsing is untested.

## Rerun (from anywhere; the worktree must be under `<main>/.claude/worktrees/`)

```sh
S=<worktree>/torviello-bench/evaluations/reports/2026-12-23-resnet18-proofs/spikes
P=<repo>/torviello-bench/benchmarks/contenders/_shared/.venv/bin/python
mv $S/s1-scaling.jsonl $S/s1-scaling.partial-battery.jsonl   # rows are appended
PYTHONDONTWRITEBYTECODE=1 nice -n 10 $P $S/s1_scaling.py 3
PYTHONDONTWRITEBYTECODE=1 nice -n 10 $P $S/s1_stages.py 3    # stage split and overlap
```

Gate (`common.py`): load1 <= 20, busy <= 60 %, nominal thermals; gives up after 45 minutes of refusals
(`SPIKE_GIVE_UP_S`). Battery is **allowed** there by the owner's decision, stopping under 25 % or in low power
mode; set `allow_battery=False` to require AC.
