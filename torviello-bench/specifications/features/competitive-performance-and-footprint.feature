@RP-016 @RP-017 @ED-012 @PA-021
Feature: Substantiate competitive performance and footprint claims
  Torviello claims "fastest" or "lightest" only inside a declared, reproducible
  envelope. Every claim compares the shipping configuration against pinned
  competitors on identical hardware, and footprint budgets gate the release.

  Background:
    Given a versioned competitor set and reference hardware manifest
    And the minimal CPU profile for the release under test

  Scenario: Claim only inside the tested envelope
    Given every contender runs through the same harness and environment
    When the reference workload completes at the declared concurrency
    Then results report p50, p95, and p99 latency, throughput, peak memory, cold start, idle cost, and artifact size
    And any "fastest" or "lightest" claim states the tested models, hardware, precision, batch, and date

  Scenario: Fail the release when a footprint budget regresses
    Given a budget for minimal-profile artifact size, cold start, idle RSS, and peak memory
    When a release exceeds a budget or its regression tolerance
    Then the release gate fails
    And the regression is reported with the measured and budgeted values

  Scenario: Reject a speedup that degrades output quality
    Given a configuration that improves latency by reducing output quality or correctness
    When the benchmark quality check runs on the same workload
    Then the result is rejected as non-comparable
    And it is not published as a performance win

  Scenario: Retract a stale competitive claim
    Given a published claim whose evidence predates the current competitor or runtime version
    When the claim is reviewed for release
    Then the claim is retracted or requalified with a new measured result
    And the evidence record states the reason for the change

  Scenario: Compare vendor numbers only with a documented reconciliation
    Given a competitor publishes vendor benchmark numbers
    When those numbers are cited alongside local measurements
    Then the evidence records the environment and methodology differences
    And no equivalence is asserted without a reconciliation run

  Scenario: Rank on one host only as a qualified relative result
    Given a competitive run on a single developer host
    When the evidence record is written
    Then it carries the LOCAL-ONLY label, the host manifest and a quiet-host record
    And it is never cited as runner or cross-hardware evidence

  Scenario: Call a beat only under the beat rule
    Given every rival ran its frozen tuned configuration under an equal compute budget
    When the engine is compared with the fastest rival over at least five interleaved runs
    Then a beat requires the median margin, a one-sided Mann-Whitney p below the threshold and a p99 no worse
    And any other outcome is reported as a tie or a loss

  Scenario: Discard a burn-in round before the measured runs
    Given a campaign of at least five measured interleaved runs
    When it starts
    Then one extra burn-in round runs first for every contender under the same budget and order rule
    And the burn-in round is recorded and reported but never enters a ratio, a p-value or a verdict
    And the beat rule and the number of measured runs are unchanged

  Scenario: Measure the login-checked engine row with a real token
    Given the engine row that keeps its login check on
    When the parity gate and the load run
    Then every request carries a valid token and none fails
    And the token is never written to a log, a state file or a report

  Scenario: Measure every route with an equivalent pinned model
    Given the routes detect, stt and tts of the engine and of every rival
    When the competitive campaign is planned
    Then each route names one model whose TorchScript and ONNX assets match their recorded digests
    And every contender serves that route with that model from the same request corpus
    And a route a rival cannot serve with an equivalent pinned model is recorded as BLOCKED with the exact reason, never faked

  Scenario: Reject a perturbed output on every route
    Given a rival server that answers a detect, stt or tts request with one value flipped
    When the parity gate runs on that route
    Then the gate rejects the rival and the route is excluded from its verdict
    And the same gate passes an unperturbed server on that route

  Scenario: Run the new routes under the same protocol
    Given the workloads of detect, stt and tts
    When a focused campaign is started for them
    Then one burn-in round and five measured interleaved runs run at concurrency 1 and 2 under the same tuning freeze
    And every cell, including a tie or a loss, is reported
