# AC-BENCH-09 — A "beat" requires the median margin T_MARGIN, a one-sided Mann-Whitney p below T_P over at least N_RUNS interleaved runs, and a p99 no worse; each rival ran its frozen tuned configuration under an equal compute budget.

**Check ID:** AC-BENCH-09  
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

A "beat" requires the median margin T_MARGIN, a one-sided Mann-Whitney p below T_P over at least N_RUNS interleaved runs, and a p99 no worse; each rival ran its frozen tuned configuration under an equal compute budget.

The check is satisfied only when the result is produced by the shipping configuration and is reproducible from the recorded procedure. A debug-only path, a unit-test double, or a documentation statement does not satisfy it.

## 3. Feature scenarios

Background shared by the scenarios:

```gherkin
Given a versioned competitor set and reference hardware manifest
    And the minimal CPU profile for the release under test
```

#### Call a beat only under the beat rule

```gherkin
Given every rival ran its frozen tuned configuration under an equal compute budget
    When the engine is compared with the fastest rival over at least five interleaved runs
    Then a beat requires the median margin, a one-sided Mann-Whitney p below the threshold and a p99 no worse
    And any other outcome is reported as a tie or a loss
```

#### Compare only against a rival that passes parity

```gherkin
Given a rival whose output differs from the golden pipeline beyond the parity tolerance
    When the verdict for that workload is computed
    Then the rival is excluded from the verdict and the exclusion is reported with its reason
    And the engine is compared with the fastest rival that passes parity
```

#### Discard a burn-in round before the measured runs

```gherkin
Given a campaign of at least five measured interleaved runs
    When it starts
    Then one extra burn-in round runs first for every contender under the same budget and order rule
    And the burn-in round is recorded and reported but never enters a ratio, a p-value or a verdict
    And the beat rule and the number of measured runs are unchanged
```

#### Report a loss as a loss

```gherkin
Given a workload where the engine is slower than, or statistically tied with, the fastest passing rival
    When the report is written
    Then that cell is reported as a tie or a loss with its numbers
    And no summary, headline or page hides it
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
- [PERF-06] The project MUST NOT drop a measured run from a finished campaign to change a verdict; only the pre-declared burn-in round is discarded
- [PERF-06] The project MUST NOT call a beat from a single run, from non-interleaved runs, or from a median alone

## 6. Procedure

1. Freeze the tuning once: every contender sweeps the same small grid under the same budget (2 cores, 4 GiB) on a short sweep, and the best configuration per contender is written to the tuning file and never edited afterwards.
2. Run the parity gate for every contender and workload against the golden pipeline before any timing. A contender that fails parity is excluded from that workload and the failure is reported.
3. Run one burn-in round first (every contender, same order rule and budget; recorded, never judged), then at least five measured interleaved runs per cell in Latin-square order, so slow drift of the host affects every contender equally. Each run has a warm-up and a measured window at concurrency 1 and 2.
4. Compute, per cell and against the fastest parity-passing rival: the median ratio, the one-sided exact Mann-Whitney p, and the p99 comparison. A beat needs a median ratio of at least T_MARGIN (1.05), p below T_P (0.05), and a p99 no worse.
5. Negative cases, run by the unit tests with real data: a ratio below the margin, a p above the threshold, a worse p99, fewer than five runs, and a rival that fails parity must each produce a tie, loss or exclusion and never a beat.
6. Confirm the report lists every cell, including ties and losses, and that the summary counts equal the number of verdicts.
7. Record the revision, host, date, result path and any skipped step.

## 7. Pass criteria

- The observable check in section 2 is satisfied.
- Every applicable requirement in section 1 is met through the mapped rule obligations.
- No prohibited condition in section 5 occurs.
- The result is reproducible from the recorded procedure and evidence.
- Every verdict in `results.json` is reproducible from the raw per-run numbers with the stated formula.
- Every non-beat cell is present in the report with its numbers.
- The burn-in round is present in `state.json` and named in the protocol text, and no verdict input contains a burn-in row.

## 8. Fail criteria

- The observable result is absent, contradictory, or not reproducible.
- The check passes only through a debug path, test double, or non-shipping configuration.
- A required negative or boundary case is untested, skipped, or bypassed.
- A prohibited condition occurs.
- Evidence is stale or the implementation changed without re-running the check.
- An exception is unapproved, expired, or missing compensating measures.
- A beat is declared without the margin, the p threshold, the p99 condition or the minimum number of interleaved runs.
- A rival was given a different budget or a configuration chosen after seeing results.
- A loss or tie is missing from the report or the page.
- A burn-in row is used in a ratio, a p-value or a verdict, or the burn-in applies to only some contenders.

## 9. Required evidence

- The command, procedure, or inspection that exercises the check, including its environment and revision.
- The observed result required by section 2.
- The result of each applicable negative or boundary case.
- A link from the change, evaluation, or assurance record to that evidence.
- For an unmet check: an approved exception with owner, rationale, compensating measures, expiry, and remediation plan.
- [PERF-06] The frozen tuning file, the parity-gate output, the raw per-run samples and the verdict table.
- [PERF-06] The unit-test run for each negative case of the beat rule.

## 10. Related checks

- [AC-BENCH-07](./AC-BENCH-07.md)
- [AC-BENCH-08](./AC-BENCH-08.md)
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
| Tests | `contenders/_shared/tests/test_campaign.py`, `test_verify.py`, `test_contenders.py` |

## 12. Change control

Update this check in the same change as its requirement, rule control, or acceptance criteria. Do not weaken the observable result, a scenario, or an evidence requirement to make an implementation pass. A threshold named here is frozen once from the first real run recorded in `torviello-bench/evaluations/reports/` and is never edited afterwards to turn a loss into a win; a threshold may only be tightened, and only by a change that re-runs the whole campaign.
