# Fleet State and Tenancy Implementation Plan

Part 1 is the plan; Part 2 is the test specification. This is plan 3 of 5 in the scale-out series (plan 1 batching/benchmark, plan 2 model lifecycle, per-model admission and the admission hooks, plan 4 Kubernetes, plan 5 CUDA own the rest).

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` or `superpowers:executing-plans`. Steps use `- [ ]` checkboxes.

**Goal:** N engine replicas behave as one service: audit and job history live in one durable store, one rate limit holds across the fleet, and every tenant gets its own rate quota, concurrency quota, priority class, and usage meter.

**Architecture:** `persistence.rs` becomes a module with two SQL dialects behind one `AuditStore` facade, chosen by the `database_url` scheme (`sqlite://` stays the default, `postgres://` selects Postgres). Replicas register in an `engine_replica` table with a database-clock heartbeat; every in-flight job row carries its `owner_replica_id`, and a job is failed as interrupted only when its owner has no live lease (never because some other replica restarted). The shared rate limit is a Postgres fixed-window counter that each replica draws from in small leases (a local atomic counter refilled off the request path), so the hot path pays a local decrement, not a database round trip. Tenant identity comes only from a verified token claim and feeds three `EntryGate` implementations that this plan registers with plan 2's `ModelAdmission` through `register_entry_gate` (`EntryStage::TenantRate`, `EntryStage::TenantConcurrency`, `EntryStage::ClassShed`, hooks in `src/runtime/admission.rs`): a per-tenant rate quota; a per-tenant concurrency permit and WebSocket session quota, carried in the `Entered` value that the response body (or the WebSocket session task) owns until the last streamed byte or the session end; and a priority-class shed read from `EntryContext.target`, the occupancy of the TARGET model's pool. A metering accumulator is flushed in batches. With tenancy enabled the pre-authentication limiter (stage 1: HTTP middleware in `api/middleware.rs`, run before authentication, NOT an `EntryGate`) stops being a global budget and becomes a per-client-address abuse guard, so the fairness limit is the tenant quota and one tenant's flood cannot consume another's budget. Replica identity is enforced at registration: a second live process with the same `replica_id` is refused at startup. Every shared-store function has a stated outage policy (closed or degraded), and every policy is proven against a real dead port.

**Tech Stack:** (verified 2026-12-10) sqlx 0.9 (`Cargo.toml:27` today: `runtime-tokio, sqlite, migrate, macros`; `Cargo.lock` pins 0.9.0, and `sqlx-postgres 0.9.0` and `sqlx-mysql 0.9.0` are already in the lockfile at lines 2981 and 2955, so `cargo audit` already scans them). Public docs for sqlx 0.9.1 on docs.rs list the feature `postgres` and the TLS features `tls-rustls-ring-webpki` (and `tls-rustls`, `tls-rustls-aws-lc-rs`, `tls-none`, among others). Rust 1.96.1 locally and for coverage; 1.100.1 in the CI clippy matrix. PostgreSQL 16 (preflight item P1 confirms).

**Spec:** none; derived from this conversation (plan 3 of 5). Written against the tree left by plans 1 and 2 (execution order P1, P2, P3, P4, P5; see Cross-plan decisions). Normative homes to extend: a new requirement ENG-024 in `torviello-engine/specifications/` (fleet state, shared limit, tenancy), a new check AC-ENG-33, `features/fleet-and-tenancy.feature`, `features/resilience-and-limits.feature`, `contracts/api-inventory.md` (rate-limit identity column, line 77-83), `contracts/events/catalog.yaml`, `contracts/openapi.yaml` (429 and 503 wording).

**Status:** 📋 PLANNED (no file has landed yet)

## What the operator does

Single node: nothing changes. No key is required and the default stays `sqlite://data/engine.db` with the in-memory limiter.

Fleet (about 10 minutes the first time, under 1 minute per added replica):
1. Provision one Postgres 16 database and a role that owns it (2 minutes). Put the URL in `TORCH_DATABASE_URL` as a secret on every replica (the engine never logs it).
2. Set on every replica: `TORCH_RATE_LIMIT_STORE=database`; optionally `TORCH_TENANCY_ENABLED=true` and a `[[tenants]]` table in the config file. Behind an ingress or load balancer, also set `abuse_guard_trusted_proxies` to the proxy's CIDR (file or `TORCH_ABUSE_GUARD_TRUSTED_PROXIES`, comma separated) so the guard sees real client addresses (2 minutes).
3. Start replicas in any order. The first one creates the schema under an advisory lock (under 5 seconds); the others wait for it and continue.
4. Check `/health/ready` is 200 on each replica and `replica_live` on `/metrics` equals the replica count (30 seconds).
5. Read usage with SQL (`SELECT tenant_id, sum(requests), sum(request_bytes+response_bytes), sum(compute_micros) FROM tenant_usage WHERE bucket_start >= ... GROUP BY 1`); no API is added.
6. Store down: replicas go not-ready (503 on `/health/ready` within 2 seconds) because audit fails closed; the limiter degrades to per-replica limits and metering buffers. Restore the store and wait under 10 seconds; no restart is needed.
7. A replica started with a `replica_id` already held by a live replica exits with code 3 within `replica_heartbeat_secs + 2` seconds and logs `replica_id_conflict`; fix the id (pod names are unique by construction) and start it again. A restart of a crashed replica with the same id needs no action (it takes the id over after at most `replica_heartbeat_secs + 1` seconds).
8. Rollback: set `TORCH_RATE_LIMIT_STORE=local` and `TORCH_TENANCY_ENABLED=false`, restart (see Rollout).

## Logging and debugging

Production runs at info (warn and error for faults); dev and staging run at debug with literal step names. Redaction: never a connection string, token, tenant id, request content, file name, or raw `sqlx` error; errors are logged as a closed `error_class` (`connect`, `timeout`, `query`, `constraint`, `closed`). Replica ids are logged (they are pod names, not content). Client addresses are never logged and never used as a metric label (the guard exports counts only).

| Event / signal | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `store_backend_selected` | info | `persistence::AuditStore::initialize` | `backend` (sqlite, postgres) | once per start |
| `replica_registered` | info | `persistence::replica` | `replica_id`, `lease_secs` | once per start |
| `replica_deregistered` | info | `AuditStore::retire` | `replica_id`, `active_jobs` | once per graceful stop |
| `job_orphan_failed` | info | `replica::sweep_orphans` | `jobs` (count), `owner` (replica id) | per sweep that changed rows |
| `shared_store_degraded` | warn | `store::breaker` | `function`, `error_class` | on transition, plus at most 1 per 10 s per function |
| `shared_store_recovered` | info | `store::breaker` | `function`, `down_ms` | on transition |
| `metering_flush_failed` | warn | `tenancy::meter` | `error_class`, `buffered_rows` | at most 1 per 10 s |
| `metering_dropped` | error | `tenancy::meter` | `rows` | on buffer overflow, at most 1 per 10 s |
| `replica_id_conflict` | error | `persistence::replica::register`, heartbeat | `replica_id`, `phase` (register, heartbeat) | once, then exit code 3 |
| `replica_id_takeover` | info | `persistence::replica::register` | `replica_id`, `reason` (stale, dead_instance), `failed_jobs` | once per start that took an id over |
| `abuse_guard_overflow` | warn | `ratelimit::guard` | `tracked` | on transition into overflow, at most 1 per 60 s |
| `global_limit_superseded` | info | `server::start` | `abuse_guard_per_minute` | once per start with tenancy enabled |
| `job_history_failed` (existing, `History::save` in `acquisition/history.rs`, line 25, re-locate by symbol) | warn | `History::save` | unchanged | unchanged |
| `audit_completion_failed` (existing, `fn finish_audit` in `api/mod.rs`, line 428, re-locate by symbol) | error | `finish_audit` | unchanged | unchanged |
| metrics | metric | `observability/fleet.rs` | see below | per request or per tick |

Metrics (all on `/metrics`; tenant labels are bounded: only tenants listed in `[[tenants]]` get their own label value, every other tenant is `other`, and at most 256 tenants may be listed):
- `rate_limit_decisions_total{scope="global|tenant",source="shared|local",outcome="allowed|limited"}`
- `rate_limit_store_seconds` (histogram, one observation per lease grant round trip)
- `rate_limit_sync_refills_total` (requests that had to wait for a grant because the prefetch lagged)
- `shared_store_up` (gauge 1/0), `shared_store_degraded_total{function="rate_limit|audit|job_history|metering|heartbeat|sweep"}`
- `tenant_requests_total{tenant,outcome="ok|limited_rate|limited_concurrency|limited_ws|shed_class|error"}`, `tenant_in_flight{tenant}` (counts a request until its last response byte, so a stream counts while it streams), `tenant_ws_sessions{tenant}` (gauge, open sessions on this replica)
- `abuse_guard_decisions_total{outcome="allowed|limited|overflow"}`, `abuse_guard_tracked_addresses` (gauge)
- `tenant_admission_total{class="interactive|standard|batch",outcome="admitted|shed"}`
- `metering_flush_total{outcome="ok|failed"}`, `metering_buffered_rows`, `metering_dropped_total`
- `replica_live` (gauge), `replica_id_conflicts_total`, `job_recovery_total{kind="startup|orphan"}`, `db_backend_info{backend}` (gauge 1)

Alert rules (hand-off, not in repo): `shared_store_up == 0` for 30 s pages; `increase(metering_dropped_total[5m]) > 0` pages; `replica_live` below the replica count for 2 minutes warns; `increase(replica_id_conflicts_total[5m]) > 0` pages (a deployment is starting duplicate ids); `rate_limit_sync_refills_total / requests > 0.001` warns that the lease size is too small. Operator runbook: store down, see step 6 above; orphaned jobs, wait `replica_lease_secs + replica_heartbeat_secs` (25 s by default) and re-read job status. Every event and metric has a test (T-FLT-80 to T-FLT-93, T-FLT-97, T-FLT-98). Log schema: one JSON object per line with `event`, `level`, `ts` and the listed fields only; no free text; each line at most 512 bytes (asserted).

## Scope

In: Postgres as a second backend with migrations, purge, size cap, and crash recovery; replica registry, the job ownership lease, and enforced replica id uniqueness; the shared fixed-window limiter; the per-client-address abuse guard that replaces the global pre-auth budget when tenancy is on; tenant resolution, rate and concurrency quotas (the concurrency permit held until the last streamed byte), a per-tenant WebSocket session quota, priority classes, usage metering; the per-function outage policy; the statement and proof of a read-only root filesystem; metrics, logs, contracts, CI service container.

Out (by design, with reasons):
- **Benchmark, batching** (plan 1) and **model lifecycle, per-model admission, and the admission and readiness hooks** (plan 2): the composition rule below fixes the boundary.
- **Kubernetes, Helm, KEDA** (plan 4) and **CUDA** (plan 5).
- **Per-tenant model allow-lists, billing exports, a usage HTTP API**: usage is SQL-readable; an API is a separate contract change. By-design limit `TICKET-P3-4`.
- **Redis**: rejected below; no second service in the fleet.
- **A durable meter across `kill -9`**: metering accumulates in memory and flushes every `metering_flush_secs`; a hard kill loses at most that interval (bound `T_FLUSH_LOSS`). A write-ahead file would need local writable state, which this plan forbids (FR-25). By-design limit `TICKET-P3-1`.
- **A sliding-window limiter**: the fixed window allows at most `2L` in any 60 s span straddling a boundary, never more than `L` per window. By-design limit `TICKET-P3-2`.
- **Mixed-version fleets**: an older binary on a shared Postgres is unsupported (it applies the old unconditional recovery rule). By-design limit `TICKET-P3-3`.

(Streaming concurrency release and per-tenant WebSocket sessions were limits in the first draft; they are now implemented: FR-22, FR-23, H10b, H10c.)

### Stack and versions

| Component | Version | Why |
|---|---|---|
| sqlx | 0.9 (`postgres`, `tls-rustls-ring-webpki` added) | already the SQLite driver; one pool and migrator API for both |
| PostgreSQL | 16 (CI `postgres:16` service; owner confirms) | `ON CONFLICT`, `RETURNING`, advisory locks, `clock_timestamp()`, `make_interval`: all available since 9.5 and 10, so no version-specific feature |
| `psql` client | 16 | independent counting in tests only (shares no code with the engine) |
| New runtime crates | none | no Redis client, no pool crate |

Feature wiring: `postgres = ["persistence", "sqlx/postgres", "sqlx/tls-rustls-ring-webpki"]`, added to `full`. `persistence` alone stays SQLite-only. A `postgres://` URL on a build without the feature is a config error (F3).

### Gaps this plan closes

1. Audit and job history are per-replica SQLite files, so a fleet has N disjoint histories (`AuditStore::initialize` in `persistence.rs`, line 75, re-locate by symbol; one file per `sqlite://` URL).
2. `recover_interrupted` fails every active job in the table (`fn recover_interrupted` in `persistence.rs`, line 277, re-locate by symbol; no owner filter): with a shared store, one restart would mark every live peer's downloads interrupted.
3. The limiter is a per-process fixed window (`RateLimiter::check` in `security.rs`, line 70, re-locate by symbol; `Arc<Mutex<RateLimiter>>` is `AppState.rate`): N replicas allow N times `rate_limit_per_minute`.
4. The limiter runs before authentication and keys on nothing (`async fn authorize_request` in `api/mod.rs` locks `state.rate` and calls `limiter.check()` at lines 243-250, then calls `authenticate_request` at line 253, re-locate by symbol; plan 2's Task 1 moves this middleware to `api/middleware.rs`, and stage 1 stays there as middleware, it is not an `EntryGate`), so one noisy caller exhausts the single global budget and every other tenant gets 429. A tenant quota placed after authentication cannot fix this: the starved request never reaches it. Closed by FR-21: with tenancy on, stage 1 is keyed per client address and the fairness limit is the tenant quota.
5. `Principal` carries `org_id` and `jti` but no tenant concept for quotas or metering (`struct Principal` in `auth.rs`, line 29, re-locate by symbol); local tokens set `org_id: None` (`fn verify_local_token` in `auth.rs`, the `Principal` literal at line 347, re-locate by symbol).
6. `audit_event` has no tenant or replica column, and an audit store fault returns 500, not a retryable 503 (`AuditStore::begin` in `persistence.rs`, line 168, maps any query error to `Internal` at line 185 while an uninitialized store returns `Unavailable` at line 169; re-locate by symbol).
7. `api/mod.rs` was 497 lines and `config.rs` 493 at commit f32e9cd8 (plan 2's Task 1 moves the middleware to `api/middleware.rs`; plans 1 and 2 change the rest, so the real numbers come from `wc -l` in Task 1): any addition breaks the 500-line rule (CQ-02) unless code moves out first. Task 1 re-measures every file this plan grows and extracts until each is at most 460 lines.
8. Replica id uniqueness is "the operator's duty and not detectable", and `/tts/stream` and `/ws/*` escape every concurrency bound after the response headers or the 101 (FR-14 cannot honestly claim a fleet bound while they do). Closed by FR-22 to FR-24.

## Alternatives considered

Shared limiter store:

| Option | Verdict |
|---|---|
| Redis (`INCR` with expiry, or a Lua token bucket) | Rejected: a second stateful service for every deployment, a new client crate under `cargo audit`, and a second failure domain. Its one advantage, sub-millisecond per-request round trips, is not needed once the hot path is local (leasing). |
| Postgres counter, one `UPDATE` per request | Rejected: one database round trip (about 0.3 to 1 ms on loopback, more over a network) in every request's path and a hot-row lock shared by the fleet; cannot meet the p99 ceiling with a remote database. |
| **Postgres counter drawn in leases, prefetched off the hot path** | **Chosen:** no new service (Postgres is already required for shared audit), no new crate, hot path is one atomic decrement, and the shared counter makes the cap exact: the database never grants more than `L` tokens per window. Cost: tokens leased to a replica but unused at window end are lost (bounded by `replicas x lease_size`, at most 1.5% of `L` by the auto sizing rule). |
| Gossip or sticky routing | Rejected: needs a mesh or ingress cooperation (plan 4) and gives no exact bound. |

Backend abstraction:

| Option | Verdict |
|---|---|
| `sqlx::Any` | Rejected: dialects differ in the SQL itself (`?1` vs `$1`, `AUTOINCREMENT` vs `BIGSERIAL`, `last_insert_rowid` vs `RETURNING`, `PRAGMA page_count` vs `pg_column_size`, `datetime('now')` vs `now()`), so one query string cannot serve both. |
| **Enum `Backend { Sqlite(SqlitePool), Postgres(PgPool) }` with one SQL module per dialect and one facade** | **Chosen:** each dialect is plain SQL a reviewer can read; the facade keeps one call surface for `server.rs`, handlers, and tests. |

Job ownership:

| Option | Verdict |
|---|---|
| Keep "fail every active job at start" | Rejected: wrong in a fleet (Gap 2). |
| Fail only jobs older than a fixed age | Rejected: kills long healthy downloads and delays real recovery. |
| Postgres advisory lock held per job by the owning connection (lock disappears when the connection dies) | Rejected: a pooled connection is not tied to a job, and a held connection per job wastes the pool. |
| **Owner id on the row plus a heartbeat lease per replica, judged on the database clock** | **Chosen:** survives pool churn, needs no extra connection, and the owner's own later save still wins. |

Pre-auth limiter under tenancy:

| Option | Verdict |
|---|---|
| Keep one global key before auth, add tenant quotas after it | Rejected: A's flood spends the global budget before authentication, so B is answered 429 and never reaches its own quota (Gap 4). Proven by the control arm of H9. |
| Move the limiter after authentication, keyed by tenant | Rejected: unauthenticated floods (bad tokens, JWKS fetch, signature checks) would cost CPU before any limit applies. |
| **Per-client-address abuse guard before auth (stage 1, in the HTTP middleware), tenant quota after auth (stage 3, an `EntryGate`)** | **Chosen:** a flood by one address cannot spend another address's budget; the fairness limit between tenants is the tenant quota, which is keyed by the verified tenant; the guard is process-local so it adds no store dependency before auth. It cannot be an `EntryGate`: `ModelAdmission::enter` runs after authentication (stages 3 to 5 only), so the guard stays where today's limiter is. |

Client address behind a proxy:

| Option | Verdict |
|---|---|
| Always trust `X-Forwarded-For` | Rejected: any client can write the header and mint a fresh key per request, which defeats the guard. |
| Peer address only | Rejected as the only mode: behind an ingress every client shares the proxy's address. Kept as the default when no proxy is trusted. |
| **Peer address, plus the rightmost `X-Forwarded-For` entry not itself a trusted proxy, honoured only when the TCP peer is in `abuse_guard_trusted_proxies`** | **Chosen:** the peer address of an established TCP connection cannot be forged; the header is read only from a peer the operator named; entries left of the proxy's own appended entry are client-controlled and are ignored. |

Replica id uniqueness:

| Option | Verdict |
|---|---|
| Operator duty (the first draft) | Rejected: undetectable, and a duplicate silently makes each process fail the other's jobs. |
| Refuse any registration when a fresh row exists | Rejected: a crashed pod restarted inside the lease would be refused for up to `replica_lease_secs`, breaking same-id recovery (FR-6b). |
| **Per-process nonce on the row; a fresh row is refused only if its heartbeat advances during one heartbeat interval of observation** | **Chosen:** a live holder advances its heartbeat, a dead one does not; the takeover is a compare-and-set, so two starters cannot both win. Cost: at most `replica_heartbeat_secs + 1` seconds extra startup, only when a fresh row for the same id exists. |

Tenant identity: header (`X-Tenant-Id`) is rejected (client controlled); the verified token claim is chosen. Metering write path: one row per request is rejected (a write in every request); per-replica accumulators flushed as additive upserts are chosen.

## Risks

| Risk | Mitigation | Pinned by |
|---|---|---|
| A restarting replica fails a live peer's in-flight job | Owner id on the row plus lease; failure only when the owner has no fresh heartbeat | T-FLT-10 (H7), mutation M1 |
| A paused replica is declared dead, then resumes | Owner's own later save overwrites the interrupted mark; heartbeat resumes | T-FLT-12 |
| Two sweepers double-count or fight | Single `UPDATE ... WHERE` re-evaluated under row lock; `job_recovery_total` sum equals rows changed | T-FLT-15 |
| Same replica id on two live processes | Registration compares a per-process nonce; a fresh row whose heartbeat advances during the observation interval is a live holder and the second process exits 3 with `replica_id_conflict`; a frozen row is a dead instance and is taken over by compare-and-set | T-FLT-17, T-FLT-18, mutation M7 |
| Concurrent first start races the migrator | Explicit `pg_advisory_lock` around `migrate` | T-FLT-04 (H2) |
| Limiter lets through more than `L` | Grant is one atomic upsert capped by `LEAST`; DB clock window | T-FLT-20, T-FLT-22, mutation M2 |
| Stranded leases starve a replica | Auto lease size caps stranding at `3 x L/200`; tested at 3 replicas | T-FLT-20 |
| Window boundary doubles the burst | Documented: at most `2L` in any 60 s span straddling a boundary, never more than `L` per window; tests start right after a boundary | T-FLT-20, T-FLT-23 |
| Tenant read from a client header | Tenant is a field of `Principal`, set only in `auth.rs` from verified claims; source guard | T-FLT-40, T-FLT-43, mutation M3 |
| Audit continues unaudited during an outage | `begin` runs before any side effect and errors propagate (`fn begin_audit` in `api/mod.rs`, line 390, re-locate by symbol) | T-FLT-63, mutation M4 |
| Metering loses counts at kill -9 | Loss bounded by the flush interval and measured; graceful stop flushes | T-FLT-50, T-FLT-54, mutation M5 |
| A noisy tenant degrades others through a shared key | Tenant buckets keyed by tenant id; with tenancy on, the pre-auth limiter is keyed per client address (FR-21) | T-FLT-30 (H9 incl. control arm), T-FLT-26, mutations M6, M8 |
| A client forges `X-Forwarded-For` to escape or frame the guard | Header read only when the peer is a configured trusted proxy; rightmost untrusted entry | T-FLT-27, mutation M9 |
| A stream or WebSocket outlives its concurrency permit | The `Entered` value (whose stage 4 `Hold` is the tenant permit) is owned by the response body wrapper `HeldBody` and by the WS session task, dropped on end, error, or client disconnect | T-FLT-34, T-FLT-35, mutations M10, M11 |
| Two plans (or a typo) register a second gate for one stage, or this plan's gates run out of order | `register_entry_gate` refuses a second gate for a stage and stage order, not call order, decides run order (plan 2); this plan registers exactly the three stages 3, 4, 5 and the order test records enter and drop order | T-FLT-33 |
| Class shed reads the wrong pool (a busy model sheds an idle one) | The gate reads only `EntryContext.target`, which plan 2 fills from `ModelAdmission::occupancy` of the model the request names | T-FLT-32 |
| A Postgres replica needs hidden local writable state | Statement in FR-25; the replica runs under a read-only root with only `/tmp` writable; a SQLite control must fail | T-FLT-19 |
| Postgres size cap loops forever (no shrink without `VACUUM FULL`) | Cap measures live-row bytes (`pg_column_size` sum), not relation size | T-FLT-01 (size cap body on Postgres) |
| Tenant label cardinality blows up `/metrics` | Only configured tenants are labeled, others are `other`, max 256 | T-FLT-98 |
| New dependency fails `cargo audit` | No new crate; `postgres` features already in the lockfile | CI `dependency-audit` |
| Source files exceed 500 lines | Task 1 measures first and extracts to at most 460; guard test | enforcer CQ-02, T-FLT-96 |

### Risks pinned by tests

Each row of the table above names its test. The mutation checks (commit first, copy the tree to the scratchpad, mutate the copy, never `checkout` after a mutation):

| M | Mutation | Test that must fail |
|---|---|---|
| M1 | `sweep_orphans` drops the owner-liveness predicate (the old unconditional rule) | T-FLT-10 |
| M2 | grant SQL drops the `LEAST(... , limit - granted)` cap | T-FLT-20 and T-FLT-22 |
| M3 | `resolve` reads `x-tenant-id` before the principal | T-FLT-40 |
| M4 | `begin_audit` swallows a store error and returns `Ok(None)` | T-FLT-63 |
| M5 | shutdown skips the final meter flush | T-FLT-50 |
| M6 | tenant limiter key replaced with the `Global` key | T-FLT-30 |
| M7 | `register` skips the observation interval (a fresh row is always taken over) | T-FLT-17 |
| M8 | with tenancy on, the pre-auth stage uses the single global key again | T-FLT-30 (B is rejected) and T-FLT-26 |
| M9 | the guard honours `X-Forwarded-For` from any peer | T-FLT-27 |
| M10 | `HeldBody` drops its `Entered` value when headers are sent instead of at end of stream | T-FLT-34 |
| M11 | the WebSocket handler drops its `Entered` value (the tenant session `Hold`) right after the first `config` reply instead of at session end | T-FLT-35 |

## Requirements

Keywords follow RFC 2119.

- **FR-1** `database_url` with scheme `postgres://` or `postgresql://` MUST select Postgres; `sqlite://` MUST remain the default and MUST behave exactly as today; any other scheme MUST be a config error (exit 2).
- **FR-2** Migrations MUST be forward-only, applied under a Postgres advisory lock, and idempotent when several replicas start together; the migration set `0001..0005` MUST exist for both dialects with identical meaning, and `0006_rate_window` for Postgres only.
- **FR-3** Audit rows MUST be durable before the response of a request whose side effect they guard (`begin` precedes the side effect); a 2xx MUST imply a committed `audit_event` row with that `request_id`.
- **FR-4** Retention purge, the size cap (`max_size_bytes`), and settled-job expiry MUST behave on Postgres as on SQLite: pending audit rows and active jobs are never deleted; the purge MUST run on one replica per tick (advisory lock).
- **FR-5** Every replica MUST register in `engine_replica` and refresh `heartbeat_at` every `replica_heartbeat_secs` using the database clock; a replica is live iff `heartbeat_at > now() - replica_lease_secs`.
- **FR-6** Every job row MUST carry `owner_replica_id`. A job in `queued`, `downloading`, `verifying`, or `extracting` MUST be failed with `model.interrupted` only when (a) its owner has no live lease, or (b) the process starting is the same `replica_id` as the owner (SQLite default id `local` makes this exactly today's rule). A replica starting MUST NOT fail any job whose owner is live and different.
- **FR-7** A job's owner MAY overwrite its own row after a peer marked it interrupted; no other writer may change a non-terminal job it does not own.
- **FR-8** A graceful stop (SIGTERM or SIGINT) MUST delete the replica's `engine_replica` row, so that peers fail its active jobs at their next sweep tick: within `T_DEREG` = `replica_heartbeat_secs + 1 s`, not after the lease.
- **FR-9** With `tenancy_enabled=false` and `rate_limit_store=database`, the fleet-wide number of requests accepted per fixed 60 s window MUST NOT exceed `rate_limit_per_minute`; under sustained overload the accepted count MUST be at least 98% of it.
- **FR-10** The shared limiter MUST add at most `T_LIM_P99` (0.25 ms) at p99 and `T_LIM_P50` (0.05 ms) at p50 per request on loopback at the real lease size, with a hard ceiling of 1.0 ms, and MUST NOT make a request wait for a database round trip on more than 0.1% of requests (refills run off the request path).
- **FR-11** A 429 from the shared limiter MUST carry `Retry-After` equal to the whole seconds left in the window (1 to 60); the local limiter keeps `60`. This plan adds `Retry-After` to the rejections of its own admission stages, because plan 2 adds no header of its own: each gate in `src/tenancy/admission.rs` returns `AppError::TooManyRequests { retry_after_seconds }` and the existing `AppError` to problem+json mapping writes the header unchanged. `TenantRateGate` (stage 3): the whole seconds left in the tenant's window (1 to 60), as above; `TenantConcurrencyGate` (stage 4, including a refused WebSocket upgrade) and `ClassShedGate` (stage 5): 1. The abuse guard (stage 1) is FR-21.
- **FR-12** With `tenancy_enabled=true`, the tenant MUST be taken from the verified claim named by `tenant_claim` (default `org_id`) on `Principal.tenant`; no request header, query value, or body field may influence it. A verified token without the claim maps to tenant `_untenanted`; with authentication disabled the tenant is `_anonymous`; a request rejected before authentication is attributed to `_unattributed`.
- **FR-13** Per-tenant rate quota: a tenant with `rate_per_minute > 0` MUST be limited on its own key across the fleet (the shared limiter when `rate_limit_store=database`, per-process windows otherwise or during an outage); `0` means no tenant quota. With tenancy enabled the tenant quota is the only fairness limit between tenants; the stage before authentication is the abuse guard of FR-21 and no other tenant's traffic can spend a tenant's budget.
- **FR-14** Per-tenant concurrency quota: with `max_concurrency = Q > 0` and `n` live replicas, each replica MUST allow `max(1, floor(Q / n))` concurrent requests for that tenant; the fleet-wide peak MUST NOT exceed `max(Q, n)`. `n` is the cached live count (refreshed every heartbeat; on outage the last value is kept). A request is concurrent from admission until its last response byte has been handed to the connection (or the client disconnects), for every route including `/tts/stream` (FR-22); `/ws/*` sessions are bounded by FR-23.
- **FR-15** Priority classes `interactive`, `standard`, `batch` come from the tenant table (never from the request). On inference routes, when the occupancy of the TARGET model's pool (`EntryContext.target`, a `PoolOccupancy { in_use, total }` that plan 2 fills from `ModelAdmission::occupancy(model_id)` for the model the request names, so a busy model never sheds requests for an idle one; the gate reads nothing else) is at or above `admission_batch_shed_occupancy` (default 0.5) `batch` requests MUST be shed with 429; at or above `admission_standard_shed_occupancy` (0.9) `standard` requests MUST be shed; `interactive` is never shed before the target model's pool itself is full.
- **FR-16** Admission has one owner (plan 2) and one order, outermost first: (1) global limit (this plan: the abuse guard when tenancy is on), (2) authentication and authorization, (3) tenant rate quota, (4) tenant concurrency permit, (5) priority-class shed, (6) per-model admission (plan 2: one lane per model; its wait line and its permits are ONE stage), (7) device permit (plan 5, CUDA only), (8) the model's batcher, then the forward. Release is the reverse. This plan implements stage 1 as middleware and stages 3, 4, 5 as three `EntryGate`s, bound to plan 2's hooks in `src/runtime/admission.rs`: stage 1 (the global limit, or the abuse guard under tenancy) runs in the HTTP middleware before authentication in `api/middleware.rs` (plan 2's Task 1 moves it there) and is NOT an `EntryGate`; stage 3 is `EntryGate` with `EntryStage::TenantRate`; stage 4 is `EntryGate` with `EntryStage::TenantConcurrency` (it also takes the WebSocket session `Hold` when `ctx.kind == RouteKind::Session`, FR-23); stage 5 is `EntryGate` with `EntryStage::ClassShed`, which reads `ctx.target`. They are registered at startup through `ModelAdmission::register_entry_gate` (one gate per stage; a second is refused) and run inside `ModelAdmission::enter`, which returns `Entered`. The chain applies to INFERENCE entry points only (plan 2's "Entry points": the nine handlers `classify`, `detect`, `stt`, `tts::speak`, `tts::stream`, `tensor::infer` and the three `/ws/*` sessions, each calling `enter` exactly once); health, metrics, docs, catalog, model-admin and `/system*` routes never call it, so stages 3 to 5 do not apply to them and they are covered by stage 1 and authentication only. The context comes from `entry_context` (FR-26). This plan does not edit plan 2's files. A stage that rejects MUST leave no resource held by an earlier stage and no side effect (`enter` releases what earlier gates took). The `Entered` value, whose only non-empty hold is stage 4's permit, stays alive through stages 6 to 8 and, for streaming responses, until the last byte: the response body (`HeldBody`) owns it, and the WebSocket session task owns it for the session.
- **FR-17** Metering MUST record per tenant, per UTC minute, per replica: `requests` (every request, including rejected ones), `rejected` (429 from this plan's stages), `request_bytes` and `response_bytes` (body lengths only), `compute_micros` (inference permit hold time, taken from the same permit that `permit_hold` observes). It MUST NOT store content, file names, model outputs, URLs, or token material.
- **FR-18** Outage policy MUST be exactly this table; the readiness probe MUST follow audit (the probe of the existing `audit_store` row is replaced, not a row added). A store outage takes every replica out of rotation (fleet consequence: alert `shared_store_up == 0`, runbook step 6, scale-from-zero requests fail fast with 503 and never hang, because `begin` gives up after `database_op_timeout_ms`):

| Function | Store down | Why |
|---|---|---|
| audit `begin` (inference, model admin, tts, stt, ws) | **closed**: 503 `unavailable` with `Retry-After`, no side effect | an unaudited action is worse than a retryable error |
| audit `finish` | open: log `audit_completion_failed`, response already computed | the action happened and `begin` row exists as `pending` |
| job history `save` / `latest` | open: download continues, status served from process memory | history is a read aid, not a gate |
| abuse guard (tenancy on) | local, unaffected (it never uses the store) | no store dependency before authentication |
| tenant WebSocket sessions | local, unaffected (last known `n`) | no store use after the upgrade |
| global and tenant rate limit | **degraded**: switch to the per-process fixed window (today's behaviour), so at most `n x L`, never unlimited and never all-429 | a store fault must not become a total outage nor an open door |
| tenant concurrency | local, unaffected (last known `n`) | no hot-path store use |
| metering | buffer in memory (`metering_buffer_rows`, default 10,000 rows), flush on recovery; overflow drops oldest and counts | never block requests for accounting |
| heartbeat, sweep | retry each tick; owner's later save still wins | peers cannot sweep without the store either |
| readiness | 503 naming `audit_store` within `T_READY_DOWN`; 200 within `T_READY_UP` of recovery. This plan adds NO row: plan 2's table already has `audit_store` at `order::SHARED_STORE` (20), and this plan calls `ReadinessTable::replace` with a shared-store `ReadinessCheck` (plan 2 owns the table; plan 4 reproduces it) | load balancer drains fail-closed replicas |

- **FR-19** Connection-class store errors (`connect`, `timeout`, `closed`) MUST map to `AppError::Unavailable` (503); other store errors stay `Internal`. A store call on the request path MUST give up after `database_op_timeout_ms` (default 500). After a failure a circuit stays open for `store_breaker_secs` (default 2) so later requests fail or degrade at once instead of each waiting.
- **FR-20** Defaults MUST equal today's behaviour: `rate_limit_store=local`, `tenancy_enabled=false`, SQLite URL; with these defaults every existing test passes unchanged.
- **FR-21** Abuse guard. Stage 1 is HTTP middleware that runs before authentication (in `api/middleware.rs`, where plan 2's Task 1 moves it) and is not an `EntryGate`. With `tenancy_enabled=true`, stage 1 MUST be keyed per client address instead of one global key: a process-local fixed 60 s window per address, limit `abuse_guard_per_minute` (default 60,000), no store access. `rate_limit_per_minute` is then not applied at stage 1 (logged once as `global_limit_superseded`); with `tenancy_enabled=false` stage 1 is exactly today's global limit (FR-9, FR-20). The client address is the TCP peer IP (IPv6 keyed by its /64). Only when the peer is inside `abuse_guard_trusted_proxies` (default empty) is the address instead the rightmost `X-Forwarded-For` entry that is not itself inside that list (no parsable entry: the peer). At most `abuse_guard_max_addresses` (default 65,536) addresses are tracked; further addresses share the key `_overflow` (counted, logged as `abuse_guard_overflow`), so memory is bounded and the guard still limits. A 429 from the guard carries `Retry-After` equal to the whole seconds left in its window (1 to 60). A request the guard rejects is attributed `_unattributed` in metering.
- **FR-22** Streaming release. The tenant concurrency permit (and `tenant_in_flight`) of a response with a streamed body MUST be owned by the response body and released when the body ends, errors, or is dropped by a client disconnect, within `T_STREAM_RELEASE` (1 s) of the last byte or the disconnect, and never before the last byte has been offered to the connection. The body owns the whole `Entered` value (released 5, 4, 3 on drop; only stage 4's hold is non-empty), so nothing else of stages 3 to 5 is held after it. Holds of stages 6 to 8 (the lane permit, the device hold) are released when their work completes, before the body ends (for `/tts/stream`, synthesis completes before the first chunk, `api/tts` `stream`), so a slow reader holds only the tenant permit.
- **FR-23** WebSocket sessions. With `max_ws_sessions = W > 0` for a tenant (`[[tenants]]` key, default `tenant_default_ws_sessions`), each replica MUST allow `max(1, floor(W / n))` open `/ws/*` sessions for that tenant; the fleet-wide peak MUST NOT exceed `max(W, n)`. The session permit is the `Hold` that the `TenantConcurrency` gate returns when `ctx.kind == RouteKind::Session` (the gate never matches on a route prefix), taken through `ModelAdmission::enter`, which plan 2 calls once per session when the first accepted `config` message selects the model (plan 2 D14), and the `Entered` value that carries it is owned by the session task; it is released on close, error, or client disconnect within `T_WS_RELEASE` (2 s). A session over its quota is refused on that `config` message with the 429 `rate_limited` error message and the session closes (counted `limited_ws`); the 101 itself is still governed only by the process-wide `ws_slots`, which keeps answering 503 when exhausted. (The model id is unknown before the first `config`, so the quota gates cannot run before the upgrade.)
- **FR-24** Replica id uniqueness. On Postgres, registering a `replica_id` MUST be refused when another live process holds it. Each process has a random `instance_nonce` stored on its `engine_replica` row. Registration: insert; if the row exists and is stale (`heartbeat_at` at least `replica_lease_secs` old), take it over by compare-and-set on (`instance_nonce`, `heartbeat_at`); if it is fresh, observe it for `replica_heartbeat_secs + 1 s`: an advanced heartbeat or a changed nonce means a live holder, and the process MUST log `replica_id_conflict`, touch no job, open no listener, and exit with code 3 (`EXIT_REPLICA_CONFLICT`, next to `EXIT_CONFIG = 2` in `entry.rs`) within `T_ID_CONFLICT` = `replica_heartbeat_secs + 2 s`; an unchanged row means the previous instance died, and the process takes it over, logs `replica_id_takeover`, and fails that id's old jobs (FR-6b). Every heartbeat is `WHERE replica_id = $1 AND instance_nonce = $mine`; zero rows because another nonce now holds the id is the same conflict and stops the process gracefully with exit code 3. SQLite (one process per file by FR-1) has no registry check.
- **FR-25** Writable local state. A replica on Postgres MUST need no persistent local state: no database file, spool, or local audit. It writes locally only under the system temporary directory and, when downloads are enabled, under the configured `model_root`. It MUST start, become ready, serve inference, run a download, and stop gracefully with the root filesystem mounted read-only and only `/tmp` (which contains `model_root` in the proof) writable (H20). A replica on SQLite writes the directory of its database file.
- **FR-26** Context and metering. Handlers build the `EntryContext` through `entry_context`, the function plan 2 provides in `runtime/admission.rs` (`entry_context(principal: &Principal, route: &'static str, kind: RouteKind, model_id: &str)`, `tenant: None`, `class: None`). This plan replaces its tenant and class derivation with `tenancy::entry_context<'a>(tenants: &'a TenantTable, principal: &'a Principal, route: &'static str, kind: RouteKind, model_id: &'a str) -> EntryContext<'a>`: it calls plan 2's function for the base context and, when `tenancy_enabled`, fills `tenant` from `Principal.tenant` (`_untenanted` when the claim is absent) and `class` from the tenant table; with tenancy off it returns the base unchanged. A handler passes `&state.tenants`. Usage metering (FR-17) is NOT a gate: it is taken in `api/middleware.rs` after `next.run`, so it counts every request that reaches the middleware, inference or not, authenticated requests against their tenant, and a gate rejection counts as `requests` + 1 and `rejected` + 1; nothing in a gate writes a meter row, and a gate that is not run (a non-inference route) cannot lose a count.
- **NFR-1** No new runtime crate. **NFR-2** Every source file at most 500 lines (CQ-02), and every file this plan grows is at most 460 lines before the plan adds code (Task 1); one test file per source file. **NFR-3** Line coverage at or above 99% (Rust 1.96.1); clippy `-D warnings` on 1.96.1 and 1.100.1; `cargo audit` clean. **NFR-4** Production logs never contain a connection string, token, tenant id, or content. **NFR-5** Hot-path store use is only the lease refill and the audit `begin`.

## Acceptance: hypotheses and proofs

"High and tight" by the owner's request: every number below is a bound the experiment must hit, and every proof counts with something that shares no code with the engine (`psql` rows, client-side tallies) or is shown able to fail (matrix and mutation table).

Named thresholds (every value is written now; nothing is frozen from a first run, so no threshold can pass by construction):

| T | Value | Notes |
|---|---|---|
| `T_PARITY` | 0 failing, 0 bodies whose normalised assertion multiset differs, 36 of 36 generated tests pass | per backend |
| `T_RATE_TOL` | accepted in `[ceil(0.98 L), L]` = `[1176, 1200]` | `L = 1200`, 3 replicas, 12,000 requests (10 x L); upper bound is hard (burst 0 inside one window); the same exact interval plan 4 H16 uses |
| `T_RATE_RUNS` | 3 of 3 runs | fresh window each run |
| `T_LIM_P99` | 0.25 ms | p99 of B minus p99 of A, loopback, real lease size (32, the auto maximum, the smallest lease per request). Replaces `clamp(1.5 x first-run p99 delta, 0.10, 1.00 ms)`: that formula was set by the measurement it judged, so it passed by construction (reviewer finding 21). 0.25 ms is about 25% of the 1.00 ms ceiling and three orders above one atomic decrement. |
| `T_LIM_P50` | 0.05 ms | p50 delta, same experiment |
| `T_LIM_CEIL` | 1.00 ms | hard ceiling on the p99 delta, unchanged |
| `T_LIM_AA` | 0.05 ms p99 and 0.02 ms p50 | A/A gate: arm A against arm A; a larger gap voids the measurement, which is repeated, never waived |
| `T_SYNC_REFILL` | at most 0.1% of requests | `rate_limit_sync_refills_total` |
| `T_DUR_ITER` | 200 iterations | kill -9 at a random point each |
| `T_LOST` | 0 lost, 0 duplicated | 2xx request ids vs `audit_event` rows |
| `T_ORPHAN` | at most `replica_lease_secs + replica_heartbeat_secs + 1 s` | test config 3 + 1 + 1 = 5 s; production default 26 s |
| `T_DEREG` | at most `replica_heartbeat_secs + 1 s` | graceful stop to peers failing the jobs; test config 2 s, strictly below the 3 s lease so the lease cannot explain a pass |
| `T_ID_CONFLICT` | at most `replica_heartbeat_secs + 2 s` | second same-id process exits 3; test config 3 s |
| `T_TENANT_ISO_REJECT` | 0 | rejected or non-2xx requests for tenant B, every run |
| `T_TENANT_ISO_SAMPLES` | at least 1,800 B samples behind every p99 | B at 30 rps for 65 s |
| `T_TENANT_ISO_RUNS` | 7 paired runs | each run: B alone, then B with A flooding |
| `T_TENANT_ISO` | 1.10 | B p99 with A noisy over B p99 alone, at most, in every one of the 7 runs (plan 3's own per-run rule; plan 2's `T_ISO` is a median over pairs and is a different threshold) | instrument gate `T_TENANT_ISO_AA` below |
| `T_TENANT_ISO_AA` | median of 7 B-alone vs B-alone p99 ratios in `[0.97, 1.03]` | A/A gate; otherwise the measurement is void and repeated, never waived |
| `T_TENANT_ISO_CTRL` | at least 50% of B's requests rejected in the control arm | proves the instrument can see starvation (global key, tenancy off) |
| `T_STREAM_RELEASE` | 1 s | from last byte or client disconnect to the permit being free |
| `T_WS_RELEASE` | 2 s | from close, error, or client reset to the session permit being free |
| `T_METER_EXACT` | equality, no tolerance | requests and bytes |
| `T_COMPUTE_TOL` | `compute_micros` within 3% of N x hold time | fixed-hold model, 50 ms, N = 2,000 |
| `T_IDENT` | 100% of 1,000 forged-header requests | attributed to the token's tenant |
| `T_FAILCLOSED_MS` | 503 within 600 ms of request arrival | dead port; breaker open means within 50 ms |
| `T_READY_DOWN` | 2 s | from store loss to `/health/ready` 503 |
| `T_READY_UP` | 10 s | from store return to 200 and `shared_store_up == 1` |
| `T_DEGRADED_RATE` | accepted in `[ceil(0.98 x 3L), 3L]` = `[3528, 3600]` | outage, 3 replicas, local windows |
| `T_FLUSH_LOSS` | at most `metering_flush_secs x peak rate` | kill -9 loss |
| `T_COVERAGE` | 99% lines | Rust 1.96.1 |

| ID | Hypothesis | Experiment | Deciding observable | Falsified if |
|---|---|---|---|---|
| H1 | The existing persistence and restart suites hold on both backends with the same assertions | T-FLT-01, T-FLT-02, T-FLT-03: each test body is written once and expanded by a macro into `_sqlite` and `_postgres` tests (13 + 5 bodies, 36 generated tests); `tests/support/assert_parity.py` takes each body from `git show 628c4774:<file>` and from the macro, normalises every line containing `assert` (whitespace and comments stripped, the URL helper call replaced by `<url>`), and compares the sha256 of the sorted multiset per body. The two backend-specific "unreadable database" bodies compare their shared assertion lines; their setup lines carry no assertion | all 36 generated tests pass; per body the two hashes are equal; generated count equals 2 x bodies | any test fails on either backend, any body's hash differs, or the count is not 2 x bodies. (The first draft grepped `^-.*assert` on the diff, which cannot pass once bodies move into a macro: every body line shows as removed.) |
| H2 | Simultaneous first start of 3 replicas on an empty database is safe | T-FLT-04: 20 repetitions of 3 simultaneous starts on fresh databases | all 3 healthy within 30 s; `psql -c "select count(*), bool_and(success) from _sqlx_migrations"` is 6 and true | any replica exits non-zero, any migration row missing or duplicated, or any `success` false |
| H3 | A SQLite file written by the previous release opens and keeps its data | T-FLT-05: create a database with commit `628c4774`'s binary (seeded audit and job rows), open with the new build | row counts per table equal before and after (`sqlite3` CLI count); migrations 4 and 5 present; exit 0 | any count differs or startup fails |
| H4 | One limit holds across 3 real processes (tenancy off) | T-FLT-20: `L = 1200`, `rate_limit_store=database`, spray 12,000 requests round-robin over 3 replicas from a start 1 s after a window boundary (read from the database clock: `psql select floor(extract(epoch from now())/60)`); 3 runs, each in a fresh window | client-side count of 2xx within `T_RATE_TOL`; `psql select granted from rate_window` for that window is at most `L` and at least accepted | any run outside `[1176, 1200]`, or `granted > 1200`, or `granted < accepted` |
| H5 | The shared limiter is nearly free on the hot path | T-FLT-21: same build, same host, one engine process per arm, `rate_limit_per_minute = 4,000,000,000`, `rate_limit_lease_size = 32` (the real lease size: auto picks `clamp(floor(L/200), 1, 32)`, which is 32 here; it is the smallest lease per request, so the hardest case for the prefetch); arm A `local`, arm B `database`; 100,000 requests each (100,000 samples behind the p99) to `GET /health/live`, 8 connections, interleaved in 10 blocks. First an A/A control: arm A against a second arm A | A/A: `abs(p99 diff) <= T_LIM_AA` and `abs(p50 diff) <= 0.02 ms`, else the measurement is void and repeated. Then `p99(B) - p99(A) <= T_LIM_P99` (0.25 ms), `p50(B) - p50(A) <= T_LIM_P50` (0.05 ms), never above `T_LIM_CEIL` (1.00 ms), and `rate_limit_sync_refills_total <= 0.001 x 100,000` | any delta above its bound, or sync refills above 100 |
| H6 | No acknowledged audit row is lost, duplicated, or invented by kill -9 | T-FLT-70: 200 iterations; each starts 3 replicas on a shared Postgres, drives `/infer` from 6 client tasks, `kill -9` of a random replica at a random instant in `[0.2 s, 2.0 s]` after load starts, drives 0.5 s more, stops the others gracefully | per iteration, with `request_id` taken from the `x-request-id` response header: every 2xx id has a row (`psql`); no `request_id` appears twice; rows not in the client set number at most the requests in flight on the killed replica and each is `pending` or `success` | any lost id, any duplicate, or more unexplained rows than in-flight requests, in any of 200 iterations |
| H7 | A replica restarting never marks another live replica's job interrupted | T-FLT-10: replica A (id `a`) owns 5 seeded active jobs while genuinely heartbeating; replica B (id `b`) is killed and restarted 50 times (also inside every H6 iteration for a surviving replica) | after each B start, A's 5 rows are still active (`psql`); `job_recovery_total` on A and B counts 0 for them | any A-owned row changes state while A is live |
| H8 | A dead owner's jobs fail as interrupted within `T_ORPHAN`, exactly once | T-FLT-11 (kill -9 A with 5 active jobs, B and C alive), T-FLT-15 (3 sweepers at once) | rows `failed` with `model.interrupted` and `finished_at` set within `T_ORPHAN`; `sum(job_recovery_total{kind="orphan"})` over replicas equals 5 | later than `T_ORPHAN`, a live-owner row touched, or the counter sum is not 5 |
| H8b | A graceful stop hands its jobs to peers at once, not after the lease (FR-8) | T-FLT-13: replica A with 5 active jobs, B and C alive, test config `heartbeat 1 s, lease 3 s`; `SIGTERM` A | `psql`: A's `engine_replica` row is gone within 1 s of the signal; A's 5 rows are `failed` with `model.interrupted` within `T_DEREG` (2 s), strictly under the 3 s lease; `sum(job_recovery_total{kind="orphan"})` is 5. Control: the same with `kill -9` takes at least `lease - heartbeat` (2 s) to fail the rows, so the lease, not the deregistration, explains it | rows failed later than `T_DEREG`, the row still present at 1 s, or the control fails faster than 2 s (the instrument cannot tell the two paths apart) |
| H9 | Tenant isolation holds under a 10x noisy neighbour, including at the stage before authentication | T-FLT-30: 3 replicas on one Postgres, `tenancy_enabled=true`, shipped default `abuse_guard_per_minute = 60,000` per address per replica; tenants A and B in `[[tenants]]`; A `rate_per_minute = 3,000` (50 rps accepted: heavy real inference load) and B `rate_per_minute = 6,000`, both `max_concurrency = 8`. A and B connect from different peer addresses (A from `127.0.0.2`, B from `127.0.0.3`; Linux CI). B sends 30 requests per second for 65 s (at least `T_TENANT_ISO_SAMPLES` = 1,800 samples). Arm "B alone", then arm "B with A" where A sends at 10 x its quota rate (500 rps, so A is accepted up to its quota and rejected for the rest). 7 paired runs after the A/A gate. Control arm (once, same load): `tenancy_enabled=false` and a global `rate_limit_per_minute = 3,000` (L = 3,000, store `database`) | B: 0 non-2xx in every run (`T_TENANT_ISO_REJECT`); B p99 with A at most `T_TENANT_ISO` (1.10) x B alone in every one of the 7 runs; gate `T_TENANT_ISO_AA` (median of 7 B-alone vs B-alone ratios in `[0.97, 1.03]`) passes first; A accepted per full 60 s window in `[ceil(0.98 x 3000), 3000]` = `[2940, 3000]`; `tenant_requests_total` and `tenant_usage` agree with the client tally. Control: at least `T_TENANT_ISO_CTRL` (50%) of B's requests are 429, which proves the old design starved B and that the instrument can see it | any B rejection, any run ratio above 1.10, A outside `[2940, 3000]`, the gate failing (the measurement is void and repeated, never passed), or the control arm failing to starve B (the instrument is blind: the test fails) |
| H10 | The tenant concurrency bound holds fleet-wide | T-FLT-31: `Q = 6`, 3 live replicas, 64 simultaneous slow requests (real traced model, large input) | client-observed peak of simultaneously active accepted requests is at most 6 (counted by the client from request start to the last body byte) and at least 6; excess requests get 429 | peak above 6, or below 6 (limit not used), or an excess request queued instead of rejected |
| H10b | The concurrency permit is held until the last streamed byte | T-FLT-34 on `/tts/stream`: `Q = 6`, 3 replicas; the test first measures this host's loopback buffering by writing to a socket nobody reads, and picks input whose PCM response is at least 8 x that size (a response smaller than that fixes nothing, so the test fails loudly); client receive buffer 4 KiB. 64 clients open streams and read slowly | peak of simultaneously open accepted streams (request start to last byte read or close) is exactly 6; the 58 others get 429 at once; while any of the 6 streams still has bytes unread, a new request is 429 (permit not released at headers); after one stream is read to the end or closed, a new request is accepted within `T_STREAM_RELEASE`; after all close, `tenant_in_flight` sums to 0 within `T_STREAM_RELEASE` | a 7th stream accepted while 6 are unfinished, the permit free before the last byte, a permit still held after `T_STREAM_RELEASE`, or the response too small to exceed the buffers |
| H10c | A per-tenant WebSocket session quota holds fleet-wide | T-FLT-35: `W = 6` (`max_ws_sessions`), 3 replicas, `max_queue_depth` at least 64 so the process-wide `ws_slots` does not interfere, 64 simultaneous `/ws/*` sessions (upgrade with the engine's subprotocol, then a valid `config` message, which is where plan 2 calls `enter` once per session); then a clean close of one session, then a TCP reset (no close frame) of all open sessions | peak established sessions is exactly 6 (counted by the client from the `ready` reply to `config`); the 58 others receive the `error` message with code `rate_limited` in reply to their `config` and are closed; after one clean close a new session is accepted within `T_WS_RELEASE`; after the resets `sum(tenant_ws_sessions)` is 0 within `T_WS_RELEASE`; `ws_slots` exhaustion still answers 503 at the upgrade | peak above 6 or below 6, a session queued instead of refused, a permit freed at the `ready` reply, or a permit held after `T_WS_RELEASE` |
| H11 | Priority classes shed in order, judged on the target model's pool (`ctx.target`) | T-FLT-32: model M1 with a pool of 10 permits and model M2 with a pool of 10, both loaded; tenant X `batch`, tenant Y `interactive`, tenant Z `standard`. X holds 5 permits of M1 with slow requests (occupancy 0.5), then X, Y, Z each send; then X holds 9 (0.9) | `tenant_admission_total`: at occupancy 0.5 X's `batch` requests to M1 are shed and X's `batch` requests to M2 (idle) are admitted 100% of 200; Z `standard` admitted 100% of 200 to M1 at 0.5 and shed at 0.9; Y `interactive` admitted 100% of 200 to M1 at 0.9 and shed only when all 10 permits are held | any `interactive` shed before the target pool is full, `batch` not shed at 0.5 of M1, `batch` shed because of M1's occupancy while targeting M2, or `standard` shed below 0.9 |
| H12 | The tenant is always the token's tenant | T-FLT-40: 1,000 requests, token of tenant A, headers `x-tenant-id`, `x-org-id`, `x-forwarded-for`, `forwarded`, `x-tenant` all set to B or to junk; plus T-FLT-43 source guard | `psql` count of `audit_event.tenant_id = 'A'` is 1,000 and `tenant_usage` rows for B are 0 | any request attributed to B or to a header value |
| H13 | Metering is exact, and compute metering is independent of the engine's timer | T-FLT-50 to T-FLT-53: (a) 10,000 requests (mixed 2xx and 429, inference routes and a share of `/health/live` probes, because metering is taken in the middleware and counts every request, FR-26) across 3 replicas from 2 tokens, then graceful stop of all replicas; (b) T-FLT-53: plan 2's controlled-hold model (a real loaded model whose forward holds for a configured time) set to 50 ms, N = 2,000 sequential requests | (a) `sum(requests)` over `tenant_usage` (via `psql`) equals the client count exactly; `sum(request_bytes)` equals the sum of body lengths the client sent exactly; `sum(response_bytes)` equals the sum of response body lengths received exactly; a canary string sent in every body appears in no table (`pg_dump | grep -c`). (b) `sum(compute_micros)` equals `N x 50,000` within `T_COMPUTE_TOL` (3%), where `N` and 50 ms come from the client and the fixture, not from the engine's timer, and is at most the client-observed latency sum | any inequality, the canary found, or `compute_micros` outside `[0.97, 1.03] x N x 50 ms` |
| H14 | Each function follows the outage table exactly | T-FLT-60 to T-FLT-64: a real TCP gate (`tests/support/tcp_gate.rs`) in front of Postgres is closed so the port refuses connections | audit routes 503 within `T_FAILCLOSED_MS` with no side effect (model not run, no row); job save and status still serve; limiter accepted within `T_DEGRADED_RATE`; the abuse guard keeps limiting; readiness 503 naming `audit_store` within `T_READY_DOWN`; metering buffered | any row of the table behaves differently |
| H15 | Recovery needs no restart | T-FLT-62: reopen the gate | within `T_READY_UP`: ready 200, `shared_store_up` 1, the next window accepted at most `L`, buffered meter rows flushed so equality (H13) holds, heartbeat resumes, no process restarted (same PIDs) | any item late, a PID changed, or a count differs |
| H16 | Defaults change nothing | T-FLT-24 and the full existing suites with defaults | 3 replicas on `local` accept `3 L` (each local window full); all existing tests pass without edits other than the macro expansion | any default behaviour differs |
| H17 | The checks can fail and one proof is independent | the matrix F1 to F24 and mutation table M1 to M11 below; every count in H2 to H13 comes from `psql` or the client | each mutation fails its named test; each fault yields its named outcome | a mutation passes (the check proves nothing) |
| H18 | The pre-auth stage is per client address and cannot be spoofed | T-FLT-26 (tenancy on, `abuse_guard_per_minute = 600` per replica, no trusted proxy): (a) A from `127.0.0.2` sends 3,000 requests in one window across 3 replicas, B from `127.0.0.3` sends 60; (b) one peer sends 3,000 requests each with a different forged `X-Forwarded-For`; (c) `abuse_guard_max_addresses = 4` with 8 distinct peer addresses. T-FLT-27 (trusted proxy `127.0.0.0/8`): requests with `X-Forwarded-For: <random>, 203.0.113.9` and `..., 203.0.113.10` | (a) A is limited at the guard (`abuse_guard_decisions_total{outcome="limited"} > 0`, accepted per replica at most 600), B has 0 non-2xx; (b) accepted at most 3 x 600 = 1,800 across the three replicas (the forged header did not mint new keys); (c) `abuse_guard_tracked_addresses <= 4`, `outcome="overflow"` counted, `abuse_guard_overflow` logged; T-FLT-27: the rightmost untrusted entry is the key (flood on `.9` limited, `.10` unaffected) even when the left entries rotate | B rejected at the guard, forged headers raising the accepted count above 1,800, tracked addresses above the cap, or a rotating left entry escaping the limit |
| H19 | Replica id uniqueness is enforced at registration | T-FLT-17: with a replica holding id `r` live, start a second process with `TORCH_REPLICA_ID=r` (20 repetitions); and 20 repetitions of two same-id processes started in the same instant. T-FLT-18: `kill -9` the holder, restart the same id within 1 s (20 repetitions) | T-FLT-17: the second process exits 3 within `T_ID_CONFLICT` with exactly one `replica_id_conflict` line, opens no listener, and the holder's 5 active jobs and heartbeats are untouched (`psql`); in the simultaneous case exactly one process is ready and the other exited 3. T-FLT-18: the restarted process becomes ready within `replica_heartbeat_secs + 1 s` plus the normal startup time, logs `replica_id_takeover`, and fails that id's old jobs exactly once (FR-6b); 0 false conflicts in 20 | a second live process becomes ready with a held id, two simultaneous starters both become ready or both exit, a holder's job is touched, or a dead holder's restart is refused |
| H20 | A Postgres replica needs no writable local state beyond `/tmp` | T-FLT-19 (Linux CI): the engine runs under `bwrap --ro-bind / / --tmpfs /tmp --dev /dev --proc /proc` with `model_root` under `/tmp`, Postgres URL, tenancy and shared limiter on; it starts, reaches ready, serves `/infer` and a download job, receives 200 requests, and stops on SIGTERM. Negative control: the same sandbox with a `sqlite://data/engine.db` URL | every request 2xx, `/health/ready` 200, exit 0 on SIGTERM, no log line with `error_class` `io`; control: the SQLite run exits non-zero before opening a listener (the sandbox really is read-only, so the Postgres pass means something) | any write failure on the Postgres run, or the control starting successfully (the instrument is blind) |

Fault-injection matrix (edit exactly one input, expect the named phase, status, and exit code):

| F | Edit | Expected |
|---|---|---|
| F1 | `TORCH_DATABASE_URL=mysql://x/y` | exit 2, `config_rejected`, no listener |
| F2 | `TORCH_RATE_LIMIT_STORE=database` with a `sqlite://` URL | exit 2, `config_rejected` |
| F3 | `postgres://` URL on a build without feature `postgres` | exit 2, `config_rejected` |
| F4 | Postgres URL pointing at a dead port at startup | non-zero exit before the listener opens (same exit code as the corrupt-database case in `test_restart.rs`, `a_corrupt_database_stops_startup_instead_of_serving`); no `store_backend_selected` for postgres success |
| F5 | `replica_lease_secs = 5`, `replica_heartbeat_secs = 5` (lease below 3 x heartbeat) | exit 2 |
| F6 | gate closed mid-run (dead port) | per the FR-18 table (H14) |
| F7 | gate drops established connections while an audit `begin` is in flight | 503 `unavailable` (not 500), no model run, no row |
| F8 | `kill -9` of a replica during load | H6 and H8 |
| F9 | `SIGSTOP` a replica for `lease + 2 s`, then `SIGCONT` | its jobs are failed by a peer, then its own final save wins and the row ends `ready` (T-FLT-12); its heartbeat resumes with the same nonce (no conflict) |
| F10 | forged `x-tenant-id: B` with a valid token for A | attributed to A (H12) |
| F11 | token for a tenant not in `[[tenants]]` | default quotas, label `other`, 2xx |
| F12 | invalid token with `x-tenant-id: B` | 401, one `_unattributed` request counted, nothing for B |
| F13 | body larger than `max_body_bytes` | 413, `requests` +1, `request_bytes` +0 |
| F14 | row lock held on the `rate_window` row by `psql` (`begin; select ... for update; select pg_sleep(5)`) so a grant stalls | limiter waits at most `database_op_timeout_ms` once, opens the breaker, degrades to local; no request waits more than 600 ms; audit `begin` is unaffected (different table) |
| F15 | `abuse_guard_per_minute = 0` with tenancy on | exit 2, `config_rejected` |
| F16 | one untrusted peer sends 3,000 requests with 3,000 different `X-Forwarded-For` values | one key; accepted at most 1,800 (H18b) |
| F17 | second process with `TORCH_REPLICA_ID` equal to a live holder's | exit 3 within `T_ID_CONFLICT`, `replica_id_conflict`, no listener, holder untouched (H19) |
| F18 | `kill -9` the holder, restart the same id within 1 s | takeover, ready, old jobs failed once (H19) |
| F19 | `SIGTERM` a replica with 5 active jobs | row deleted within 1 s, jobs failed within `T_DEREG` (H8b) |
| F20 | client stops reading a `/tts/stream` response mid-body, then closes | permit stays held while open; free within `T_STREAM_RELEASE` after close (H10b) |
| F21 | client resets the TCP connection of an open WebSocket session with no close frame | session permit free within `T_WS_RELEASE` (H10c) |
| F22 | the read-only sandbox with a `sqlite://data/engine.db` URL | non-zero exit before the listener (H20 control) |
| F23 | `abuse_guard_trusted_proxies = ["not-a-cidr"]`, or a negative `tenant_default_ws_sessions` | exit 2, `config_rejected` |
| F24 | `abuse_guard_max_addresses = 0` with tenancy on | exit 2, `config_rejected` |

Given / When / Then (acceptance rows traced to requirement and test):

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| 3 replicas on one Postgres with `L = 1200`, tenancy off | 12,000 requests are sprayed in one window | 1,176 to 1,200 are accepted, never more | FR-9 | T-FLT-20 |
| replica A holds 5 active jobs and is live | replica B restarts | A's jobs stay active | FR-6 | T-FLT-10 |
| replica A is killed with 5 active jobs | the lease expires | a peer fails them as `model.interrupted` once | FR-5, FR-6 | T-FLT-11, T-FLT-15 |
| replica A holds 5 active jobs | A stops gracefully | peers fail them within `T_DEREG`, before any lease expiry | FR-8 | T-FLT-13 |
| tenancy on, tenant A at 10 x its quota from one address, tenant B within quota from another | both run for 65 s | B has 0 rejections and p99 within 1.10 x in 7 of 7 runs; with tenancy off and a global limit the same load rejects at least half of B's requests | FR-13, FR-21 | T-FLT-30 |
| tenancy on, one peer forges `X-Forwarded-For` | 3,000 requests arrive | the guard still sees one key | FR-21 | T-FLT-26, T-FLT-27 |
| a token for A and header `x-tenant-id: B` | the request is served | the row, quota, and meter are A's | FR-12 | T-FLT-40 |
| `Q = 6` and 64 slow `/tts/stream` clients | all connect | exactly 6 stream; a slot is free only after a stream's last byte or close | FR-14, FR-22 | T-FLT-34 |
| `W = 6` and 64 WebSocket upgrades | all connect | exactly 6 sessions; a reset frees its slot within 2 s | FR-23 | T-FLT-35 |
| a model M1 pool at occupancy 0.5 and M2 idle | a `batch` tenant calls each | M1 sheds, M2 admits | FR-15 | T-FLT-32 |
| a replica holds id `r` live | a second process starts with `r` | it exits 3 within 3 s and the holder is untouched | FR-24 | T-FLT-17 |
| a root filesystem mounted read-only except `/tmp` | a Postgres replica runs a full workload | no write failure; the SQLite control cannot start | FR-25 | T-FLT-19 |
| the store port is dead | a client calls `/infer` | 503 within 600 ms and nothing ran | FR-18, FR-19 | T-FLT-63 |
| the store returns | 10 s pass | ready, shared limiter, flushed meters, no restart | FR-18 | T-FLT-62 |
| defaults | any existing test runs | passes unchanged | FR-20 | T-FLT-24 |

## Execution contract: one shot, nothing left open

**Preflight gate.** The run starts only when everything below is supplied; if any item is missing, print the list and stop. Nothing is built on a guess.

| # | Needed from Evint | Default offered |
|---|---|---|
| P1 | A real PostgreSQL instance for local runs: version (default 16), host and port, a superuser role able to `CREATE DATABASE`, and its URL exported as `TORCH_TEST_POSTGRES_URL`. The agent never starts or stops Docker; approval to run `docker run -d --name torviello-pg -p 127.0.0.1:55432:5432 -e POSTGRES_PASSWORD=<owner> postgres:16` is a decision for the owner. | postgres:16 |
| P2 | `psql` 16 on `PATH` (independent counting). | `brew install libpq` |
| P3 | The tenant claim name in production tokens. | `org_id` (already parsed: `claims.org_id` in the OIDC `Principal` literal in `auth.rs`, line 226, re-locate by symbol) |
| P4 | Quota defaults: `tenant_default_rate_per_minute`, `tenant_default_max_concurrency`, `tenant_default_ws_sessions`, `tenant_default_class`, and the initial `[[tenants]]` list. | 0, 0, 0, `standard`, empty (no quota) |
| P5 | Redis: not needed (decided). Confirm no Redis is mandated elsewhere. | none |
| P6 | Approval to add a `postgres:16` service container to CI jobs `rust`, `coverage`, and a new `fleet` job, and `bubblewrap` (`apt-get install bubblewrap`) on that job's `ubuntu-latest` runner. | yes |
| P7 | Free CPU: load below half the cores, `nice -n 10`, `-j 2`, one Cargo command at a time. | checked before each run |
| P8 | The tickets created in the tracker before execution starts, so the by-design limits below cite real ids: `TICKET-P3-1` (durable meter across kill -9), `TICKET-P3-2` (sliding-window limiter), `TICKET-P3-3` (mixed-version fleets on a shared Postgres), `TICKET-P3-4` (usage HTTP API, billing export, per-tenant model allow-lists). | created by the owner |
| P9 | `python3` on `PATH` for `tests/support/assert_parity.py`; a Linux host or the CI `fleet` job for H9, H18, H20 (they need loopback source addresses `127.0.0.2`, `127.0.0.3` and `bwrap`; the macOS developer machine runs everything else). | CI `fleet` job |
| P10 | Plan 1 and plan 2 have landed (execution order P1, P2, P3, P4, P5). The run first greps the merged tree and stops, printing the missing names, unless every one exists: in `src/runtime/admission.rs` `EntryStage::{TenantRate, TenantConcurrency, ClassShed}`, `trait EntryGate`, `EntryContext` (fields `route`, `kind`, `model_id`, `tenant`, `class`, `target`), `RouteKind::{Unary, Stream, Session}`, `fn entry_context` (signature `entry_context<'a>(principal: &'a Principal, route: &'static str, kind: RouteKind, model_id: &'a str) -> EntryContext<'a>`), `PoolOccupancy`, `Hold`, `Entered`, `ModelAdmission::register_entry_gate`, `ModelAdmission::enter`, `ModelAdmission::occupancy`; in `src/runtime/readiness.rs` `ReadinessTable::replace`, `order::SHARED_STORE`, and a row with id `audit_store`; `src/api/middleware.rs` holding `authorize_request` with the global limiter call; plan 2's controlled-hold fixture model. | confirmed by `git log` and `grep -rn` of each name |
| P11 | The TTS model the existing TTS integration tests use is present (H10b needs `/tts/stream`). | existing fixture |

- No stub, TODO, skip, xfail, placeholder, "decide later", or deferred spike. A test needing Postgres FAILS loudly when `TORCH_TEST_POSTGRES_URL` is unset on a build with the `postgres` feature; it is not skipped. Builds without the feature compile the SQLite arms only. Tests that need Linux (`bwrap`, extra loopback addresses) are compiled for Linux only and are run by the CI `fleet` job; their CI run ids are the evidence for H9, H18, H20, and the plan is not done without them.
- By-design limits, each with a reason and a ticket (recorded as BLOCKED-by-design in AC-ENG-33; none is an item left to be decided): `TICKET-P3-1` kill -9 meter loss bounded by `T_FLUSH_LOSS`; `TICKET-P3-2` window-boundary burst of at most `2L` per 60 s span; `TICKET-P3-3` an older binary on a shared Postgres is unsupported; `TICKET-P3-4` no usage API, billing export, or per-tenant allow-list. Streaming concurrency release and WebSocket session quotas are not limits: they are implemented (FR-22, FR-23). No item is "next sprint".
- Every threshold is written in this plan before the run. Nothing is frozen from a first measurement (`T_LIM_P99` was; see Decisions), so there is no `thresholds.json` and no first-run guard.
- A failed hypothesis is reported as failed with its log; the run stops and the plan is NOT done. It is never reported as an acceptable completion.
- Done means proven: every hypothesis H1 to H20 (including H8b, H10b, H10c; each is named in the Acceptance line of the task that proves it) holds on evidence recorded as run ids in `reports/2026-12-10-fleet/proof-log.md`; clippy clean on 1.96.1 and 1.100.1; fmt clean; every test passes with `--all-features`; coverage at least 99%; `cargo audit` clean; `contracts.py check` and the enforcer suite pass; CI is green on `manual-review`.
- If it fails partway: stop at the failing task, leave the tree clean (no stray Postgres databases: the harness drops what it creates), and report the failing proof with its log.
- Out of scope for the run: merge, push without approval, production runs, recurring runs, plans 1, 2, 4, and 5.

## Global Constraints

`-j 2`, `nice -n 10`, never overlap Cargo commands, 10-minute incremental and 20-minute clean build limits; fleet tests run with `--test-threads=1`. No mocks, fakes, or in-memory stand-ins: real Postgres, real engine processes, real `kill -9` and `SIGSTOP`, a real TCP gate for the dead-port fault, a real `bwrap` read-only sandbox, real loopback source addresses for distinct clients. Source files at most 500 lines (files this plan grows are first extracted to at most 460, Task 1); one test file per source file; support code under `tests/support/` included with `#[path]`. Coverage gate 99% on 1.96.1 (engine processes in tests stop with SIGTERM so coverage flushes; `kill -9` iterations rely on the graceful paths for line coverage). No new runtime crate. Production logs at info. New behaviour behind config that defaults to today's. Never push or merge without the owner's approval; never start or stop the owner's Docker.

## Review Focus

1. The sweep predicate (FR-6): can any path fail a live different-id replica's job? Read `replica.rs` SQL line by line, then T-FLT-10.
2. The grant SQL: atomic under concurrency, DB clock only, the cap holds across the window boundary. The guard key: can any header move a request to another address's budget, and can any request skip the guard?
3. `Principal.tenant` provenance: only `auth.rs` writes it; nothing reads a header.
4. Admission ordering and release: the three `EntryGate`s are registered once each and only through `register_entry_gate`, every early return drops earlier holds (FR-16), and the body wrapper and the WebSocket session own the `Entered` value on every exit path (FR-22, FR-23).
5. Outage table: each row against the code path, especially `begin_audit` error mapping and the breaker.
6. Metering exactness at graceful stop and the documented loss at kill -9.
7. The 500-line extractions did not change behaviour (characterization tests first).
8. Registration (FR-24): can two live processes both pass it, and can a dead holder's restart be refused?

## Decisions (all settled)

- **Shared limiter store: Postgres, drawn in leases.** Reason: Postgres is already required for the shared audit, so no second service or crate; leasing keeps the hot path local and the cap exact.
- **Lease size:** `rate_limit_lease_size = 0` means auto: `clamp(floor(L / 200), 1, 32)`; refill starts when fewer than half remain, single-flight, off the request path; denial is cached until the window ends so rejected requests cost nothing.
- **Window:** fixed 60 s on the database clock (`floor(extract(epoch from clock_timestamp()) / 60)`); replicas never use their own clocks for limits or leases.
- **Job ownership rule:** owner id plus heartbeat lease (FR-5 to FR-8). Default `replica_id` is a random UUID per process start on Postgres and `local` on SQLite; operators running stable ids (pod names) get the immediate same-id recovery. Uniqueness is enforced and detectable (FR-24): a per-process nonce on the row, a compare-and-set takeover of a stale or frozen row, and exit code 3 with `replica_id_conflict` when a live holder exists.
- **False-positive interrupted:** possible only if a replica stalls longer than the lease; the owner's final save wins, so the row converges to the truth.
- **Outage policy:** the FR-18 table. Audit closed (an unaudited action is worse than a 503); the limiter degraded to per-process (bounded by `n x L`, never open, never all-429); history open; metering buffered.
- **Tenant source:** `Principal.tenant` from `tenant_claim`; missing claim is `_untenanted` with default quotas, not a 401.
- **Concurrency quota:** local permits sized `max(1, floor(Q / n))` from the live replica count, so the fleet bound is `max(Q, n)` with no per-request store use.
- **Classes:** occupancy-based shed (0.5 batch, 0.9 standard), applied to inference routes only, with occupancy defined on `EntryContext.target` (`ModelAdmission::occupancy` of the model the request names: permits in use / permits total of that model's lane pool).
- **Composition with plan 2 (admission order and hooks, owned by plan 2):** the order in FR-16 is fixed by cross-plan decision X3. Plan 2's `src/runtime/admission.rs` defines `EntryStage`, `EntryGate`, `EntryContext`, `Hold`, `Entered`, and `ModelAdmission::{register_entry_gate, enter, occupancy}`. This plan implements three gates in `src/tenancy/admission.rs` (`TenantRateGate` for `EntryStage::TenantRate`, `TenantConcurrencyGate` for `TenantConcurrency`, `ClassShedGate` for `ClassShed`) and registers each through `register_entry_gate` from `tenancy::install` at startup; it supplies stage 1 (the abuse guard) as middleware in `api/middleware.rs`, which is not an `EntryGate`; it does not edit plan 2's files. Plan 2's wait line and its permits are one stage (6): this plan never describes them as two. Tenant stages run before any model admission and release on the same drop path (`Entered` drops 5, 4, 3 after stages 6 and 7). The tenant concurrency hold stays in `Entered` while a request waits in a model's lane and, for streaming responses, until the last byte (`HeldBody` owns the `Entered`), so a tenant cannot occupy more wait-line slots or open streams than its quota. Plan 2's lane MAY order dequeues by class (this plan passes the class in `EntryContext.class`) but MUST NOT admit what a gate rejected, and its own full-queue rejection is counted by its own metric, not the tenant counters.
- **Stage 1 under tenancy:** the abuse guard (FR-21): per client address, process-local, default 60,000 per minute per replica. Reason for the default: it is a ceiling against floods from one address (1,000 requests per second per replica), high enough that an untuned deployment behind a proxy is not capped below its capacity, while the fairness limit between tenants is the tenant quota. Reason for process-local: it must work before authentication and during a store outage. With tenancy off nothing changes.
- **Which address:** the TCP peer IP; behind a proxy the rightmost `X-Forwarded-For` entry not inside `abuse_guard_trusted_proxies`, read only when the peer is inside that list. It cannot be spoofed: an established connection's peer address is kernel-authenticated, and the header is ignored from every peer the operator did not name (H18, mutation M9). An operator behind a proxy who does not set the list gets one key per proxy (a per-proxy ceiling), which the high default tolerates; the runbook says to set it.
- **Streaming and WebSocket:** plan 2 hands the `Entered` value that `ModelAdmission::enter` returned to the caller (`RouteKind::Stream`, `RouteKind::Session`); it rides the response body (`HeldBody`, defined here) and the WS session task owns it for the session (FR-22, FR-23), so a fleet-wide bound holds for every route; the tenant permit is the stage 4 `Hold` inside it (the WS session permit on `/ws/*`). For `/tts/stream`, synthesis finishes before the first chunk (`stream` in `api/tts`), so only the tenant hold is kept by a slow reader; lane permits are not.
- **Writable local state:** none on Postgres beyond `/tmp` and `model_root` (FR-25, H20); this is why a kill -9 meter loss cannot be fixed by a local write-ahead file (`TICKET-P3-1`), and it lets plan 4 set `readOnlyRootFilesystem: true` with an `emptyDir` on `/tmp`.
- **Metering granularity:** per tenant, UTC minute, replica; additive upsert; flush every `metering_flush_secs` (5) and on graceful stop.
- **Size cap on Postgres:** live-row bytes via `sum(pg_column_size(t.*))` over `audit_event` and `acquisition_job` (no `VACUUM FULL`, so relation size would never shrink).
- **Numbers replaced, with the reason (reviewer findings):** (20) the `grep '^-.*assert'` guard could never pass once bodies move into a macro (every moved line shows as removed): replaced by the per-body normalised-assertion hash. (21) `T_LIM_P99 = clamp(1.5 x first-run p99 delta, 0.10, 1.00 ms)` was set by the run it judged: replaced by 0.25 ms p99 and 0.05 ms p50 written now, ceiling 1.00 ms unchanged, with an A/A gate; `thresholds.json` and its one-commit guard are deleted. (22) the first H9 gave A and B one shared pre-auth budget (`RateLimiter::check` runs before `authenticate_request`, `api/mod.rs` middleware), so B at 3 rps below a 300/min quota could still be starved, and p99 had about 180 samples: B is now 30 rps for 65 s (at least 1,800 samples), quotas are raised, A is heavily accepted and 10x over, 7 paired runs with an A/A gate, and a control arm proves starvation is visible. (23) compute metering was compared with the engine's own timer: now `N x 50 ms` from a fixed-hold fixture within 3%. (24) FR-14 excluded streaming and WebSocket "by design" with the ticket left to the owner: implemented (FR-22, FR-23). (25) FR-8 had no hypothesis: H8b.
- **Contract wording:** 429 stays `rate_limited` for every limit (no new error code); 503 stays `unavailable`; the quota kind is visible in metrics, not in the body.

### Cross-plan decisions (X1..X10)

Settled for all five plans; this plan embeds the ones that touch it.

- **X1** Execution order is P1, P2, P3, P4, P5; this plan is written against the tree plans 1 and 2 leave. Its first task is "make room": `wc -l` of every file it grows, extraction until each is at most 460 lines before code is added. Code citations name the symbol first and give the line as "`fn name` (line N, re-locate by symbol)".
- **X2** `config.rs` keeps the struct and `validate`; this plan's keys live in `config/fleet.rs` and nothing else touches another plan's config file (plan 1 `config/perf.rs`, plan 2 `config/lifecycle.rs`, plan 5 `config/gpu.rs`).
- **X3** Admission has one owner (plan 2) and one order, outermost first: 1 global rate limit (pre-auth; under tenancy this plan's abuse guard) -> 2 authentication -> 3 tenant rate quota (this plan) -> 4 tenant concurrency permit (this plan) -> 5 priority-class shed (this plan) -> 6 per-model admission (plan 2; one `InferencePool` per model, its queue and its permits ONE stage) -> 7 device permit (plan 5, CUDA only) -> 8 the model's batcher -> forward. Release is the reverse. Class-shed occupancy is `EntryContext.target`, from `ModelAdmission::occupancy` of the TARGET model. Hooks: `EntryGate`/`EntryStage` for stages 3 to 5, registered with `register_entry_gate`; stage 1 is middleware, not a gate.
- **X4** Batching is per loaded model (plan 2) and sits on that model's device (plan 5); this plan neither creates nor changes a batcher.
- **X5** Prepare slots are per model (plan 2); not touched here.
- **X6** Readiness is one table owned by plan 2 and extended, never redefined. This plan adds no row: it replaces the probe of the existing `audit_store` row (order 20, `order::SHARED_STORE`) through `ReadinessTable::replace`: shared store unreachable -> 503 naming `audit_store` (audit fails closed). Fleet consequence: a store outage takes every replica out of rotation; it is an alert (`shared_store_up == 0`) and a runbook entry, and scale-from-zero requests fail fast with 503 and never hang. No other readiness row is added or replaced (the replica id conflict ends the process; it is not a readiness state).
- **X7** Threshold names are unique across plans; this plan's names are `T_LIM_*`, `T_TENANT_ISO*` (prefixed so plan 2's names stay unique), `T_RATE_*`, `T_STREAM_RELEASE`, `T_WS_RELEASE`, `T_DEREG`, `T_ID_CONFLICT`, none of which collides with plan 2's `T_COLD`, plan 2's `T_ISO`, plan 2's `T_AA` or plan 4's `T_COLD_K8S`. This plan keeps `T_RATE_TOL` and `T_COVERAGE`; plan 4 and plan 5 cite them.
- **X8** Any threshold frozen from a first run carries an absolute ceiling written now. This plan freezes nothing; every value is written in the thresholds table.
- **X9** Any latency-ratio criterion tighter than 1.25x has an A/A noise gate (ratio in `[0.97, 1.03]` or the measurement is void and repeated, never waived), at least 7 paired runs, and at least 1,000 samples behind every p99: applied to H5 (A/A gate `T_LIM_AA`, 100,000 samples) and H9 (`T_TENANT_ISO_AA`, 7 runs, at least 1,800 samples).
- **X10** Nothing is left for the owner to open: streaming release and the WebSocket quota are implemented; the remaining by-design limits carry `TICKET-P3-1` to `TICKET-P3-4`, listed in preflight item P8.

## Configuration keys

| Key | Env | Default | Notes |
|---|---|---|---|
| `database_url` (existing) | `TORCH_DATABASE_URL` | `sqlite://data/engine.db` | `postgres://` selects Postgres |
| `database_max_connections` | `TORCH_DATABASE_MAX_CONNECTIONS` | 8 | today's `MAX_POOL_CONNECTIONS` (`persistence.rs:14`) |
| `database_op_timeout_ms` | `TORCH_DATABASE_OP_TIMEOUT_MS` | 500 | request-path store calls |
| `store_breaker_secs` | `TORCH_STORE_BREAKER_SECS` | 2 | circuit open time |
| `replica_id` | `TORCH_REPLICA_ID` | empty: `local` (SQLite) or random UUID (Postgres) | |
| `replica_heartbeat_secs` | `TORCH_REPLICA_HEARTBEAT_SECS` | 5 | |
| `replica_lease_secs` | `TORCH_REPLICA_LEASE_SECS` | 20 | at least 3 x heartbeat |
| `rate_limit_store` | `TORCH_RATE_LIMIT_STORE` | `local` | `local` or `database` (database needs Postgres) |
| `rate_limit_lease_size` | `TORCH_RATE_LIMIT_LEASE_SIZE` | 0 (auto) | |
| `tenancy_enabled` | `TORCH_TENANCY_ENABLED` | false | |
| `abuse_guard_per_minute` | `TORCH_ABUSE_GUARD_PER_MINUTE` | 60000 | per client address per replica, only with tenancy on; at least 1 |
| `abuse_guard_trusted_proxies` | `TORCH_ABUSE_GUARD_TRUSTED_PROXIES` | empty | comma-separated CIDRs; invalid CIDR is a config error |
| `abuse_guard_max_addresses` | `TORCH_ABUSE_GUARD_MAX_ADDRESSES` | 65536 | tracked addresses; the rest share `_overflow`; at least 1 |
| `tenant_claim` | `TORCH_TENANT_CLAIM` | `org_id` | claim read from verified tokens |
| `tenant_default_rate_per_minute` | `TORCH_TENANT_DEFAULT_RATE` | 0 | 0 = no tenant quota |
| `tenant_default_max_concurrency` | `TORCH_TENANT_DEFAULT_CONCURRENCY` | 0 | 0 = no quota |
| `tenant_default_ws_sessions` | `TORCH_TENANT_DEFAULT_WS_SESSIONS` | 0 | 0 = no session quota |
| `tenant_default_class` | `TORCH_TENANT_DEFAULT_CLASS` | `standard` | |
| `[[tenants]]` | file only | empty | `id`, `class`, `rate_per_minute`, `max_concurrency`, `max_ws_sessions`; at most 256 |
| `admission_batch_shed_occupancy` | `TORCH_ADMISSION_BATCH_SHED` | 0.5 | |
| `admission_standard_shed_occupancy` | `TORCH_ADMISSION_STANDARD_SHED` | 0.9 | |
| `metering_flush_secs` | `TORCH_METERING_FLUSH_SECS` | 5 | |
| `metering_buffer_rows` | `TORCH_METERING_BUFFER_ROWS` | 10000 | |
| `metering_retention_days` | `TORCH_METERING_RETENTION_DAYS` | 90 | separate from audit retention (`retention_max_age_days`) |

Schema (migrations are forward-only; SQLite and Postgres have the same version numbers and the same meaning):

- `0004_fleet`: `engine_replica(replica_id TEXT PRIMARY KEY, instance_nonce TEXT NOT NULL, started_at, heartbeat_at, version TEXT)`; `acquisition_job.owner_replica_id TEXT`; `audit_event.replica_id TEXT`, `audit_event.tenant_id TEXT`; index `idx_audit_event_tenant (tenant_id, created_at)`; index `idx_acquisition_job_owner (owner_replica_id, state)`.
- `0005_tenant_usage`: `tenant_usage(tenant_id TEXT, bucket_start BIGINT, replica_id TEXT, requests BIGINT, rejected BIGINT, request_bytes BIGINT, response_bytes BIGINT, compute_micros BIGINT, PRIMARY KEY (tenant_id, bucket_start, replica_id))`.
- `0006_rate_window` (Postgres only): `rate_window(key TEXT, window_start BIGINT, granted INTEGER NOT NULL, PRIMARY KEY (key, window_start))`; rows older than 2 minutes are purged each tick.
- Postgres `0001..0003` mirror the SQLite files with `BIGSERIAL`, `TIMESTAMPTZ`, and `now()`; the existing SQLite files move unchanged to `migrations/sqlite/` (content, hence checksum, unchanged: T-FLT-05 proves an existing database still opens).

## File Structure

Paths relative to `torviello-engine/services/engine/`. Every source file at most 500 lines; every row's test file mirrors it.

| Source | Test |
|---|---|
| `src/persistence/mod.rs` (facade `AuditStore`, `Backend`, `JobRecord`, constants; split from `src/persistence.rs`, 426 lines at commit f32e9cd8, re-measured in Task 1) | `tests/integration/test_persistence.rs` (parameterised, T-FLT-01, 06, 07) |
| `src/persistence/sqlite.rs` (today's SQL, moved) | same file, `_sqlite` arms; `tests/integration/test_restart.rs` (T-FLT-02) |
| `src/persistence/postgres.rs` (connect, migrate under advisory lock, begin/finish, jobs, purge, size cap) | same file, `_postgres` arms; `tests/integration/test_migration.rs` (T-FLT-04, 05) |
| `src/persistence/replica.rs` (register with nonce and takeover, heartbeat, sweep, retire, live count) | `tests/integration/test_fleet_recovery.rs` (T-FLT-10 to 16); `tests/integration/test_replica_identity.rs` (T-FLT-17, 18) |
| `src/persistence/usage.rs` (usage upserts, retention) | `tests/integration/test_metering.rs` (T-FLT-50 to 54) |
| `src/ratelimit/mod.rs` (`Limiter`, `LimitKey`), `lease.rs` (local bucket and single-flight refill), `store.rs` (grant SQL, breaker) | `tests/integration/test_shared_ratelimit.rs` (T-FLT-20 to 25) |
| `src/ratelimit/guard.rs` (`AbuseGuard`: client key, per-address window, trusted-proxy parsing, overflow key) | `tests/integration/test_abuse_guard.rs` (T-FLT-26, 27) |
| `src/tenancy/mod.rs` (`TenantId`, `Quota`, `Class`, `TenantTable`, `install(&mut ModelAdmission, ...)` which registers the three gates), `admission.rs` (`TenantRateGate`, `TenantConcurrencyGate` incl. WS session holds, `ClassShedGate`: the three `EntryGate` impls), `held_body.rs` (`HeldBody`: response body owning the `Entered` value), `meter.rs` (accumulators, flush) | `tests/integration/test_tenancy.rs` (T-FLT-30 to 32); `test_tenant_streaming.rs` (T-FLT-34, 35); `test_tenant_identity.rs` (T-FLT-40 to 43) |
| `src/api/middleware.rs` (created by plan 2's Task 1; this plan edits only stage 1 in `authorize_request`: global limiter or abuse guard; no new file here) | `tests/integration/test_admission_order.rs` (T-FLT-33; plan 2's `src/api/middleware_tests.rs` stays plan 2's) |
| `src/config/fleet.rs` (new keys, `[[tenants]]`, validation; no other plan's config file is edited) | `src/config/fleet_unit.rs` via `#[path]` (T-FLT-95) |
| `src/auth.rs` (`Principal.tenant`, claim extraction) | `src/auth/tests.rs` (existing, extended) |
| `src/api/ws/mod.rs` (plan 2's single `enter` call at the first accepted `config`; this plan moves the returned `Entered` into the session task and keeps it to the session end) | `tests/integration/test_tenant_streaming.rs` (T-FLT-35) |
| `src/entry.rs` (`EXIT_REPLICA_CONFLICT = 3`) | `tests/integration/test_replica_identity.rs` (T-FLT-17) |
| `src/observability/fleet.rs` (metrics) | `tests/integration/test_fleet_metrics.rs` (T-FLT-97, 98) |
| `src/persistence/probe.rs` (`SharedStoreProbe: ReadinessCheck` with id `audit_store`; `install(&mut ReadinessTable, AuditStore)` calls `replace`; no row added, `readiness.rs` and `api/health/mod.rs` untouched) | `tests/integration/test_store_outage.rs` (T-FLT-60 to 64) |
| kill -9 loop | `tests/integration/test_fleet_durability.rs` (T-FLT-70) |
| read-only root proof | `tests/integration/test_readonly_root.rs` (T-FLT-19; Linux only) |
| logging events | `tests/integration/test_fleet_logging.rs` (T-FLT-80 to 93) |
| `tests/support/backend.rs` (backend enum, per-test database create and drop), `fleet.rs` (spawn and kill N replicas), `tcp_gate.rs`, `psql.rs`, `tokens.rs` (mint tenant tokens), `bench_client.rs` (spray, percentile, optional local source address), `sandbox.rs` (`bwrap` launcher), `assert_parity.py` (T-FLT-03's semantic guard) | exercised by the files above |
| `migrations/sqlite/0001..0005`, `migrations/postgres/0001..0006` | T-FLT-04, T-FLT-05 |

A guard test (the enforcer's 1:1 source to test rule, extended for this table) fails on a missing mirror or a file above 500 lines.

## Tasks

All tasks are test-first: add tests, run, expect FAIL, implement, run, expect PASS, commit with the exact message, then run the task's gate (`nice -n 10 cargo test -j 2 --all-features -- --test-threads=1 <filter>`, one Cargo command at a time).

### Task 1: Make room; extract without changing behaviour; parameterise the suites
- **Tests:** existing suites unchanged and green on SQLite (characterization); `tests/support/backend.rs`, the `backend_tests!` macro, `tests/support/assert_parity.py`; T-FLT-03.
- **Creates:** `src/persistence/{mod,sqlite}.rs`, `tests/support/backend.rs`, `tests/support/assert_parity.py`. **Modifies:** `src/persistence.rs` (removed, moved), `src/api/mod.rs`, `migrations/` (move 0001-0003 to `migrations/sqlite/`, update `sqlx::migrate!` path), `test_persistence.rs`, `test_restart.rs`.
- **Interfaces:** `pub enum Backend { Sqlite, Postgres }` with `Backend::from_url(&str) -> AppResult<Backend>`; `backend_tests!(name, |backend: Backend| async { ... })` expanding to `name_sqlite` and (under `cfg(feature = "postgres")`) `name_postgres`; `assert_parity.py <old-rev> <file>...` exits non-zero and prints the body name on any hash difference.
- [ ] Re-measure with `wc -l` every file this plan grows (`src/api/mod.rs`, `src/config.rs`, `src/persistence.rs`, `src/auth.rs`, `src/server.rs`, `src/entry.rs`, `src/runtime/pool.rs`, `src/api/ws/mod.rs`) after plans 1 and 2; record the numbers in the proof log; extract (behaviour-neutral, characterization tests first) until each is at most 460 lines.
- [ ] Add T-FLT-03 and the macro; convert the 18 bodies; run: `_sqlite` pass, `_postgres` not yet compiled, parity script exits 0 for the SQLite arms.
- [ ] Move `persistence.rs` into the module (the middleware move to `api/middleware.rs` is plan 2's Task 1 and is already done: verify with `grep`); run the whole engine suite: PASS, no assertion changed.
- [ ] Commit: `refactor(engine): make room and split persistence into modules under the 500-line rule`
- **Acceptance:** H1 (SQLite half), H16 (no behaviour change).

### Task 2: Postgres backend
- **Tests:** T-FLT-01 and 02 `_postgres` arms, T-FLT-04, T-FLT-05, T-FLT-06, T-FLT-07; F1 to F4.
- **Creates:** `src/persistence/postgres.rs`, `migrations/postgres/0001..0003`, `tests/integration/test_migration.rs`, `tests/support/{psql,backend}.rs` additions. **Modifies:** `Cargo.toml` (features `postgres`, sqlx `postgres` and `tls-rustls-ring-webpki`; add to `full`), `server.rs` and `config` (scheme dispatch and exit 2), `.github/workflows/ci.yml` (Postgres service on `rust` and `coverage`; `TORCH_TEST_POSTGRES_URL`).
- **Interfaces:** `AuditStore::backend(&self) -> Backend`; Postgres `connect(url, max_connections) -> AppResult<PgPool>`; `migrate_pg(&PgPool)` holding `pg_advisory_lock(7450001)` on one connection for the duration; `begin` uses `INSERT ... RETURNING id`; `used_bytes_pg(&PgPool) -> AppResult<u64>`; purge guarded by `pg_try_advisory_lock(7450002)`; `map_store_error(&sqlx::Error) -> AppError` (connect, timeout, closed to `Unavailable`; others `Internal`).
- [ ] Run: Postgres arms FAIL (not implemented) and F1 to F4 FAIL.
- [ ] Implement; run: 36 generated tests PASS, T-FLT-04, 05 PASS, and `assert_parity.py` exits 0 on both arms.
- [ ] Commit: `feat(engine): add a Postgres persistence backend selected by the database URL`
- **Acceptance:** H1, H2, H3, F1, F2, F3, F4, F7 (503 mapping).

### Task 3: Replica registry, job ownership, enforced id uniqueness
- **Tests:** T-FLT-10 to 18; mutations M1, M7; F9, F17, F18, F19.
- **Creates:** `src/persistence/replica.rs`, migration `0004_fleet` (both dialects, including `instance_nonce`), `tests/integration/test_fleet_recovery.rs`, `tests/integration/test_replica_identity.rs`, `tests/support/fleet.rs`. **Modifies:** `persistence/mod.rs` (`save_job` writes the owner; `initialize` replaces `recover_interrupted`), `server.rs` (spawn heartbeat and sweep loop, `retire` on graceful stop), `entry.rs` (`EXIT_REPLICA_CONFLICT = 3`), `src/config/fleet.rs` fields used.
- **Interfaces:** `AuditStore::with_replica_id(self, impl Into<String>) -> Self`; `with_lease(self, heartbeat: Duration, lease: Duration) -> Self`; `async fn register(&self) -> AppResult<Registration>` with `enum Registration { Fresh, TookOver { failed_jobs: u64 }, Conflict }` (insert; stale row: compare-and-set takeover; fresh row: observe for `heartbeat + 1 s`, advanced heartbeat or changed nonce is `Conflict`, unchanged is `TookOver`); `async fn heartbeat(&self) -> AppResult<Heartbeat>` (`UPDATE ... WHERE replica_id=$1 AND instance_nonce=$2`; zero rows with another nonce present is `Heartbeat::Lost`, which stops the process with exit 3); `async fn sweep_orphans(&self) -> AppResult<u64>`; `async fn fail_own_jobs(&self) -> AppResult<u64>`; `async fn retire(&self) -> AppResult<()>` (deletes the row); `async fn live_replicas(&self) -> AppResult<u32>`. Sweep SQL (Postgres): `UPDATE acquisition_job j SET state='failed', error_code='model.interrupted', finished_at=COALESCE(finished_at, to_char(now() AT TIME ZONE 'utc','YYYY-MM-DD"T"HH24:MI:SS"Z"')), updated_at=now() WHERE j.state IN ('queued','downloading','verifying','extracting') AND NOT EXISTS (SELECT 1 FROM engine_replica r WHERE r.replica_id=j.owner_replica_id AND r.heartbeat_at > now() - make_interval(secs => $1))`. `save_job` on conflict updates only `WHERE acquisition_job.owner_replica_id = excluded.owner_replica_id`, so the owner always wins on its own row and no other replica can write it. Takeover SQL: `UPDATE engine_replica SET instance_nonce=$mine, started_at=now(), heartbeat_at=now() WHERE replica_id=$1 AND instance_nonce=$old AND heartbeat_at=$h0`; one affected row is the only winner.
- [ ] Run: T-FLT-10 to 18 FAIL against the unconditional rule and the unchecked registration.
- [ ] Implement; run PASS; run M1 and M7 on scratchpad copies: T-FLT-10 and T-FLT-17 FAIL (proof logged).
- [ ] Commit: `feat(engine): fail only orphaned jobs by heartbeat lease and refuse a live duplicate replica id`
- **Acceptance:** H7, H8, H8b, H19, F5, F8, F9, F17, F18, F19, M1, M7.

### Task 4: Fleet configuration, tenant on `Principal`
- **Tests:** T-FLT-41, 42, 43, 95 (config table: every key, default, env override, invalid values, F2, F5, F15, F23, F24); characterization of `Config` parsing.
- **Creates:** `src/config/fleet.rs`, `src/config/fleet_unit.rs`. **Modifies:** `src/config.rs` (field `fleet: FleetConfig` only), `tests/support/engine_config.rs` (add the field), `src/auth.rs` (`Principal.tenant`; OIDC claims gain `#[serde(flatten)] extra: HashMap<String, Value>` to read `tenant_claim`; local `Claims` gains the same optional extra), `config/default.toml`.
- **Interfaces:** `pub struct FleetConfig { pub tenancy_enabled: bool, pub tenant_claim: String, pub tenants: Vec<TenantConfig>, pub rate_limit_store: RateStore, pub abuse_guard_per_minute: u32, pub abuse_guard_trusted_proxies: Vec<IpNet>, pub abuse_guard_max_addresses: usize, ... }`; `pub enum RateStore { Local, Database }`; `Principal { ..., pub tenant: Option<String> }`; `Config::validate` rejects `RateStore::Database` with a non-Postgres URL, lease under 3 x heartbeat, more than 256 tenants, duplicate tenant ids, unknown class, `abuse_guard_per_minute == 0` or `abuse_guard_max_addresses == 0` with tenancy on, an unparsable CIDR, negative quotas. CIDR parsing uses `std::net` and a 20-line prefix match (no new crate, NFR-1).
- [ ] Tests FAIL; implement; PASS; commit: `feat(engine): configure fleet state and read the tenant from the verified claim`
- **Acceptance:** H12 (claim path), H16, F2, F5, F15, F23, F24.

### Task 5: Shared limiter
- **Tests:** T-FLT-20 to 25; mutation M2; F14.
- **Creates:** `src/ratelimit/{mod,lease,store}.rs`, migration `0006_rate_window`, `tests/integration/test_shared_ratelimit.rs`, `tests/support/bench_client.rs`. **Modifies:** `src/api/mod.rs` (`AppState.limiter: Arc<Limiter>` replaces `rate`), `src/api/middleware.rs` (stage 1 in `authorize_request` calls the limiter), `security.rs` untouched (`RateLimiter` remains the degraded local limiter).
- **Interfaces:** `pub enum LimitKey { Global, Tenant(Arc<str>) }`; `Limiter::new(config, store: Option<AuditStore>) -> Limiter`; `async fn check(&self, key: &LimitKey, limit: u32) -> AppResult<()>` (429 carries `retry_after_seconds` from the window); `AuditStore::grant_tokens(&self, key: &str, limit: u32, want: u32) -> AppResult<Grant>` with `pub struct Grant { pub granted: u32, pub window_remaining_secs: u32 }`. Grant SQL: `INSERT INTO rate_window (key, window_start, granted) VALUES ($1, w, LEAST($3, $2)) ON CONFLICT (key, window_start) DO UPDATE SET granted = rate_window.granted + LEAST($3, $2 - rate_window.granted) WHERE rate_window.granted < $2 RETURNING ...`, where `w = floor(extract(epoch from clock_timestamp())/60)::bigint`.
- [ ] Tests FAIL; implement; PASS; run M2 on the copy (T-FLT-20 and 22 FAIL).
- [ ] Run the H5 A/A control, then T-FLT-21 against the written bounds (0.25 ms p99, 0.05 ms p50, 1.00 ms ceiling); a void control is repeated, a missed bound is a failed hypothesis.
- [ ] Commit: `feat(engine): share one rate limit across replicas through leased Postgres counters`
- **Acceptance:** H4, H5, H16, F14, M2.

### Task 6: Abuse guard (stage 1 under tenancy)
- **Tests:** T-FLT-26, 27; mutations M8, M9; F16.
- **Creates:** `src/ratelimit/guard.rs`, `tests/integration/test_abuse_guard.rs`. **Modifies:** `src/server.rs` (`axum::serve(listener, router(&state).into_make_service_with_connect_info::<SocketAddr>())` so the peer address is available), `src/api/middleware.rs` (stage 1 in `authorize_request` chooses the guard when `tenancy_enabled`, otherwise today's global limit; it stays middleware, not an `EntryGate`), `observability/fleet.rs`, `tests/support/bench_client.rs` (bind a source address).
- **Interfaces:** `pub struct AbuseGuard`; `AbuseGuard::new(cfg: &FleetConfig) -> AbuseGuard`; `fn client_key(&self, peer: Option<IpAddr>, forwarded_for: Option<&str>) -> GuardKey` (peer IPv6 collapsed to its /64; header read only when `peer` is inside the trusted list; rightmost entry not inside the list; unparsable header or no peer: the peer, or `_noaddr` when absent); `fn check(&self, key: &GuardKey) -> AppResult<()>` (process-local fixed 60 s window, `Retry-After` the seconds left, `_overflow` key beyond `abuse_guard_max_addresses`, expired windows swept on access so memory is bounded). A pure `client_key` is unit tested for the spoofing table (untrusted peer plus header, trusted peer plus header, IPv6, junk).
- [ ] Tests FAIL; implement; PASS; run M8 and M9 on copies (T-FLT-30 and T-FLT-26, and T-FLT-27 respectively, FAIL).
- [ ] Commit: `feat(engine): key the pre-auth limiter per client address when tenancy is on`
- **Acceptance:** H18, F16, M8, M9.

### Task 7: Tenant admission, streaming and WebSocket permits
- **Tests:** T-FLT-30 to 35 (T-FLT-33 also pins `Retry-After` and the `RouteKind` source guard), 40; mutations M3, M6, M10, M11; F10, F11, F12, F20, F21.
- **Creates:** `src/tenancy/{mod,admission,held_body}.rs`, `tests/integration/test_tenancy.rs`, `test_tenant_streaming.rs`, `test_tenant_identity.rs`, `test_admission_order.rs`, `tests/support/tokens.rs`. **Modifies:** the nine inference handlers that plan 2's "Entry points" lists, at the one `enter` call each already has: the context comes from `tenancy::entry_context(&state.tenants, principal, route, kind, model_id)` instead of plan 2's `entry_context`, then `state.admission.enter(ctx)`; for `RouteKind::Unary` the `Entered` drops when the handler returns, for `RouteKind::Stream` (`tts::stream`) the response is wrapped with `HeldBody::wrap(response, entered)`, for `RouteKind::Session` the `Entered` is moved into the `session` task (plan 2 D14: taken at the first accepted `config`; `ws_slots` stays taken at the upgrade as today); `AppState` gains `tenants: Arc<TenantTable>`; `observability/fleet.rs`. It does not edit `src/runtime/admission.rs`, `src/runtime/pool.rs`, or `src/runtime/readiness.rs` (plan 2's; the occupancy comes from `ModelAdmission::occupancy`).
- **Interfaces:** `pub struct TenantId(Arc<str>)`; `pub fn resolve(principal: Option<&Principal>, auth_enabled: bool) -> TenantId`; `pub enum Class { Interactive, Standard, Batch }`; `pub struct Quota { pub rate_per_minute: u32, pub max_concurrency: u32, pub max_ws_sessions: u32, pub class: Class }`; `TenantTable::quota(&self, &TenantId) -> Quota`; `pub struct TenantPermit` (dropped on every exit path); `pub struct TenantRateGate`, `pub struct TenantConcurrencyGate`, `pub struct ClassShedGate`, each `impl EntryGate` (plan 2: `fn stage(&self) -> EntryStage` returning `TenantRate`, `TenantConcurrency`, `ClassShed` respectively; `fn enter<'a>(&'a self, ctx: &'a EntryContext<'a>) -> GateFuture<'a>`): `TenantRateGate` checks the tenant's `LimitKey` and returns `Hold::none()`; `TenantConcurrencyGate` returns `Hold::new(TenantPermit)` (per-replica limit `max(1, floor(Q / n))`) and, when `ctx.kind == RouteKind::Session`, `Hold::new(WsPermit)` instead (limit `max(1, floor(W / n))`); `ClassShedGate` compares `ctx.target.in_use / ctx.target.total` with the class thresholds and returns `Hold::none()` (every `enter` call names a model, so `total` is at least 1 on a validated config; a `total` of 0 is treated as no shed, defensively); each gate's 429 is `AppError::TooManyRequests { retry_after_seconds }` with the values of FR-11; `pub fn install(admission: &mut ModelAdmission, table: Arc<TenantTable>, ...) -> AppResult<()>` calls `register_entry_gate` three times; `pub fn entry_context<'a>(tenants: &'a TenantTable, principal: &'a Principal, route: &'static str, kind: RouteKind, model_id: &'a str) -> EntryContext<'a>` is this plan's replacement for plan 2's function of the same name (tenant from `Principal.tenant`, class from the tenant table, FR-26); `resolve` is used by the metering middleware, which also sees requests that have no principal; `pub struct HeldBody<B>` implementing `http_body::Body`, owning the `Entered` value, counting bytes for metering, and dropping the `Entered` on end of stream, on error, and in `Drop`.
- [ ] Tests FAIL; implement; PASS; run M3, M6, M10, M11 on copies. T-FLT-30 runs its instrument gate first. T-FLT-33 asserts the three gates are registered through `register_entry_gate`, a second gate for any of the three stages is refused, and enter and drop order is 3,4,5 / 5,4,3.
- [ ] Commit: `feat(engine): add per-tenant rate, concurrency, session, and priority admission held to the last byte`
- **Acceptance:** H9, H10, H10b, H10c, H11, H12, F10, F11, F12, F20, F21, M3, M6, M10, M11; FR-11 (Retry-After of stages 3 to 5, T-FLT-33(d)), FR-16 and FR-26 (T-FLT-33).

### Task 8: Metering
- **Tests:** T-FLT-50 to 54; mutation M5; F13.
- **Creates:** `src/tenancy/meter.rs`, `src/persistence/usage.rs`, migration `0005_tenant_usage`, `tests/integration/test_metering.rs`. **Modifies:** `src/api/middleware.rs` (record after `next.run`, byte counts through `HeldBody`), `server.rs` (flush loop, final flush on shutdown).
- **Interfaces:** `Meter::record(&self, tenant: &TenantId, delta: UsageDelta)`; `pub struct UsageDelta { pub requests: u64, pub rejected: u64, pub request_bytes: u64, pub response_bytes: u64, pub compute_micros: u64 }`; `Meter::flush(&self) -> AppResult<usize>`; `AuditStore::flush_usage(&self, rows: &[(TenantId, i64, UsageDelta)]) -> AppResult<()>` as `INSERT ... ON CONFLICT (tenant_id, bucket_start, replica_id) DO UPDATE SET requests = tenant_usage.requests + EXCLUDED.requests, ...`. Response bytes counted by `HeldBody`, so streaming responses are exact.
- [ ] Tests FAIL; implement; PASS; run M5.
- [ ] Commit: `feat(engine): meter requests, payload bytes, and compute time per tenant`
- **Acceptance:** H13, F13, M5.

### Task 9: Store outage behaviour and observability
- **Tests:** T-FLT-60 to 64, 70, 80 to 93, 97, 98; mutation M4.
- **Creates:** `src/ratelimit/store.rs` breaker (if not already), `src/persistence/probe.rs`, `tests/support/tcp_gate.rs`, `test_store_outage.rs`, `test_fleet_durability.rs`, `test_fleet_logging.rs`, `test_fleet_metrics.rs`. **Modifies:** `src/api/mod.rs` (`begin_audit` maps via `map_store_error`, applies `database_op_timeout_ms`), `observability.rs` (module hook). **Interfaces:** `pub struct SharedStoreProbe` implementing plan 2's `ReadinessCheck` (`fn id(&self) -> &'static str` returns `"audit_store"`; `fn check<'a>(&'a self, state: &'a AppState) -> CheckFuture<'a>` returns `CheckOutcome::Failed("audit_store")` when the store is unreachable); `pub fn install(table: &mut ReadinessTable, store: AuditStore) -> AppResult<()>` calls `ReadinessTable::replace` (it adds no row; an unknown id is refused by plan 2's `replace`).
- [ ] Tests FAIL; implement; PASS; run M4.
- [ ] Commit: `feat(engine): make every shared-store function fail closed or degrade as documented`
- **Acceptance:** H6 (T-FLT-70), H14, H15, F6, F7, F14, M4; the readiness path of H14 proves the `replace` of `audit_store`.

### Task 10: Writable-state proof
- **Tests:** T-FLT-19 (Linux only, CI `fleet` job); F22.
- **Creates:** `tests/integration/test_readonly_root.rs`, `tests/support/sandbox.rs`. **Modifies:** nothing in `src/` unless the proof finds a write outside `/tmp` and `model_root`; such a write is a defect fixed in this task by moving it under `std::env::temp_dir()`, with the test unchanged.
- **Interfaces:** `Sandbox::bwrap(root_ro: bool, tmp_rw: &Path) -> Command` wrapping the engine binary with `--ro-bind / / --tmpfs /tmp --dev /dev --proc /proc`.
- [ ] Run the SQLite control first: expect the engine to refuse to start (F22); then run the Postgres workload (start, ready, `/infer`, a download job, SIGTERM): expect PASS or a named write failure to fix.
- [ ] Commit: `test(engine): prove a Postgres replica runs on a read-only root with only /tmp writable`
- **Acceptance:** H20, F22.

### Task 11: Contracts, specifications, CI
- **Tests:** T-FLT-96: `contracts.py generate` then `check`, enforcer suite, feature files parse.
- **Modifies:** `contracts/openapi.yaml` (429 and 503 descriptions), `contracts/api-inventory.md` (rate-limit identity per tenant and per client address), `contracts/events/catalog.yaml` (the twelve new events), `specifications/` (ENG-024, AC-ENG-33 and its check file with the four BLOCKED-by-design limits and their `TICKET-P3-n` ids, `fleet-and-tenancy.feature`, `resilience-and-limits.feature` rows), `.github/workflows/ci.yml` (job `fleet`: Postgres service, `bubblewrap`, runs T-FLT-04, 10 to 19, 20, 26, 27, 30, 31, 34, 35, 50, 60 to 64, 70 on `ubuntu-latest`, timeout 60 minutes), `torviello-engine/config/default.toml`, README config table.
- [ ] Run the gates; commit: `docs(engine): specify fleet state, shared limits, and tenancy`
- **Acceptance:** T-FLT-96 (contract and spec text in sync); no hypothesis is proven here, and CI green means the `fleet` job carries the Linux proofs of H2, H4, H6, H7, H8, H8b, H9, H10, H10b, H10c, H13, H14, H15, H18, H19, H20 (its run ids go to the proof log).

### Task 12: Fleet acceptance run
- **Tests:** T-FLT-21 (A/A gate then bounds), T-FLT-30 (instrument gate first, 7 paired runs plus control arm), T-FLT-70 (200 iterations), plus the full suite on both backends.
- [ ] Run each hypothesis once for the proof log (`reports/2026-12-10-fleet/proof-log.md` with run ids, `psql` outputs, per-iteration summary of H6, the `wc -l` table from Task 1); run the coverage job locally only if load allows, otherwise rely on CI. A failed hypothesis is recorded as failed and the plan is NOT done.
- [ ] Push only with the owner's approval; then `gh pr checks` until green, fixing any red job from its log.
- [ ] Commit: `test(engine): record the fleet acceptance run`
- **Acceptance:** H1, H2, H3, H4, H5, H6, H7, H8, H8b, H9, H10, H10b, H10c, H11, H12, H13, H14, H15, H16, H17 (every mutation M1, M2, M3, M4, M5, M6, M7, M8, M9, M10, M11 recorded failing its named test in Tasks 3 to 9, and every fault F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24 yielding its named outcome), H18, H19, H20; coverage at least 99%.

## Rollout and rollback

Flags, all defaulting to today's behaviour: `database_url` scheme, `rate_limit_store`, `tenancy_enabled`. Order for a fleet: (1) point replicas at Postgres (audit and history shared; verify `replica_live`), (2) enable `rate_limit_store=database`, (3) set `abuse_guard_trusted_proxies` if behind a proxy, then enable tenancy with an empty `[[tenants]]` (metering and the per-address guard only, no quotas; the global `rate_limit_per_minute` stops applying at this step), (4) add quotas tenant by tenant. Observable rollback triggers: `shared_store_up == 0` for 2 minutes, `rate_limit_sync_refills_total / requests > 0.001`, any `metering_dropped_total` increase, or `tenant_requests_total{outcome="limited_rate"}` spiking for a tenant that is within quota, `abuse_guard_decisions_total{outcome="limited"}` rising for many addresses at once (the trusted-proxy list is missing), or any `replica_id_conflicts_total` increase. Rollback is a config change plus restart: `rate_limit_store=local`, `tenancy_enabled=false`; the database URL can stay Postgres. Migrations are forward-only and additive, so older binaries ignore the new columns and tables, with one exception to state plainly: an older binary on the shared Postgres is unsupported (it would apply the old unconditional recovery rule; by-design limit `TICKET-P3-3`). Hand-offs outside the repo: (a) the alert rules in Logging and debugging go to the monitoring owner; (b) plan 2's author receives the composition rule (this plan registers three `EntryGate`s with `register_entry_gate`, replaces the `audit_store` probe with `ReadinessTable::replace`, keeps stage 1 as middleware in `api/middleware.rs`) and the facts this plan relies on, which plan 2 now states in "Entry points, context, ownership and errors" (stage 1 in `authorize_request`, the nine inference call sites, `entry_context` and `RouteKind`, ownership of `Entered`, errors as `AppError` with no header); (c) plan 4's author receives `replica_id` from the pod name (unique by construction, and a duplicate now exits 3 with `replica_id_conflict`), the readiness behaviour (the `audit_store` row, store unreachable gives 503 naming it) with its fleet consequence, the metric `replica_live`, the exact window interval `[ceil(0.98 L), L]`, the fact that a replica needs no writable local state beyond `/tmp` (so `readOnlyRootFilesystem: true` with an `emptyDir` on `/tmp` is supported, H20), the config key `abuse_guard_trusted_proxies` (the chart must set it to the ingress CIDR when tenancy is on), and the two alerts `replica_id_conflicts_total` and `shared_store_up`; (d) the four by-design tickets `TICKET-P3-1` to `TICKET-P3-4` are created before execution (preflight P8); none is left for the owner to open afterwards.

# Part 2: test specification

Shared helpers, `tests/support/`:
- `backend.rs`: `enum TestBackend { Sqlite, Postgres }`; `TestBackend::url(&self, name: &str) -> TestDatabase` (SQLite: a temp directory; Postgres: `CREATE DATABASE t_<uuid>` through `TORCH_TEST_POSTGRES_URL`, dropped in `Drop`); `backend_tests!` macro. A Postgres test with the variable unset panics with a message naming the variable.
- `psql.rs`: `fn psql(url: &str, sql: &str) -> String` runs the `psql` binary (`-X -A -t`) and returns trimmed stdout; used for every count in H2 to H13 so the proofs share no code with the engine.
- `fleet.rs`: `struct Fleet { replicas: Vec<Replica> }`; `Fleet::start(n, &TestDatabase, &[(&str, &str)]) -> Fleet`; `Replica::{url, pid, kill9(), stop_graceful(), sigstop(), sigcont(), restart(), exit_status(), metrics()}`; ports allocated by binding port 0.
- `tcp_gate.rs`: `struct Gate`; `Gate::open(upstream: SocketAddr) -> Gate` forwards bytes; `close()` stops accepting and drops live connections (a dead port); `reopen()` listens on the same port again.
- `tokens.rs`: `fn token(secret: &str, sub: &str, tenant: Option<&str>, roles: &[&str]) -> String` (local HS256) and `OidcFixture` (a loopback JWKS server signing ES256 tokens).
- `sandbox.rs`: `Sandbox::bwrap(tmp_rw: &Path) -> Command` (Linux only).
- `assert_parity.py`: `assert_parity.py <old-rev> <file>...`; per test body, sha256 of the sorted multiset of normalised assertion lines; exit 1 naming the body on any difference.
- `bench_client.rs`: `async fn spray(targets: &[String], total: usize, connections: usize, source: Option<IpAddr>, mk: impl Fn(usize) -> Request) -> Vec<Outcome>` with `Outcome { status, request_id, sent_body_bytes, received_body_bytes, latency }` and `fn percentile(&[Duration], f64) -> Duration`.

`tests/integration/test_persistence.rs` and `test_restart.rs` (`#![cfg(feature = "persistence")]`, macro-generated per backend):
- `T-FLT-01 existing_persistence_bodies_on_both_backends`: the 13 existing bodies unchanged in meaning: `audit_store_migrates_and_records_actions`, `audit_context_and_outcome_are_recorded_before_completion`, `uninitialized_audit_store_fails_closed`, `broken_database_fails_closed` (Postgres: a dead-port URL), `retention_purges_expired_audit_rows`, `job_history_round_trips_and_the_latest_state_wins`, `jobs_in_flight_at_a_crash_are_failed_as_interrupted_on_the_next_start` (seed and restart share `replica_id`, so recovery is immediate on both), `size_cap_removes_the_oldest_settled_rows_and_keeps_pending_ones`, and the rest by their current names. Assertions copied verbatim; only the URL helper and backend-specific corruption setup differ (`a_corrupt_database_file...` and `a_read_only_directory...` become "unreadable database" bodies: SQLite corrupt file, Postgres wrong password; both assert `AppError` fail-closed at initialize).
- `T-FLT-02 existing_restart_bodies_on_both_backends`: the 5 restart bodies against real engine processes on both backends: finished download still reported after kill; in-flight job reported failed as interrupted (engine started with the seed's `TORCH_REPLICA_ID`); corrupt or unreachable database stops startup with the same exit code; config refused exits 2; SIGINT stops gracefully with exit 0.
- `T-FLT-03 parity_is_semantic`: counts macro bodies (18) and generated tests (36); runs `tests/support/assert_parity.py 628c4774 tests/integration/test_persistence.rs tests/integration/test_restart.rs` and asserts exit 0; then proves the guard can fail: on a scratchpad copy it changes one assertion operand in one body and asserts the script exits 1 naming that body, and it removes one assertion and asserts exit 1.
- `T-FLT-06 url_scheme_selects_backend` (unit-level in the same file): `Backend::from_url` table for `sqlite://x`, `sqlite::memory:`, `postgres://x`, `postgresql://x`, `mysql://x` (error), empty (error).
- `T-FLT-07 postgres_purge_runs_on_one_replica_per_tick`: hold `pg_advisory_lock(7450002)` from a `psql` session, call `purge`, assert no rows deleted and `purge` returns `Ok`; release, call again, rows deleted.

`tests/integration/test_migration.rs`:
- `T-FLT-04 three_replicas_starting_together_migrate_once`: 20 repetitions; assertions from H2 via `psql`.
- `T-FLT-05 a_database_from_the_previous_release_upgrades`: fixture SQLite file built by the previous release binary at `tests/fixtures/previous-release.db` (generated once by checking out `628c4774` into the scratchpad and running its test seeding code; committed as a binary fixture with its SHA-256 in the test); assert counts via `sqlite3`, migrations 4 and 5 applied, audit and job rows intact.

`tests/integration/test_fleet_recovery.rs`:
- `T-FLT-10 a_peer_restart_never_fails_a_live_replicas_job` (H7): A live with 5 seeded active jobs (rows written by a store configured with A's id), B killed and restarted 50 times; after each start `psql` shows 5 active rows owned by `a`.
- `T-FLT-11 a_killed_replicas_jobs_fail_as_interrupted_within_the_lease`: `kill9` A; poll `psql` until 5 `failed` rows with `model.interrupted`; elapsed at most `T_ORPHAN` (3 s lease, 1 s heartbeat in test config).
- `T-FLT-12 a_stalled_replica_that_resumes_wins_its_own_job` (F9): `sigstop` A for lease + 2 s; peers fail the job; `sigcont`; A saves `ready`; final row `ready`, `error_code` NULL.
- `T-FLT-13 a_graceful_stop_deregisters_and_peers_sweep_at_once` (H8b, F19): A with 5 active jobs, B and C alive, test config heartbeat 1 s lease 3 s; `SIGTERM` A; `psql` shows no `engine_replica` row for A within 1 s and 5 `failed` `model.interrupted` rows within `T_DEREG` (2 s); `sum(job_recovery_total{kind="orphan"})` is 5; control in the same test: after `kill9` of another replica the rows take at least 2 s (instrument can tell the paths apart).
- `T-FLT-14 a_restart_with_the_same_id_fails_its_own_old_jobs_immediately`.
- `T-FLT-16 a_resumed_replica_keeps_its_identity` (F9): after `sigstop` for lease + 2 s and `sigcont`, the replica heartbeats under its own nonce, no `replica_id_conflict`, still one `engine_replica` row.
- `T-FLT-15 three_sweepers_fail_each_job_exactly_once`: 5 orphan rows, 3 replicas; `sum(job_recovery_total{kind="orphan"})` across `/metrics` equals 5; `updated_at` of each row changes once (psql `xmin` unchanged after the first change).

`tests/integration/test_replica_identity.rs`:
- `T-FLT-17 a_second_process_with_a_live_id_exits_three` (H19, F17): 20 repetitions with the holder live: the second process exits with code 3 within `T_ID_CONFLICT` (3 s), exactly one `replica_id_conflict` line, no listener ever opened, holder's 5 jobs untouched and heartbeat advancing (`psql`); then 20 repetitions of two same-id processes started in the same instant: exactly one reaches `/health/ready` and the other exits 3 (`Replica::exit_status()`).
- `T-FLT-18 a_restart_after_kill_nine_takes_the_id_over` (H19, F18): `kill9` the holder, start the same id within 1 s, 20 repetitions: ready within `replica_heartbeat_secs + 1 s` plus normal startup, one `replica_id_takeover`, the id's old jobs failed once, 0 conflicts.

`tests/integration/test_shared_ratelimit.rs`:
- `T-FLT-20 three_replicas_share_one_limit` (H4, F-free path): `L = 1200`; asserts the accepted count within `[1176, 1200]` per run and the `psql` `granted` figure; 3 runs.
- `T-FLT-21 shared_limiter_overhead` (H5): `rate_limit_lease_size = 32`; first the A/A control (two arm-A engines, asserts `abs(p99 diff) <= 0.05 ms` and `abs(p50 diff) <= 0.02 ms`, otherwise fails as "measurement void, repeat"); then asserts `p99(B) - p99(A) <= 0.25 ms`, `p50(B) - p50(A) <= 0.05 ms`, p99 delta below 1.00 ms, and `sync_refills <= 100`. Thresholds are constants in the test file; there is no frozen file.
- `T-FLT-22 concurrent_grants_never_exceed_the_limit`: 64 tasks call `grant_tokens("k", 500, 7)` until zero; `sum(granted) == 500` exactly and `psql` agrees.
- `T-FLT-23 retry_after_is_the_remaining_window`: a 429 from the shared limiter carries `Retry-After` in `[1, 60]` and within 1 s of `60 - (now mod 60)` read from `psql`; the same value rule for the tenant rate quota is asserted in T-FLT-33(d) (Task 7).
- `T-FLT-24 local_store_is_the_default_and_unchanged` (H16): three replicas on `local` accept `3 L` of `3 L + 600` requests (each limited independently); `Retry-After` is `60`.
- `T-FLT-25 the_window_comes_from_the_database_clock`: after a grant, `psql select window_start = floor(extract(epoch from now())/60) from rate_window` is true.

`tests/integration/test_abuse_guard.rs`:
- `T-FLT-26 the_guard_is_keyed_per_peer_address` (H18, F16): `abuse_guard_per_minute = 600`; (a) A from `127.0.0.2` sends 3,000 requests, B from `127.0.0.3` sends 60: A limited, accepted per replica at most 600, B 0 non-2xx; (b) one peer sends 3,000 requests with 3,000 different `X-Forwarded-For` values: accepted at most 1,800 across the 3 replicas; (c) `abuse_guard_max_addresses = 4` with 8 peer addresses: `abuse_guard_tracked_addresses <= 4`, `outcome="overflow"` counted, `abuse_guard_overflow` logged. Also unit-level `client_key` table (untrusted peer plus header ignored; IPv6 /64 collapse; junk header falls back to the peer).
- `T-FLT-27 a_trusted_proxy_header_is_read_from_the_right` (H18): `abuse_guard_trusted_proxies = ["127.0.0.0/8"]`; `X-Forwarded-For: <rotating>, 203.0.113.9` flooded is limited while `..., 203.0.113.10` is unaffected; a request whose rightmost entry is itself in the trusted list takes the next entry to its left.

`tests/integration/test_tenancy.rs`:
- `T-FLT-30 a_noisy_tenant_cannot_hurt_a_quiet_one` (H9): first the A/A gate (7 B-alone vs B-alone pairs, median p99 ratio in `[0.97, 1.03]`, else fails as "measurement void, repeat"); then 7 paired runs (B 30 rps for 65 s, at least 1,800 samples, from `127.0.0.3`; A from `127.0.0.2` at 500 rps against `rate_per_minute = 3,000`; B quota 6,000; both `max_concurrency = 8`) asserting 0 non-2xx for B in every run, ratio at most 1.10 in every run, A accepted per full window in `[2940, 3000]`, counters equal to the client tally; then the control arm (`tenancy_enabled=false`, global `rate_limit_per_minute = 3,000`, store `database`) asserting at least 50% of B's requests are 429.
- `T-FLT-31 tenant_concurrency_is_bounded_fleet_wide` (H10).
- `T-FLT-32 batch_is_shed_before_standard_before_interactive_on_the_target_pool` (H11): two models with pools of 10 permits; the shed decision is read from `ctx.target`; reads `tenant_admission_total` before and after at occupancy 0.5 and 0.9 of M1; asserts the batch tenant is admitted 200 of 200 on idle M2 while shed on M1.
- `T-FLT-33 a_rejection_at_stage_k_holds_nothing_from_later_stages` (in `test_admission_order.rs`): (a) the three gates are registered through `ModelAdmission::register_entry_gate` with stages `TenantRate`, `TenantConcurrency`, `ClassShed`, and registering a second gate for each of the three stages returns the refusal (`InvalidInput`); (b) for each of this plan's stages (1 guard in `api/middleware.rs`, which is middleware and not an `EntryGate`; 3 `TenantRate`, 4 `TenantConcurrency`, 5 `ClassShed`) force a rejection, in the order of FR-16 (stage 6 and later belong to plans 2 and 5), and assert `tenant_in_flight` returns to 0, no audit row, no `permit_hold` observation, and that a rejection at stage k never ran a gate of a stage above k; (c) enter order is 3,4,5 and drop order 5,4,3 when the `Entered` is moved into a spawned task and dropped there; (d) every rejection of stages 3, 4 and 5 carries `Retry-After` with the FR-11 value (1 to 60 for stage 3, 1 for stages 4 and 5); (e) a source guard: `src/tenancy/admission.rs` contains no `"/ws/"` literal and never calls `starts_with` on `ctx.route` (the gates decide on `ctx.kind`), and the tenant and class of a context come from `tenancy::entry_context`.

`tests/integration/test_tenant_streaming.rs`:
- `T-FLT-34 a_stream_holds_its_permit_to_the_last_byte` (H10b, F20; `HeldBody` owns the `Entered` value): `Q = 6`, 3 replicas; measures the host's loopback buffering by writing to an unread socket and asserts the chosen `/tts/stream` response is at least 8 x that (fails loudly otherwise); 64 slow readers with a 4 KiB receive buffer; asserts exactly 6 open streams, 58 immediate 429s, a 7th request refused while any stream has unread bytes, accepted within 1 s after one stream ends or closes, `tenant_in_flight` 0 within 1 s after all close.
- `T-FLT-35 a_websocket_session_holds_its_permit_for_its_lifetime` (H10c, F21; the session task owns the `Entered` value): `W = 6`, 3 replicas, 64 sessions each sending `config` after the upgrade: exactly 6 get `ready`, 58 get the `rate_limited` error message and are closed; a clean close frees a slot within 2 s; a TCP reset (SO_LINGER 0) of all 6 returns `sum(tenant_ws_sessions)` to 0 within 2 s; process-wide `ws_slots` exhaustion (a separate run with `max_queue_depth` 4) still answers 503 at the upgrade.

`tests/integration/test_tenant_identity.rs`:
- `T-FLT-40 forged_headers_never_change_the_tenant` (H12): 1,000 requests, rotating forged headers; `psql` counts.
- `T-FLT-41 a_token_without_the_claim_is_untenanted`: row tenant `_untenanted`, default quotas, 2xx.
- `T-FLT-42 the_claim_name_is_configurable_for_local_and_oidc_tokens` (OIDC fixture with `tenant_claim = "org"`).
- `T-FLT-43 no_source_file_reads_a_tenant_header`: scans `src/` for `x-tenant`, `x-org`, `tenant` near `headers().get`; asserts none outside `auth.rs`.

`tests/integration/test_metering.rs`:
- `T-FLT-50 metered_requests_equal_the_client_count` (H13): 10,000 requests, 3 replicas, 2 tokens, mix of 2xx and 429 (quota on one tenant), plus 100 requests with an invalid token (`_unattributed`); graceful stop; `psql` sums equal the client tally per tenant and in total.
- `T-FLT-51 metered_bytes_equal_sent_and_received_bytes`: bodies of random lengths 1 to 4,096 bytes; exact equality for `request_bytes` and `response_bytes`.
- `T-FLT-52 metering_stores_no_content`: canary string in every body, header, and query; `psql` dump of every table contains it 0 times; the column list of `tenant_usage` equals the expected eight columns.
- `T-FLT-53 compute_time_matches_a_known_hold` (H13, part b): plan 2's controlled-hold model set to 50 ms, N = 2,000 sequential requests; `sum(compute_micros)` from `psql` is within `[0.97, 1.03] x 2,000 x 50,000` and at most the client latency sum; the expectation comes from N and the fixture, never from the engine's `permit_hold` histogram.
- `T-FLT-54 kill_nine_loses_at_most_one_flush_interval`: with `metering_flush_secs = 5`, kill -9 mid-load; the unmetered count at most `T_FLUSH_LOSS`; also F13 (413: `requests` +1, `request_bytes` +0).

`tests/integration/test_store_outage.rs` (real `Gate` in front of Postgres):
- `T-FLT-60 each_function_follows_the_outage_table` (H14): one assertion block per FR-18 row.
- `T-FLT-61 readiness_follows_the_store_within_the_bounds`: `/health/ready` 503 with `failed: ["audit_store"]` within 2 s of `close()`; 200 within 10 s of `reopen()`; asserts this plan adds no row: the table has the same row ids and orders as plan 2 built it (`audit_store` still at 20, `order::SHARED_STORE`) and its probe is `SharedStoreProbe` after `replace`.
- `T-FLT-62 recovery_needs_no_restart` (H15): PIDs unchanged, `shared_store_up` 1, next window at most `L`, meters flushed with exact equality.
- `T-FLT-63 audit_fails_closed_with_no_side_effect` (F7): `/infer` returns 503 `unavailable` within 600 ms, `Retry-After` present, the model's `permit_hold` count unchanged, no `audit_event` row after recovery for that `request_id`.
- `T-FLT-64 the_limiter_degrades_to_local_windows`: accepted within `[3528, 3600]` with the gate closed (the abuse guard keeps limiting); a slow store (F14) never makes a request wait more than 600 ms.

`tests/integration/test_fleet_durability.rs`:
- `T-FLT-70 kill_nine_at_a_random_point_loses_no_acknowledged_audit_row` (H6, H7; created in Task 9): 200 iterations with the seed logged for replay; per-iteration assertions as in H6 plus H7's A-owned jobs untouched; a summary line per iteration written to the proof log.

Logging and metrics tests:
- `T-FLT-80 .. T-FLT-93` one test per event in the catalogue (`store_backend_selected`, `replica_registered`, `replica_deregistered`, `job_orphan_failed`, `shared_store_degraded`, `shared_store_recovered`, `metering_flush_failed`, `metering_dropped`, `replica_id_conflict`, `replica_id_takeover`, `abuse_guard_overflow`, `global_limit_superseded`, plus the two existing events on Postgres); each captures stdout JSON from a real process, asserts the fields, asserts none of: connection string, token, tenant id, canary; asserts line length at most 512 and level info or above.
- `T-FLT-97 metrics_are_present_and_move`: scrape before and after a scripted workload, assert each metric named in Logging and debugging changes as expected.
- `T-FLT-98 tenant_labels_are_bounded`: 300 distinct unlisted tenants appear as one label value `other`; 257 configured tenants is a config error.

`src/config/fleet_unit.rs`:
- `T-FLT-95 fleet_config_table`: each key's default, env override, and invalid value (F2, F5, F15, F23, F24, duplicate tenant, unknown class, 257 tenants, negative quota, negative `tenant_default_ws_sessions`, invalid CIDR).

Contracts and guards:
- `T-FLT-96 contracts_and_specs_are_in_sync`: runs `contracts.py generate` then `check`, the enforcer 1:1 mapping and CQ-02 guard, and asserts every file in the File Structure table that this plan created is at most 500 lines and that `reports/2026-12-10-fleet/` holds no `thresholds.json` (nothing is frozen from a run).

Read-only root test:
- `T-FLT-19 a_postgres_replica_needs_only_tmp_writable` (H20, F22; `#![cfg(target_os = "linux")]`): first the control: `Sandbox::bwrap` with a `sqlite://data/engine.db` URL must exit non-zero before opening a listener; then the Postgres replica (tenancy and shared limiter on, `model_root` under the sandbox `/tmp`) starts, becomes ready, serves `/infer` and a download job with all 2xx, and exits 0 on SIGTERM; asserts no stdout line carries `error_class` `io`.
