# AC-BENCH-10 — Every inference route that the competitive benchmark measures (/classify, /detect, /stt, /tts) has one pinned model per task on every contender, the same burn-in plus five interleaved runs, and a parity gate that rejects a perturbed output.

**Check ID:** AC-BENCH-10  
**Requirement:** RP-016  
**Type:** Automated  
**Source:** [acceptance-criteria.md](../acceptance-criteria.md)  
**Status:** Specified; no implementation or evaluation evidence is recorded in this repository.

## 1. Requirement

### RP-016 — The engine shall substantiate any "fastest" claim against a declared competitor set, on identical hardware and workloads, for latency, throughput, memory, startup, idle cost, and artifact size

**Priority:** MUST  
**Requirement document:** [RP-016](../../../torviello-enforcer/requirements/items/RP-016.md)

The engine shall substantiate any "fastest" claim against a declared competitor set, on identical hardware and workloads, for latency, throughput, memory, startup, idle cost, and artifact size.

**Acceptance:** A dated evidence record names competitors and versions, hardware, OS, runtime/driver, model digests, input corpus, batch/sequence, precision, concurrency, metric definitions, and allowed margin; the same harness measures every contender; public claims state the tested envelope and are retracted or requalified when stale.


## 2. Observable check

Every inference route that the competitive benchmark measures (/classify, /detect, /stt, /tts) has one pinned model per task on every contender, the same burn-in plus five interleaved runs, and a parity gate that rejects a perturbed output.

The check is satisfied only when the result is produced by the shipping configuration and is reproducible from the recorded procedure. A debug-only path, a unit-test double, or a documentation statement does not satisfy it.

## 3. Feature scenarios

Background shared by the scenarios:

```gherkin
Given a versioned competitor set and reference hardware manifest
    And the minimal CPU profile for the release under test
```

#### Measure every route with an equivalent pinned model

```gherkin
Given the routes detect, stt and tts of the engine and of every rival
    When the competitive campaign is planned
    Then each route names one model whose TorchScript and ONNX assets match their recorded digests
    And every contender serves that route with that model from the same request corpus
    And a route a rival cannot serve with an equivalent pinned model is recorded as BLOCKED with the exact reason, never faked
```

#### Reject a perturbed output on every route

```gherkin
Given a rival server that answers a detect, stt or tts request with one value flipped
    When the parity gate runs on that route
    Then the gate rejects the rival and the route is excluded from its verdict
    And the same gate passes an unperturbed server on that route
```

#### Run the new routes under the same protocol

```gherkin
Given the workloads of detect, stt and tts
    When a focused campaign is started for them
    Then one burn-in round and five measured interleaved runs run at concurrency 1 and 2 under the same tuning freeze
    And every cell, including a tie or a loss, is reported
```

## 4. Rule obligations

| Control | Title | Rule document |
|---|---|---|
| PERF-06 | Competitive performance and footprint | [06-competitive-performance-and-footprint.md](../../../torviello-enforcer/performance/rules/06-competitive-performance-and-footprint.md) |

#### PERF-06.01 — Declare the competitor set and claim envelope before measuring

The project MUST name the competitors and pinned versions, hardware, operating system, runtime and driver, model digests, input distributions, batch and sequence lengths, precision, concurrency, and metric definitions before running a comparison. The project MUST state whether the claim is fastest, lightest, or parity and the allowed statistical margin. The project MUST NOT claim a universal ranking across all hardware, models, or workloads.

#### PERF-06.02 — Measure every contender through one harness and environment

The project MUST use one versioned harness, identical warmup, repetitions, percentiles, telemetry, and isolation for every contender. The project MUST record failures, exclusions, and configuration differences. The project MUST NOT treat vendor-published numbers and locally measured numbers as equivalent without a documented reconciliation.

#### PERF-06.05 — Publish reproducible evidence and requalify stale claims

The project MUST publish the harness revision, commands, environment manifest, raw results, and analysis for every competitive claim. The project MUST re-run the comparison for each release and whenever a competitor, runtime, driver, or reference model changes. The project MUST retract or requalify a claim when its evidence is stale or no longer reproducible.

#### PERF-06.06 — Keep marketing and documentation aligned with evidence

The project MUST link every public "fastest" or "lightest" statement to its evidence record and scope. The project MUST state conditions, caveats, and measurement date. The project MUST NOT imply superiority outside the tested envelope or omit losing results and material regressions.

## 5. Prohibited conditions

- [PERF-06] The project MUST NOT claim "fastest" or "lightest" without a current, reproducible evidence record
- [PERF-06] The project MUST NOT compare results across different hardware, precision, batch size, sequence length, or concurrency as equivalent
- [PERF-06] The project MUST NOT weaken correctness, output quality, safety, or security to improve a benchmark result
- [PERF-06] The project MUST NOT hide losing results, exclusions, regressions, or stale evidence
- [PERF-06] The project MUST NOT tune the engine more than a rival, change a rival's configuration after the tuning freeze, or give any contender more than the declared compute budget
- [PERF-06] The project MUST NOT measure a route without a parity gate that rejects a perturbed output

## 6. Procedure

1. Read the workload table: every route has a workload, a model id, a task and a model digest; list the contenders that serve it and any BLOCKED pair with its reason.
2. Run the route tests (`test_routes_detect_stt_tts.py`): the digest of each model asset equals the recorded digest, every contender maps the route, and the focused campaign selects the three workloads with the unchanged protocol.
3. Run the parity gate against a real server that answers with the golden pipeline: it passes; flip one score, one transcript character or one PCM sample: it rejects (faults F9, F10, F11).
4. Run the focused campaign for the three workloads (`python -m benchlib.compete campaign --workloads w4-detect w5-stt w6-tts`) on a quiet host after the tuning freeze covers them; verdicts follow AC-BENCH-09.
5. Record the revision, host, date, result path and any skipped step.

## 7. Pass criteria

- The observable check in section 2 is satisfied.
- Every applicable requirement in section 1 is met through the mapped rule obligations.
- No prohibited condition in section 5 occurs.
- The result is reproducible from the recorded procedure and evidence.
- Each of detect, stt and tts has a workload, a digest-pinned model and a parity gate that rejects a perturbed output.
- Every contender that serves a route passes the gate on it, or its exclusion is reported with its reason.

## 8. Fail criteria

- The observable result is absent, contradictory, or not reproducible.
- The check passes only through a debug path, test double, or non-shipping configuration.
- A required negative or boundary case is untested, skipped, or bypassed.
- A prohibited condition occurs.
- Evidence is stale or the implementation changed without re-running the check.
- An exception is unapproved, expired, or missing compensating measures.
- A route is measured without a parity gate, or its gate cannot fail.
- A rival is compared on a route with a model that is not the pinned one, or a blocked pair is hidden.

## 9. Required evidence

- The command, procedure, or inspection that exercises the check, including its environment and revision.
- The observed result required by section 2.
- The result of each applicable negative or boundary case.
- A link from the change, evaluation, or assurance record to that evidence.
- For an unmet check: an approved exception with owner, rationale, compensating measures, expiry, and remediation plan.
- [PERF-06] The route test run (with the perturbed-output cases), the F9 to F11 rows of `faults.json`, the parity-gate output per route and the per-route verdict table.

## 10. Related checks

- [AC-BENCH-06](./AC-BENCH-06.md)
- [AC-BENCH-09](./AC-BENCH-09.md)
- [AC-BENCH-02](./AC-BENCH-02.md)
- [AC-BENCH-03](./AC-BENCH-03.md)

## 11. Traceability

| Type | Reference |
|---|---|
| Requirement | [RP-016](../../../torviello-enforcer/requirements/items/RP-016.md) |
| Specification | [acceptance-criteria.md](../acceptance-criteria.md) |
| Feature | [competitive-performance-and-footprint.feature](../features/competitive-performance-and-footprint.feature) |
| Rule controls | PERF-06 |
| Unit | torviello-bench |
| Implementation | `torviello-bench/benchmarks/benchlib/campaign.py`, `tuning.py`, `measure.py`, `verify.py` |
| Tests | `tests/test_routes_detect_stt_tts.py`, `contenders/_shared/tests/test_verify.py` |

## 12. Change control

Update this check in the same change as its requirement, rule control, or acceptance criteria. Do not weaken the observable result, a scenario, or an evidence requirement to make an implementation pass. A threshold named here is frozen once from the first real run recorded in `torviello-bench/evaluations/reports/` and is never edited afterwards to turn a loss into a win; a threshold may only be tightened, and only by a change that re-runs the whole campaign.
