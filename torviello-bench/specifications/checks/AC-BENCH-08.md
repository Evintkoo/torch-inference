# AC-BENCH-08 — A competitive result run on one developer host is valid only as a same-host relative ranking: it carries the LOCAL-ONLY label, the host manifest and a quiet-host record, and is never cited as runner or cross-hardware evidence.

**Check ID:** AC-BENCH-08  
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

A competitive result run on one developer host is valid only as a same-host relative ranking: it carries the LOCAL-ONLY label, the host manifest and a quiet-host record, and is never cited as runner or cross-hardware evidence.

The check is satisfied only when the result is produced by the shipping configuration and is reproducible from the recorded procedure. A debug-only path, a unit-test double, or a documentation statement does not satisfy it.

## 3. Feature scenarios

Background shared by the scenarios:

```gherkin
Given a versioned competitor set and reference hardware manifest
    And the minimal CPU profile for the release under test
```

#### Rank on one host only as a qualified relative result

```gherkin
Given a competitive run on a single developer host
    When the evidence record is written
    Then it carries the LOCAL-ONLY label, the host manifest and a quiet-host record
    And it is never cited as runner or cross-hardware evidence
```

#### Refuse to measure on a busy or unplugged host

```gherkin
Given the host one-minute load average is above the quiet-host limit, or the CPU is busy above its limit, or the machine is on battery
    When the competitive campaign is started
    Then the host gate refuses to run and names the failed condition
    And no timing is recorded
```

#### Refuse to cite local numbers as runner evidence

```gherkin
Given a result file labelled LOCAL-ONLY
    When a document, page or release note quotes it as a runner, cloud or cross-hardware number
    Then the claim linter rejects the text
    And the result is quoted only as a ranking on this host and date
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
- [PERF-06] The project MUST NOT record a timing while the host gate fails, and MUST NOT drop the quiet-host record from a result
- [PERF-06] The project MUST NOT remove the LOCAL-ONLY label, the host manifest or the date from a result, a chart, a page or a headline

## 6. Procedure

1. Put the host on AC power, close other work, and let the load average settle. The campaign runner waits until the one-minute load stays below 5.0 for three consecutive minutes and CPU busy stays below 40 percent.
2. Run `just bench-compete`. The harness writes the host manifest first (machine, operating system, CPU model and core count, memory, power state, load, tool and runtime versions, model digests) and then the host-gate record, before any contender starts.
2a. Power: the gate requires AC power. The owner may override this for one run (2026-12-03, `BENCH_ALLOW_BATTERY=1`); the load, CPU-busy and thermal checks still apply, the host record keeps `power: battery`, and the report adds a limit saying the run was unplugged.
3. Confirm the run budget is the declared one for every contender: 2 cores and 4 GiB of memory, with the memory peak of the whole process tree checked after each cell.
4. Confirm the report writes the label `LOCAL-ONLY`, carries the manifest and the host-gate record, and passes the claim linter over its headline and its limits.
5. Negative case: start the campaign with the load limit lowered below the current load. The run must refuse with a non-zero exit code and must record no timing.
6. Negative case: feed the claim linter a sentence that calls the local number a runner or cross-hardware result. It must reject the sentence.
7. Record the revision, host, date, result path and any skipped step. A skipped step is a failed check, not a pass.

## 7. Pass criteria

- The observable check in section 2 is satisfied.
- Every applicable requirement in section 1 is met through the mapped rule obligations.
- No prohibited condition in section 5 occurs.
- The result is reproducible from the recorded procedure and evidence.
- The result file names the label `LOCAL-ONLY`, contains the host manifest and the quiet-host record, and states the date.
- The host gate refused the deliberately loaded run with the named condition.
- The claim linter rejected the runner-evidence sentence.

## 8. Fail criteria

- The observable result is absent, contradictory, or not reproducible.
- The check passes only through a debug path, test double, or non-shipping configuration.
- A required negative or boundary case is untested, skipped, or bypassed.
- A prohibited condition occurs.
- Evidence is stale or the implementation changed without re-running the check.
- An exception is unapproved, expired, or missing compensating measures.
- A result lacks the label, the manifest or the quiet-host record.
- Timings exist from a run whose host gate failed.
- A headline, page or document presents a local number as a runner or cross-hardware result.

## 9. Required evidence

- The command, procedure, or inspection that exercises the check, including its environment and revision.
- The observed result required by section 2.
- The result of each applicable negative or boundary case.
- A link from the change, evaluation, or assurance record to that evidence.
- For an unmet check: an approved exception with owner, rationale, compensating measures, expiry, and remediation plan.
- [PERF-06] `results.json` with the manifest and quiet-host record, the host-gate output, and the claim-linter run over the headline and limits.
- [PERF-06] The refused-run log from the loaded-host negative case.

## 10. Related checks

- [AC-BENCH-07](./AC-BENCH-07.md)
- [AC-BENCH-09](./AC-BENCH-09.md)
- [AC-BENCH-01](./AC-BENCH-01.md)
- [AC-BENCH-06](./AC-BENCH-06.md)

## 11. Traceability

| Type | Reference |
|---|---|
| Requirement | [RP-016](../../../torviello-enforcer/requirements/items/RP-016.md) |
| Specification | [acceptance-criteria.md](../acceptance-criteria.md) |
| Feature | [competitive-performance-and-footprint.feature](../features/competitive-performance-and-footprint.feature) |
| Rule controls | PERF-06 |
| Unit | torviello-bench |
| Implementation | `torviello-bench/benchmarks/benchlib/hostgate.py`, `host.py`, `claims.py`, `report.py` |
| Tests | `torviello-bench/benchmarks/tests/`, `contenders/_shared/tests/test_campaign.py` |

## 12. Change control

Update this check in the same change as its requirement, rule control, or acceptance criteria. Do not weaken the observable result, a scenario, or an evidence requirement to make an implementation pass. A threshold named here is frozen once from the first real run recorded in `torviello-bench/evaluations/reports/` and is never edited afterwards to turn a loss into a win; a threshold may only be tightened, and only by a change that re-runs the whole campaign.
