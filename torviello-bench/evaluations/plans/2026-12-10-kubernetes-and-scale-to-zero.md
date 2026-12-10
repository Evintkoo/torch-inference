# Kubernetes Fleet and Scale-to-Zero Implementation Plan

Part 1 is the plan; Part 2 is the test specification. This is plan 4 of 5 in the fleet series.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or `superpowers:executing-plans`). Steps use `- [ ]` checkboxes.

**Goal:** Run the engine as an autoscaled fleet on Kubernetes that scales to zero when idle and back up on demand, with safe canary and rolling releases, and with a published Helm chart, Grafana dashboard, Prometheus alert rules, SLO definitions, and operator runbook, every claim proven on a real cluster.

**Architecture:** One Helm chart (`torviello-engine/deploy/helm/torviello-engine`) renders a Deployment (rolling mode) or an Argo `Rollout` (canary mode), a Service, a read-only versioned model cache (PVC filled once by a verifying seed Job), probes on the existing `/health/live` and `/health/ready`, and a KEDA `ScaledObject` plus a KEDA HTTP add-on `InterceptorRoute`. The add-on's interceptor holds requests while a pod starts (0 to 1), so the engine grows no buffer of its own. Per-model Prometheus triggers (plan 2's `model_queue_depth`, `model_inflight`, and `model_queue_wait_ms` series) scale 1 to N and back. Shared state (plan 3: Postgres, shared rate limit, replica identity from the pod name) is a hard prerequisite for more than one replica. Everything is proven by a Python driver (`torviello_deploy`) that drives a real `kind` cluster **and**, for the hypotheses kind cannot settle (H1, H2, H6, H7), a real cloud cluster; an independent k6 load generator outside the cluster supplies counts that are cross-checked against server-side counters. A shared-store outage takes every replica out of rotation (the combined readiness table below), so a request that arrives then must fail fast with 503 and never hang (H18).

**Tech Stack:** Helm 4.3.3, KEDA 2.21.1 with the HTTP add-on 0.16.0 (beta), Argo Rollouts 1.11.0, kind 0.33.0, kubeconform 0.8.0, kube-prometheus-stack 94.6.0, k6 2.4.0, Python 3.12 with pytest and uv, Kubernetes 1.36 and 1.37 (all verified 2026-12-10).

**Spec:** none; derived from this conversation (plan 4 of 5). Hard dependencies: plan 2 (`2026-12-10-model-lifecycle-and-admission.md`) and plan 3 (`2026-12-10-fleet-state-and-tenancy.md`), stated exactly in "Dependencies". Plan 5 (`2026-12-10-cuda-gpu-path.md`) consumes this chart's GPU extension point ("Dependencies", table C5; order of the five plans: preflight P0).

**Status:** 📋 PLANNED

States this plan can reach, in order: 📋 PLANNED, 🚧 WIP, 🧪 **KIND-PROVEN**, ✅ **DONE** (files that landed are listed here when it is).

- 🧪 **KIND-PROVEN** means every hypothesis holds on the `kind` cluster, but the real-cluster proof of H1, H2, H6, H7 (plus `T_COLD_CLOUD`) is missing or failed. It is an intermediate state and is **NOT done**: the plan is not complete, no merge is requested, and the report says "NOT DONE: cloud proof outstanding".
- ✅ **DONE** requires both proofs, each with run ids in the proof log. `torviello-deploy status` computes the state from the proof log and exits 7 for KIND-PROVEN (T-K8S-81, F31); a hand-written status line that disagrees with it fails the guard.

## What the operator does

Times are targets that Task 12 measures and records.

1. **Install prerequisites once** (15 min): KEDA 2.21.1, the HTTP add-on 0.16.0, Argo Rollouts (only for canary mode), kube-prometheus-stack, with the pinned versions in `deploy/PREREQUISITES.yaml`. `torviello-deploy prereqs --check` prints what is missing (under 1 min).
2. **Publish a model version** (5 min): `torviello-deploy seed --model resnet18 --version 3 --from <dir>` builds the seed image; `helm upgrade` runs the seed Job (a pre-upgrade hook), which verifies sha256 and writes `/models/resnet18/3` read-only.
3. **Install or upgrade the fleet** (10 min): `helm upgrade --install torviello torviello-engine -f values-prod.yaml`. A canary release watches itself for about 4 minutes and promotes or aborts.
4. **Idle**: with no traffic for `autoscaling.idleSeconds` (default 300) the fleet is at 0 pods and costs nothing. The first request after that waits up to `T_COLD_K8S` (plan 2's frozen plan 2's `T_COLD` for ResNet-18 plus 8 s, never above 30 s) and gets its real answer. If the shared store is down at that moment the request is answered 503 within `T_FAILFAST` instead (H18).
5. **Roll back** (under 2 min): canary mode rolls back by itself; manual: `kubectl argo rollouts abort torviello` or `helm rollback torviello`.
6. **Respond to an alert** (first action under 5 min): open the runbook section named in the alert's `runbook_url` annotation (`torviello-docs/docs/operations/kubernetes-runbook.md`). A page for `TorvielloSharedStoreDown` means every replica is out of rotation: restore the store first (runbook "Shared store down"), then confirm pods turn Ready within `T_STORE_BACK` without a restart.
7. **Prove a release of this plan** (once, by the owner's approval): `torviello-deploy prove --phase kind` (about 5 h on a quiet host, in scenario groups), then `torviello-deploy prove --phase cloud` on the P8 cluster (about 2 h). `torviello-deploy status` prints PLANNED, WIP, KIND-PROVEN or DONE; only DONE is complete.

## Logging and debugging

The engine's own logs are unchanged by this plan (no engine edits here); plans 2 and 3 add engine events this plan relies on (`serving_ready`, `model_serve_failed`, `drain_finished`, `shared_store_degraded`, `replica_registered`; names read from plan 2 "Logging and debugging" and plan 3 "Logging and debugging"). Signals this plan relies on or adds:

| Event / signal | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `startup` | info | engine (`observability.rs`, existing) | version | once per pod |
| `startup_failed` | error | engine (`entry.rs:44`, existing) | error kind | once per failed start |
| `graceful shutdown timed out` | warn | engine (`server.rs:60`, existing) | none | once per overdue drain |
| `drain_started` / `drain_finished` | info (`completed`) or warn (`timed_out`) | engine (`server::run`, added by plan 2, T-LIFE-62) | `in_flight_requests`, `grace_ms`; `outcome`, `abandoned_requests`, `elapsed_ms` | once per pod stop |
| `model_seed_started` / `model_seed_verified` / `model_seed_failed` | info / info / error | `seed/seed.py` | `model_id`, `version`, `bytes`, `reason` (enum: `checksum`, `short_read`, `exists_differs`, `io`) | one per seed Job pod |
| `ready_transition` | info | driver | `phase`, `replicas`, `seconds` | per scale event in a run |
| `hypothesis_result` | info | driver | `h`, `value`, `threshold`, `verdict`, `run_id` | one per hypothesis |
| `noise_gate` | info | driver | `h`, `ratio`, `band`, `verdict` (`pass`, `void`), `run_id` | one per A/A gate (H5) |
| `proof_status` | info | driver | `state` (`WIP`, `KIND-PROVEN`, `DONE`), `missing` (hypothesis ids) | once per `status` call |
| Kubernetes events `Unhealthy`, `FailedScheduling`, `BackOff`, `ScalingReplicaSet`, `RolloutAborted` | cluster | kubelet / controllers | object, reason | as emitted |

- **Production = info only**; every failure is diagnosable from info: a pod that never becomes Ready shows `startup_failed` (engine) or an `Unhealthy` event with the readiness body's `pending`/`failed` arrays (`health/mod.rs:52-60`); a failed seed shows `model_seed_failed{reason}`. No debug toggle exists in the chart (a test asserts no `RUST_LOG`/`TORCH_LOG*` debug value in rendered env). Dev/staging may set `logging.level: debug` through the values key `env.extra` only in `values-dev.yaml`.
- **Redaction:** the seed and driver never log file names, paths, model bytes, tokens, JWKS contents, or raw exception text; `reason` is an enum; `bytes` is a length. T-K8S-21 and T-K8S-51 assert it (a sentinel secret and a sentinel file name appear in zero log lines).
- **Alert rules** (catalogue in "SLO definitions and burn-rate maths"): twelve rules, each with a test that fires it and a test that shows it resolves (T-K8S-53..61 and T-K8S-70..72 on a cluster, plus synthetic fire-and-resolve cases under `promtool` in T-K8S-24).
- **Operator runbook:** `torviello-docs/docs/operations/kubernetes-runbook.md`, one section per alert and one per row of the combined readiness table: symptom, query to run, first action, escalation. T-K8S-82 fails when an alert or a readiness row has no section.
- **Schema and size cap:** driver and seed lines are one JSON object per line, keys `ts`, `level`, `event`, plus the fields above; a line is at most 2 KiB (T-K8S-21 asserts the cap by truncating `reason`). The proof log is a file of these lines.

## Scope

In: Dockerfile fixes and a `torchscript` image variant; the Helm chart; the model-cache seed image; KEDA scale-to-zero; canary and rolling release; Grafana dashboard JSON; Prometheus rules generated from `slo.yaml` (twelve alerts); the combined readiness table with its fleet consequences; the runbook; the Python driver and k6 proofs on kind and on a real cluster; a `chart` CI job and a `kubernetes-e2e` workflow; the DEPLOYMENT.md correction.

Out (by design, with reasons):
- **Engine-internal changes** (admission, warm-up, drain, Postgres, shared rate limit): plans 1, 2, 3. This plan consumes their contracts and fails at preflight if they are absent.
- **CUDA/GPU node pools** (plan 5): `cuda` has no provider (`DEPLOYMENT.md:19-21`). A tested extension point exists and covers each chart need that plan 5 states (table C5 in "Dependencies"): `resources.extraLimits` (renders `resources.limits."nvidia.com/gpu"`), `scheduling.nodeSelector`, `scheduling.tolerations`, `scheduling.affinity`, `scheduling.runtimeClassName`, `gpu.driverCapabilities` (renders `NVIDIA_DRIVER_CAPABILITIES`), `engine.configFile` (a mounted config file), `engine.acceleratorFallback` (`TORCH_ACCELERATOR_FALLBACK`), and `image.repository`/`image.tag` (the `-cuda13` tag); T-K8S-09, T-K8S-63, T-K8S-65, T-K8S-85, T-K8S-86, T-K8S-87. It is proven by rendering tests only (a kind node has no GPU; `TICKET-P4-4`); nothing GPU-specific ships in the chart's default values, and no GPU template exists. The accelerator rows of the readiness table are proven by plan 5 on a GPU host.
- **Cluster autoscaler / node creation latency**: kind has one fixed node. The real-cluster proof covers a pull onto a fresh node of an existing pool (`T_COLD_CLOUD`) but not the time a cloud provider needs to create a node (`TICKET-P4-3`).
- **Service mesh, multi-region, ingress controller selection**: the chart exposes a Service; Ingress/Gateway is the owner's (preflight item).

### Stack and versions

Read from the upstream GitHub release feeds on 2026-12-10:

| Component | Version | Released | Note |
|---|---|---|---|
| Helm | v4.3.3 | 2026-12-06 | chart `apiVersion: v2` |
| KEDA | 2.21.1 | 2026-11-15 | ScaledObject `keda.sh/v1alpha1` |
| KEDA HTTP add-on | 0.16.0 | 2026-09-16 | **beta**: its README says "v1.0 release planned" and that minor breaking changes may land before 1.0. API `http.keda.sh/v1beta1` `InterceptorRoute`. |
| Argo Rollouts | v1.11.0 | 2026-12-09 | canary mode only |
| kind | v0.33.0 | 2026-08-26 | default node image Kubernetes 1.37.0 |
| kubeconform | v0.8.0 | 2026-06-04 | `-strict`, CRD schemas pinned by file |
| kube-prometheus-stack | 94.6.0 | 2026-12-08 | Prometheus Operator, Grafana, kube-state-metrics |
| k6 | v2.4.0 | 2026-11-12 | independent load generator |
| Knative Serving (rejected) | 1.24.2 | 2026-12-08 | see Alternatives |
| Kubernetes | 1.37 (verified: kind default) and 1.36 (assumed previous minor; Task 0 Q6 confirms the `kindest/node` tag exists) | | the supported window |

### Verified current state (read 2026-12-10)

Citation convention (X1): evidence names the symbol first; every line number is "(line N at commit f32e9cd8 lineage, re-locate by symbol)", because plans 1 to 3 move lines. Plans 2, 3 and 5 split `config.rs` into `src/config/*.rs` (X2), so every scrape of config names in this plan covers `src/config.rs` and `src/config/*.rs`.

| Fact | Evidence |
|---|---|
| Only a Dockerfile, a compose file, and a systemd unit exist; no chart, no `deploy/` directory. `DEPLOYMENT.md` says "Kubernetes is not a supported deployment target". | `torviello-engine/containers/Dockerfile`, `containers/compose.yaml`, `packaging/systemd/torviello-engine.service`; `torviello-docs/docs/DEPLOYMENT.md:80-81` |
| Build image defaults to `rust:1.85-bookworm`; CI builds on `stable` and the coverage job pins `1.96.1`. | `Dockerfile:3`; `.github/workflows/ci.yml:55-57`, `:195` |
| The build copies only `services/engine`, but the workspace lists `crates/freeze-shim`, so `cargo build --locked` in the image should fail on a missing member. (Read, not built; Task 1 proves it.) | `Dockerfile:9-11`; `torviello-engine/Cargo.toml:3` |
| The image builds `--features engine` only: no `torchscript`, no libtorch, so it cannot serve ResNet-18. The release workflow publishes only the `engine` variant until a libtorch runtime is packaged. | `Dockerfile:6,13`; `DEPLOYMENT.md:74-76`; `.github/workflows/release.yml:148-150` |
| `TORCH_HOST=127.0.0.1` is baked into the image; a pod must listen on `0.0.0.0`. | `Dockerfile:32`; `compose.yaml:16` |
| Local auth requires a loopback host, auth cannot be disabled, and an OIDC JWKS URL must be `https` (plain `http` only for loopback). The HTTP client is `reqwest` with `rustls-tls`. So a pod needs `TORCH_AUTH_MODE=oidc` and a publicly trusted HTTPS JWKS. | `src/config.rs:168-174`, `:365-366`, `:466-467`; `Cargo.toml:23` |
| The user is a named system user with no fixed uid, so `runAsNonRoot` cannot be verified by kubelet. | `Dockerfile:20-21,30` |
| `/health/live` always 200; `/health/ready` is 200 once any model is loaded and does not read a shutdown flag. Plan 2 changes this (503 until every `serve_models` entry is warm or idle-evicted; 503 with `"draining": true` on SIGTERM; liveness stays 200); plan 3 adds 503 `audit_store` while the shared store is down. | `src/api/health/mod.rs:41-68`, `:84-86`; plan 2 FR-2, FR-3, Task 6; plan 3 FR-18 |
| SIGTERM and SIGINT are handled; graceful shutdown stops accepting, waits up to `shutdown_timeout_ms` (15000), then logs and exits. | `src/entry.rs:51-70`; `src/server.rs:43-66`; `config/default.toml:43` |
| `/metrics` and `/health*` are public by default; series today: `http_requests_total{method,path,status}`, `request_duration_seconds{method,path}`, `http_requests_in_flight`, `inference_shed_total`, `wire_requests_total`. No per-model series exist yet (plan 2 adds `model_queue_depth`, `model_inflight`, `model_queue_wait_ms` and eight more, eleven families in all, unprefixed). | `config/default.toml:73`; `src/observability.rs:31-34,42,55,64,93` |
| Env names all start with `TORCH_` (`TORCH_HOST`, `TORCH_PORT`, `TORCH_MODEL_ROOT`, `TORCH_DATABASE_URL`, `TORCH_INFERENCE_PERMITS`, `TORCH_MAX_LOADED_MODELS`, `TORCH_SHUTDOWN_TIMEOUT_MS`, ...). | `src/config.rs:141,164,193,203,246,250,257,272` |
| State is embedded SQLite (`database_url = "sqlite://data/engine.db"`), rate limit is `rate_limit_per_minute = 120`, per process. Plan 3 adds `postgres://` URLs behind the Cargo feature `postgres` (which depends on `persistence`; the image today builds `--features engine` only, which has neither). Only `accelerator_fallback` has an env override among the accelerator keys (`config.rs:293`); `[accelerators]` keys are file keys; `TORCH_CONFIG` names the file and a missing file is an error (`config.rs:141-148`). | `config/default.toml:5,46,59`; `DEPLOYMENT.md:78-80`; `Cargo.toml` `[features]`; plan 3 "Stack and versions" |
| `DEPLOYMENT.md:86` links `../monitoring/README.md`, which does not exist. | `ls torviello-docs/docs/monitoring` (absent) |
| Existing SLO: availability 99.5% monthly (3.6 h budget), latency p95 under 250 ms, burn rate above 2x pauses features. A 95%-under-250-ms objective has a 5% budget, so a 14.4x page needs 72% of requests slow: it pages only in a near-total outage (finding 32). This plan restates the latency objective as 99% of requests under 250 ms (stricter; it implies the p95 line). | `torviello-docs/docs/SLO.md:7-12` |
| CI conventions: jobs in `ci.yml`, actions pinned by SHA with a version comment, `permissions: contents: read`, per-ref concurrency, a coverage job pinned to `1.96.1`. Accelerator runs live in their own workflow. | `.github/workflows/ci.yml:1-16,184-232`; `accelerator-bench.yml:1-20` |
| Repository rules: deploy manifests and dashboards live inside the owning unit; no committed shell scripts (GOV-13); no root files. | root `AGENTS.md` |

### Gaps this plan closes

1. No way to run the engine on Kubernetes, and the docs say it is unsupported.
2. The published image cannot serve a TorchScript model, builds on a stale compiler, may not build at all (missing workspace member), and cannot be proven non-root.
3. No scale-to-zero, no per-model autoscaling, no safe release, no operator artefacts.

## Dependencies on plans 2, 3 and 5

This plan does **not** work, and the preflight gate stops, unless plans 2 and 3 are `✅ DONE` and merged (execution order, X1: plan 1, 2, 3, then this plan, then 5; this plan is written against the tree plans 1 to 3 leave). The chart is written against the exact names below, read from the plans' text on 2026-12-10 (plan 2: `2026-12-10-model-lifecycle-and-admission.md`; plan 3: `2026-12-10-fleet-state-and-tenancy.md`). A contract test (T-K8S-69) greps the merged engine source for every name and fails on drift; T-K8S-13 and the e2e fail on any mismatch that reaches a pod. Plan 5 states what it needs from this chart (table C5); those needs are proven here by rendering tests only, and plan 5's code is not merged when this plan runs, so nothing here greps for it.

Name collision avoided (X7): plan 2's `T_COLD` (ResNet-18 alone) and plan 2's `T_COLD_3` (the 3-model list), both process start to `/health/ready` 200, are frozen by plan 2 in `tests/fixtures/cold_start_budget.json`, each as `min(ceil(1.25 x p95 of 30 runs, to 50 ms), plan 2's T_COLD_CEIL)`. Plan 2's pre-registered ceilings are plan 2's `T_COLD_CEIL` = `min(3 x (median load_ms + median warmup_ms) + 1,000 ms, 10,000 ms)` for ResNet-18 alone and `min(3 x sum over models of (median load_ms + median warmup_ms) + 3 x 1,000 ms, 14,000 ms)` for the 3-model list, so plan 2's `T_COLD` is at most 10 s and plan 2's `T_COLD_3` at most 14 s. This plan's own quantity (0 pods to first 2xx through the interceptor, serving ResNet-18) is named `T_COLD_K8S` and its ceiling is written from plan 2's `T_COLD` plus 8 s (never above 30 s); plan 2's file is read, never rewritten. Plan 2's `T_COLD_3` only sizes the startup probe (T-K8S-66).

Plan 2 (units: plan 2 D1 fixes names and units; every per-model series is `{model_id}`, registry ids only, present from start so a scrape shows zeros):

| ID | Contract (exact) | Source |
|---|---|---|
| C2-1 | Gauge `model_queue_depth{model_id}`: requests waiting for a permit of that model | plan 2 Logging "Metrics", FR-8, D1 |
| C2-2 | Gauge `model_inflight{model_id}`: requests holding a permit; never above that model's `permits` (H6) | plan 2 FR-8, H6, D1 |
| C2-3 | Histogram `model_queue_wait_ms{model_id}` (`_bucket`, `_sum`, `_count`), **milliseconds** waited (same buckets as `millis_histogram`) | plan 2 D1, H7 |
| C2-4 | Config keys, TOML or env, env wins: `serve_models` / `TORCH_SERVE_MODELS` (comma separated registry ids); `model_warmup_runs` / `TORCH_MODEL_WARMUP_RUNS` (0 to 32; default 3 with a non-empty list; explicit 0 with a non-empty list is refused at config load, exit 2); `[model_limits.<id>]` (`permits`, `queue_depth`, `queue_wait_ms`, optional `prepare_slots`) / `TORCH_MODEL_LIMITS=id:permits:queue_depth:queue_wait_ms[:prepare_slots],...`; `model_idle_unload_ms` / `TORCH_MODEL_IDLE_UNLOAD_MS` (0 = off); `model_idle_sweep_ms` / `TORCH_MODEL_IDLE_SWEEP_MS` (default 1000, 10 to 60000; the unload window must be at least the sweep period); `shutdown_drain_grace_ms` / `TORCH_SHUTDOWN_DRAIN_GRACE_MS` (default 0, must be below `shutdown_timeout_ms`). Existing: `shutdown_timeout_ms` / `TORCH_SHUTDOWN_TIMEOUT_MS` (15000), `max_loaded_models` / `TORCH_MAX_LOADED_MODELS` (a list longer than it is refused, exit 2). A `[model_limits.<id>]` entry for an id not in the registry exits 1 | plan 2 FR-1, FR-4, FR-6, FR-9, FR-12, Fault matrix F4 to F9 |
| C2-5 | `/health/ready` is 200 only after every `serve_models` entry is `Ready` (loaded **and** warmed) or idle-evicted (D4: an idle-evicted listed model still counts as ready); 503 with `Retry-After` before, with the failed check named in `failed` (`model_load` or `model_warmup`); a failed listed model keeps 503 for the life of the process while `/health/live` stays 200 (D6); on SIGTERM readiness is 503 at once with `"draining": true` | plan 2 FR-2, FR-3, D4, D6, T-LIFE-65 |
| C2-6 | Drain: after SIGTERM, every accepted request (in flight and queued, including rows in an in-flight batch) completes with its real result; the process exits 0 within `shutdown_timeout_ms` **measured from the signal**; `shutdown_drain_grace_ms` is spent with readiness 503 and the listener still accepting, **inside** `shutdown_timeout_ms`, not added to it; a timed-out drain still exits 0 and logs `drain_finished outcome=timed_out` | plan 2 FR-12, FR-13, D8 |
| C2-7 | Also consumed (dashboard, alert rules, runbook): `model_admitted_total{model_id}`, `model_shed_total{model_id}`, `model_loaded{model_id}` (0 or 1), `model_loads_total{model_id,reason}` with `reason` in `api`, `startup`, `reload` | plan 2 Logging "Metrics" |
| C2-9 | Gauges `model_queue_limit{model_id}` (the configured `queue_depth`) and `model_permits_limit{model_id}` (the configured `permits`), set once at lane creation so a scrape shows them from start (for a lane that batches, `model_queue_limit` is the batcher queue capacity); they make saturation expressible as a ratio (`TorvielloQueueSaturated`, dashboard) | plan 2 "Logging and debugging" Metrics (added after review), with tests there |
| C2-8 | Plan 2's hand-off to this plan: `terminationGracePeriodSeconds` at least `shutdown_timeout_ms` + 5 s; the startup probe uses `/health/ready` with a budget of at least 2 x plan 2's `T_COLD_3` | plan 2 "Rollout and rollback", hand-offs outside the repo to plan 4 |

Plan 3:

| ID | Contract (exact) | Source |
|---|---|---|
| C3-1 | `database_url` / `TORCH_DATABASE_URL` accepts `postgres://` or `postgresql://` (selects Postgres; `sqlite://` stays default; any other scheme is exit 2); the engine must be built with the Cargo feature `postgres` (a `postgres://` URL on a build without it is exit 2); `database_op_timeout_ms` / `TORCH_DATABASE_OP_TIMEOUT_MS` (500); the URL carries a password, so the chart injects it only from a Secret | plan 3 FR-1, F1, F3, "Configuration keys" |
| C3-2 | `rate_limit_store` / `TORCH_RATE_LIMIT_STORE` (`local` default, `database`; `database` needs a Postgres URL, else exit 2). With `database`, requests accepted per fixed 60 s window across all replicas never exceed `rate_limit_per_minute` and are at least 98% of it under sustained overload; the proof starts about 1 s after a window boundary (a run straddling a boundary may take `2L`) | plan 3 FR-9, H4, F2, Risks (window boundary) |
| C3-3 | A replica on Postgres needs no writable local state except `/tmp` (plan 3's read-only-root proof is being added in its revision). This plan does not rely on that text alone: Task 0 Q7 proves it on a real pod with `readOnlyRootFilesystem`, and the chart keeps `emptyDir` mounts for `/tmp` and `/var/lib/torviello` regardless | plan 3 revision; Task 0 Q7 |
| C3-4 | Replica identity: `replica_id` / `TORCH_REPLICA_ID` (default random UUID per process start on Postgres, `local` on SQLite). Plan 3's revision refuses a second live registration of the same id (the second process fails startup with a named event and exit code), so a duplicate is detectable; the chart still derives the id from the pod name, which makes a duplicate unreachable (T-K8S-67). A restart of the same id fails that id's own non-terminal jobs at once (correct only when ids are unique). Peers fail a dead owner's jobs after `replica_lease_secs` + `replica_heartbeat_secs` (default 20 + 5; production default 26 s with the 1 s margin) | plan 3 FR-5, FR-6, Decisions "Job ownership rule", T-FLT-14 |
| C3-5 | `replica_heartbeat_secs` / `TORCH_REPLICA_HEARTBEAT_SECS` (5), `replica_lease_secs` / `TORCH_REPLICA_LEASE_SECS` (20, at least 3 x heartbeat, else exit 2) | plan 3 "Configuration keys", F5 |
| C3-6 | `tenancy_enabled` / `TORCH_TENANCY_ENABLED` (false). Tenants live in a file-only `[[tenants]]` table; the chart renders that table only into `engine.configFile` and ships no tenant by default | plan 3 "Configuration keys" |
| C3-7 | Store down: `/health/ready` is 503 (`audit_store`) within 2 s and 200 again within 10 s of recovery with no restart; audit fails closed (503), the limiter degrades to per-process windows (at most `n x L`), metering buffers | plan 3 FR-18, plan 3's T_READY_DOWN, plan 3's T_READY_UP |
| C3-8 | Metrics consumed by the dashboard, the alerts and the runbook: `shared_store_up` (gauge 1/0, exported by every pod including an unready one), `replica_live` (gauge: the number of live replica rows the exporting replica reads from the store; Task 0 Q8 confirms the semantics on the merged source before the alert is written), `shared_store_degraded_total{function}`, `rate_limit_decisions_total{scope,source,outcome}`, `rate_limit_sync_refills_total`, `db_backend_info{backend}` | plan 3 Logging "Metrics" |

Plan 5 (what it needs from this chart, `2026-12-10-cuda-gpu-path.md` "Composition rules with plans 2 and 4") and where this plan supplies it:

| ID | Plan 5 needs | Chart key (exact) | Rendering proof |
|---|---|---|---|
| C5-1 | `resources.limits."nvidia.com/gpu": <n>` | `resources.extraLimits: {"nvidia.com/gpu": <n>}`, merged into container `resources.limits` | T-K8S-09, T-K8S-65 |
| C5-2 | `nodeSelector` and `tolerations` for GPU nodes | `scheduling.nodeSelector`, `scheduling.tolerations` (plus `scheduling.affinity`) | T-K8S-09, T-K8S-65, T-K8S-63 (F18) |
| C5-3 | optional `runtimeClassName` | `scheduling.runtimeClassName` (omitted from the pod spec when empty) | T-K8S-85 |
| C5-4 | env `NVIDIA_DRIVER_CAPABILITIES=compute,utility` (`utility` injects `nvidia-smi`, which plan 5's sampler needs) | `gpu.driverCapabilities` (default `compute,utility`), rendered as that env only when `resources.extraLimits` contains `nvidia.com/gpu`; the schema rejects a GPU limit with a value lacking `utility` (F20) | T-K8S-86 |
| C5-5 | the config file mounted (the `[accelerators]` keys, e.g. `accelerators.cuda`, are file keys; only `accelerator_fallback` has an env override, verified at `config.rs:293`) | `engine.configFile` (a map rendered as TOML into a ConfigMap, mounted read-only at `/etc/torviello/config.toml`, with `TORCH_CONFIG` pointing at it) and `engine.acceleratorFallback` (renders `TORCH_ACCELERATOR_FALLBACK`). When `engine.configFile` is empty the chart sets no `TORCH_CONFIG`, so the image's own config applies (plan 5 D9 sets `TORCH_CONFIG=/opt/torviello/config/gpu.toml` in the `-cuda13` image). A non-empty `engine.configFile` **replaces** that file, so a GPU values file must repeat the keys it needs | T-K8S-87, T-K8S-13 |
| C5-6 | the GPU image tag (`<version>-cuda13`) | `image.repository` and `image.tag` (free string matching `^[A-Za-z0-9._-]+$`); no template changes | T-K8S-65 |
| C5-7 | NVIDIA device plugin and driver are cluster prerequisites named in the chart README, never installed by the chart | `deploy/PREREQUISITES.yaml` lists them under `gpu_cluster_prerequisites` (documentation only; `prereqs --check` does not require them) | T-K8S-65 asserts the chart installs no DaemonSet |

Plan 5 (revised) consumes exactly these chart keys and no others: `gpu.driverCapabilities`, `engine.configFile`, `engine.acceleratorFallback`, `scheduling.*`, `resources.extraLimits`, `image.repository`, `image.tag`. The GPU image ships a default `gpu.toml` (`TORCH_CONFIG` baked in); the chart may override it with a mounted file through `engine.configFile`. Rules for the chart: engine settings reach pods through the exact env names above (named values keys, not a free-form map, so a typo fails the schema), and `engine.configFile` carries only file-only keys. If plan 2 or 3 is not delivered, `autoscaling.maxReplicas > 1` fails `helm template` (F1) and a fleet stuck at one replica is **never** a silent fallback: it is a preflight stop. Today's behaviour (readiness ignores shutdown, `health/mod.rs:45-68`; per-process rate limit; SQLite per replica) is why C2-5, C2-6, C3-1, C3-2 are required.

### Combined readiness table and fleet consequences (X6)

Plan 2 owns the table; plan 3 added the store row and plan 5 adds the accelerator rows; this plan reproduces it and never redefines a row. For each row: what a pod does, what that does to the fleet, the alert that tells the operator, and the runbook entry (`kubernetes-runbook.md` section named in the last column; T-K8S-82 fails when a section is missing).

| # | Row (owner) | Pod behaviour | Fleet consequence | Alert | Runbook entry |
|---|---|---|---|---|---|
| R1 | Config invalid (plan 2, FR-1, F4 to F9) | exits 2 (or 1 for an unknown `[model_limits]` id) before listening | pod is never Ready (CrashLoopBackOff); a rolling update with `maxUnavailable: 0` keeps the old pods serving and stalls until `progressDeadlineSeconds` (300 s), a canary aborts; a scale-up from 0 never produces a ready pod | `TorvielloModelNotReady`; `TorvielloRolloutAborted` in canary mode | "Pod exits at start" |
| R2 | Every listed model loaded and warmed (plan 2, FR-2, D4, D6) | `/health/ready` 503 with `Retry-After`, `failed` names `model_load` or `model_warmup`; a failed model keeps 503 for the life of the process while `/health/live` stays 200 | pod stays out of the Service endpoints; the startup probe (120 s budget) restarts it; an idle-evicted listed model still counts as ready | `TorvielloModelNotReady` (kube-state-metrics, never `model_loaded`) | "Model not ready" |
| R3 | Draining (plan 2, FR-12, FR-13, H13) | on SIGTERM readiness is 503 at once with `"draining": true`, the listener keeps accepting for `shutdown_drain_grace_ms`, in-flight work completes | the pod leaves the endpoints on every deploy and scale-down; this is a normal event | none by design (a drain is routine); a drain that loses requests shows as 5xx in `TorvielloAvailabilityFastBurn`, and `drain_finished outcome=timed_out` is the log evidence | "Drain timed out" |
| R4 | Shared store reachable (plan 3, FR-18, C3-7) | `/health/ready` 503 naming `audit_store` within 2 s of the outage, 200 within 10 s of recovery with no restart; audit fails closed | **every replica leaves rotation at the same moment** (they share the store): the Service has no ready endpoint, the interceptor holds requests up to its readiness timeout and then answers 503 (H18); a scale-from-zero starts pods that cannot become ready, and a pod that began its start during the outage is restarted when the 120 s startup budget ends; the autoscaler keeps scraping because metrics are served from unready pods (metrics Service with `publishNotReadyAddresses`) | `TorvielloSharedStoreDown` (page) | "Shared store down" |
| R5 | Requested accelerator available, `accelerator_fallback = fail` (plan 5) | readiness never reaches 200; `failed` names the accelerator check of plan 5's row | the pod is Running and NotReady forever; a GPU rollout aborts at `progressDeadlineSeconds`; traffic stays on old pods | `TorvielloModelNotReady`; `TorvielloRolloutAborted` | "Accelerator unavailable" |
| R6 | Requested accelerator unavailable, `accelerator_fallback = cpu` (plan 5) | ready, and the readiness body reports the fallback | the pod serves on CPU: capacity and latency are worse, the autoscaler compensates with more replicas and cost rises; it is deliberate operator policy, so no readiness alert | the user-visible effect is caught by `TorvielloLatencyFastBurn` | "Serving on CPU fallback" |

Proofs: R1 by F25 on kind (T-K8S-73); R2 by F7 and H10 (T-K8S-49); R3 by H9 (T-K8S-48); R4 by H18 (T-K8S-74) and the alert test T-K8S-70; R5 and R6 are proven by plan 5 on a GPU host, and here only their chart values render (`engine.acceleratorFallback: fail` and `cpu`, T-K8S-87) and their runbook entries exist (T-K8S-82) (`TICKET-P4-4`).

## Alternatives considered

| Option | Verdict |
|---|---|
| **KEDA 2.21.1 + HTTP add-on 0.16.0** | **Chosen.** Scale-to-zero with an interceptor that holds the request during 0 to 1 (so no engine buffer), plus arbitrary Prometheus triggers for per-model scaling, on plain Deployment/Rollout objects. Cost: the add-on is beta. Mitigations: pinned exactly, its CRD kinds checked by kubeconform, and the e2e re-run on every bump (workflow trigger on `PREREQUISITES.yaml`). |
| Knative Serving 1.24.2 | Rejected. Its autoscaler (KPA) scales to zero only on request concurrency or rate from its queue-proxy; scaling on custom per-model series needs the HPA class, which cannot scale to zero. It also needs a networking layer and replaces Deployment with Service/Revision, which complicates canary and the chart. |
| KEDA Prometheus trigger alone (min 0) | Rejected: with 0 pods there is nothing to receive the first request; something must buffer. |
| An engine-side request buffer | Rejected by requirement: the engine must not grow one. |
| HPA on CPU | Rejected: CPU does not track per-model queueing, and HPA cannot reach 0. |
| Models baked into the image | Rejected: model version and engine version become one artefact (big images for large models, a rebuild per model change); cold pull grows with model size. |
| Init-container model fetch | Rejected: puts a network download on the 0 to 1 path, so `T_COLD_K8S` depends on a remote host. |
| **Shared read-only versioned cache PVC filled by a seed Job** | **Chosen.** Cold start does no download; a model version is an immutable directory `/models/<id>/<version>` selected by pod-template config, so a model rollout is an ordinary canary and a rollback keeps the old directory. |
| Weighted canary through a Gateway/service-mesh router | Rejected here: a router in front of the interceptor breaks scale-to-zero routing; replica-weighted canary with a measured blast-radius bound (H7) is enough and needs no extra data plane. |
| Plain `Deployment` for canary | Rejected: no analysis-driven abort. Rolling mode stays on `Deployment`. |

## Risks

| Risk | Mitigation | Pinned by |
|---|---|---|
| HTTP add-on is beta and may change (by-design limit, `TICKET-P4-2`) | exact pin; CRD kinds validated; e2e on every bump | T-K8S-02, T-K8S-40 |
| ScaledObject on a Rollout with an `external-push` plus Prometheus triggers misbehaves | Spike Q1 proves it first; stop if impossible | Task 0 Q1, T-K8S-41 |
| A pod receives traffic before its model is warm | readiness inherits plan 2 (C2-5); F11 shows the test can fail | T-K8S-49 |
| A failed listed model leaves a pod live but never ready (plan 2 D6) | startup probe on `/health/ready` with a budget of at least 2 x plan 2's `T_COLD_3` so kubelet restarts it and the Rollout aborts at `progressDeadlineSeconds` | T-K8S-66, T-K8S-49 |
| Shared store down takes every pod out of rotation (plan 3 C3-7) and a request that arrives then hangs | readiness 503 within `T_STORE_OUT`, recovery within `T_STORE_BACK`; the interceptor's readiness timeout bounds the wait and the answer is 503 within `T_FAILFAST`; alert `TorvielloSharedStoreDown`; runbook section | H18: T-K8S-74, T-K8S-70, T-K8S-26 (series exist) |
| Metrics are not scraped from unready pods, so the outage alert would be silent exactly when it matters | the ServiceMonitor targets a headless metrics Service with `publishNotReadyAddresses: true`; the alert test runs with every pod unready | T-K8S-80, T-K8S-70, F30 |
| A per-hypothesis threshold derived from the run it judges passes by construction | every measured threshold carries an absolute ceiling written in this plan; the first run is judged against the ceiling; `budget.py` refuses to raise it | T-K8S-27, T-K8S-28, T-K8S-83, T-K8S-76 |
| A latency ratio is noise | A/A gate (same arm against itself within [0.97, 1.03]), 7 paired runs, at least 1,000 samples behind every p99; a failed gate voids the measurement | T-K8S-78, F27 |
| Completion on kind is reported as done | status is computed from the proof log; kind alone is KIND-PROVEN (exit 7) | T-K8S-81, F31 |
| A rate-limit proof straddles a window boundary and passes at 2L | the run is void when the database clock shows it crossed a boundary; it is repeated, never accepted | T-K8S-90 |
| Two live pods share a replica id | `TORCH_REPLICA_ID` is always the pod name (downward API); schema forbids overriding it | T-K8S-67, H16 |
| In-flight requests lost on SIGTERM | `preStop` sleep, derived grace period, engine drain (C2-6) | T-K8S-07, T-K8S-47, T-K8S-48 |
| Image does not build or runs as an unverifiable user | fix toolchain, copy `crates/`, numeric uid | T-K8S-15..17 |
| Chart scales past 1 replica without shared state | schema/template gate on `fleet.sharedState` (Postgres URL secret, `rateLimitStore: database`) | T-K8S-10, T-K8S-62 |
| Secrets leak through ConfigMap, values, or logs | secrets only by `existingSecret` reference; sentinel scan | T-K8S-06, T-K8S-51 |
| An alert that cannot fire gives false comfort | each of the twelve alerts has an induced-fire test and a resolve check; series existence checked against a real scrape | T-K8S-26, T-K8S-53..61, T-K8S-70..72 |
| A latency page that needs 72% of requests slow never pages | latency objective restated to 99% under 250 ms; the page threshold is 14.4% slow, with a worked incident that must page | T-K8S-22, T-K8S-79 |
| A canary bound has zero margin (10% weight x 60 s of a 600 s window is exactly 1%) | abort bound and affected-fraction bound derived from each other with 1.5x and 1.2x margins | T-K8S-75, F28 |
| The load generator misreports | k6 is independent of the driver; counts cross-checked three ways; F13 miscounts on purpose | T-K8S-30, T-K8S-41 |
| kind cannot show everything | stated below; the real-cluster re-run of H1, H2, H6, H7 is required for DONE | T-K8S-88, T-K8S-89, T-K8S-81, Task 12 |
| 10-pod canary test overloads a CI runner | requests 200m / limits 1 CPU; 1 intra-op thread; runner is 4 vCPU | T-K8S-45, T-K8S-46 |

### Risks pinned by tests

Every risk above maps to at least one test id (and to the hypothesis or fault ids in the `Pinned by` column):

| Risk (short) | Test id(s) |
|---|---|
| HTTP add-on is beta | T-K8S-02, T-K8S-40 |
| ScaledObject on a Rollout with mixed triggers | T-K8S-41 (after Task 0 Q1) |
| Traffic before a model is warm | T-K8S-49 |
| A failed listed model leaves a pod live but never ready | T-K8S-66, T-K8S-49 |
| Shared store down, requests hang | T-K8S-74, T-K8S-70, T-K8S-26 |
| Metrics not scraped from unready pods | T-K8S-80, T-K8S-70 |
| A threshold derived from the run it judges | T-K8S-27, T-K8S-28, T-K8S-83, T-K8S-76 |
| A latency ratio is noise | T-K8S-78 |
| Completion on kind reported as done | T-K8S-81 |
| Rate-limit proof straddles a window boundary | T-K8S-90, T-K8S-62 |
| Two live pods share a replica id | T-K8S-67 |
| In-flight requests lost on SIGTERM | T-K8S-07, T-K8S-47, T-K8S-48 |
| Image does not build or runs as an unverifiable user | T-K8S-15, T-K8S-16, T-K8S-17 |
| Chart scales past 1 replica without shared state | T-K8S-10, T-K8S-62 |
| Secrets leak | T-K8S-06, T-K8S-51 |
| An alert that cannot fire | T-K8S-26, T-K8S-53 to T-K8S-61, T-K8S-70, T-K8S-71, T-K8S-72 |
| A latency page that never pages | T-K8S-22, T-K8S-79 |
| A canary bound has zero margin | T-K8S-75 |
| The load generator misreports | T-K8S-29, T-K8S-30, T-K8S-41 |
| kind cannot show everything | T-K8S-88, T-K8S-89, T-K8S-81 |
| 10-pod canary test overloads a runner | T-K8S-45, T-K8S-46 |

### What kind cannot prove (stated, not hidden)

kind is a real Kubernetes API, real kubelet, real KEDA/HPA/Argo controllers, and real containers on one node. Precisely, per hypothesis, what it cannot prove and why the real-cluster proof is required for ✅ DONE:

| Hypothesis | What kind cannot show | What only the real cluster shows |
|---|---|---|
| H1 cold start | image pull from a remote registry onto a node that has not got the image (the image is `kind load`ed); a `ReadOnlyMany` volume attach on a fresh node | `T_COLD_K8S` against real scheduling, kubelet and attach latency, plus `T_COLD_CLOUD` (pull-inclusive) |
| H2 ramp loses nothing | a cloud load balancer or Ingress path (idle timeouts, connection reuse, health-check lag); scale across more than one node | zero loss through the real data path, with the interceptor behind the owner's Ingress or Gateway class |
| H6 rolling update drops nothing | multi-node surge scheduling, PDB and eviction across nodes, zone spreading, load-balancer deregistration delay (a real source of dropped requests during a rollout) | zero non-2xx while pods move between nodes behind the real balancer |
| H7 bad canary self-aborts | replica-weighted traffic split through a real balancer (connection reuse can skew the 10% weight), the cloud Prometheus scrape path | the abort time and affected fraction with the real split |

It also cannot prove: node creation by a cluster autoscaler (`TICKET-P4-3`) and a GPU node pool (plan 5). The real-cluster proof (preflight P8, a hard item) re-runs H1, H2, H6, H7 with the same thresholds and adds one measurement, `T_COLD_CLOUD` (pull-inclusive, image evicted from the node before each of 10 trials), with a ceiling of 60 s written now; the first run is judged against that ceiling and the value frozen afterwards is `min(60 s, ceil(1.5 x slowest))`. Without that run the state is KIND-PROVEN, which is not done.

## Requirements

- **FR-1** The repository MUST contain a Helm chart at `torviello-engine/deploy/helm/torviello-engine` that renders a Deployment (rolling mode) or an Argo Rollout (canary mode), a Service, a headless metrics Service with `publishNotReadyAddresses: true`, a ConfigMap, optional Secret references, a PodDisruptionBudget, a model-cache PVC and seed Job, a ServiceMonitor (targeting the metrics Service), a PrometheusRule, a dashboard ConfigMap, a KEDA ScaledObject, and an InterceptorRoute.
- **FR-2** Pods MUST listen on `0.0.0.0`, use `TORCH_AUTH_MODE=oidc`, and expose liveness on `/health/live`, readiness on `/health/ready`, and a startup probe on `/health/ready` whose budget (period x failure threshold) is at least 2 x plan 2's `T_COLD_3` and at least 120 s (plan 2 C2-8).
- **FR-3** Pods MUST run as numeric non-root uid 10001, with a read-only root filesystem, no privilege escalation, all capabilities dropped, and the `RuntimeDefault` seccomp profile.
- **FR-4** Secrets MUST be referenced by name (`existingSecret`) and never appear in a ConfigMap, in values, or in logs.
- **FR-5** The model cache MUST be mounted read-only in serving pods and written only by the seed Job, which MUST verify sha256 before marking a version read-only.
- **FR-6** With zero requests for `autoscaling.idleSeconds` the fleet MUST reach 0 pods; the next request MUST be answered with its real result.
- **FR-7** Scaling above 1 MUST be driven per served model (`engine.serveModels`) by `model_queue_depth`, `model_inflight`, and `model_queue_wait_ms` (milliseconds), never by CPU.
- **FR-8** The chart MUST refuse `autoscaling.maxReplicas > 1` unless `fleet.sharedState.enabled` is true, `fleet.sharedState.databaseUrlSecret` (name and key of a Secret holding a `postgres://` URL, injected as `TORCH_DATABASE_URL`) is set, and `fleet.sharedState.rateLimitStore` is `database` (`TORCH_RATE_LIMIT_STORE`), so the rate limit is fleet-wide (plan 3 C3-1, C3-2). The error names `fleet.sharedState`. Every pod MUST get `TORCH_REPLICA_ID` from `metadata.name` (downward API), never from values (C3-4).
- **FR-9** A rolling update MUST drop no request; a canary release MUST abort on error rate and on latency without operator action.
- **FR-10** `terminationGracePeriodSeconds` MUST equal `preStop seconds + ceil(shutdown_timeout_ms / 1000) + 10`, where `shutdown_timeout_ms` is `engine.shutdownTimeoutMs` (`TORCH_SHUTDOWN_TIMEOUT_MS`); `engine.shutdownDrainGraceMs` (`TORCH_SHUTDOWN_DRAIN_GRACE_MS`, default 2000) MUST be below it and is **not** added, because plan 2 D8 counts the grace inside `shutdown_timeout_ms` from the signal. A `preStop` sleep MUST precede SIGTERM so endpoint removal propagates. The result is at least `shutdown_timeout_ms` + 5 s (plan 2 C2-8).
- **FR-11** A PodDisruptionBudget (`maxUnavailable: 1`) MUST exist.
- **FR-12** The chart MUST expose `scheduling.nodeSelector`, `scheduling.tolerations`, `scheduling.affinity`, `scheduling.runtimeClassName`, `resources.extraLimits`, `gpu.driverCapabilities`, `engine.configFile`, `engine.acceleratorFallback`, `image.repository`, and `image.tag`, and apply them to the pod spec as table C5 states (plan 5's needs).
- **FR-13** The repository MUST publish a Grafana dashboard JSON, Prometheus alert rules (twelve), SLO definitions (`slo.yaml`), and a runbook with one section per alert and one per row of the combined readiness table.
- **FR-14** The Dockerfile MUST build on the CI-pinned toolchain, copy every workspace member, pin uid 10001, build with the Cargo feature `postgres` in every variant (`engine,postgres` and `torchscript,postgres`; plan 3 C3-1), and provide a `torchscript` variant that ships libtorch.
- **NFR-1** Every source file MUST be at most 500 lines (CQ-02), with a mirrored test file.
- **NFR-2** No new shell script; automation is Python (GOV-13).
- **NFR-3** Thresholds that need a measurement MUST be frozen once from the first real run and never edited, and MUST carry an absolute ceiling written in this plan; the first run is judged against that ceiling, not against a value derived from itself (X8).
- **NFR-4** Production logs MUST be info only and MUST NOT contain content, file names, secrets, or raw errors.
- **FR-15** Engine settings MUST use exactly the keys and env names of table C2-4 and C3-1..C3-6 (named values keys under `engine.*` and `fleet.*`), and a test MUST fail when a merged engine source lacks any name (T-K8S-69).
- **NFR-5** Chart output MUST validate with `helm lint --strict` and `kubeconform -strict` for Kubernetes 1.36 and 1.37.
- **FR-16** The combined readiness table (plan 2 rows, plan 3 store row, plan 5 accelerator rows) MUST be reproduced in the runbook with, per row, the fleet consequence, the alert, and the runbook entry; a shared-store outage MUST take every replica out of rotation and a request arriving then MUST be answered 503 within `T_FAILFAST`, never held longer and never reset (H18).
- **FR-17** The state of this plan MUST be computed from the proof log: DONE needs the kind proof of H1..H20 and the real-cluster proof of H1, H2, H6, H7 with `T_COLD_CLOUD`; anything less is KIND-PROVEN and is not done (T-K8S-81).
- **FR-18** Every ratio criterion tighter than 1.25x MUST have an A/A noise gate first (ratio within [0.97, 1.03], else the measurement is void and repeated), at least 7 paired runs, and at least 1,000 samples behind every p99 (X9). H5 (1.5x) uses the same gate by choice.
- **NFR-6** The kind-phase e2e MUST run as independent scenario groups, each on its own cluster with `timeout-minutes: 120`, because the 7-run paired measurements do not fit one job.

## Acceptance: hypotheses and proofs

Every criterion is falsifiable. Principle: do not trust the instrument. H17 and the F rows show each check can fail, and the load proofs use k6, which shares no code with the Python driver or the engine.

Named thresholds:

| Name | Value | Meaning |
|---|---|---|
| `T_COLD_K8S` | **ceiling written now:** `min(plan 2's T_COLD + 8 s, 30 s)`, where plan 2's `T_COLD` is plan 2's frozen value for ResNet-18 alone, the model the proofs serve (read from `tests/fixtures/cold_start_budget.json`, never rewritten; plan 2's `T_COLD_CEIL` caps it at `min(3 x (median load_ms + median warmup_ms) + 1,000 ms, 10,000 ms)` for ResNet-18 on the benchmark host, so `T_COLD_K8S` is at most 18 s there). The first 50 trials are judged against this ceiling. Value frozen after the first run for later runs and CI: `min(ceiling, ceil(1.5 x slowest of the 50))`; it can only be lower than the ceiling | 0 pods to first 2xx through the interceptor, warm cache, image on node (renamed in X7 so plan 2's name stays unique). The 8 s is itemised: pod scheduling and container start 2 s, readiness probe period 2 s, endpoint propagation 1 s, KEDA activation and interceptor forward 2 s, plan 3 migration check and registration 1 s |
| `T_COLD_TRIALS` | 50, all must pass | |
| `T_IDLE_K8S` | 120 s (e2e `autoscaling.idleSeconds`; production default 300) | cooldown |
| `W_HPA` | 300 s | HPA scale-down stabilisation window (`scaleDown.stabilizationSeconds`, production default, used in e2e too) |
| `T_ZERO_1` | `T_IDLE_K8S` + 60 s = 180 s | last request to 0 pods when the trial starts from **exactly 1 replica** (KEDA's cooldown alone governs 1 to 0; the HPA window does not apply) |
| `T_ZERO_N` | `W_HPA` + `T_IDLE_K8S` + 60 s = 480 s | last request to 0 pods when the trial starts from **3 replicas**: the HPA window to get to 1, then the cooldown, taken as a sequential worst case (Task 0 Q10 records whether they overlap; the bound is not lowered afterwards). Production values (idle 300): 360 s and 660 s |
| `T_FLAP_WINDOW` | 10 min, at most 1 scale event per window, over 20 min of steady load at 12 rps after a 5 min settle | |
| `T_QDEPTH` | 4 queued requests per replica | trigger target on `avg_over_time(sum(model_queue_depth{model_id="<id>"})[T_QSUSTAIN:T_SCRAPE])`; must not exceed `engine.modelLimits.<id>.queueDepth` (T-K8S-11) |
| `T_QWAIT_MS` | 250 ms (was 0.25 s on a seconds series; plan 2 D1 fixes milliseconds) | trigger target on p95 of `model_queue_wait_ms` over a `T_QSUSTAIN` rate window; must be below `engine.modelLimits.<id>.queueWaitMs` (default 500), otherwise a request is shed before it can wait that long |
| `T_QSUSTAIN` | 30 s | the trigger queries average over this window, so a threshold must hold this long (worst case) before a trigger activates |
| `T_SCRAPE` | 5 s | Prometheus scrape interval of the engine (ServiceMonitor) |
| `T_KEDA_POLL` | 5 s | KEDA `pollingInterval` |
| `T_HPA_SYNC` | 15 s | HPA controller sync period (a Kubernetes default that managed clusters do not let the operator change) |
| `T_POD_START` | measured in Task 0 Q11 (median of 5 scale-out pod starts, schedule to first 200, under the e2e values); **precondition `T_POD_START` <= 20 s**, otherwise H5 is infeasible by this plan's own arithmetic and the run stops (NOT done) | pod start for a replica added while the fleet is already up |
| `T_SCALE_OUT` | **derived:** `min(90 s, 1.2 x (T_SCRAPE + T_KEDA_POLL + T_HPA_SYNC + T_QSUSTAIN + T_POD_START))` = `min(90, 1.2 x (55 + T_POD_START))`; reaches the 90 s ceiling exactly at `T_POD_START` = 20 s (was a flat 120 s with no derivation) | first threshold crossing to a new replica Ready **and** having served a 200 |
| `T_P99_RATIO` | 1.5 (was 2.0; the finding that H5 must be judged by a tighter, gated ratio) | pooled p99 during scale-out over pooled steady-state p99, 7 paired runs, A/A gate first |
| `T_AA_BAND` | ratio in [0.97, 1.03] | A/A gate (X9): the same arm against itself; outside the band the measurement is void and repeated, never waived; 3 consecutive voids stop the run (NOT done) |
| `T_PAIRED_RUNS` | 7 | runs behind every ratio |
| `T_MIN_SAMPLES` | 1,000 | samples behind every p99 (pooled over the 7 runs when one run is shorter); otherwise p95 is reported as such |
| `T_RAMP_N` | 10,000 requests minimum | 0 to 1 to N to 0 cycle |
| `T_ROLL_N` | 10,000 requests minimum | during one rollout |
| `T_ABORT_PARTS` | 5 s scrape + 5 s to the first analysis evaluation + 5 s for the second failing measurement (`failureLimit: 1`, `interval: 5s`) + 5 s controller reaction (abort, scale-down, endpoint removal) = 20 s | derivation of `T_ROLLBACK` |
| `T_ROLLBACK` | **derived:** 1.5 x `T_ABORT_PARTS` = 30 s (was 60 s, which left zero margin to `T_BAD_FRAC`) | first canary 5xx to Rollout `Degraded` **and** the canary pod out of the Service endpoints (blast radius ends) |
| `T_ROLLBACK_GONE` | 60 s (the old `T_ROLLBACK`; clean-up, not blast radius) | first canary 5xx to canary pods gone |
| `T_BAD_FRAC` | **derived:** 1.2 x `canary_weight` x `T_ROLLBACK` / `window` = 1.2 x 0.10 x 30 s / 600 s = **0.6%** (was 1.0%) | bad canary blast radius over the 600 s window at 25 rps (15,000 requests). Margin shown in H7: bound 0.5% at the abort limit, 0.33% expected at 20 s |
| `T_DRAIN` | 30 s | derived grace period (5 + 15 + 10); the drain grace of plan 2 is inside the 15 |
| `T_DRAIN_ENGINE` | `preStop` 5 s + `ceil(shutdown_timeout_ms / 1000)` = 20 s | pod gone after delete in the H9 run: the engine's own bound (plan 2 FR-13, D8) plus the preStop; tighter than `T_DRAIN` |
| `T_XCHK_ENGINE` | 0.5% | engine-side 2xx sum vs client count (scrape gap of pods that died) |
| `T_ALERT_FIRE` | rule `for` + 2 evaluation intervals + 60 s | induced condition to `ALERTS{alertstate="firing"}` |
| `T_ALERT_RESOLVE` | `max(300 s, gating range of the rule + 2 evaluation intervals + 60 s)`; evaluation interval 30 s, so 300 s for every rule except `TorvielloEvictionThrash` (10 min range: 600 + 2 x 30 + 60 = 720 s): 720 s | condition removed to resolved (a rule cannot resolve before its range window empties) |
| plan 3's `T_RATE_TOL` (cited, not redefined here) | applied to H16 with `L` = 60: accepted in `[ceil(0.98 L), L]` = `[59, 60]` (upper bound hard), 3 of 3 runs (plan 3's `T_RATE_RUNS`) | shared limiter, H16. The lower bound is the ceiling because accepted is an integer count and 0.98 x 60 = 58.8; plan 3 applies the same rule at `L` = 1,200 |
| `T_STORE_OUT` | 5 s | store outage to every pod NotReady: engine 2 s (plan 3's `T_READY_DOWN`) + readiness `periodSeconds` 2 s + 1 s slack (`failureThreshold` 1) |
| `T_STORE_BACK` | 13 s | store recovery to every pod Ready without restart: engine 10 s (plan 3's `T_READY_UP`) + 2 s probe period + 1 s slack |
| `T_FAILFAST` | interceptor `timeouts.readiness` + 2 s = 32 s | outage-time request to its 503: the longest a request may be held |
| `T_COLD_CLOUD` | **ceiling written now: 60 s**; first run (10 trials, image evicted from the node before each) judged against it; frozen afterwards as `min(60 s, ceil(1.5 x slowest))` | 0 pods to first 2xx including the image pull, real cluster |

| ID | Hypothesis | Experiment | Deciding observable | Falsified if |
|---|---|---|---|---|
| H1 | A request to a fleet at 0 pods returns the real result within `T_COLD_K8S` | `T_COLD_TRIALS` (50) trials; each begins only after `kubectl get pods -l app=torviello-engine` is empty and the scale target reports 0; k6 posts one fixed ResNet-18 image to `/classify`. The first 50 trials are judged against the ceiling `min(plan 2's T_COLD + 8 s, 30 s)` written in the thresholds table; later runs against the frozen value (never higher) | k6 status and wall time; body top-1 label equals the label from a direct offline run of the same model (shares no code with the engine path) | any trial is not 200, returns a different label, or exceeds `T_COLD_K8S` (the ceiling on the first run, the frozen value afterwards) |
| H2 | A 0 to 1 to N to 0 cycle under a ramp loses nothing | one k6 run: 0 to 25 rps over 3 min, hold 4 min, down to 0, then idle to 0 pods; total at least `T_RAMP_N` requests, all counted | k6 `http_reqs` equals interceptor proxied count (exact) and engine 2xx sum is within `T_XCHK_ENGINE`; k6 non-2xx and connection errors are 0 | any non-2xx, any reset, any count mismatch above the stated tolerance, or total below 10,000 |
| H3 | The fleet reaches 0 pods within its derived bound of the last request, from a stated starting replica count | 10 trials in two classes, each asserting its starting count from the scale subresource before the load ends: **5 trials from exactly 1 replica** (30 s of load at 8 rps, below `T_QDEPTH`, so no scale-out happens; bound `T_ZERO_1` = 180 s) and **5 trials from 3 replicas** (replicas reached by a step load, then 30 s of load; bound `T_ZERO_N` = `W_HPA` + `T_IDLE_K8S` + 60 s = 480 s, because HPA scale-down stabilisation of 300 s applies before the cooldown). Poll pods every 2 s | seconds from the last k6 response to the first poll with 0 pods (including terminating), per class | any 1-replica trial exceeds `T_ZERO_1`, any 3-replica trial exceeds `T_ZERO_N`, or a trial did not start from its stated replica count (the trial is void and repeated, never counted) |
| H4 | Steady load does not flap | 12 rps for 20 min after a 5 min settle; watch the scale subresource | count of `spec.replicas` changes per sliding `T_FLAP_WINDOW` (10 min) | any window has more than 1 change |
| H5 | Queue depth above target scales out in time without latency blow-up | **`T_PAIRED_RUNS` (7) paired runs**, each: 1 replica at 8 rps for 5 min (baseline), then a step to the rate Q11 found that holds `model_queue_depth` above `T_QDEPTH` x replicas (at least 15 rps) for `T_QSUSTAIN` and until the new pod serves. First the **A/A gate** (X9): the two halves of the pooled baselines (each at least `T_MIN_SAMPLES`, 8 rps x 150 s x 7 runs) must give a p99 ratio inside `T_AA_BAND`; otherwise `noise_gate verdict=void`, the 7 runs are repeated, never waived | seconds from first crossing (Prometheus `query_range`, 5 s step) to a pod Ready whose `http_requests_total{path="/classify",status="200"}` is above 0, per run; pooled k6 p99 during the 7 scale-out windows over pooled p99 of the 7 baselines (pooled window samples at least `T_MIN_SAMPLES`, asserted before the verdict) | any run above `T_SCALE_OUT` (derived from its parts, ceiling 90 s), or pooled ratio above `T_P99_RATIO` (1.5), or any non-2xx, or a void gate repeated 3 times |
| H6 | A rolling update drops nothing | 3 replicas (autoscaling paused with `autoscaling.keda.sh/paused-replicas`), image tag change, k6 at 25 rps for the whole rollout, at least `T_ROLL_N` requests, in both rolling and canary modes | k6 non-2xx count and error tags (`error_code` 1xxx connection class) | any non-2xx or any connection reset |
| H7 | A bad canary aborts itself within `T_ROLLBACK` (30 s) and harms at most `T_BAD_FRAC` (0.6%) | 10 replicas paused, canary step `setWeight: 10` (1 canary pod of 10, so 10% of requests), AnalysisRun `interval: 5s`, `failureLimit: 1`, Prometheus scrape 5 s; the canary's model version is a real TorchScript module whose forward raises for the test input (loads and warms fine); 600 s k6 window at 25 rps = 15,000 requests. **Arithmetic (each bound derived from the other):** abort parts 5 + 5 + 5 + 5 = 20 s, so `T_ROLLBACK` = 1.5 x 20 = 30 s; worst case at the limit, bad requests = 0.10 x 25 rps x 30 s = 75 of 15,000 = 0.50%; `T_BAD_FRAC` = 1.2 x 0.50% = 0.6%; expected at 20 s: 50 of 15,000 = 0.33%. A bound loosened to 60 s would give exactly 1.0% and no margin, which is why it is not used | time from first canary 5xx (engine `http_requests_total{status="500"}`) to `Rollout.status.phase=Degraded` and the canary pod out of the Service EndpointSlice; time to canary pods gone (`T_ROLLBACK_GONE`, 60 s); fraction of 5xx over all requests | abort slower than 30 s, canary pods not gone within 60 s, 5xx fraction above 0.6%, or the bad version ever serves at weight above 10% |
| H8 | Losing a pod loses nothing it should not | 3 replicas under 20 rps: (a) `kubectl delete pod` (SIGTERM path); (b) force delete with grace 0 (SIGKILL); (c) eviction API twice against the PDB | (a) k6 non-2xx; (b) k6 non-2xx vs bound `inflight_at_kill + 20 rps x 2 s`, and zero failures after 5 s; (c) first eviction 201, second 429 | (a) any failure; (b) failures above the bound or any after 5 s; (c) second eviction accepted |
| H9 | SIGTERM drains in-flight work within `T_DRAIN` | 8 concurrent max-batch classify requests are in flight on one pod when it is deleted | all 8 return 200; the pod terminates in at most `T_DRAIN_ENGINE` (and so within `T_DRAIN`); no `graceful shutdown timed out` event and no `drain_finished` with `outcome=timed_out`; `drain_finished.abandoned_requests` is 0 | any of the 8 fails, or termination exceeds `T_DRAIN_ENGINE`, or any timed-out or abandoned count |
| H10 | Traffic never reaches an unready pod | (a) readiness path in a Rollout is polled every 100 ms during a deploy with a slow-warm model (bloat fixture); (b) a model asset is corrupted in the cache | (a) no pod appears in EndpointSlice `ready=true` before its `/health/ready` returned 200; (b) the pod stays NotReady, its `http_requests_total{path="/classify"}` is absent for 120 s under load, and the Rollout aborts by `progressDeadlineSeconds` (300 s) | (a) any endpoint ready earlier; (b) any request counted on that pod |
| H11 | The chart is valid | `helm lint --strict`; `helm template` for default, canary, dev, GPU-key values; `kubeconform -strict` on 1.36 and 1.37 with CRD schemas | exit codes and kubeconform summary (0 invalid, 0 errors, 0 skipped kinds) | any warning, invalid, or skipped resource |
| H12 | The running pod is hardened and leaks no secret | `kubectl exec` reads `/proc/1/status` (`Uid`), attempts a write to `/` and to `/models`; a sentinel secret value is set in the Secret and a request sends a sentinel file name | `Uid` is 10001 (not 0); both writes fail; sentinel absent from all pod logs, all ConfigMaps, and `kubectl get -o yaml` of the Deployment | uid 0, any write succeeds, or any sentinel occurrence |
| H13 | The model cache is verified and immutable | seed with a right and a wrong checksum; mount in a serving pod | wrong checksum: Job fails with `model_seed_failed{reason="checksum"}` and no directory exists; right: directory read-only; serving pod cannot write; re-seed is a no-op | a bad seed leaves a directory, a pod can write, or a re-seed changes bytes |
| H14 | Every alert fires in a real induced condition and resolves | twelve induced conditions (table below), each after a 10 minute quiet control | `ALERTS{alertname=...,alertstate="firing"}` within `T_ALERT_FIRE`, gone within `T_ALERT_RESOLVE`; Alertmanager API shows the same | any alert not firing, not resolving, or firing in its quiet control window |
| H15 | SLO burn-rate thresholds are arithmetically correct | recompute thresholds (availability 0.072 / 0.030 / 0.005 and latency 0.144 / 0.06 / 0.01) from `slo.yaml` by a hand-written table, by `slo.py`, and by `promtool test rules` | the three agree to 1e-9 | any disagreement |
| H16 | Replicas share state (plan 3) | 3 pods on one in-cluster Postgres 16 (`fleet.sharedState`, `rateLimitStore: database`), one token, `rate_limit_per_minute` L = 60, 180 requests in 30 s. Each run starts its first request 1 s after a 60 s window boundary read from the **database clock** (`psql` `now()` at the start, offset to the host clock measured immediately before, so the k6 start time is `boundary - offset + 1 s`), and the database clock is read again at the end: a run that crossed the next boundary is void and repeated, never accepted at 2L. 3 valid runs in 3 fresh windows; pod names equal the `engine_replica` ids | k6 accepted 2xx count per run; `granted` from `rate_window` and the `engine_replica` rows read with `psql` through `kubectl exec` (shares no code with the engine) | any run with accepted outside plan 3's `T_RATE_TOL` = [ceil(0.98 L), L] = [59, 60], `granted` above 60 or below accepted, or a replica id that is not a pod name |
| H17 | The measurement is trustworthy | cross-check k6 vs interceptor vs engine counters in H2 and H6; F13 sends one request around the interceptor; F14/F16 break rules and dashboard; F27 injects noise into an A/A baseline | exact client-interceptor match; F13 detected as a difference of exactly 1; F27 turns the gate void | the check passes when the counts were deliberately made to differ, or the gate passes with injected noise |
| H18 | A shared-store outage fails fast and never hangs (X6, plan 3 C3-7) | Postgres pod scaled to 0 for 60 s in three situations: (a) fleet at 3 replicas, k6 at 2 rps; (b) fleet at 0 replicas, one request; (c) the same as (b) followed by recovery. Readiness is read from pod `Ready` conditions and from `/health/ready` through `kubectl exec` (body must name `audit_store`) | (a) every pod NotReady within `T_STORE_OUT`; every request during the outage ends 503 within `T_FAILFAST`, none reset, none open at `T_FAILFAST + 5 s`, none 2xx (audit fails closed); (b) the request ends 503 within `T_FAILFAST`; (c) after Postgres returns, every pod Ready within `T_STORE_BACK` with restart count 0 for pods older than the startup budget, and the next request is 200 within `T_COLD_K8S` | any request held longer than `T_FAILFAST`, reset, or answered 2xx or a status other than 503 during the outage; readiness later than `T_STORE_OUT` or `T_STORE_BACK`; a restart of a pod that was already Ready |
| H19 | Each row of the combined readiness table has the stated fleet consequence | R1: `kubectl set env` puts `TORCH_MODEL_WARMUP_RUNS=0` on a Deployment with listed models (bypassing the chart check, F25) under 20 rps; R2 is H10(b); R3 is H9; R4 is H18; R5, R6 render only | R1: new pods exit 2 and CrashLoop, old pods keep serving with zero non-2xx, the Deployment reports `Progressing=False` after `progressDeadlineSeconds`, `TorvielloModelNotReady` fires; every row has a runbook section (T-K8S-82) | any non-2xx during R1, a new pod ever Ready, or a row without a runbook section |
| H20 | The latency page fires in a realistic incident and not in a mild one | `promtool test rules` on synthetic series (hand-computed): incident A, 40% of requests slower than 250 ms from t0; incident B, 10% slow for 4 h | A: the page condition becomes true at t0 + 21.6 min (1 h window average reaches 0.144) and `TorvielloLatencyFastBurn` is firing 2 min later (`for: 2m`), at t0 + 23.6 min within one evaluation interval, and is not pending before 21.6 min; B: the page never fires (0.10 is below 0.144 in every window), which is the "mild incident does not wake anyone" half of the criterion | A fires earlier or later than the computed time by more than one evaluation interval, or B pages |

Alert induction (H14):

| Alert | Induced condition |
|---|---|
| `TorvielloAvailabilityFastBurn` | bad-model route returns 5xx for 100% of requests for 3 min (windows compressed, below) |
| `TorvielloAvailabilitySlowBurn` | 8% 5xx for 12 min |
| `TorvielloLatencyFastBurn` | load at 5x capacity with `engine.modelLimits.<id>.permits: 1` (`TORCH_MODEL_LIMITS=<id>:1:...`; a per-model pool replaces the global one, plan 2 D7, so `TORCH_INFERENCE_PERMITS` would not bind) |
| `TorvielloColdStartSlow` | deploy a model version padded to 400 MB so load exceeds `T_COLD_K8S` |
| `TorvielloScaleFlapping` | square-wave load around the threshold with `scaleDown.stabilizationSeconds=0` |
| `TorvielloModelNotReady` (kube-state-metrics pod readiness, never `model_loaded`: an idle-evicted listed model has `model_loaded` 0 and is still ready, plan 2 D4) | corrupted asset (F7) for 5 min |
| `TorvielloQueueSaturated` (ratio of plan 2's limit gauges, catalogue below) | load at 3x capacity with `maxReplicas=1`; fires on the queue ratio before the first shed |
| `TorvielloAtMaxReplicas` | sustained load with `maxReplicas=2` |
| `TorvielloRolloutAborted` | the bad canary of H7 |
| `TorvielloSharedStoreDown` | Postgres pod scaled to 0 for 3 min with the fleet at 3 replicas (every pod unready, so the alert must fire from series scraped off unready pods); resolved by restoring Postgres (T-K8S-70) |
| `TorvielloReplicaMissing` | a NetworkPolicy blocks one pod's egress to Postgres: the pod stays Running, stops heartbeating, peers drop it from `replica_live` after the lease; resolved by deleting that pod, the replacement registers (T-K8S-71; Task 0 Q12 proves the CNI enforces it) |
| `TorvielloEvictionThrash` | `engine.modelIdleUnloadMs: 10000` with one request every 15 s to the model, so each request reloads it (`model_loads_total{reason="reload"}`, about 40 per 10 min); resolved by stopping the traffic (T-K8S-72) |

Burn-rate windows are compressed 60 to 1 in the e2e (1 h becomes 1 min, 5 min becomes 5 s, 6 h becomes 6 min, 30 min becomes 30 s, 3 d becomes 72 min, 6 h becomes 6 min) with ratios and thresholds unchanged; production windows are checked by H15 and H20 arithmetic only. This is a by-design limit with its reason (a 1 h window cannot be waited for in a test) and its ticket `TICKET-P4-1`.

### SLO definitions and burn-rate maths

`slo.yaml` is the source; `slo.py render` writes the recording and alert rules, and a test fails if the committed rules differ.

- **Availability SLI:** non-5xx responses divided by all responses, measured at the interceptor (so a failed cold start counts) and cross-checked at the engine. **SLO 99.5% over 30 days**, so the error budget is 0.5% = 216 min, i.e. 3.6 h, matching `SLO.md:7`.
- **Latency SLI:** requests under 250 ms divided by all, on `request_duration_seconds` for inference routes. **SLO: 99% of requests under 250 ms over 30 days** (budget 1%). This is stricter than `SLO.md:8` ("p95 under 250 ms", i.e. 95% under 250 ms) and implies it, so the existing line stays true. Reason for the restatement (finding 32): with a 5% budget the fast-burn page threshold is 14.4 x 0.05 = 0.72, so the page fires only when 72% of requests are slow, which is a near-total outage that the availability page already catches; a 1% budget puts it at 14.4%, a realistic incident. Cold-start requests are excluded from the latency SLI and covered by the cold-start rule, because the cold path is a stated budget, not a latency SLO. The quiet 10-minute control windows of H14 would show a slow ratio above 0.01 if the benchmark host cannot meet the objective; that stops the run (NOT done) rather than editing the objective.
- **Burn rate** = observed error ratio / budget ratio. Alert threshold on the error ratio = burn x 0.005 (availability) or burn x 0.01 (latency).

| Alert | Burn | Long / short window | Budget used in the long window | Availability ratio threshold | Latency slow-ratio threshold (was) |
|---|---|---|---|---|---|
| fast (page) | 14.4 | 1 h / 5 min | 14.4 x 1h / 720h = 2.0% | 0.072 | **0.144** (0.72) |
| slow (ticket) | 6 | 6 h / 30 min | 6 x 6/720 = 5.0% | 0.030 | **0.06** (0.30) |
| drift (ticket) | 1 | 3 d / 6 h | 1 x 72/720 = 10.0% | 0.005 | **0.01** (0.05) |

Both windows must exceed the threshold to fire (the short window makes it reset quickly). `SLO.md:12` says a burn above 2x pauses feature work; the runbook ties that to the "drift" row. The slow-burn availability e2e at 8% exceeds 0.030 and stays under 0.072, so it fires only the ticket alert, which is the point of the test.

**Worked incident (latency page).** A model is CPU-throttled and 40% of requests take longer than 250 ms from 12:00. The 5-minute window reads 0.40 after 5 minutes (above 0.144). The 1-hour window averages `0.40 x t / 60 min`, which reaches 0.144 at `t = 0.144 / 0.40 x 60 = 21.6 min`, so the page condition is true from 12:21:36 and the alert fires after its `for: 2m` at 12:23:36 (plus up to one evaluation interval). Budget consumed by then: `0.40 x 21.6 min / (0.01 x 43,200 min) = 8.64 / 432 = 2.0%`, exactly the "budget used" cell of the fast row. A milder incident at 10% slow never pages (0.10 < 0.144) and consumes the budget at 10x, which the drift threshold (0.01) and the 6 h window catch. Under the old 5% budget the same 40% incident would not have paged at all (0.40 < 0.72) and a 100% outage would have needed 43 minutes (`0.72 / 1.0 x 60`) against 8.6 minutes now. H20 and T-K8S-79 reproduce the 21.6 minutes with `promtool`.

### Alert catalogue (twelve rules)

Evaluation interval 30 s. `T_ALERT_FIRE` = `for` + 2 intervals + 60 s.

| Alert | Expression (abridged) | for | Severity | Runbook section |
|---|---|---|---|---|
| `TorvielloAvailabilityFastBurn` | availability ratio over 1 h and 5 min both above 0.072 | 2 m | page | "Availability burn" |
| `TorvielloAvailabilitySlowBurn` | ratio over 6 h and 30 min both above 0.030 | 15 m | ticket | "Availability burn" |
| `TorvielloLatencyFastBurn` | slow ratio over 1 h and 5 min both above 0.144 | 2 m | page | "Latency burn" |
| `TorvielloColdStartSlow` | interceptor cold-start duration p95 above `T_COLD_K8S` | 5 m | ticket | "Cold start slow" |
| `TorvielloScaleFlapping` | `changes(kube_horizontalpodautoscaler_status_desired_replicas[10m]) > 1` | 0 | ticket | "Scale flapping" |
| `TorvielloModelNotReady` | kube-state-metrics: a pod of the fleet not Ready for 5 min | 5 m | page | "Model not ready", "Pod exits at start", "Accelerator unavailable" |
| `TorvielloQueueSaturated` | `max by (model_id) (model_queue_depth / on (model_id) model_queue_limit) > 0.8` **or** `max by (model_id) (model_inflight / on (model_id) model_permits_limit) >= 1 and on (model_id) rate(model_shed_total[1m]) > 0` | 5 m | ticket | "Queue saturated" |
| `TorvielloAtMaxReplicas` | `kube_horizontalpodautoscaler_status_current_replicas == spec_max_replicas` | 10 m | ticket | "At max replicas" |
| `TorvielloRolloutAborted` | Argo Rollout phase `Degraded` (series name fixed by Task 0 Q3) | 0 | page | "Rollout aborted" |
| `TorvielloSharedStoreDown` | `min(shared_store_up) == 0` | 1 m | page | "Shared store down" |
| `TorvielloReplicaMissing` | `max(replica_live) < count(up{job="<fullname>-metrics"})` (a scraped pod the store no longer lists; Q8 fixes the gauge semantics) | 3 m (more than lease 20 s + heartbeat 5 s, with margin) | page | "Replica missing" |
| `TorvielloEvictionThrash` | `increase(model_loads_total{reason="reload"}[10m]) > 3` (plan 2's expression, quoted verbatim from its Logging section) | 5 m | ticket | "Eviction thrash" |

The queue-saturation expression exists because plan 2's own alert (`model_queue_depth / queue_depth > 0.8`) could not be written without a limit series; C2-9 supplies `model_queue_limit` and `model_permits_limit`.

## Fault-injection matrix

Edit exactly one input; expect a named phase, status, and driver exit code (see `cli.py` codes).

| F | Edit | Expected phase | Expected result | Exit |
|---|---|---|---|---|
| F1 | `autoscaling.maxReplicas: 3`, no `fleet.sharedState` (no `databaseUrlSecret`) | `helm template` | fails naming `fleet.sharedState` | 3 |
| F2 | `networking.host: 127.0.0.1` | schema | rejected at `networking.host` | 4 |
| F3 | `auth.mode: local` | schema | rejected at `auth.mode` | 4 |
| F4 | `securityContext.runAsUser: 0` | schema | rejected | 4 |
| F5 | `secrets.inline.TORCH_AUTH_JWT_SECRET: x` | schema | rejected (unknown key) | 4 |
| F6 | seed payload with one byte changed | seed Job | `model_seed_failed{reason="checksum"}`, no model dir | 5 |
| F7 | corrupt `asset.bin` in the cache | probes | pod NotReady, 0 requests counted, Rollout aborted at 300 s | 5 if traffic arrives |
| F8 | canary model whose forward raises | release | H7 passes only if rolled back in `T_ROLLBACK` (30 s); the fixture sends 5xx | 5 if not aborted |
| F9 | `autoscaling.idleSeconds: 600` | scale to zero | H3 falsified (pods remain after `T_ZERO_1`) | 5 |
| F10 | `preStop.sleep: 0` and grace 5 | disruption | H8/H9 falsified (failures or timeout) | 5 |
| F11 | readiness path `/health/live` | probes | H10 falsified (a non-2xx before warm) | 5 |
| F12 | queue-depth target 10000 | scale-out | H5 falsified (no new replica) | 5 |
| F13 | one request sent around the interceptor | cross-check | client vs interceptor differ by exactly 1 | 5 |
| F14 | wrong label in one alert expression | alerts | that alert never fires, H14 falsified | 5 |
| F15 | `RUST_IMAGE` default back to 1.85 | image guard | T-K8S-15 fails | 3 |
| F16 | dashboard panel on `model_missing` | observability | T-K8S-26 fails | 3 |
| F17 | `modelCache.readOnly: false` | schema | rejected | 4 |
| F18 | `scheduling.nodeSelector` that matches no node | placement | pod stays Pending with `FailedScheduling`, no request lost (interceptor times out at the 30 s readiness timeout, 503 within `T_FAILFAST`) | 5 if it ever serves |
| F19 | `fleet.sharedState.rateLimitStore: local` (Postgres on) while 3 replicas are forced | shared state | H16 falsified (about 180 accepted: each pod's local window) | 5 |
| F20 | `resources.extraLimits: {"nvidia.com/gpu": 1}` with `gpu.driverCapabilities: compute` (no `utility`) | schema | rejected at `gpu.driverCapabilities` | 4 |
| F21 | `autoscaling.maxReplicas: 3`, `fleet.sharedState.enabled: true` with a secret but `rateLimitStore: local` | `helm template` | fails naming `fleet.sharedState.rateLimitStore` | 3 |
| F22 | `fleet.sharedState.replicaLeaseSecs: 5`, `replicaHeartbeatSecs: 5` (plan 3 F5) | schema | rejected at `replicaLeaseSecs` | 4 |
| F23 | `engine.shutdownDrainGraceMs: 15000` with `engine.shutdownTimeoutMs: 15000` (plan 2 F9) | schema | rejected at `shutdownDrainGraceMs` | 4 |
| F24 | `engine.serveModels` with 3 ids and `engine.maxLoadedModels: 2` (plan 2 F4) | schema | rejected at `serveModels` | 4 |
| F25 | `kubectl set env` puts `TORCH_MODEL_WARMUP_RUNS=0` on a running Deployment with listed models (the chart check bypassed) | readiness R1 | new pods exit 2 and CrashLoop, none ever Ready, old pods keep serving with zero non-2xx, `Progressing=False` after 300 s; H19 falsified if any request fails | 5 if a request failed |
| F26 | the in-cluster Postgres pod scaled to 0 for 60 s | readiness R4 | every pod NotReady within `T_STORE_OUT`; requests 503 within `T_FAILFAST`; H18 falsified by any hang, reset, or 2xx | 5 if falsified |
| F27 | a CPU-hog pod on the node during the H5 baseline halves | noise gate | `noise_gate verdict=void` (ratio outside [0.97, 1.03]); the 7 runs are repeated; 3 voids in a row stop the run | 6 after 3 voids |
| F28 | `analysis.failureLimit: 5` (abort after 6 failed measurements) | release | abort takes about 40 s: H7 falsified against `T_ROLLBACK` = 30 s | 5 |
| F29 | latency fast-burn threshold put back to 0.72 | observability | T-K8S-22 and the 21.6 minute incident of T-K8S-79 fail (no page at 40% slow) | 3 |
| F30 | the ServiceMonitor targets the ordinary Service instead of the metrics Service | alerts | `shared_store_up` absent while pods are unready: `TorvielloSharedStoreDown` never fires, H14 falsified; the render test T-K8S-80 fails first | 3 (render), 5 (alert) |
| F31 | the cloud run ids removed from the proof log | status | `torviello-deploy status` prints KIND-PROVEN, never DONE | 7 |
| F32 | `autoscaling.scaleDown.stabilizationSeconds: 900` | scale to zero | H3 falsified for the 3-replica class (`T_ZERO_N` = 480 s is exceeded) | 5 |

## Given / When / Then

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| The fleet at 0 pods | one classify request arrives | 200 with the correct label in at most `T_COLD_K8S`; the engine held no buffer | FR-6, FR-7 | T-K8S-40, 88 |
| A 10,000-request ramp | the fleet goes 0, 1, N, 0 | zero non-2xx; client, interceptor, engine counts agree | FR-6, NFR-3 | T-K8S-41, 88 |
| 30 s of load ends from 1 replica, or from 3 | `T_ZERO_1` (180 s), or `T_ZERO_N` (480 s) passes | 0 pods, in 10 of 10 trials (5 and 5) | FR-6 | T-K8S-42, 77 |
| 12 rps for 20 min | the autoscaler runs | at most 1 scale event per 10 min | FR-7 | T-K8S-43 |
| Queue depth above target for 30 s | `T_SCALE_OUT` passes (derived, at most 90 s) | a new replica has served 200 in each of 7 runs; pooled p99 within 1.5x; the A/A gate passed first | FR-7, FR-18 | T-K8S-44, 76, 78 |
| 3 replicas and a new image tag | the release rolls | zero non-2xx, zero resets, 10,000 requests | FR-9 | T-K8S-45, 88 |
| A canary that returns 500 | it takes 10% of traffic | aborted in 30 s, at most 0.6% of requests failed | FR-9 | T-K8S-46, 75, 88 |
| The shared store goes down | requests arrive at 3 replicas, or at 0 replicas | every pod NotReady within 5 s; each request 503 within 32 s, none held, reset, or 2xx; recovery within 13 s without restart | FR-16 | T-K8S-74 |
| The store down, every pod unready | one minute passes | `TorvielloSharedStoreDown` fires from series scraped off unready pods, then resolves | FR-13, FR-16 | T-K8S-70, 80 |
| A replica stops heartbeating while its pod runs | the lease passes | `TorvielloReplicaMissing` fires; deleting the pod resolves it | FR-13 | T-K8S-71 |
| A model is evicted and reloaded every 15 s | 6 minutes pass | `TorvielloEvictionThrash` fires; stopping the traffic resolves it | FR-13 | T-K8S-72 |
| 40% of requests slower than 250 ms from t0 | 21.6 minutes pass | `TorvielloLatencyFastBurn` pages; a 10% incident does not | FR-13 | T-K8S-79 |
| An invalid engine setting reaches a rollout (F25) | a rolling update starts | new pods CrashLoop, old pods keep serving, zero non-2xx | FR-16 | T-K8S-73 |
| Only the kind proof holds | `status` is computed | KIND-PROVEN, exit 7, not done | FR-17 | T-K8S-81 |
| The real-cluster proof also holds | `status` is computed | DONE | FR-17 | T-K8S-81, 88, 89 |
| 3 pods under load | one is deleted | zero failures; in-flight complete in 30 s | FR-10, FR-11 | T-K8S-47, 48, 64 |
| A pod whose model asset is corrupt | traffic flows | it never becomes Ready and serves nothing | FR-2 | T-K8S-49 |
| Rendered values for any mode | linted and validated | clean on 1.36 and 1.37 | FR-1, NFR-5 | T-K8S-02, 03 |
| A running pod | inspected | uid 10001, read-only root, no secret in logs or ConfigMaps | FR-3, FR-4 | T-K8S-50, 51 |
| Plan 3 not configured | `maxReplicas: 3` | render fails naming `fleet.sharedState` | FR-8 | T-K8S-10 |
| GPU values (limit, selector, toleration, runtime class, driver capabilities, config file, `-cuda13` tag) | rendered and validated | each lands in the pod spec; no DaemonSet | FR-12 | T-K8S-65, 85, 86, 87 |
| A pod being stopped | SIGTERM after the 5 s `preStop` | grace period is 5 + 15 + 10 with the drain grace inside the 15; pod gone within 20 s | FR-10 | T-K8S-68, T-K8S-48 |
| Three pods, one Postgres | 180 requests at `rate_limit_per_minute: 60`, started 1 s after a database-clock window boundary | 59 to 60 accepted, ids are pod names; a run that crossed a boundary is void | FR-8 | T-K8S-62, 90 |
| Each of the nine original alert conditions induced | time passes | the alert fires, then resolves | FR-13 | T-K8S-53..61 |

## Execution contract: one shot, nothing left open

- **Preflight gate** (print the list and stop if anything is missing; nothing is built on a guess):
  - P0 **Order across the five plans (X1):** 1 (throughput) -> 2 (model lifecycle and admission) -> 3 (fleet state and tenancy) -> 4 (this plan) -> 5 (CUDA). Plan 4 hard-depends on plans 2 and 3 being merged and is written against the tree plans 1 to 3 leave (plan 1's batching defaults and prepare slots are what the shipped chart runs with). Plan 5 comes after this plan; its chart needs are an extension point proven here by rendering tests only (table C5), and nothing in this plan needs plan 5's code. If plan 2 or 3 is not merged, the run stops here.
  - P1 A ticket for this work exists (GOV-11) and plans 2 and 3 are `✅ DONE`, merged. `torviello-deploy prereqs --contracts` (T-K8S-69) greps the merged engine source for every name in tables C2 and C3 (`model_queue_depth`, `model_inflight`, `model_queue_wait_ms`, `model_admitted_total`, `model_shed_total`, `model_loaded`, `model_loads_total`, `model_queue_limit`, `model_permits_limit`, `serve_models`, `model_warmup_runs`, `model_limits`, `model_idle_unload_ms`, `model_idle_sweep_ms`, `shutdown_drain_grace_ms`, `TORCH_SERVE_MODELS`, `TORCH_MODEL_WARMUP_RUNS`, `TORCH_MODEL_LIMITS`, `TORCH_MODEL_IDLE_UNLOAD_MS`, `TORCH_MODEL_IDLE_SWEEP_MS`, `TORCH_SHUTDOWN_DRAIN_GRACE_MS`, `rate_limit_store`, `TORCH_RATE_LIMIT_STORE`, `replica_id`, `TORCH_REPLICA_ID`, `replica_heartbeat_secs`, `replica_lease_secs`, `tenancy_enabled`, `TORCH_TENANCY_ENABLED`, `shared_store_up`, `replica_live`, the Cargo feature `postgres`) in `src/config.rs`, `src/config/*.rs` and the rest of `src` (X2), and stops on any miss, so a rename in plan 2 or 3 is caught here and not in a pod.
  - P2 Owner approves starting and stopping a local `kind` cluster on Docker for the proofs (the run never touches other containers), and a free disk of at least 20 GB; host load checked first (stop above twice the core count).
  - P3 Tools at the table versions: helm, kind, kubectl, kubeconform, k6, promtool, uv, docker; `kindest/node` tags for 1.36 and 1.37 resolvable.
  - P4 Owner confirms the autoscaler decision (KEDA + HTTP add-on, beta) and Argo Rollouts for canary mode.
  - P5 A **publicly trusted HTTPS JWKS URL, issuer string, and audience** for test tokens, with the signing key stored as a GitHub secret `E2E_OIDC_SIGNING_KEY` (required by `config.rs:168-174,466-467`; the engine cannot use a private CA or plain HTTP in a pod).
  - P6 Registry and namespace: GHCR path `ghcr.io/evint/torviello-engine` (and `-model-seed`); pushing needs the owner's explicit approval, so the run uses `kind load` only.
  - P7 Owner approves cross-unit edits to `torviello-docs` (`DEPLOYMENT.md`, `SLO.md`, `SUMMARY.md`, new runbook), per root `AGENTS.md`.
  - P8 **Hard item, required for ✅ DONE:** a cloud Kubernetes cluster for the real-cluster proof of H1, H2, H6, H7 and `T_COLD_CLOUD`: provider and region, a kubeconfig with a dedicated namespace and rights to create the chart's CRD-backed objects there, at least 2 nodes in one pool with node auto-provisioning not required, a `ReadOnlyMany` or `ReadWriteMany` storage class name, the public domain and Ingress/Gateway class, KEDA, the HTTP add-on, Argo Rollouts and kube-prometheus-stack installed at the pinned versions (or the owner's approval for the driver to install them in the proof namespace), a Postgres 16 URL as a Secret, a budget cap, and permission to evict the image from one node between trials. `torviello-deploy prereqs --check` exits 2 without it and the run stops here. There is no "complete without it": `--phase kind` exists to iterate while developing, and a run limited to it ends in 🧪 KIND-PROVEN, which is NOT done (FR-17, T-K8S-81).
  - P9 The ResNet-18 TorchScript fixture exported by `torviello-bench/benchmarks/contenders/_shared` (`pipelines.export_models`), as the coverage job does (`ci.yml:213-217`).
  - P10 A Postgres 16 for the fleet proofs: on kind the driver runs a `postgres:16` pod in the test cluster (image `kind load`ed, a test manifest at `deploy/tests/e2e/fixtures/postgres.yaml`, no Docker action outside kind, covered by the P2 approval); for the P8 cloud proof the owner supplies a Postgres 16 URL as a Secret in the proof namespace. `psql` 16 is available inside the Postgres pod for independent counting (plan 3 P2).
  - P11 **Tickets for the by-design limits (X10), created before execution starts**, ids of exactly this form: `TICKET-P4-1` production-length burn windows (1 h, 6 h, 3 d) are checked by arithmetic and `promtool` only, e2e windows are compressed 60 to 1; `TICKET-P4-2` the KEDA HTTP add-on is beta (pinned, re-run on every bump) and its 1.0 migration; `TICKET-P4-3` cluster-autoscaler node creation latency is outside every threshold; `TICKET-P4-4` accelerator rows R5 and R6 and the GPU values are proven by rendering here and on a GPU host by plan 5. `prereqs --check` lists the four and stops if one is not referenced in the owner's tracker.
- No stub, TODO, skip, xfail, placeholder, or "decide later". Spikes (Task 0) end in written answers; a spike that shows something impossible ends the run as "NOT done" with the failing proof and its log; it is never an acceptable completion. No "next sprint".
- By-design limits are only the four tickets of P11, each stated with its reason and reported as BLOCKED with its ticket id, not as an open item. Nothing is left for the owner to open (X10).
- Thresholds that need a measurement (`T_COLD_K8S`, `T_COLD_CLOUD`) are frozen once from the first real run into `deploy/budgets/cold-start.json` by `budget.py`, which refuses a second write (T-K8S-27) and refuses any value above the ceiling written in this plan (T-K8S-28, T-K8S-83). The first run is judged against the ceiling, so a slow first run fails instead of defining its own pass. Thresholds derived from parts (`T_SCALE_OUT`, `T_ROLLBACK`, `T_BAD_FRAC`, `T_ZERO_1`, `T_ZERO_N`) are computed by `thresholds.py` from the constants of this plan and are never edited after a run (T-K8S-75, 76, 77).
- **Done means proven:** every hypothesis H1..H20 holds on kind with a run id in `torviello-bench/evaluations/reports/2026-12-<run>-kubernetes/proof-log.jsonl`, **and** H1, H2, H6, H7 and `T_COLD_CLOUD` hold on the P8 real cluster with their own run ids; `helm lint`, `kubeconform`, `ruff`, and the whole `pytest` suite are green; CI is green on the branch. `torviello-deploy status` prints DONE only then; with the kind proof alone it prints KIND-PROVEN and exits 7.
- If it fails partway: stop at the failing task, delete the `kind` cluster the run created and the cloud proof namespace it created (and only those), leave the tree clean, and report the failing proof with its log and the state (WIP or KIND-PROVEN, never DONE).
- Out of scope for the run: merge (needs the owner's go-ahead), production or cloud deployment beyond the P8 proof namespace, pushing images or the chart, and later recurring runs.

## Global Constraints

- `nice -n 10`; check load before every heavy step; never overlap Cargo commands; Rust builds use `-j 2` (`AGENTS.md`). Image builds run one at a time. Scenario groups of the kind phase run one after another on one local cluster; the CI workflow runs them as separate jobs (NFR-6).
- The cloud proof touches only the P8 namespace, never cluster-scoped objects the owner did not approve, and is torn down at the end.
- No mocks or fakes: a real kind cluster, the real engine image, real faults (bad-model fixture, corrupted asset, forced pod kill, dead JWKS is not simulated). `promtool test rules` is used only as an independent arithmetic cross-check (H15), never as the fire proof.
- No new shell scripts; Python for automation; k6 `.js` scripts are test assets, not shell. Platform command strings (`kubectl exec`) are built at runtime.
- Files inside `torviello-engine/deploy/`, `torviello-engine/containers/`, `torviello-docs/docs/operations/`; nothing at the repository root.
- Never push, never publish an image or chart, never delete anything not created by the run.

## Review Focus

1. Whether the interceptor truly holds requests during 0 to 1 and the engine never buffers (H1, H2).
2. The drain chain: `preStop` sleep, readiness flip (C2-5), engine drain with its grace inside `shutdown_timeout_ms` (C2-6), grace period arithmetic (H8, H9, T-K8S-68).
3. That the bad-canary fixture is a real fault that passes warm-up (otherwise H7 tests the wrong thing; Q2).
4. That the cross-checks cannot pass when counts differ (H17, F13).
5. The plan-2, plan-3, and plan-5 contracts (tables C2, C3, C5): a wrong name fails at preflight (T-K8S-69), not in production; and plan 3's replica-id uniqueness (pod name) and the Postgres-down readiness behaviour.
6. The derived thresholds: whether `T_SCALE_OUT`, `T_ROLLBACK`, `T_BAD_FRAC`, `T_ZERO_N` are sums of real parts with visible margin, and whether any threshold still equals a function of the run it judges (T-K8S-75, 76, 77, 83).
7. Whether the outage alert can fire when every pod is unready (metrics Service with `publishNotReadyAddresses`) and whether a request during the outage can still hang (H18, F26, F30).
8. That KIND-PROVEN can never be reported as done (T-K8S-81, F31) and that the A/A gate can be made to fail (F27).

## Decisions (all settled)

- Autoscaler: **KEDA + HTTP add-on** (reasons in Alternatives). Knative is not used.
- Model delivery: **shared read-only versioned PVC, seeded by a verifying Job**; model version is a pod-template value so a model rollout is a normal release.
- Release modes: `rollout.mode: rolling` (Deployment, default) and `canary` (Argo Rollout, `setWeight` 10, then 50, then 100, background AnalysisRun on error rate over 5% and p95 over 500 ms, `interval: 5s`, `failureLimit: 1`, which are the parts of `T_ABORT_PARTS`); both proven.
- Pods use OIDC; local HS256 is never rendered (schema enum).
- Image keeps `TORCH_HOST=127.0.0.1` as its secure default (`DEPLOYMENT.md:39-42`); the chart sets `0.0.0.0` explicitly and the schema rejects any other host.
- Dockerfile default build image becomes `rust:1.96.1-bookworm`, guarded by a test against the `1.96.1` pin in `ci.yml`.
- Metrics scrape interval **5 s** (was 15 s), KEDA `pollingInterval` **5 s** (was 15 s), `cooldownPeriod` = `autoscaling.idleSeconds`, HPA scale-down stabilization 300 s (production defaults; e2e uses the same except `idleSeconds=120`). Reason: with 15 s and 15 s the scale-out budget is `1.2 x (15 + 15 + 15 + 30 + 20)` = 114 s, above the 90 s ceiling; with 5 s and 5 s it is `1.2 x 75` = 90 s at the largest permitted pod start. The engine's series are small, so the 5 s scrape costs little.
- Readiness probe `periodSeconds: 2`, `failureThreshold: 1`, `successThreshold: 1`, so `T_STORE_OUT` (5 s) and `T_STORE_BACK` (13 s) hold; the interceptor `timeouts.readiness` is 30 s (the cap of `T_COLD_K8S`), so `T_FAILFAST` is 32 s.
- The ServiceMonitor scrapes a headless `<fullname>-metrics` Service with `publishNotReadyAddresses: true`, so series of unready pods (`shared_store_up` = 0 above all) are collected; the interceptor and clients use the ordinary Service.
- The latency objective is 99% under 250 ms (stricter than `SLO.md:8`, which it implies); reason and worked incident in "SLO definitions and burn-rate maths".
- Status is a computed state (PLANNED, WIP, KIND-PROVEN, DONE); only DONE is complete; the real-cluster proof is required, not optional.
- PDB `maxUnavailable: 1`; `preStop` native sleep 5 s; `startupProbe` on `/health/ready`, period 2 s, budget 120 s (`probes.startup.budgetSeconds`, failure threshold derived = 60), never below 2 x plan 2's `T_COLD_3` (plan 2 C2-8; a failed listed model keeps liveness 200, so only a ready-path startup probe turns it into a restart).
- Engine settings are named values keys: `engine.serveModels`, `engine.modelWarmupRuns` (default 3), `engine.modelLimits.<id>.{permits,queueDepth,queueWaitMs}` (required for every served model when autoscaling is on, so the in-flight and wait targets are defined), `engine.modelIdleUnloadMs` (0), `engine.modelIdleSweepMs` (1000), `engine.maxLoadedModels` (`TORCH_MAX_LOADED_MODELS`, existing; at least the number of served models), `engine.shutdownTimeoutMs` (15000), `engine.shutdownDrainGraceMs` (2000, below the timeout), `engine.acceleratorFallback`, `engine.configFile`; fleet keys `fleet.sharedState.{enabled,databaseUrlSecret,rateLimitStore,replicaHeartbeatSecs,replicaLeaseSecs}` and `fleet.tenancy.enabled`. Chart-side checks mirror plan 2 and 3 config rejections (list longer than `maxLoadedModels`, warm-up 0 with models, drain grace at or above the timeout, lease below 3 x heartbeat, `postgres` scheme) so `helm template` fails before the engine would exit 2.
- Replica identity: `TORCH_REPLICA_ID` from `metadata.name`; a pod's container restart keeps its id (plan 3 expects this); the Deployment and the Rollout create unique pod names.
- Images: every variant builds with the Cargo feature `postgres`; `image.tag` is a free string so the `-cuda13` tag of plan 5 works unchanged.
- GPU: values keys only; no GPU template.
- The twelve alerts of the catalogue; the availability SLO and the latency p95 line reuse `SLO.md` numbers (the latency objective is restated stricter, above).

### Replaced numbers (each with its reason)

| Old | New | Reason |
|---|---|---|
| this plan's former cold-start bound (its first-draft name, replaced in X7) = `ceil(1.5 x slowest)` frozen from the first run, ceiling 30 s | `T_COLD_K8S` ceiling `min(plan 2's T_COLD + 8 s, 30 s)` written now | a threshold computed from the run it judges passes by construction (finding 26, X7, X8) |
| the single zero bound (`T_IDLE_K8S` + 60 s from an unstated count) | `T_ZERO_1` 180 s from 1 replica, `T_ZERO_N` 480 s from 3 | the HPA 300 s scale-down window applies above one replica (finding 30) |
| `T_SCALE_OUT` 120 s | `min(90 s, 1.2 x sum of parts)` | the number had no derivation (finding 29) |
| `T_P99_RATIO` 2.0 | 1.5 with the A/A gate and 7 paired runs | a loose ratio over a few hundred samples measures noise (finding 29, X9) |
| `T_ROLLBACK` 60 s, `T_BAD_FRAC` 1.0% | 30 s, 0.6% (60 s kept as `T_ROLLBACK_GONE`) | 10% x 60 s / 600 s was exactly 1.0%, zero margin (finding 28) |
| latency slow-ratio thresholds 0.72 / 0.30 / 0.05 (SLO 95%) | 0.144 / 0.06 / 0.01 (SLO 99%) | 0.72 pages only when 72% of requests are slow (finding 32) |
| `T_ALERT_RESOLVE` 300 s for every rule | `max(300 s, range + 2 intervals + 60 s)` | `TorvielloEvictionThrash` has a 10 min range (`[10m]`, plan 2's expression), which cannot clear in 300 s: 600 + 2 x 30 + 60 = 720 s (Part D) |
| plan 3's `T_RATE_TOL` stated as `[59, 60]` | `[ceil(0.98 L), L]`, same integers, with the reason | plan 3's exact interval (finding 27) |

### Cross-plan decisions (X1..X10)

- **X1** Execution order is plan 1, 2, 3, then this plan, then 5; this plan is written against the tree its predecessors leave. Its first task is "make room": `wc -l` of every existing file it will grow (`ci.yml`, `release.yml`, `justfile`, `Dockerfile`, `DEPLOYMENT.md`, `SLO.md`, `SUMMARY.md`) and extraction or a new file until each stays at or below 460 lines before anything is added (T-K8S-84). Citations name the symbol first and give lines "at commit f32e9cd8 lineage, re-locate by symbol".
- **X2** Config layout: this plan adds no engine config. It reads names from `src/config.rs` and `src/config/*.rs` (plan 1 `perf.rs`, plan 2 `lifecycle.rs` and `net.rs`, plan 3 `fleet.rs`, plan 5 `gpu.rs`) and edits none of them.
- **X3** Admission has one owner (plan 2) and one order: global rate limit, authentication, tenant rate quota, tenant concurrency permit, priority-class shed, per-model admission (one pool per model, queue and permits one stage), device permit (CUDA only), the model's batcher. The chart adds no admission stage; its autoscaling triggers read plan 2's per-model series (stage 6) only.
- **X4** Batchers: plan 1 keeps one batcher with the `batch_max` hint, plan 2 makes it per model, plan 5 places it on the model's GPU behind the device permit. The chart sets none of that; row ceilings are the engine's.
- **X5** Prepare slots are per model (plan 2) and the shipped defaults pass `Config::validate` (plan 1); the chart's default values rely on the shipped engine defaults and add no batching or prepare-slot key, so `inference_batch_max > 1` with `inference_prepare_slots == 0` cannot be rendered by this chart.
- **X6** Readiness is one table owned by plan 2 and extended by plans 3 and 5; this plan reproduces it with the fleet consequence, alert and runbook entry per row, and a shared-store outage fails requests fast with 503 and never hangs (H18).
- **X7** Threshold names are unique across plans: plan 2 keeps its own cold-start names (process start to ready); this plan's is `T_COLD_K8S`. This plan defines no plan 3's `T_RATE_TOL`: it cites plan 3's.
- **X8** Every frozen threshold carries an absolute ceiling written now (`T_COLD_K8S`, `T_COLD_CLOUD`) and the first run is judged against it; no `k x worst observed` formula remains.
- **X9** Every latency ratio tighter than 1.25x has an A/A gate in [0.97, 1.03], at least 7 paired runs and at least 1,000 samples behind every p99. This plan's only latency ratio (`T_P99_RATIO` 1.5) uses it by choice; H7 and H1 are absolute time bounds, not ratios.
- **X10** Nothing is left for the owner to open: the four by-design limits are `TICKET-P4-1` to `TICKET-P4-4`, listed in preflight P11 so the tickets exist before execution starts.

## File Structure

All paths under `torviello-engine/` unless noted. One source file maps to one test file; `tests/test_mirror.py` (T-K8S-99) fails if a source has no mirror.

| Source | Test |
|---|---|
| `containers/Dockerfile` | `deploy/tests/test_dockerfile.py` (T-K8S-15..18) |
| `deploy/helm/torviello-engine/values.schema.json` | `deploy/tests/test_values_schema.py` (T-K8S-01) |
| `deploy/helm/torviello-engine/templates/*` rendered via `tools/torviello_deploy/render.py` | `deploy/tests/test_render.py` (T-K8S-02..14, 65..69, 80, 85..87) |
| `deploy/seed/seed.py` | `deploy/tests/test_seed.py` (T-K8S-19..21) |
| `deploy/tools/torviello_deploy/slo.py` and `observability/slo.yaml` | `deploy/tests/test_slo.py` (T-K8S-22..24, 79) |
| `deploy/observability/dashboards/torviello-fleet.json`, `alerts/torviello.rules.yaml` | `deploy/tests/test_observability.py` (T-K8S-25, 26) |
| `deploy/tools/torviello_deploy/budget.py` | `deploy/tests/test_budget.py` (T-K8S-27, 28) |
| `deploy/tools/torviello_deploy/thresholds.py` (derived thresholds: `t_cold_k8s`, `t_scale_out`, `t_rollback`, `t_bad_frac`, `t_zero`) | `deploy/tests/test_thresholds.py` (T-K8S-75, 76, 77, 83) |
| `deploy/tools/torviello_deploy/status.py` (PLANNED, WIP, KIND-PROVEN, DONE from the proof log) | `deploy/tests/test_status.py` (T-K8S-81) |
| `deploy/tools/torviello_deploy/loadgen.py` and `deploy/tests/e2e/k6/*.js` | `deploy/tests/test_loadgen.py` (T-K8S-29, 30, 78, 90) |
| `torviello-docs/docs/operations/kubernetes-runbook.md` | `deploy/tests/test_runbook.py` (T-K8S-82) |
| `deploy/tools/torviello_deploy/cluster.py` | `deploy/tests/test_cluster.py` (T-K8S-31..33) |
| `deploy/tools/torviello_deploy/prom.py` | `deploy/tests/test_prom.py` (T-K8S-34) |
| `deploy/tools/torviello_deploy/scenarios/cold_start.py` | `deploy/tests/e2e/test_cold_start.py` (T-K8S-40) |
| `.../scenarios/cycle.py` (ramp, scale to zero, flapping) | `deploy/tests/e2e/test_cycle.py` (T-K8S-41..43) |
| `.../scenarios/scale_out.py` | `deploy/tests/e2e/test_scale_out.py` (T-K8S-44) |
| `.../scenarios/release.py` (rolling, canary) | `deploy/tests/e2e/test_release.py` (T-K8S-45, 46) |
| `.../scenarios/disruption.py` (kill, drain, eviction) | `deploy/tests/e2e/test_disruption.py` (T-K8S-47, 48, 64) |
| `.../scenarios/probes.py` | `deploy/tests/e2e/test_probes.py` (T-K8S-49) |
| `.../scenarios/hardening.py` | `deploy/tests/e2e/test_hardening.py` (T-K8S-50..52) |
| `.../scenarios/alerts.py` | `deploy/tests/e2e/test_alerts.py` (T-K8S-53..61, 70..72) |
| `.../scenarios/shared_state.py` | `deploy/tests/e2e/test_shared_state.py` (T-K8S-62, 63) |
| `.../scenarios/readiness.py` (readiness rows R1, R4: config invalid, store outage) | `deploy/tests/e2e/test_readiness.py` (T-K8S-73, 74) |
| `.../scenarios/cloud.py` (real-cluster H1, H2, H6, H7 and `T_COLD_CLOUD`) | `deploy/tests/e2e/test_cloud.py` (T-K8S-88, 89; marker `cloud`) |
| `deploy/tools/torviello_deploy/cli.py` | `deploy/tests/test_cli.py` (T-K8S-91, exit codes 0 to 7) |
| `deploy/tests/` as a whole | `deploy/tests/test_mirror.py` (T-K8S-84, 99) |

Also created: `deploy/pyproject.toml`, `deploy/helm/torviello-engine/{Chart.yaml,values.yaml,values-e2e.yaml}`, `deploy/PREREQUISITES.yaml`, `deploy/budgets/cold-start.json` (written once by Task 12), `deploy/seed/Dockerfile`, `deploy/tests/e2e/fixtures/make_bad_model.py` (bad and padded TorchScript modules), `deploy/tests/e2e/fixtures/postgres.yaml` (the in-cluster Postgres 16 test manifest), `deploy/tests/e2e/fixtures/block-postgres.yaml` (the NetworkPolicy of the `TorvielloReplicaMissing` test), `deploy/tests/fixtures/incident-latency.promtool.yaml` (hand-computed series of H20), `deploy/tests/fixtures/values-gpu.yaml` (render-only GPU values: `resources.extraLimits`, `scheduling.*`, `gpu.driverCapabilities`, `engine.configFile` with `[accelerators] cuda = true`, `engine.acceleratorFallback: fail`, an `image.tag` ending `-cuda13`; not shipped as chart defaults). Modified: `containers/Dockerfile`, `.github/workflows/ci.yml` (job `chart`, or a new `chart.yml` when Task 0 finds `ci.yml` above 460 lines), `.github/workflows/release.yml` (chart publish job, not run), new `.github/workflows/kubernetes-e2e.yml`, `justfile` (`deploy-check`), `torviello-docs/docs/{DEPLOYMENT.md,SLO.md,SUMMARY.md}`, new `torviello-docs/docs/operations/kubernetes-runbook.md`, `packaging/packaging.toml` is **not** changed.

## Tasks

### Task 0: Make room, then spikes (end in written answers recorded in the proof log)

**Tests:** `test_mirror.py` T-K8S-84, T-K8S-99. 

- [ ] **Make room first (X1).** Run `wc -l` on every existing file this plan modifies: `containers/Dockerfile`, `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `justfile`, `torviello-docs/docs/{DEPLOYMENT.md,SLO.md,SUMMARY.md}`. Record the numbers in the proof log. Any file above 460 lines gets the new content in a new sibling file instead (a workflow gets a new `chart.yml` in place of a `chart` job in `ci.yml`; a doc gets a new page linked from `SUMMARY.md`) before any edit, and T-K8S-84 asserts that no modified file crosses 460 lines and no new file crosses 300 (Python) or 500 (anything). Re-locate every cited symbol of "Verified current state" in the tree plans 1 to 3 left, and update the line numbers in the proof log (not in this plan).
- [ ] Stand up kind (v0.33.0, 1.37), KEDA, the add-on, Argo Rollouts, kube-prometheus-stack.
- [ ] **Q1** Does one `ScaledObject` (min 0) targeting an Argo `Rollout` accept the add-on's `external-push` trigger (`interceptorRoute`) together with `prometheus` triggers, activate from 0 on an interceptor request, and scale to 0 after `cooldownPeriod`? (The v0.16 docs describe the `external-push` trigger and combining metrics; composition with Prometheus triggers is not stated for v0.16.)
- [ ] **Q2** Does a TorchScript module that raises only for the test input load, warm, and return 500 on `/classify` from the engine (not a crash)? Does a 400 MB padded module load slowly but correctly?
- [ ] **Q3** Record the exact series names for: interceptor request count with status and cold-start labels and the cold-start duration (v0.16 notes mention both), Argo Rollout phase, kube-state-metrics pod-ready and HPA desired replicas. These names are written into the rules in Task 6.
- [ ] **Q4** Does the engine accept a token against the P5 public JWKS in `oidc` mode inside a pod, and does the pod start with `TORCH_HOST=0.0.0.0`?
- [ ] **Q5** Can two pods on the one kind node mount one `local-path` PVC read-only?
- [ ] **Q6** Does `lifecycle.preStop.sleep` work on 1.37; does the `kindest/node` 1.36 tag exist; do KEDA 2.21.1 and Argo Rollouts v1.11.0 document support for both versions?
- [ ] **Q7** (plan 3 does not define C3-3) Does a pod with `readOnlyRootFilesystem`, `emptyDir` at `/tmp` and `/var/lib/torviello`, `TORCH_DATABASE_URL` to the in-cluster Postgres 16, `TORCH_RATE_LIMIT_STORE=database`, and `TORCH_REPLICA_ID` from the pod name start, run migrations, and become Ready, and does `engine_replica` list exactly the pod name? Does a second pod started at the same time start safely (plan 3 H2)?
- [ ] **Q8** Read the merged engine source: is `replica_live` the number of live replica rows the exporting replica reads (so `max(replica_live)` is the fleet's live count) or one series per replica? Does an unready pod still serve `/metrics` and is it scraped through a headless Service with `publishNotReadyAddresses: true` while its `Ready` condition is false? The alert expression of `TorvielloReplicaMissing` is written to the answer.
- [ ] **Q9** With the store down and no pod able to become Ready, which status does the HTTP add-on interceptor return when `timeouts.readiness` expires (503 is the contract of X6/H18), and after how long? A different status, or a request held beyond `T_FAILFAST`, ends the run as NOT done with the log; no workaround is invented.
- [ ] **Q10** From 3 replicas, after the last request, do the HPA scale-down window (300 s) and the KEDA cooldown run in sequence or overlap? Recorded for information; `T_ZERO_N` keeps its pre-registered sequential bound.
- [ ] **Q11** Measure `T_POD_START` (schedule to first 200, median of 5 scale-out pod starts with `fleet.sharedState` on, e2e values) and the step rate that holds `model_queue_depth` above `T_QDEPTH` x replicas (at least 15 rps). `T_POD_START` above 20 s ends the run as NOT done: the 90 s ceiling of `T_SCALE_OUT` would be unreachable by its own arithmetic.
- [ ] **Q12** Does kind's CNI enforce a NetworkPolicy that blocks one pod's egress to the Postgres pod (needed by the `TorvielloReplicaMissing` test)? When a replica is isolated, do its peers drop it from `replica_live` after `replica_lease_secs`, and does a replacement pod register?
- [ ] **Q13** Process start to `/health/ready` 200 with Postgres, migration check and registration, against plan 2's frozen plan 2's `T_COLD`: the difference must be at most 1 s (it is part of the 8 s of `T_COLD_K8S`). A larger difference ends the run as NOT done with the measurement.
- **Acceptance:** each Q answered with evidence; any "no" stops the run as NOT done (no workaround is invented). Proves: preconditions of H1, H3, H5, H18, H14 (`TorvielloReplicaMissing`).

### Task 1: Image fixes (test-first)

**Tests:** `test_dockerfile.py` T-K8S-15..18. **Modifies:** `containers/Dockerfile`, `.dockerignore` check (no change expected). **Interfaces:** build args `RUST_IMAGE`, `CARGO_FEATURES`, `LIBTORCH_VARIANT`.

- [ ] Add T-K8S-15 (the `RUST_IMAGE` default tag equals the `toolchain:` pin of the `coverage` job in `ci.yml`), T-K8S-16 (every `members` entry of `Cargo.toml:3` has a `COPY`), T-K8S-17 (`useradd --uid 10001 --gid 10001` and `USER 10001:10001`), T-K8S-18 (when `CARGO_FEATURES` starts with `torchscript`, libtorch `lib/*.so` are copied and `LD_LIBRARY_PATH` set; every variant's default `CARGO_FEATURES` contains `postgres`, plan 3 C3-1). Run: FAIL (1.85, no `crates/` copy, no uid).
- [ ] Prove the missing-member claim: build the `engine` variant from the current Dockerfile once and record the failure (the first real observation of that bug).
- [ ] Fix: `rust:1.96.1-bookworm`; `COPY torviello-engine/crates ./torviello-engine/crates`; fixed uid/gid 10001; a `torchscript` stage that copies the libtorch lib directory the build downloaded (found as the coverage job does, `ci.yml:219-224`) and installs `libgomp1`.
- [ ] Build both variants (one at a time, `nice -n 10`); run PASS; run each image with the compose-equivalent config and `curl /health/live` on loopback.
- [ ] Commit `fix(engine): build the image on the CI toolchain with every workspace member and a fixed uid`.
- **Acceptance:** F15, supports H12.

### Task 2: Chart skeleton and values schema (test-first)

**Tests:** `test_values_schema.py` T-K8S-01, `test_render.py` T-K8S-03. **Creates:** `Chart.yaml`, `values.yaml`, `values.schema.json`, `render.py` (`render(values: dict, kube_version: str) -> list[dict]`, `lint() -> int`).

- [ ] Write T-K8S-01 (defaults accepted; F2, F3, F4, F5, F17 rejected with the offending key path in the message) and T-K8S-03. Run: FAIL.
- [ ] Implement the schema (`additionalProperties: false`; `networking.host` enum `["0.0.0.0"]`; `auth.mode` enum `["oidc"]`; `securityContext.runAsUser` const 10001; no inline secret keys; `modelCache.readOnly` const true) and the default values.
- [ ] Run: PASS. Commit `feat(engine): add the Helm chart skeleton and its values schema`.
- **Acceptance:** H11 (part), F2, F3, F4, F5, F17.

### Task 3: Workload, probes, hardening, drain (test-first)

**Tests:** `test_render.py` T-K8S-02, 04..09, 12, 13, 65, 66, 67, 68, 80, 85, 86, 87. **Creates:** `templates/{_helpers.tpl,workload.yaml,service.yaml,metrics-service.yaml,configmap.yaml,secret-refs.yaml,pdb.yaml,serviceaccount.yaml}`.

- [ ] Write the tests: probes on `/health/live` (liveness) and `/health/ready` (startup, readiness; readiness `periodSeconds: 2`, `failureThreshold: 1`); the headless `<fullname>-metrics` Service has `publishNotReadyAddresses: true` and is the only target of the ServiceMonitor (T-K8S-80); security context; no secret value in any ConfigMap; `terminationGracePeriodSeconds == 5 + ceil(shutdown_timeout_ms/1000) + 10` with the drain grace not added (T-K8S-68); startup budget at least 2 x plan 2's `T_COLD_3` (T-K8S-66); `TORCH_REPLICA_ID` from `metadata.name` (T-K8S-67); the GPU needs of table C5, one test each (T-K8S-65 limits, selectors, affinity, image tag; T-K8S-85 `runtimeClassName`; T-K8S-86 `NVIDIA_DRIVER_CAPABILITIES`; T-K8S-87 mounted config file and `TORCH_ACCELERATOR_FALLBACK`); the contract-drift grep (T-K8S-69); PDB `maxUnavailable: 1`; requests/limits present; GPU keys reach the pod spec; rolling and canary switch; every chart env name is in the set of `TORCH_*` names scraped from `src/config.rs` and `src/config/*.rs` (typo guard). Run: FAIL.
- [ ] Implement templates (env from the named `engine.*` and `fleet.*` keys, `engine.configFile` as a ConfigMap mounted at `/etc/torviello/config.toml` with `TORCH_CONFIG` only when non-empty); `emptyDir` for `/tmp` and `/var/lib/torviello`; model cache mount at `TORCH_MODEL_ROOT=/models` read-only; `lifecycle.preStop.sleep.seconds: 5`; `rollingUpdate.maxUnavailable: 0`, `maxSurge: 1`.
- [ ] Run PASS (kubeconform on 1.36, 1.37). Commit `feat(engine): render the engine workload with probes, hardening, and a derived drain window`.
- **Acceptance:** H11, H12 (static), H10 (probe paths), H18 (probe settings and metrics Service, static), F2, F20, F22, F23, F24, F30 (static half).

### Task 4: Model cache and seed (test-first)

**Tests:** `test_seed.py` T-K8S-19..21; `test_render.py` T-K8S-14. **Creates:** `seed/seed.py`, `seed/Dockerfile`, `templates/model-cache.yaml`, `templates/seed-job.yaml`.

- [ ] Write tests: seed copies `/payload/<id>/<version>` to `/models/<id>/<version>`, recomputes sha256 against `payload.sha256`, then `chmod -R a-w`; a wrong checksum leaves no directory (F6); a second run with identical bytes is a no-op and with different bytes is `exists_differs`; log lines are valid JSON, at most 2 KiB, contain no path. Run: FAIL.
- [ ] Implement `seed.py` (standard library only, at most 200 lines) and the pre-install/pre-upgrade hook Job with `backoffLimit: 0`, deletion policy `before-hook-creation`.
- [ ] Run PASS. Commit `feat(engine): seed a verified read-only model cache before each release`.
- **Acceptance:** H13, F6, F17.

### Task 5: Autoscaling templates and the fleet gates (test-first)

**Tests:** `test_render.py` T-K8S-10, 11; `test_thresholds.py` T-K8S-75, 76. **Creates:** `templates/{scaledobject.yaml,interceptorroute.yaml,analysis.yaml,servicemonitor.yaml}`, `tools/torviello_deploy/thresholds.py` (`t_cold_k8s(t_cold_plan2: float) -> float`, `t_scale_out(t_pod_start: float) -> float`, `t_rollback() -> float`, `t_bad_frac() -> float`, `t_zero(replicas: int) -> float`).

- [ ] Write T-K8S-75 and T-K8S-76 first: the rendered AnalysisTemplate has `interval: 5s` and `failureLimit: 1`, the ServiceMonitor `interval: 5s`, the ScaledObject `pollingInterval: 5`; `t_rollback() == 30`, `t_bad_frac() == 0.006`, `t_scale_out(20) == 90`, `t_scale_out(10) == 78`, `t_scale_out(25) == 90` (the ceiling), each computed again by hand in the test from the table constants. Run: FAIL.

- [ ] Write T-K8S-10 (F1, F21) and T-K8S-11 (for N entries of `engine.serveModels` there are exactly 3N Prometheus triggers, each with the right `model_id` label and `ignoreNullValues: "true"`: `avg_over_time(sum(model_queue_depth{model_id="<id>"})[30s:5s])` `AverageValue` `T_QDEPTH`; `avg_over_time(sum(model_inflight{model_id="<id>"})[30s:5s])` `AverageValue` 75% of `engine.modelLimits.<id>.permits`; `histogram_quantile(0.95, sum by (le) (rate(model_queue_wait_ms_bucket{model_id="<id>"}[30s])))` `Value` `T_QWAIT_MS` = 250 (milliseconds; was 0.25 on a seconds series). The 30 s windows are `T_QSUSTAIN` (a part of `T_SCALE_OUT`), the 5 s subquery step is `T_SCRAPE`. Also asserted: `T_QDEPTH` is at most the model's `queueDepth`, and `T_QWAIT_MS` is below its `queueWaitMs`). Run: FAIL.
- [ ] Implement: `ScaledObject` (`minReplicaCount: 0`, `pollingInterval: 5`, `cooldownPeriod: idleSeconds`, HPA `scaleDown.stabilizationWindowSeconds: 300`), `InterceptorRoute` (`http.keda.sh/v1beta1`; `target` the Service, `scalingMetric.concurrency.targetValue`, `coldStart.maxPendingRequests`, `timeouts.readiness` = 30 s, the cap of `T_COLD_K8S`, which also gives `T_FAILFAST` = 32 s), plus an `external-push` trigger naming it (Q1/Q3 answers fix exact fields); the failing template for `maxReplicas > 1` unless `fleet.sharedState.enabled`, `fleet.sharedState.databaseUrlSecret` and `fleet.sharedState.rateLimitStore: database` are all set (F1, F21).
- [ ] Run PASS. Commit `feat(engine): scale each model on queue pressure and to zero through the HTTP add-on`.
- **Acceptance:** H5 (static, derivation), H7 (static, derivation), H16 (gate), H18 (interceptor timeout, static), F1, F21, F28 (static half).

### Task 6: Observability artefacts (test-first)

**Tests:** `test_slo.py` T-K8S-22..24, 79, `test_observability.py` T-K8S-25, 26. **Creates:** `observability/slo.yaml`, `slo.py` (`render(slo: dict) -> str`, `burn_threshold(burn: float, budget: float) -> float`), `alerts/torviello.rules.yaml` (generated), `dashboards/torviello-fleet.json`, `templates/{prometheusrule.yaml,dashboard.yaml}`.

- [ ] Write the burn table as literals computed by hand in the test (share no code with `slo.py`: availability 0.072, 0.030, 0.005; latency 0.144, 0.06, 0.01); T-K8S-24 runs `promtool test rules` on a series whose ratios sit just above and below each threshold, and on synthetic fire-and-resolve series for the three new alerts (`shared_store_up` 0 for 2 m then 1; `replica_live` 2 against 3 scraped targets for 4 m then 3; `model_loads_total{reason="reload"}` rising 1 per 15 s for 6 m then flat, resolving after the 5 m range empties) and for the restated `TorvielloQueueSaturated` (queue 9 of limit 10 fires, 7 of 10 does not; permits full with a rising `model_shed_total` fires); T-K8S-79 feeds the H20 incident (40% slow from t0) and requires the alert pending at 21.6 min and firing at 23.6 min within one evaluation interval and no page for the 10% incident, both times written as literals in the test; T-K8S-25 asserts panels: replicas by state, per-model queue depth (`model_queue_depth`), in-flight (`model_inflight`), queue wait p95 (`model_queue_wait_ms`, ms), queue and permit saturation (`model_queue_depth / model_queue_limit`, `model_inflight / model_permits_limit`), sheds and admissions (`model_shed_total`, `model_admitted_total`), model loads by reason (`model_loads_total`, so eviction thrash is visible), shared store up and live replicas (`shared_store_up`, `replica_live`), request rate by status, error ratio, latency p50/p95/p99, cold-start duration, SLO burn, rollout phase; T-K8S-26 (cluster) asserts each metric name in each rule expression and each dashboard query exists in a real Prometheus after a short run, and that every dashboard query returns at least one series through Grafana's `/api/ds/query`. Run: FAIL.
- [ ] Implement the generator and files (the twelve alerts of the catalogue), with `runbook_url` annotations and `severity` labels (the runbook sections they point to are written and tested in Task 11).
- [ ] Run PASS. Commit `feat(engine): publish the fleet dashboard, alert rules, and SLO definitions`.
- **Acceptance:** H15, H20, F14, F16, F29 (the old 0.72 latency threshold makes T-K8S-22 and T-K8S-79 fail).

### Task 7: Driver core (test-first)

**Tests:** `test_budget.py`, `test_thresholds.py` (T-K8S-77, 83), `test_loadgen.py` (T-K8S-78, 90), `test_status.py`, `test_cluster.py`, `test_prom.py`, `test_cli.py` (T-K8S-91). **Creates:** `budget.py` (`freeze(path, name, observed, ceiling) -> float`), `status.py` (`compute(proof_log: Path) -> State`, `State` in `PLANNED|WIP|KIND_PROVEN|DONE`, plus the ids still missing), `loadgen.py` (`run_k6(script, env) -> K6Result`, `crosscheck(client, interceptor, engine, tol) -> list[str]`, `noise_gate(a: list[float], b: list[float], band=(0.97, 1.03)) -> GateResult`, `window_start(db_now_epoch: float, host_now_epoch: float, window_s: int = 60, lead_s: float = 1.0) -> float`, `run_is_void(start_db_epoch: float, end_db_epoch: float, window_s: int = 60) -> bool`), `cluster.py` (`up()`, `down()`, `load_guard(max_ratio=2.0)`, `watch_replicas()`), `prom.py` (`query_range()`, `series_names()`), `cli.py` (exit codes: 0 ok, 2 preflight, 3 render/lint/image guard, 4 schema, 5 hypothesis falsified, 6 infrastructure error or a gate void 3 times, 7 KIND-PROVEN: cloud proof outstanding).

- [ ] Write the tests (T-K8S-27..34, 77, 78, 81, 83, 90) including: second `freeze` raises; a value above the ceiling raises (never raises the ceiling); `t_cold_k8s` returns `min(t_cold + 8, 30)` for plan 2 values 4, 10 and 25 (12, 18, 30) and `freeze` refuses a first-run observation above that ceiling (T-K8S-83); `t_zero(1) == 180` and `t_zero(3) == 480` built from the pre-registered constants `W_HPA` = 300 and `T_IDLE_K8S` = 120, while a render test asserts the chart's defaults equal those constants, so a values override such as F32 changes the system and never the bound (T-K8S-77); `crosscheck` returns exactly one difference for a client count one below the interceptor (F13); `noise_gate` returns `void` for ratio 0.96 and 1.04 and `pass` for 0.97 and 1.03, and refuses fewer than 1,000 samples per side (T-K8S-78); `window_start` returns a host time that lands at second 1 of a database window despite a 3.7 s clock offset, and `run_is_void` is true when the run crosses a boundary (T-K8S-90); `status.compute` returns KIND_PROVEN for a log with H1..H20 on kind and no cloud ids, WIP for a log missing one kind hypothesis, DONE only with H1, H2, H6, H7 and `T_COLD_CLOUD` cloud ids, and `cli status` exits 7 for KIND_PROVEN (T-K8S-81); `cluster.up` refuses a non-kind context; the load guard refuses at load above 2x cores. Run: FAIL.
- [ ] Implement each at most 300 lines; `up()` writes a kind config with a labelled node and an extra port mapping for the interceptor proxy.
- [ ] Run PASS. Commit `feat(engine): add the deploy driver with frozen budgets, a noise gate, and a computed proof status`.
- **Acceptance:** H17, H5 (gate logic), H16 (window logic), F13, F27 (unit half), F31.

### Task 8: Scale proofs (test-first)

**Tests:** `e2e/test_cold_start.py`, `test_cycle.py`, `test_scale_out.py`, `test_shared_state.py`. **Creates:** the matching scenario modules and `k6/{cold.js,ramp.js,steady.js,step.js}`.

- [ ] Write T-K8S-40..44, 62, 63 against `values-e2e.yaml` (`fleet.sharedState` on, pointing at the in-cluster Postgres 16 that the driver installs first, so every multi-replica scenario runs on the plan 3 contract; the cold path includes migration check, replica registration, and model warm-up, so `T_COLD_K8S` is judged with them included); each scenario first asserts its own precondition (for example 0 pods, or exactly 1 or 3 replicas for H3) so it cannot pass vacuously. T-K8S-42 runs 5 trials from 1 replica and 5 from 3; T-K8S-44 runs the 7 paired runs with the A/A gate first. Run on a cluster without the chart: FAIL.
- [ ] Install the chart with the real image, run, fix defects found in chart or driver (not thresholds). F9 (`idleSeconds` raised), F12 (target 10000), F19 (shared state off), F27 (noise injected into the A/A baseline), F32 (HPA window 900 s) must each turn their test red; record the red run id.
- [ ] Run PASS. Commit `test(engine): prove cold start, zero-loss scaling, scale-out, and no flapping on kind`.
- **Acceptance:** H1, H2, H3, H4, H5, H16, F9, F12, F18, F19, F27, F32.

### Task 9: Release and disruption proofs (test-first)

**Tests:** `e2e/test_release.py`, `test_disruption.py`, `test_probes.py`, `test_hardening.py`, `test_readiness.py`. **Creates:** scenario modules (including `scenarios/readiness.py`), `fixtures/make_bad_model.py`, `fixtures/block-postgres.yaml`, `k6/{release.js,drain.js,outage.js}`.

- [ ] Write T-K8S-45..52, 64, 73, 74. T-K8S-46 asserts abort within 30 s, canary pod out of the endpoints at that moment, canary pods gone within 60 s, failed fraction at most 0.006. T-K8S-73 puts `TORCH_MODEL_WARMUP_RUNS=0` on the Deployment with `kubectl set env` (F25). T-K8S-74 stops Postgres and runs the three H18 situations. F7 (corrupt asset), F10 (`preStop` 0 and grace 5), F11 (readiness path `/health/live`), F25 (warm-up 0 bypassing the chart), F26 (Postgres stopped), F28 (`failureLimit: 5`) must each turn their test red.
- [ ] Run, fix, PASS. Commit `test(engine): prove zero-drop rollouts, self-rollback, drain, unready isolation, and fast failure during a store outage on kind`.
- **Acceptance:** H6, H7, H8, H9, H10, H12, H18, H19, F7, F8, F10, F11, F25, F26, F28.

### Task 10: Alert proofs (test-first)

**Tests:** `e2e/test_alerts.py` T-K8S-53..61 (the nine original alerts in the order of the induction table) and T-K8S-70 (`TorvielloSharedStoreDown`), T-K8S-71 (`TorvielloReplicaMissing`), T-K8S-72 (`TorvielloEvictionThrash`).

- [ ] Write the twelve induced-condition tests, each with a 10-minute quiet control that must not fire and each asserting both the fire (within `T_ALERT_FIRE`) and the resolve (within `T_ALERT_RESOLVE`). T-K8S-70 runs with every pod unready, so it fails if the ServiceMonitor targets the ordinary Service (F30). T-K8S-71 applies `block-postgres.yaml` to one pod and resolves by deleting that pod. T-K8S-72 restarts the engine with `engine.modelIdleUnloadMs: 10000` and sends one request every 15 s. Run: FAIL.
- [ ] Run, fix, PASS; F14 (wrong label in one rule) turns exactly that test red, F30 turns T-K8S-70 red. Commit `test(engine): fire and resolve every alert rule in a real induced condition`.
- **Acceptance:** H14, F14, F30.

### Task 11: CI, docs, runbook, release job

- [ ] Write T-K8S-82 first (the runbook has a section for each of the twelve alerts and each of R1 to R6, each with symptom, query, first action, escalation; and each `runbook_url` annotation resolves to a heading); run: FAIL; then write the runbook.
- [ ] `ci.yml` (or `chart.yml` when Task 0 found `ci.yml` above 460 lines): add job `chart` (runs on every pull request: `helm lint --strict`, `kubeconform`, `pytest deploy/tests --ignore=deploy/tests/e2e -m "not cluster"`, `promtool test rules`; actions pinned by SHA with a version comment, `permissions: contents: read`; install helm/kubeconform/promtool through pinned install actions, as `ci.yml` does for mdbook and cargo-audit at `:331-348`).
- [ ] New `kubernetes-e2e.yml`: triggers `workflow_dispatch`, weekly `schedule`, and `pull_request` with `paths: [torviello-engine/deploy/**, torviello-engine/containers/**, .github/workflows/kubernetes-e2e.yml]`; own workflow because it is a long, heavy job; scenario groups (cold start and cycle; scale-out; release and disruption; probes, hardening and readiness; alerts; shared state) are separate jobs, each with its own kind cluster and `timeout-minutes: 120` (NFR-6); the `cloud` marker is never run in CI (it needs the owner's P8 kubeconfig); `E2E_OIDC_SIGNING_KEY` read only on non-fork runs.
- [ ] `release.yml`: add job `helm-chart` (package, `helm push` to `oci://ghcr.io/evint/charts`, cosign sign by digest) and the `torchscript` image variant in the container matrix, guarded to release tags; not executed in this run. Update the comment at `:148-150`.
- [ ] Docs (P7): replace `DEPLOYMENT.md:80-81` with the supported Kubernetes path and an honest beta note; fix the dead link at `:86` to the runbook; link the chart in `SUMMARY.md`; align `SLO.md` with `slo.yaml` (latency objective restated as 99% under 250 ms, which implies its p95 line); write the runbook (twelve alert sections and R1 to R6, from the combined readiness table).
- [ ] `justfile`: `deploy-check` recipe (the unit tests, no cluster).
- [ ] Commit `docs(engine): support Kubernetes and publish the fleet runbook` and `ci: validate the chart on every pull request and prove the fleet on kind`.
- **Acceptance:** H11, FR-13, FR-16 (runbook entries, T-K8S-82); the CI jobs are green after the push the owner approves.

### Task 12: First real run, freeze, cloud proof, and proof log

**Tests:** `e2e/test_cloud.py` T-K8S-88, 89 (marker `cloud`); `test_status.py` T-K8S-81. **Creates:** `scenarios/cloud.py`.

- [ ] Write T-K8S-88 (H1, H2, H6, H7 against the P8 namespace through its Ingress or Gateway class with the thresholds of the kind phase unchanged; `T_COLD_K8S` judged with the image already on the node) and T-K8S-89 (10 trials with the image evicted from the node before each, judged against the 60 s ceiling of `T_COLD_CLOUD`). Run without a kubeconfig: FAIL (preflight exit 2).
- [ ] **Kind phase.** Run the full e2e once on a quiet host. Every H1..H20 is judged: H1 against the ceiling `min(plan 2's T_COLD + 8 s, 30 s)` for its first 50 trials. `budget.py` then freezes `T_COLD_K8S` into `deploy/budgets/cold-start.json` as `min(ceiling, ceil(1.5 x slowest))`; it refuses a value above the ceiling. A first run above the ceiling is a FAILED H1 reported with its log; the ceiling is never raised.
- [ ] Run again; every hypothesis must pass against the frozen file. Write `proof-log.jsonl` with run ids. `torviello-deploy status` now prints 🧪 KIND-PROVEN (exit 7). That is not done.
- [ ] **Cloud phase (required for DONE).** On the P8 cluster run H1, H2, H6, H7 (T-K8S-88) and the 10 pull-inclusive trials (T-K8S-89) with the same thresholds; freeze `T_COLD_CLOUD` (ceiling 60 s, judged first); tear the proof namespace down. Any failure leaves the state at KIND-PROVEN and the report says NOT DONE with the failing proof and its log.
- [ ] `torviello-deploy status` prints ✅ DONE only now (F31 removes the cloud ids and must flip it back to KIND-PROVEN). Update the Status line of this plan to DONE with the files that landed.
- [ ] Commit `docs(engine): record the Kubernetes fleet proofs and frozen cold-start budget`.
- **Acceptance:** on kind: H1, H2, H3, H4, H5, H6, H7, H8, H9, H10, H11, H12, H13, H14, H15, H16, H17, H18, H19, H20; on the real cluster: H1, H2, H6, H7 and `T_COLD_CLOUD`; F31.

## Rollout and rollback

This plan's own change is additive (new directory, new workflows, a Dockerfile fix) and has a flag by construction: the chart is opt-in, so nothing is deployed until the owner installs it. Rollback of the change is a revert of its commits. Rollback of a fleet release made with the chart is automatic in canary mode (H7: Rollout `Degraded`, `TorvielloRolloutAborted`) and manual with `kubectl argo rollouts abort torviello` or `helm rollback torviello`; the observable triggers are `TorvielloRolloutAborted`, `TorvielloAvailabilityFastBurn` and `TorvielloModelNotReady`. Hand-offs outside the repo, all supplied before execution by the preflight gate: P5 (JWKS host and key), P8 (the real cluster, required for DONE), P11 (the four tickets `TICKET-P4-1` to `TICKET-P4-4`). Publishing the chart and the `torchscript` image is performed by the `release.yml` jobs when the owner tags a release (exact content named there); it is not part of this plan's run and this plan does not run it.

# Part 2: test specification

Python 3.12, `pytest`, run with `uv run --project torviello-engine/deploy pytest`. Markers: `cluster` (needs kind), `e2e` (long). Helpers in `deploy/tests/support.py` (at most 150 lines): `chart_values(**overrides) -> dict`, `fleet(values) -> Fleet` (installs, yields `base_url`, `namespace`, cleans up), `k6(script, **env) -> K6Result` (`.reqs`, `.non_2xx`, `.conn_errors`, `.p99_ms`), `prom(query) -> list`, `pods(selector) -> list`, `wait_zero(timeout) -> float`.

`test_values_schema.py`
- `T-K8S-01 schema_accepts_defaults_and_rejects_unsafe_keys`: default values validate; F2, F3, F4, F5, F17 each fail with the key path in the message.

`test_render.py`
- `T-K8S-02 kubeconform_clean_on_1_36_and_1_37`: default, canary, dev, GPU-key values; summary shows 0 invalid, 0 errors, 0 skipped.
- `T-K8S-03 helm_lint_strict_has_no_warnings`.
- `T-K8S-04 probes_use_live_and_ready_paths`: liveness `/health/live`; startup and readiness `/health/ready` (plan 2 C2-8); readiness `periodSeconds` 2, `failureThreshold` 1, `successThreshold` 1 (the basis of `T_STORE_OUT` and `T_STORE_BACK`).
- `T-K8S-05 pod_security_is_nonroot_readonly`: uid 10001, `readOnlyRootFilesystem`, `allowPrivilegeEscalation: false`, `drop: [ALL]`, `RuntimeDefault`.
- `T-K8S-06 secrets_only_by_reference`: no value of any `[secrets].variables` name in a ConfigMap; env uses `secretKeyRef`.
- `T-K8S-07 grace_period_is_derived`: equals `5 + ceil(shutdown_timeout_ms/1000) + 10` for three `engine.shutdownTimeoutMs` values; unchanged when `engine.shutdownDrainGraceMs` changes (it is inside the timeout, plan 2 D8).
- `T-K8S-08 pdb_and_resources_present`.
- `T-K8S-09 gpu_extension_keys_reach_the_pod_spec`: `nodeSelector`, `tolerations`, `affinity`, `runtimeClassName`, extra limits appear verbatim; `runtimeClassName` absent when empty.
- `T-K8S-10 maxreplicas_above_one_requires_shared_state` (F1, F21): each of `enabled`, `databaseUrlSecret`, `rateLimitStore: database` removed in turn fails the render naming `fleet.sharedState`; the URL appears only as a `secretKeyRef`, never as a value.
- `T-K8S-11 three_triggers_per_declared_model`: N = 1, 2, 3 entries in `engine.serveModels` give 3N triggers with correct `model_id`; query strings use `model_queue_depth`, `model_inflight`, `model_queue_wait_ms` and no `torviello_model_` name, with the 30 s sustain windows (`[30s:5s]`, `[30s]`); the wait target is 250 (milliseconds) and below `queueWaitMs`; `T_QDEPTH` is at most `queueDepth`.
- `T-K8S-12 rollout_mode_switch`: rolling renders a Deployment only; canary a Rollout only.
- `T-K8S-13 chart_env_names_exist_in_config_rs`: every `TORCH_*` in the rendered chart (including the plan 2 and plan 3 names, which live in `src/config/*.rs` once those plans are merged, X2) is in the set scraped from `src/config.rs` and `src/config/*.rs`; every key of `engine.configFile` examples exists in the engine's config schema (`services/engine/api/contracts/schema.json`).
- `T-K8S-14 model_cache_mounts_are_readonly` (F17).
- `T-K8S-65 gpu_limits_selectors_affinity_and_image_tag_render`: with `deploy/tests/fixtures/values-gpu.yaml`, the Deployment (and the Rollout in canary mode) has `resources.limits."nvidia.com/gpu"`, `nodeSelector`, `tolerations`, `affinity`, and the image tag ending `-cuda13`; no DaemonSet anywhere in the render.
- `T-K8S-85 runtime_class_name_renders_only_when_set`: `scheduling.runtimeClassName: nvidia` appears as `runtimeClassName: nvidia` in the pod spec in both modes; empty value omits the key.
- `T-K8S-86 driver_capabilities_env_renders_with_a_gpu_limit` (F20): with a GPU limit, env `NVIDIA_DRIVER_CAPABILITIES=compute,utility` (the default), a custom value containing `utility` is passed through, a value without `utility` is rejected by the schema; with no GPU limit the env is absent.
- `T-K8S-87 mounted_config_file_and_fallback_render`: a non-empty `engine.configFile` (`[accelerators] cuda = true`) becomes a ConfigMap mounted read-only at `/etc/torviello/config.toml` with `TORCH_CONFIG` pointing at it; `engine.acceleratorFallback` `fail` and `cpu` each render `TORCH_ACCELERATOR_FALLBACK`; an empty `engine.configFile` sets no `TORCH_CONFIG` (the image's own `gpu.toml` applies).
- `T-K8S-80 metrics_service_publishes_unready_addresses`: the rendered `<fullname>-metrics` Service is headless with `publishNotReadyAddresses: true`, and the ServiceMonitor selects it and only it (F30); the ordinary Service does not publish unready addresses.
- `T-K8S-66 startup_budget_covers_twice_cold_3`: rendered `failureThreshold x periodSeconds` is at least 120 and at least 2 x plan 2's `T_COLD_3` read from plan 2's `tests/fixtures/cold_start_budget.json` (the test fails, never skips, when the file is absent).
- `T-K8S-67 replica_id_is_the_pod_name`: `TORCH_REPLICA_ID` is a `fieldRef` to `metadata.name` in both modes; a values override of it is rejected by the schema.
- `T-K8S-68 drain_keys_are_consistent` (F22, F23, F24): drain grace below the timeout, lease at least 3 x heartbeat, list length at most `maxLoadedModels`, warm-up at least 1 with models, idle unload at least the sweep period; grace period arithmetic with the grace inside the timeout.
- `T-K8S-69 engine_contract_names_exist` (no cluster): greps the merged `torviello-engine/services/engine/src` (including `src/config/*.rs`) and `Cargo.toml` for every name in tables C2 (including `model_queue_limit` and `model_permits_limit`) and C3 (list in `deploy/PREREQUISITES.yaml`, `engine_contract:`); removing one name from a copy of the source makes it fail.

`test_dockerfile.py`
- `T-K8S-15 toolchain_matches_ci_pin` (F15): parse `Dockerfile` `ARG RUST_IMAGE` and the coverage job's `toolchain:`.
- `T-K8S-16 every_workspace_member_is_copied`.
- `T-K8S-17 uid_is_numeric_and_pinned`.
- `T-K8S-18 torchscript_variant_ships_libtorch`: also asserts every variant's default `CARGO_FEATURES` contains `postgres`.

`test_seed.py`
- `T-K8S-19 seed_verifies_checksum_and_locks_the_version` (F6).
- `T-K8S-20 seed_is_idempotent`.
- `T-K8S-21 seed_logs_are_json_small_and_pathless`.

`test_slo.py`
- `T-K8S-22 burn_table_matches_hand_computed_values`: literals 0.072, 0.030, 0.005 and 0.144, 0.06, 0.01; budgets 0.005 and 0.01 (the old 0.72, 0.30, 0.05 and budget 0.05 are asserted absent, F29).
- `T-K8S-23 committed_rules_equal_generated_rules`.
- `T-K8S-24 promtool_agrees_with_slo_maths_and_new_alerts_fire_and_resolve`: ratios at 0.99x and 1.01x of each threshold; synthetic fire-and-resolve series for `TorvielloSharedStoreDown`, `TorvielloReplicaMissing`, `TorvielloEvictionThrash` and the restated `TorvielloQueueSaturated` (queue 9 of 10 fires, 7 of 10 does not).
- `T-K8S-79 latency_page_fires_at_21_6_minutes_in_the_worked_incident`: the H20 series; the condition is true at 1,296 s, the alert is pending from then and firing at 1,416 s (`for: 2m`) within one 30 s evaluation interval, and not pending before 1,296 s; the 10% incident never pages.

`test_observability.py`
- `T-K8S-25 dashboard_has_required_panels` and valid JSON, unique uid `torviello-fleet`.
- `T-K8S-26 every_series_exists_in_a_real_scrape` (`cluster`; F14, F16): rule and dashboard series against Prometheus, dashboard queries through Grafana's API return at least one series.

`test_budget.py`
- `T-K8S-27 freeze_writes_once_and_refuses_edit`.
- `T-K8S-28 freeze_never_exceeds_ceiling`.

`test_thresholds.py`
- `T-K8S-75 canary_bounds_are_derived_from_each_other`: `t_rollback() == 1.5 x (5 + 5 + 5 + 5) == 30`; `t_bad_frac() == 1.2 x 0.10 x 30 / 600 == 0.006`; worst-case fraction at the limit is 0.005 and strictly below `t_bad_frac()` by at least 20%; the old pair (60 s, 1.0%) is shown to have zero margin; the rendered AnalysisTemplate carries `interval: 5s`, `failureLimit: 1` (F28).
- `T-K8S-76 scale_out_budget_is_the_sum_of_its_parts`: `t_scale_out(p) == min(90, 1.2 x (5 + 5 + 15 + 30 + p))` for p = 10, 20, 25 (78, 90, 90); the ServiceMonitor and ScaledObject intervals rendered by the chart equal the 5 s used in the sum; p above 20 s is reported infeasible.
- `T-K8S-77 zero_bounds_use_the_pre_registered_windows`: `t_zero(1) == 180`, `t_zero(3) == 480`; the chart's rendered defaults equal `W_HPA` = 300 and `T_IDLE_K8S` = 120 for the e2e values (an override such as F32 changes the system, not the bound).
- `T-K8S-83 cold_ceiling_is_derived_from_plan_2`: `t_cold_k8s` for plan 2 values 4, 10 and 25 gives 12, 18 and 30; reads plan 2's `tests/fixtures/cold_start_budget.json` and fails (never skips) when it is absent; `budget.freeze` refuses a first-run slowest value above the ceiling.

`test_loadgen.py`
- `T-K8S-29 k6_summary_counts_status_and_resets`: runs real k6 against a local HTTP server returning 200, 500, and a reset; counts are exact.
- `T-K8S-30 crosscheck_detects_a_one_request_difference` (F13).
- `T-K8S-78 noise_gate_voids_outside_the_band_and_needs_samples` (F27): ratios 0.96 and 1.04 are void, 0.97 and 1.03 pass, fewer than 1,000 samples per side is refused, three consecutive voids return exit 6.
- `T-K8S-90 rate_window_start_and_void_detection` (H16): `window_start` lands the first request at second 1 of a database-clock window given a 3.7 s host offset; `run_is_void` is true for a run that crosses a boundary and false for one that ends 29 s later.

`test_status.py`
- `T-K8S-81 kind_alone_is_never_done` (F31): a proof log with H1..H20 on kind and no cloud ids gives KIND_PROVEN and exit 7; with H1, H2, H6, H7 and `T_COLD_CLOUD` cloud ids it gives DONE; a missing kind hypothesis gives WIP; a hand-edited Status line that disagrees fails the guard.

`test_runbook.py`
- `T-K8S-82 runbook_has_a_section_per_alert_and_per_readiness_row`: the twelve alert names and R1 to R6 each have a heading with symptom, query, first action and escalation; every `runbook_url` resolves to a heading.

`test_cluster.py`
- `T-K8S-31 up_and_down_leave_nothing_behind` (`cluster`).
- `T-K8S-32 load_guard_refuses_when_busy`.
- `T-K8S-33 refuses_a_non_kind_context`.

`test_prom.py`
- `T-K8S-34 query_range_reads_real_prometheus` (`cluster`).

`test_cli.py`
- `T-K8S-91 cli_exit_codes_match_the_matrix`: F1 gives 3, F2 gives 4, a falsified hypothesis gives 5, three voided gates give 6, `status` on a KIND_PROVEN log gives 7 (F31).

`e2e/` (all `cluster`, `e2e`; each begins by asserting its precondition and writes `hypothesis_result` lines):
- `T-K8S-40 cold_start_fifty_trials`: before each trial `pods([]) == []` and the scale target is 0; k6 `cold.js` posts the fixed image; asserts status 200, top-1 label equals the offline label, `elapsed <= min(plan 2's T_COLD + 8, 30)` on the first run (read from plan 2's file, T-K8S-83) and `<=` the frozen value afterwards; freezes `T_COLD_K8S` only when `deploy/budgets/cold-start.json` is absent.
- `T-K8S-41 ramp_cycle_has_no_loss`: `ramp.js` at least 10,000 requests; asserts `k6.non_2xx == 0`, `k6.conn_errors == 0`, `k6.reqs == interceptor_total`, `abs(engine_2xx - k6.reqs) / k6.reqs <= 0.005`.
- `T-K8S-42 scale_to_zero_ten_trials`: 5 trials that assert exactly 1 replica before the load ends and finish at 0 pods within `T_ZERO_1` = 180 s; 5 trials that assert 3 replicas and finish within `T_ZERO_N` = 480 s; a trial that did not start from its count is void and repeated (F9, F32).
- `T-K8S-43 no_flapping_under_steady_load`: `watch_replicas()` over 20 min, at most 1 change in any 10 min window.
- `T-K8S-44 scale_out_on_queue_depth`: A/A gate first (pooled baseline halves, p99 ratio in [0.97, 1.03], at least 1,000 samples each side, else `void` and repeat); then 7 paired runs, each with the first crossing from Prometheus to a pod ready that has served 200 within `t_scale_out(T_POD_START)` (at most 90 s); pooled `p99_scale_out / p99_baseline <= 1.5` with at least 1,000 pooled samples asserted before the verdict; any non-2xx fails (F12, F27).
- `T-K8S-45 rolling_update_has_no_failures` (F11 variant red): both modes, at least 10,000 requests, zero non-2xx and zero connection errors.
- `T-K8S-46 bad_canary_rolls_back_itself` (F8, F28): abort within 30 s with the canary pod out of the endpoints at that moment, canary pods gone within 60 s; failed fraction at most 0.006 of 15,000 requests; bad version never above 10% weight.
- `T-K8S-47 pod_delete_and_kill_under_load` (F10): (a) zero failures; (b) failures at most `inflight_at_kill + 40`, none after 5 s.
- `T-K8S-48 sigterm_drains_in_flight_work`: 8 concurrent max-batch requests return 200, termination at most `T_DRAIN_ENGINE` (20 s) and so within 30 s, no `graceful shutdown timed out`, no `drain_finished` with `outcome=timed_out`, `abandoned_requests` 0.
- `T-K8S-49 unready_model_never_receives_traffic` (F7, F11).
- `T-K8S-50 pod_runs_nonroot_with_readonly_root`: `/proc/1/status` `Uid: 10001`, write to `/` and `/models` fails.
- `T-K8S-51 sentinels_never_leak`: sentinel secret and sentinel file name absent from logs, ConfigMaps, rendered Deployment YAML.
- `T-K8S-52 seeded_cache_is_immutable_in_the_pod`.
- `T-K8S-53..61 alert_<name>_fires_and_resolves`: one per original alert in the induction table, in table order (availability fast, availability slow, latency fast, cold start slow, scale flapping, model not ready, queue saturated, at max replicas, rollout aborted); asserts firing within `T_ALERT_FIRE`, resolved within `T_ALERT_RESOLVE`, and silent through a 10 minute control window first.
- `T-K8S-70 alert_shared_store_down_fires_and_resolves` (F26, F30): Postgres scaled to 0 for 3 minutes with 3 replicas, every pod unready; `shared_store_up` is read from Prometheus for those unready pods; fires within `T_ALERT_FIRE` (1 m + 2 x 30 s + 60 s), resolves within 300 s of Postgres returning.
- `T-K8S-71 alert_replica_missing_fires_and_resolves`: `block-postgres.yaml` on one pod; the pod stays Running, `max(replica_live)` falls below the scraped target count after the lease, the alert fires within `T_ALERT_FIRE` (3 m + 2 x 30 s + 60 s); deleting the pod and waiting for the replacement to register resolves it within 300 s.
- `T-K8S-72 alert_eviction_thrash_fires_and_resolves`: `engine.modelIdleUnloadMs: 10000`, one request per 15 s for 6 minutes (the reload counter rises about 40 per 10 min); fires within `T_ALERT_FIRE`; traffic stopped, resolves within `T_ALERT_RESOLVE` = 720 s.
- `T-K8S-73 invalid_engine_setting_never_reaches_rotation` (F25, H19 R1): `kubectl set env TORCH_MODEL_WARMUP_RUNS=0` under 20 rps; asserts zero non-2xx from k6, new pods CrashLoop with exit code 2 and are never Ready, `Progressing=False` after `progressDeadlineSeconds`, and `TorvielloModelNotReady` fires.
- `T-K8S-74 store_outage_fails_fast_and_never_hangs` (F26, H18): (a) 3 replicas at 2 rps, Postgres to 0 for 60 s: every pod NotReady within 5 s, every request 503 within 32 s, none reset or 2xx or open at 37 s, `/health/ready` body names `audit_store`; (b) 0 replicas, one request: 503 within 32 s; (c) Postgres back: every pod Ready within 13 s, restart count 0 on pods that were Ready, next request 200 within `T_COLD_K8S`.
- `T-K8S-62 shared_rate_limit_across_three_pods` (F19): three valid runs in three fresh windows (first request 1 s after a database-clock boundary, `window_start`, void when `run_is_void`), 180 requests in 30 s each, accepted in plan 3's `T_RATE_TOL` = [ceil(0.98 x 60), 60] = [59, 60], `granted` from `rate_window` at most 60 and at least accepted, `engine_replica` ids equal the pod names.
- `T-K8S-63 nodeselector_places_or_pends` (F18, GPU extension point, C5-2): matching label schedules; non-matching stays Pending.
- `T-K8S-64 eviction_respects_the_pdb`: first eviction 201, second 429.

`e2e/test_cloud.py` (marker `cloud`; needs the P8 kubeconfig, fails with exit 2 without it, never skips):
- `T-K8S-88 real_cluster_proves_h1_h2_h6_h7`: the kind-phase tests T-K8S-40 (50 trials, image on node, `T_COLD_K8S`), T-K8S-41, T-K8S-45 (both modes) and T-K8S-46 run against the P8 namespace through its Ingress or Gateway class with unchanged thresholds; run ids written to the proof log with `phase: cloud`.
- `T-K8S-89 cold_start_with_image_pull_stays_under_the_cloud_ceiling`: 10 trials, the image evicted from the node before each; every trial returns 200 with the right label within the 60 s ceiling on the first run; `T_COLD_CLOUD` then frozen as `min(60, ceil(1.5 x slowest))`.

`test_mirror.py`
- `T-K8S-84 make_room_guard`: for each existing file this plan modifies, the line count after the plan's change is at most 460, or the addition lives in a new sibling file (the Task 0 measurement is read from the proof log); no new Python file is above 300 lines.
- `T-K8S-99 every_source_has_a_mirrored_test_and_no_file_exceeds_500_lines`.
