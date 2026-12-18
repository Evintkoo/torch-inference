# Model Lifecycle and Per-Model Admission Implementation Plan

Part 1 is the plan; Part 2 is the test specification. This is plan 2 of 5 (execution order P1 -> P2 -> P3 -> P4 -> P5: plan 1 benchmark lanes and tail latency, plan 3 Postgres and tenancy, plan 4 Kubernetes/Helm/KEDA, plan 5 CUDA). This plan OWNS two shared artefacts that the later plans extend and never redefine: the admission order (section "Admission order", X3) and the readiness table (section "Readiness table", X6). Plan 4 consumes the metric names, the readiness table and the limit gauges fixed here.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or `superpowers:executing-plans`). Steps use `- [ ]` checkboxes.

**Goal:** One engine replica starts from a declared model list, reports ready only when every listed model is loaded and warmed, admits load per model (one lane per model: its own permits, queue, decode slots and batcher) so a slow model cannot starve another, frees idle models by itself, publishes per-model load signals, and drains cleanly on SIGTERM, so an autoscaler (plan 4) has a sound unit to scale.

**Architecture:** Small modules under `runtime/` plus one config module, all inert until configured. (1) `config/lifecycle.rs` holds the new keys. (2) `runtime/serving.rs` loads the listed models after the listener is bound; `runtime/warmup.rs` runs real forward passes inside `ModelManager::load`, so a slot is `Ready` only once warm. (3) `runtime/admission.rs` maps `model_id` to its own **lane**: an `InferencePool` (the existing type, reused), a `PrepareStage` share and a `Batcher`, created together and dropped together; it also owns the admission-order hooks. (4) `runtime/readiness.rs` is the readiness table with its registration hook. (5) `runtime/eviction.rs` unloads idle models in one lock-protected check-and-mark step and reloads on the next request, single-flight. (6) `server.rs` flips a `draining` flag (readiness 503) before it stops the listener. Per-model gauges are RAII-driven, so they cannot drift.

**Tech Stack:** Rust 1.96.1 locally / 1.100.1 in CI (clippy `-D warnings` on both), axum 0.8, tokio 1, prometheus 0.14, tch 0.27 (`torchscript` feature), prost untouched. No new runtime dependency (NFR-3). Versions read from `torviello-engine/services/engine/Cargo.toml` lines 14-37 on 2026-12-10; nothing was fetched from outside the repo. Citation convention (X1): a `@f32e9cd8` after a line number means "line N at the commit f32e9cd8 lineage; re-locate by the symbol named first", because plan 1 moves lines before this plan runs.

**Spec:** none; derived from this conversation. Normative homes to extend: ENG-002 (start, ready, stop), ENG-006 (lifecycle, capacity, eviction; AC-ENG-12), ENG-018 (readiness, metrics; AC-ENG-24), ENG-022 (admission, shutdown; AC-ENG-28), `specifications/features/model-loading.feature`, `health-and-metrics.feature`, `concurrency-and-streaming.feature`.

**Status:** 📋 PLANNED

## What the operator does

1. Sets `serve_models = ["resnet18", "demo-a"]` (or `TORCH_SERVE_MODELS=resnet18,demo-a`) and starts the engine. Time target: process start to `/health/ready` 200 is at most `T_COLD` (frozen in Task 9, with the absolute ceilings below); the operator watches `serving_ready` in the log or polls `/health/ready` (under 1 minute).
2. Optionally sets per-model limits (`[model_limits.resnet18] permits = 2`, optionally `prepare_slots`), `model_idle_unload_ms`, and `shutdown_drain_grace_ms`. Every key left unset keeps today's behaviour.
3. Points the autoscaler at `model_queue_depth{model_id}`, `model_inflight{model_id}`, `model_queue_wait_ms{model_id}` and the limits `model_queue_limit`, `model_permits_limit` on `/metrics` (public route, `api/mod.rs:146` @f32e9cd8).
4. To stop: SIGTERM. Readiness goes 503 at once, the listener closes after `shutdown_drain_grace_ms`, in-flight work finishes, exit code 0 within `shutdown_timeout_ms` (under 20 s with defaults).
5. Diagnosing a replica that never turns ready: `GET /health/ready` names the failed check (`model_load` or `model_warmup`); the log has one `model_serve_failed` record with `model_id`, `check`, `error_code`. Under 2 minutes, no debug level needed.

## Logging and debugging

Production runs at info; every failure is diagnosable from info. Dev and staging run at debug (`RUST_LOG=debug`) and add the literal step events. No debug toggle exists in production.

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `serve_config` | info | `serving::announce` | `listed`, `warmup_runs`, `idle_unload_ms`, `limits`, `drain_grace_ms` | once at start |
| `admission_config` | info | `admission::announce` | `model_id`, `permits`, `queue_depth`, `queue_wait_ms`, `prepare_slots`, `batch_max`, `own_pool` | once per lane at start |
| `model_warm_done` | info | `warmup::run` | `model_id`, `runs`, `load_ms`, `warmup_ms`, `seq` | once per load or reload |
| `model_serve_failed` | error | `serving::load_listed` | `model_id`, `check` (`load`, `warmup`), `error_code`, `seq` | once per failed listed model |
| `serving_ready` | info | `serving::load_listed` | `models`, `since_start_ms`, `seq` | once at start |
| `inference_shed` (existing, `InferencePool::log_shed`, `pool.rs:244` @f32e9cd8) | warn | `InferencePool::log_shed` | existing fields plus `model_id` (omitted for non-lane callers) | at most 1/s per pool |
| `model_idle_evicted` | info | `eviction::sweep` | `model_id`, `idle_ms` | once per eviction |
| `model_reloaded` | info | `eviction::acquire_or_reload` | `model_id`, `load_ms` | once per reload |
| `drain_started` | info | `server::run` | `in_flight_requests`, `grace_ms` | once |
| `drain_finished` | info (`completed`) or warn (`timed_out`) | `server::run` | `outcome`, `abandoned_requests`, `elapsed_ms` | once |
| `readiness_row_registered` | info | `ReadinessTable::register` / `replace` | `check`, `order`, `replaced` | once per row at start |
| `admission_gate_registered` | info | `ModelAdmission::register_entry_gate` / `set_device_gate` | `stage`, `owner` | once per gate at start |
| `warmup_step`, `evict_scan` | debug | `warmup::run`, `eviction::sweep` | `model_id`, `run`, `ms` / `candidates` | per step, dev only |
| `batch_formed` (existing, `flush` in `batch.rs` @f32e9cd8) | debug | `batch::flush` | existing fields plus `model_id` | per batch, dev only |

- **`seq`:** a process-wide `AtomicU64` counter read with `fetch_add` and stamped on `model_warm_done`, `model_serve_failed` and `serving_ready`, so proofs order lifecycle events by sequence number and never by timestamps (H1).
- **Redaction:** only `model_id` (a validated registry id), counts, durations and fixed error codes are logged. Never request content, model output, filenames, paths, or raw error strings. Test T-LIFE-80 greps a full startup, failure, eviction and drain log for the model root path, asset file names and the digest string and requires zero matches.
- **Metrics (names follow the repo convention, see Decisions D1):** `model_queue_depth{model_id}` gauge (requests waiting for a permit, or rows waiting in the model's batcher queue when the lane batches), `model_inflight{model_id}` gauge, `model_queue_wait_ms{model_id}` histogram (observes every request that entered the wait line, shed or not; a request admitted without waiting is not observed), `model_admitted_total{model_id}`, `model_shed_total{model_id}`, `model_loaded{model_id}` gauge (0 or 1), `model_loads_total{model_id,reason}` with `reason` in `api`, `startup`, `reload`, and the four additions of this revision: `model_queue_limit{model_id}` and `model_permits_limit{model_id}` gauges (set once at lane creation; for a lane that batches, `model_queue_limit` is the batcher queue capacity, otherwise the pool's wait-line capacity), `model_prepare_inflight{model_id}` gauge (decode slots in use in the model's lane; 0 when the lane has no decode stage), `model_resident_bytes{model_id}` gauge (sum of the loaded module's parameter and buffer bytes from libtorch tensor sizes; 0 when unloaded). Labels are registry ids only; every registered id gets its series at start, so a scrape shows zeros, never gaps, and the label set is bounded by the registry (AC-ENG-24 cardinality).
- **Alert rules (hand-off to plan 4, not in repo), written as PromQL against the limit gauges:**
  - saturation of the wait line: `model_queue_depth / on(model_id) model_queue_limit > 0.8` for 1 minute (warn);
  - saturation of the permits: `model_inflight / on(model_id) model_permits_limit >= 1` for 5 minutes (warn: the model runs at its ceiling);
  - not ready: `/health/ready` not 200 within `T_COLD_3 + 60 s` of start (page);
  - shedding: `rate(model_shed_total[1m]) > 0` for 5 minutes (warn);
  - eviction thrash: `increase(model_loads_total{reason="reload"}[10m]) > 3` (warn; more than 3 reloads in any 10 minutes; this is the one expression for this rule, owned here and quoted verbatim by plan 4);
  - any `drain_finished` with `outcome=timed_out` (warn).
  T-LIFE-46 evaluates the two ratio expressions from a real scrape (same arithmetic as PromQL, computed from `prom_text` samples) and proves each crosses its threshold when the lane is driven to it and returns below it afterwards.
- **Runbook:** not ready, `failed:["model_load"]` -> check the asset (download status route) and `error_code`; `failed:["model_warmup"]` -> the warm input does not fit the model (`warmup_shape` in the registry); ready but 429s on one model -> raise that model's `permits`, not the global one; reload thrash -> raise `model_idle_unload_ms` or the replica count; `pending:["draining"]` -> the replica is shutting down, do not restart it.
- **Log schema and size cap:** one JSON object per line (existing `init_logging`, `observability.rs:211` @f32e9cd8); the new info events add at most 10 lines per model per process lifetime plus 1 line/s/pool under shedding (existing cap), so a day of steady state adds 0 lines.
- A test exists for every event (T-LIFE-80 .. T-LIFE-89, T-LIFE-94, T-LIFE-95).

## Scope

In: the seven items of the request (declarative serving and readiness gate, warm-up, per-model admission, idle eviction with transparent reload, per-model scaling signals, cold-start budget plus the mmap spike, drain) plus the three revisions of the cross-plan reconciliation: the admission order with its hooks (X3), a per-model batcher and per-model decode slots (X4, X5), and the readiness table with its hook (X6).

Out (other plans own them):
- Benchmark lanes, batching tuning, tail latency, the per-model `batch_max` registry hint and the flipped batching default: plan 1 (it lands first; this plan reads the tree it leaves, preflight P6).
- Postgres, rate limiting, tenancy, the stages 3 to 5 implementations and the shared-store readiness probe: plan 3. Kubernetes, Helm, KEDA, the combined readiness table's fleet consequences: plan 4. CUDA, the stage 7 device permit implementation, the accelerator readiness row, the per-device row ceiling: plan 5.
- Multi-replica coordination: each replica decides alone; that is what makes it scalable.

There is no by-design limit left in this plan. The earlier "shared decode stage" limit and the ticket it needed are removed: decode slots are per model (FR-16, H17, T-LIFE-27). No `TICKET-P2-<n>` id is used.

### Stack and versions

| Component | Version | Why |
|---|---|---|
| tokio | 1 (`Cargo.toml:37`) | spawn, `timeout`, semaphores; unchanged |
| prometheus | 0.14 (`Cargo.toml:18`) | `IntGaugeVec`, `HistogramVec`, `IntCounterVec`; unchanged |
| tch / libtorch | 0.27 / local cache `~/.cache/torviello/libtorch` | real forward passes for warm-up; `CModule::create_by_tracing` (already used in `tests/support/api_traced.rs`) builds the controlled-hold model |
| memmap | none | mmap needs `unsafe`; the main crate has `unsafe_code = "forbid"`; decided mechanically by T-LIFE-73 from the spike measurements |

### Gaps this plan closes (verified by reading the code)

1. **No startup load.** `ModelManager::new` (`runtime.rs:287-318` @f32e9cd8) builds empty slots for every registry record; the only caller of `load` is `POST /models/{modelId}/load` (`api/mod.rs:144` @f32e9cd8, `api/models/mod.rs:65-80`). No startup load exists in `src/` and `config.rs:29-85` has no such key.
2. **Readiness is "at least one model", not "all".** `readiness_state` returns ready as soon as `loaded_models() > 0` (`api/health/mod.rs:84-86` @f32e9cd8), and its checks are a hard-coded sequence that later plans cannot extend without editing it.
3. **No warm-up.** `ModelManager::load` ends at `LoadState::Ready` right after `load_runtime` (`runtime.rs:421-428` @f32e9cd8); the first request pays libtorch's first-call cost.
4. **Admission is global and has no defined order.** One `InferencePool` (`AppState.pool`, built in `build_state` from `inference_permits`, `inference_queue_wait_ms`, `max_queue_depth`, `pool.rs:111-123` @f32e9cd8) serves every model; six handler sites call `state.pool.admit_wait` (`classify/prepared.rs:151,173`, `detect/mod.rs:328`, `tts/mod.rs:129`, `tensor/mod.rs:130`, `stt/mod.rs:131` @f32e9cd8) and WebSocket uses `admit("ws")` (`ws/mod.rs:303` @f32e9cd8). The decode stage (`AppState.prepare`, `PrepareStage` in `prepare.rs`) and the batcher (`AppState.batcher`, `Batcher::from_config`) are also single shared objects: one model's flood can hold the decode slots another model needs, and the single batcher queue lets rows of a model whose permit is held sit ahead of another model's rows (`flush` takes `pool.admit_patient` for the head row's batch before it can gather any other model's rows, `batch.rs:285-296` @f32e9cd8).
5. **Eviction is a hard cap only.** `ModelManager::load` refuses with `CapacityExceeded` at `max_loaded_models` (`runtime.rs:376-379` @f32e9cd8); nothing unloads an idle model.
6. **No per-model signals.** `observability.rs:15-24` @f32e9cd8 holds route-labelled metrics only; `inference_shed_total` is by route (`observability.rs:62-72` @f32e9cd8); no metric exposes a limit, so a ratio alert cannot be written.
7. **Drain does not flip readiness.** `server::run` stops the listener as soon as the signal resolves (`server.rs:43-63` @f32e9cd8); `/health/ready` has no draining state. Batch flusher tasks are detached (`batch.rs:308` @f32e9cd8); they finish because every waiting request handler holds the connection open, which axum waits for, but nothing proves it.
8. **File-size pressure.** Measured with `wc -l` on 2026-12-10: `runtime.rs` 496, `config.rs` 493, `api/mod.rs` 497, `pool.rs` 389, `batch.rs` 384, `server.rs` 301 against the 500-line rule (CQ-02). Three of them are within 7 lines of the cap and must shed code before they can grow (Task 1, X1: each file this plan grows is at most 460 lines before code is added).

### Admission order (X3, owned by this plan)

The ONE admission order for the engine, outermost first. Release is the exact reverse. "Owner" is the plan that implements the stage; this plan implements the registry, the order, and the hooks for the stages it does not own.

| Stage | Name | Owner | Where it runs | Hook P2 provides |
|---|---|---|---|---|
| 1 | global rate limit (existing, pre-auth) | existing: the rate-limit call at the top of `async fn authorize_request` (`api/mod.rs:243-250` @628c4774, before `authenticate_request` at line 253). It moves with `authorize_request` into `api/middleware.rs` in Task 1 and is NOT part of `ModelAdmission`. (`enforce_limits`, `api/mod.rs:289`, is the body-size and decompression limiter, a separate layer that this table does not number.) | middleware | none; the order only fixes that it is outermost |
| 2 | authentication | existing (`authenticate_request`, called by the same `authorize_request`; the `Principal` lands in `RequestContext`) | middleware | none; a handler passes that principal to `entry_context`, which is how it reaches stage 3 |
| 3 | tenant rate quota | P3 | `ModelAdmission::enter` | `EntryGate` with `EntryStage::TenantRate` |
| 4 | tenant concurrency permit | P3 | `ModelAdmission::enter` | `EntryGate` with `EntryStage::TenantConcurrency` |
| 5 | priority-class shed | P3 | `ModelAdmission::enter` | `EntryGate` with `EntryStage::ClassShed`; reads stage 6 occupancy of the TARGET model |
| 6 | per-model admission: ONE stage made of the lane's decode slot (when the lane has one), its wait line and its permit | P2 | `Lane::admit_forward` (and `Lane::prepare` for decode) | none; P3 reads it through `ModelAdmission::occupancy` |
| 7 | device permit (CUDA only; one permit pool per GPU; absent on CPU) | P5 | `Lane::admit_forward`, after the permit | `DeviceGate` set with `ModelAdmission::set_device_gate` |
| 8 | the model's batcher (per model, lives in the lane) | P2 (P1 keeps the single batcher and the `batch_max` hint) | `Batcher::submit` then `flush` | none |
| - | forward | existing | `Admission::run` | none |

Rules that are part of the contract:
- **Stage 6 is one stage.** The per-model queue (the wait line, or the batcher row queue when the lane batches) and the per-model permits are the same stage; no plan may describe them as two. With a decode stage in the lane, the order inside stage 6 is: decode slot (held only while decoding) -> wait line -> permit.
- **Batched path.** In a lane that batches, the unit of stages 6 and 7 is the batch: `flush` takes the permit (stage 6) and the device hold (stage 7) first, then gathers rows (stage 8), then forwards. Rows queue before they are gathered, and that wait is their stage 6 wait (`model_queue_depth` counts it).
- **Occupancy for the class shed.** `ModelAdmission::occupancy(model_id) -> PoolOccupancy { in_use, total }` is permits in use over permits total of the target model's lane pool (for a model without its own pool, the shared default pool). P3's class-shed rule is defined on this value and on nothing else.
- **Release order.** Forward ends -> the device hold (7) drops -> the lane permit (6) drops -> the entered holds drop in reverse stage order (5, 4, 3). A request rejected at stage k holds nothing from stages above k and has never entered any stage below k. Holds are `'static` and `Send`, so a streaming or WebSocket handler can move the `Entered` value into its response body and release stages 3 to 5 at the last byte (P3 FR on streaming).
- **Hot path cost.** With no gate registered (the shipped default) the path adds zero heap allocations (NFR-4). Each registered gate costs the one `Box` its `Hold` needs; the owning plan budgets that.

The exact hook signatures (in `src/runtime/admission.rs`; P3 and P5 implement the traits in their own files and register at startup, and do not edit this file):

```rust
pub type GateFuture<'a> = Pin<Box<dyn Future<Output = AppResult<Hold>> + Send + 'a>>;

/// Dropping a `Hold` releases whatever the gate took.
pub struct Hold(Option<Box<dyn Send + 'static>>);
impl Hold { pub fn new<T: Send + 'static>(guard: T) -> Self; pub fn none() -> Self; }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryStage { TenantRate = 3, TenantConcurrency = 4, ClassShed = 5 }

pub struct PoolOccupancy { pub in_use: usize, pub total: usize }

/// What kind of response the entry point produces, so a gate never matches on a route prefix.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RouteKind { Unary, Stream, Session }

pub struct EntryContext<'a> {
    pub route: &'static str,
    pub kind: RouteKind,              // Unary: one reply; Stream: held body (/tts/stream); Session: WebSocket
    pub model_id: &'a str,
    pub tenant: Option<&'a str>,      // None from `entry_context`; plan 3's version fills it from the principal
    pub class: Option<&'a str>,       // None from `entry_context`; plan 3's version fills it
    pub target: PoolOccupancy,        // stage 6 of the target model, read by `enter`, not by the caller
}

/// The one constructor handlers use (`runtime/admission.rs`). Plan 2 fills `tenant: None`, `class: None`
/// and `target` with an empty occupancy that `enter` overwrites; plan 3 replaces the tenant and class derivation inside this function.
pub fn entry_context<'a>(principal: &'a Principal, route: &'static str, kind: RouteKind, model_id: &'a str) -> EntryContext<'a>;

pub trait EntryGate: Send + Sync {
    fn stage(&self) -> EntryStage;
    fn enter<'a>(&'a self, ctx: &'a EntryContext<'a>) -> GateFuture<'a>;
}

pub trait DeviceGate: Send + Sync {
    /// Stage 7: take one permit on the device the model runs on; held until the forward ends.
    fn acquire<'a>(&'a self, model_id: &'a str) -> GateFuture<'a>;
}

impl ModelAdmission {
    /// Refuses a second gate for the same stage (`InvalidInput`); stage order, not call order, decides run order.
    pub fn register_entry_gate(&mut self, gate: Arc<dyn EntryGate>) -> AppResult<()>;
    /// Refuses a second device gate (`InvalidInput`).
    pub fn set_device_gate(&mut self, gate: Arc<dyn DeviceGate>) -> AppResult<()>;
    /// Runs stages 3 to 5 in stage order; the first error stops the chain and releases what was taken.
    /// Called exactly once per inference request or session ("Entry points" below).
    pub async fn enter(&self, ctx: EntryContext<'_>) -> AppResult<Entered>;
    pub fn occupancy(&self, model_id: &str) -> PoolOccupancy;
    pub fn lane(&self, model_id: &str) -> &Lane;
}
impl Lane {
    pub async fn admit_forward(&self, route: &'static str) -> AppResult<ForwardAdmission>; // stage 6 permit, then stage 7
    pub fn prepare(&self) -> Option<&PrepareStage>;  // stage 6 decode slot
    pub fn batcher(&self) -> Option<&Batcher>;       // stage 8
}
pub struct Entered { /* holds of stages 3..5; released 5, 4, 3 on drop */ }
pub struct ForwardAdmission { /* device hold first, then the permit: drop order is 7 then 6 */ }
```

### Entry points, context, ownership and errors (X3, owned by this plan; plan 3 relies on every line)

`Principal` is `crate::auth::Principal` (`auth.rs:29`: `subject`, `roles`, `scopes`, `actor`, `org_id`, `jti`). It reaches a handler as `RequestContext.principal: Option<Principal>` (`api/mod.rs:45-48`); the inference routes are authenticated (`required_access` returns `inference` / `engine.inference`), so a handler passes `context.principal.as_ref().ok_or(AppError::Unauthorized)?` to `entry_context`.

1. **Stage 1 is middleware, not admission.** The global rate limit is the call at the top of `async fn authorize_request` (`api/mod.rs:243-250` @628c4774), which runs before `authenticate_request` (line 253). Task 1 moves it with the function into `api/middleware.rs`. It is not part of `ModelAdmission`, it has no hook, and it applies to every route. (`enforce_limits`, line 289, limits body size and decompression and is a different layer.)
2. **Call sites: inference entry points only.** The admission chain (stages 3 to 8) applies to the entry points that today take the global pool, and to no other route. Seven pool call sites exist today (`classify/prepared.rs:151,173`, `detect/mod.rs:328`, `tts/mod.rs:129`, `tensor/mod.rs:130`, `stt/mod.rs:131`, `ws/mod.rs:303` @f32e9cd8); they belong to nine handlers, and each handler calls `ModelAdmission::enter` exactly once per request or session, immediately after its model id is known and before its first lane stage:

   | Handler | Routes | `RouteKind` | `enter` is called |
   |---|---|---|---|
   | `classify::classify` | `/classify`, `/api/v1/classify` | `Unary` | after `state.models.acquire` (`classify/mod.rs:158`), before `run_inference`; the two pool sites inside `run_inference` become lane permits, not entries |
   | `detect::detect` | `/detect`, `/api/v1/detect` | `Unary` | after `acquire` (`detect/mod.rs:324`), before the permit |
   | `stt::transcribe` | `/stt`, `/api/v1/stt` | `Unary` | after `acquire` (`stt/mod.rs:126`) |
   | `tts::speak` | `/tts`, `/api/v1/tts` | `Unary` | in `tts::synthesize` after `acquire` (`tts/mod.rs:125`); the value is returned to `speak` |
   | `tts::stream` | `/tts/stream`, `/api/v1/tts/stream` | `Stream` | same `tts::synthesize`, the caller keeps the value |
   | `tensor::infer` | `/infer` | `Unary` | the model id is inside the body, so the parse step keeps running under the default lane's permit as today; `enter` is called with the parsed id before `state.models.acquire` (`tensor/mod.rs:134`), then the parse permit is released and the forward takes the model's lane permit |
   | `ws::audio`, `ws::classify`, `ws::detect` | `/ws/audio`, `/ws/classify`, `/ws/detect` | `Session` | once per session, when the first accepted `config` message selects the model (`ws/mod.rs:242`); a later `config` naming another model switches only the stage 6 lane of later messages and does not enter again (decision D14) |

   Non-inference routes (`/health/*`, `/metrics`, docs, `/api/v1/models` catalog, model admin `load`/`unload`/`download`, `/system*`, the `not_implemented` stubs and the fallbacks) never call `enter`; they are covered by stage 1 and authentication only. Test T-LIFE-96 pins this (H19).
3. **Who builds the context.** Handlers call `entry_context(principal, route, kind, model_id)` (signature above, in `runtime/admission.rs`). Plan 2's version fills `tenant: None` and `class: None`. Plan 3 replaces the tenant and class derivation inside that function, keeping the signature unless it states otherwise. `kind` exists so that a gate decides on `RouteKind::Session` or `RouteKind::Stream` and never on a route prefix.
4. **Who owns the admission value.** `enter` returns `Entered`. The handler keeps it alive until the response is complete: for `Unary` it is a local that drops when the handler returns; for `Stream` and `Session` plan 2 hands it to the caller, which moves it into the response body or the session task. Plan 2 does not define the body wrapper (plan 3 does, `HeldBody`); `Entered` is `Send + 'static` so it can move.
5. **Errors.** A gate returns `AppError`; the existing `AppError` to `application/problem+json` mapping is used unchanged and plan 2 adds no header. A rejection by stage k is the `AppError` that gate returned (plan 3 owns `Retry-After` for its stages).

### Readiness table (X6, owned by this plan)

`/health/ready` is the evaluation of one ordered table. A row is evaluated in `order`; the first row that is not `Ok` decides the response (today's short-circuit behaviour is kept, FR-15), except the listed-models row, which reports every listed model that is pending or failed. `/health/live` is never part of the table and stays 200.

| Order | Row id | Owner | Condition -> response | Body names |
|---|---|---|---|---|
| 0 | `draining` | P2 | draining flag set -> 503, `Retry-After`, `draining: true` | `pending: ["draining"]` |
| 10 | `configuration` | P2 (moved from `readiness_state`, unchanged) | `Config::validate()` errors -> 503 | `failed: ["configuration"]` |
| 20 | `audit_store` | P2 moves today's `persistence`-feature ping into the table unchanged; **P3 replaces its probe** with the shared-store probe through `replace` (a store outage -> 503 naming `audit_store`, because audit fails closed) | store unreachable -> 503 | `failed: ["audit_store"]` |
| 30 | `accelerator` | **P5 adds** through `register` (requested accelerator unavailable under `accelerator_fallback = fail` never reaches ready; under `cpu` the row is `Ok` and the existing `accelerator` body field reports the fallback) | unavailable and `fail` -> 503 | `failed: ["accelerator"]` |
| 40 | `model_catalog` | P2 (moved, unchanged) | registry empty -> 503 | `pending: ["model_catalog"]` |
| 50 | `listed_models` | P2 | `serve_models` non-empty: any listed model `Loading` (load or warm-up running) -> 503 `pending: ["model_load"]`; a listed model `Failed` with a load code -> `failed: ["model_load"]`; with `model.warmup_failed` -> `failed: ["model_warmup"]`; a listed model idle-evicted counts as satisfied (D4); all satisfied -> `Ok` | as stated |
| 60 | `loaded_models` | P2 (moved, unchanged; evaluated only when `serve_models` is empty) | `loaded_models() > 0` -> `Ok`; else an asset is ready -> `pending: ["model_load"]`; else `pending: ["model_assets"]` | as stated |

The body keeps today's fields (`ready`, `pending`, `failed`, `backend`, `loaded_models`, `accelerator`, `request_id`) and gains `draining: true` only while draining (absent otherwise, so the body of an engine that never drains is unchanged).

The extension mechanism (in `src/runtime/readiness.rs`; later plans implement the trait in their own file and register at startup):

```rust
pub enum CheckOutcome { Ok, Pending(&'static str), Failed(&'static str) }
pub type CheckFuture<'a> = Pin<Box<dyn Future<Output = CheckOutcome> + Send + 'a>>;

pub trait ReadinessCheck: Send + Sync {
    fn id(&self) -> &'static str;
    fn check<'a>(&'a self, state: &'a AppState) -> CheckFuture<'a>;
}

pub mod order { pub const DRAINING: u16 = 0; pub const CONFIGURATION: u16 = 10; pub const SHARED_STORE: u16 = 20;
                pub const ACCELERATOR: u16 = 30; pub const CATALOG: u16 = 40; pub const MODELS: u16 = 50; pub const LEGACY_MODELS: u16 = 60; }

impl ReadinessTable {
    /// Adds a row; refuses a duplicate id or a duplicate order (`InvalidInput`).
    pub fn register(&mut self, order: u16, row: Arc<dyn ReadinessCheck>) -> AppResult<()>;
    /// Swaps the implementation of an existing row, keeping its order; refuses an unknown id.
    pub fn replace(&mut self, row: Arc<dyn ReadinessCheck>) -> AppResult<()>;
    pub async fn evaluate(&self, state: &AppState) -> Readiness; // { ready, pending, failed }
}
```

`AppState.readiness: Arc<ReadinessTable>` is built in `build_state` with the P2 rows; P3 calls `replace` for `audit_store` and P5 calls `register(order::ACCELERATOR, ...)` from their own `build_state` extension functions (each in its own file), so neither edits `readiness.rs`. Plan 4 reproduces this table and states the fleet consequence of each row.

## Alternatives considered

| Option | Verdict |
|---|---|
| Load the listed models before binding the listener | Rejected: `/health/ready` would be unreachable (connection refused) during load, so an orchestrator cannot tell "loading" from "dead"; FR-2 needs a 503 with a named check. |
| Parallel startup load | Rejected: concurrent peak memory is the sum of all models and per-model load times become unmeasurable (cold-start budget is per model). Sequential load; revisit only with a measured need. |
| Reuse one global semaphore, add per-model sub-limits | Rejected: a model holding global permits still starves another. Independent pools per model (the existing `InferencePool`, one per id) isolate by construction. |
| Per-model `tokio::sync::Semaphore` written fresh | Rejected: duplicates `WaitSlot`, shed logging and adaptive threads already in `pool.rs`. |
| Keep one shared decode stage and one shared batcher, isolate only the permits | Rejected (X4, X5): a flood of model A's classify requests holds the shared decode slots and the shared batcher queue, so B waits even though B's permits are free (Gap 4). Per-model lanes cost one small struct per model. |
| Admission hooks as a closure list instead of traits | Rejected: a trait names the stage, so registration can refuse a duplicate and the order is data, not call order. |
| Readiness hooks by editing `readiness_state` in each plan | Rejected: three plans editing one function is how a row gets dropped; one table with `register` and `replace` is the single place. |
| Error (503 `model_not_ready`) for a request to an evicted model | Rejected, see D3: every idle-to-busy transition would fail requests. |
| Evict by LRU on capacity only (extend the hard cap) | Rejected: does not return memory when load drops; the owner asked for idle time. |
| Flip readiness from a separate probe task | Rejected: the flag must be set by the same code that stops the listener, in order; one owner (`server::run`). |
| **Chosen:** inert-by-default keys, one lane per model (pool + decode share + batcher), the admission-order hooks, the readiness table, warm-up inside `load`, RAII gauges, single check-and-mark eviction. | |

## Risks

| Risk | Mitigation | Pinned by |
|---|---|---|
| Readiness turns 200 while a listed model is still warming | `Ready` is set only after the warm forward; readiness reads slot state | T-LIFE-20 (H1), mutation M1 |
| An evicted listed model flips readiness to 503 and the load balancer never sends the request that would reload it | Readiness treats an idle-evicted listed model as satisfied (D4) | T-LIFE-52 |
| Eviction races an arriving request | Check `references == 0 && idle` and set `Draining` in one slot-lock critical section; `acquire` increments under the same lock (`ModelManager::acquire`, `runtime.rs:471-481` @f32e9cd8) | T-LIFE-50 (1,000 iterations, H9), M5 |
| Gauges drift on cancellation or panic | Gauge changes live in `Drop` impls (`WaitSlot`, queue mark, permit holder, decode slot) | T-LIFE-33 (H6), M7 |
| Warm input unknown for a model (tensor, audio) | Registry `warmup_shape`; a listed model with no usable warm input is refused at start with exit 1 | T-LIFE-22 table, F3 |
| libtorch keeps freed memory (allocator retention, or macOS never returns pages) so RSS does not drop | Task 3 spike runs FIRST and applies a rule written now (H10 / H10'); the sweeper is not built before the rule is decided | T-LIFE-68, T-LIFE-69, T-LIFE-55 |
| Per-model pools oversubscribe the CPU | Startup log `admission_config`; sizing rule in the runbook (sum of permits x intra threads at most the cores); isolation proof pins `inference_intra_threads = 1` | T-LIFE-40 (H4) |
| One model's decode or batch queue starves another (the shared stages) | One lane per model: own decode slots, own batcher | T-LIFE-67 (H17), T-LIFE-74 (H18), M8, M9 |
| A later plan registers a gate or row that reorders or leaks a hold | Order is data (`EntryStage`, `order::*`); release order proven with real gate implementations; duplicate registrations refused | T-LIFE-47 (H19), T-LIFE-49 (H20), M10, M11 |
| An inference entry point skips `enter` (a tenant quota is bypassed) or a non-inference route calls it (a health probe is shed) | One call per handler at a table-listed place; a counting gate over the whole route table | T-LIFE-96 (H19), M12 |
| A batching default with zero decode slots fails config validation (`Config::validate`, `config.rs:378` @f32e9cd8) | Per-model validation of the same rule; the shipped default config is built and started in a test | T-LIFE-29, T-LIFE-90, F17 |
| Drain returns while a `spawn_blocking` forward still runs | Test with a forward longer than `shutdown_timeout_ms`; process must still exit | T-LIFE-63 (F12) |
| A metric instrument that cannot fail | Independent client and parser, plus mutations M3, M4, M7; client-side concurrency bound with a control | T-LIFE-31, T-LIFE-32, T-LIFE-76 (F16) |
| Config literal sites drift (22 files build `Config { .. }`) | One mechanical edit per site, found by `grep -rl "freeze_at_load:"`; compile errors list any missed site | Task 4 step 3 |

### Risks pinned by tests

Every row above names its test; the Part 2 index maps each test to H/F/FR ids.

## Requirements

Key words follow RFC 2119.

- **FR-1** `serve_models` (TOML list, env `TORCH_SERVE_MODELS`, comma separated, env wins) MUST name registry ids; default empty means today's behaviour (no startup load).
- **FR-2** With a non-empty list, `/health/ready` MUST return 503 until every listed model is `Ready` (loaded and warmed) or idle-evicted (D4); the listener MUST be bound before the first load starts.
- **FR-3** A listed model whose load or warm-up fails MUST keep readiness 503 for the life of the process, the body's `failed` array MUST contain `model_load` or `model_warmup`, and `/health/live` MUST stay 200.
- **FR-4** `model_warmup_runs` (env `TORCH_MODEL_WARMUP_RUNS`, 0 to 32; default 0 with an empty list, 3 with a non-empty list; explicit 0 with a non-empty list is refused) real forward passes MUST run inside `ModelManager::load` before the slot becomes `Ready`; `acquire` MUST refuse the model until then.
- **FR-5** The first request after readiness MUST NOT pay first-call cost (H3).
- **FR-6** `[model_limits.<id>]` (`permits`, `queue_depth`, `queue_wait_ms`, optional `prepare_slots`; env `TORCH_MODEL_LIMITS=id:permits:queue_depth:queue_wait_ms[:prepare_slots],...`, env wins per id) MUST create an independent lane (own pool, own decode share, own batcher) for that model; unlisted models share the default pool and default decode stage (D7) but each still has its own batcher; no entry at all keeps one global pool exactly as today.
- **FR-7** A shed MUST remain `429`, `application/problem+json`, code `rate_limited`, `Retry-After: 1` (`pool.rs:198-204` @f32e9cd8).
- **FR-8** `/metrics` MUST publish the per-model families listed in Logging, updated by RAII so they return to exactly 0 when load stops; the two limit gauges MUST equal the configured limits from the first scrape.
- **FR-9** `model_idle_unload_ms` (env `TORCH_MODEL_IDLE_UNLOAD_MS`, default 0 = off) and `model_idle_sweep_ms` (env `TORCH_MODEL_IDLE_SWEEP_MS`, default 1000, 10 to 60000) MUST unload a model idle for the window; idle means zero references and no guard dropped within the window; the window MUST be at least the sweep period.
- **FR-10** A model with a live `ModelGuard` MUST NOT be unloaded by the sweeper.
- **FR-11** A request for an idle-evicted model MUST reload it transparently, single-flight, and return the same result as before eviction; concurrent requests share one load.
- **FR-12** `shutdown_drain_grace_ms` (env `TORCH_SHUTDOWN_DRAIN_GRACE_MS`, default 0, must be below `shutdown_timeout_ms`) MUST be spent with readiness 503 and the listener still accepting, before the listener stops.
- **FR-13** On SIGTERM every accepted request MUST complete with its real result (including rows in an in-flight batch) within `shutdown_timeout_ms`, the process MUST exit 0, and the clock starts at the signal, not after the grace.
- **FR-14** The engine MUST log, per model, `load_ms` and `warmup_ms`, and `since_start_ms` at `serving_ready` (FR-17 budget).
- **FR-15** With none of the new keys set, behaviour, metrics output for existing families, the readiness body, and every existing test MUST be unchanged.
- **FR-16 (X5)** Decode ("prepare") slots MUST be per model: each lane owns its own `PrepareStage` sized by its `prepare_slots` (default: `inference_prepare_slots` capped at 4 x the lane's permits; 0 stays 0). A lane whose effective batch rows exceed 1 MUST have at least 1 decode slot (the per-model form of the rule in `Config::validate`, `config.rs:378` @f32e9cd8); a flood of one model's decode work MUST NOT delay another model's lane.
- **FR-17 (X4)** The batcher MUST be per model: created with the model's lane and dropped with it, so a batch never contains rows of two models and one model's batch queue never delays another's rows. The per-model row maximum is plan 1's `batch_max` hint when present, else `inference_batch_max`, validated against the device row ceiling (CPU 64, the existing `MAX_ROWS` in `batch.rs`; plan 5 adds the CUDA ceiling).
- **FR-18 (X3)** Admission MUST follow the order in "Admission order": stages 3 to 5 enter in stage order through `EntryGate`, stage 6 is one stage per model, stage 7 is the optional `DeviceGate`, and release is the exact reverse; a registration that duplicates a stage MUST be refused.
- **FR-19 (X6)** `/health/ready` MUST be the evaluation of the readiness table; a row added through `register` or swapped through `replace` MUST take effect without any edit to P2's rows, and a duplicate row id or order MUST be refused.
- **NFR-1** Every touched source file MUST be at most 500 lines (and at most 460 before this plan adds code, X1); one test file per source file.
- **NFR-2** Line coverage MUST stay at or above 99% on Rust 1.96.1.
- **NFR-3** No new runtime dependency.
- **NFR-4** The admission hot path MUST add zero heap allocations per request with no extension gate registered (existing `alloc_baseline` budget, `Cargo.toml:203` @f32e9cd8); metric handles are resolved once per lane.
- **NFR-5** The sweeper MUST cost one lock per slot per tick and no busy loop (`model_idle_unload_ms = 0` spawns no task).

## Acceptance: hypotheses and proofs

Every hypothesis is falsifiable, has a number, an experiment, a deciding observable and a falsification condition. A FAILED hypothesis is reported as failed with its log and the plan is NOT done; no outcome here is an acceptable completion by being reported. Hosts for timing proofs run the existing host gate first (load average below 1.0 per used core, no other Cargo job). Any latency-ratio criterion tighter than 1.25 (here `T_ISO`) carries an A/A noise gate first (X9): the same arm against itself must land in `T_AA`, otherwise the measurement is void and repeated, never waived; it uses at least `T_PAIRS` paired runs and at least 1,000 samples behind every p99.

Named thresholds:

| Name | Value | Meaning |
|---|---|---|
| `T_POLLS` | 1,000 | minimum readiness polls before ready, else the instrument is too coarse and the test fails |
| `T_WARM` | 1.20 | median over 20 fresh-process trials of (first request latency / p50 of the next `T_WARM_N`) |
| `T_WARM_MAX` | 1.50 | the worst single trial, and the bound on the first request after the first 200 in H1 |
| `T_WARM_CTRL` | 1.50 | the warm-up-off control median must be at least this, else the instrument is blind and the test fails |
| `T_WARM_TRIALS` | 20 | fresh-process trials per model in H3 |
| `T_WARM_N` | 200 | steady-state sample after the first request |
| `T_ISO` | 1.10 | B's p99 with A saturated over B's p99 alone (median of `T_PAIRS` alternating pairs); any single pair above 1.25 also falsifies |
| `T_PAIRS` | 7 | paired runs in every ratio proof (H4, H17, H18) |
| `T_B_SAMPLES` | 10,000 | B requests per arm per pair, so B's p99 stands on 100 tail samples and the p99 of each arm on at least 1,000 samples x 10 (B at 200 requests/s for 50 s; if B's alone p50 exceeds 2.5 ms the rate is lowered to keep utilisation at most 0.5 and the duration lengthened to keep 10,000 samples; fixed before the run from B's alone p50) |
| `T_AA` | [0.97, 1.03] | A/A gate: B alone against B alone, median ratio of `T_PAIRS` runs; outside it the measurement is void and repeated |
| `T_SENT` | 10,000 | requests in the accounting run |
| `T_IDLE` | 10,000 ms | idle window in the process-level eviction proof |
| `T_EVICT_LATE` | 1,500 ms | unload happens at or after `T_IDLE` and by `T_IDLE + 1,500 ms` (one sweep period plus 500 ms; tighter than the +5 s minimum) |
| `T_RACE` | 1,000 | iterations of the evict/acquire race |
| `T_FREE` | 0.80 | share of the model's measured footprint returned (applies when Task 3's rule selects H10; otherwise H10' below) |
| `T_RSS_REUSE` | 1.05 | H10': RSS after a second (and a fifth) load over RSS after the first load |
| `T_HOLD` | 200 ms | forward time of the controlled-hold model: measured median within +-10% of it, coefficient of variation at most 5% over 30 single-client runs, else the instrument is not fixed and the test fails |
| `T_Q` | max(2 ms, 5% of the client-derived mean wait) | allowed gap between the histogram's mean queue wait and the client-derived wait (H7) |
| `T_ORDER_N` | 1,000 | requests per stage-rejection case in the admission-order proof (H19) |
| `T_DRAIN_FLIP` | 100 ms | first 503 after SIGTERM (named so it cannot collide with plan 1's `T_FLIP`, X7) |
| `T_GRACE` | 500 ms | drain grace in the proof |
| `T_COLD`, `T_COLD_3` | frozen once in Task 9 as `min(ceil(1.25 x p95 of 30 runs, to 50 ms), ceiling)`; the first 30 runs are judged against the ceiling | process start to ready, ResNet-18 alone and the 3-model list |
| `T_COLD_CEIL` | ResNet-18 alone: `min(3 x (median load_ms + median warmup_ms) + 1,000 ms, 10,000 ms)`; 3-model list: `min(3 x sum over models of (median load_ms + median warmup_ms) + 3 x 1,000 ms, 14,000 ms)` | pre-registered absolute ceilings (X8), written now. The 10,000 ms is the benchmark-host bound for ResNet-18; the 14,000 ms adds 2 x 2,000 ms for the two small demo modules |
| `T_COLD_RUNS` | 30 | recorded runs per case before the freeze |
| `T_MMAP` | 0.25 | mmap is only worth adopting if file read plus copy is at least this share of `load_ms` |
| `T_ALLOC` | 0 | extra allocations per admitted request with no extension gate |

| ID | Hypothesis | Experiment | Deciding observable | Falsified if |
|---|---|---|---|---|
| H1 | Readiness never precedes the last warm-up | Real binary, 3 listed models (ResNet-18, `engine-demo-torchscript`, `engine-demo-affine`), `warmup_runs` 3; a raw-TCP client polls `/health/ready` back to back from spawn until the first 200. Oracle A: the engine's own log read from the child's stdout, ordered by the `seq` field. Oracle B (independent of the log): within 5 ms of the first 200 the client sends one classify request to each listed model | A: every `model_warm_done.seq` is smaller than `serving_ready.seq`, and no `model_warm_done` follows `serving_ready`; count of 200s before the last `model_warm_done` line is read; polls before ready. B: latency of each first request over that model's p50 of the next `T_WARM_N` | A: any 200 before the last `model_warm_done` line is read, or any seq inversion; fewer than `T_POLLS` polls (too coarse); ready later than `T_COLD_3`. B: any first request above `T_WARM_MAX` (readiness preceded warm-up even if the log says otherwise). The H3 control proves oracle B can see a cold model |
| H2 | A failed listed model holds readiness at 503 forever, named, with no leaks | Same start, one asset digest corrupted (F2), then one `warmup_shape` wrong (F3); poll 60 s at 20 ms | status of every poll; `failed` array; liveness status; log grep | any 200; `failed` lacks `model_load` (F2) or `model_warmup` (F3); `/health/live` not 200; the root path, an asset file name or the digest appears in the log |
| H3 | Warm-up removes first-call cost per model | 20 fresh-process trials per model (`T_WARM_TRIALS`): start, wait ready, 1 request, then `T_WARM_N` more, sequential. Control: 20 trials of an engine with `warmup_runs` 0 and POST `/load` | per trial first latency over p50 of the next 200; median and max per model | any listed model with median above `T_WARM` or any trial above `T_WARM_MAX`; or the ResNet-18 control median below `T_WARM_CTRL` (the instrument cannot see first-call cost, so the test fails) |
| H4 | One saturated model does not hurt another, with the SHIPPED defaults | the effective shipped default `Config`: the value `Config::load()` returns with `TORCH_CONFIG` unset, no other `TORCH_*` tuning variable and no extra TOML (plan 1 sets its defaults in code in `config/perf.rs` and `config/default.toml` keeps those keys commented out, so the text of that file is never read or parsed by the proof); the resulting `inference_batch_max` and `inference_prepare_slots` are taken from that `Config` and cross-checked against the engine's own `admission_config` event, and both are recorded in the proof log; no override; A = ResNet-18 `permits 1, queue_depth 2`, B = `engine-demo-torchscript` `permits 1`, `inference_intra_threads 1`; A driven by 4 concurrent closed-loop clients per permit slot over limit; B at the `T_B_SAMPLES` rate. First the A/A gate: `T_PAIRS` runs of B alone vs B alone must land in `T_AA`. Then `T_PAIRS` alternating pairs of (B alone, B with A saturated), each arm with `T_B_SAMPLES` B requests | median ratio of B's p99; every pair; B's shed count; A's shed count; if the shipped default has `inference_prepare_slots > 0`, the scraped max of `model_prepare_inflight{A}` | A/A outside `T_AA` (void, repeat); median above `T_ISO`; any pair above 1.25; B sheds any request; A sheds none (saturation not reached); shipped prepare slots above 0 and `model_prepare_inflight{A}` never reached A's slot count (the decode stage was not saturated, so isolation was not exercised); control F10 (one global pool) does not break it |
| H5 | Admission accounting is exact | `T_SENT` requests at model A (`permits 2, queue_depth 4, queue_wait_ms 50`), 16 clients; a second, independent client scrapes `/metrics` | client counts `ok`, `shed`, `other`; scraped `model_admitted_total`, `model_shed_total` | `ok + shed + other != T_SENT`; `other != 0`; `model_admitted_total != ok`; `model_shed_total != shed`; admitted + shed != `T_SENT` |
| H6 | In-flight never exceeds the limit, the gauges return to 0, and the limit gauges equal the configuration | Controlled-hold model (`T_HOLD`), `permits 2, queue_depth 4`, 16 closed-loop clients for 20 s; the scraper reads every 2 ms (at least 2,000 samples) including `model_permits_limit` and `model_queue_limit`; in-process variant reads `peak_in_flight()`; then idle 1 s and scrape 10 times at 100 ms. Independent client-side bound (does not read any engine metric): with the minimum alone forward time `h_min` measured over 30 single-client runs, completed requests over the run must not exceed `permits x (duration / h_min) + permits` | max of `model_inflight`; peak; final values; client completion count against the bound; limit gauges against the TOML | any gauge sample above `permits`; peak above `permits`; any of the 10 final `model_inflight`, `model_queue_depth`, `model_prepare_inflight` samples non-zero (all models); client completions above the bound (the gauge was wrong or permits leaked); `model_permits_limit` or `model_queue_limit` differs from the configured value in any sample; control F16 does not violate the bound |
| H7 | The queue-wait histogram is true | Controlled-hold model (`T_HOLD`, fixed 200 ms forward), `permits 1`: request 1 holds the permit, request 2 is sent 20 ms later and queues behind it; 200 repetitions; client-derived wait = latency of request 2 minus the alone latency (median of 20 alone runs) | mean of `model_queue_wait_ms` over the 200 (sum over count) versus the mean client-derived wait | absolute gap above `T_Q`; `_count` differs from 200 (request 1 takes the fast path and is not observed); the hold model fails its `T_HOLD` check |
| H8 | Idle eviction is on time and not early | `model_idle_unload_ms = T_IDLE`, `sweep 1000`; one request, then wait | wall time from the last response to `GET /models/{id}` reporting `unloaded`, and `model_loaded` 0 | earlier than `T_IDLE`; later than `T_IDLE + T_EVICT_LATE` |
| H9 | A referenced model is never unloaded | In-process: `idle 10 ms, sweep 10 ms`; `T_RACE` iterations: acquire a guard at a random 0 to 25 ms offset, hold 0 to 15 ms, infer, assert; plus one guard held 3 x `T_IDLE` | each iteration's infer result and slot state | any infer error; any state other than `Ready` while a guard is live; model unloaded while held |
| H10 | Eviction returns memory (selected by Task 3, rule below) | Real binary, ResNet-18; RSS read by `ps -o rss= -p <pid>` from the test: baseline after start with no model, loaded and idle, 2 s after eviction | `(loaded - baseline)` footprint and `(loaded - after)` | freed share below `T_FREE` |
| H10' | If Task 3 proves RSS cannot be returned on the host: the model's memory is released and does not leak | Same process, 5 load/evict cycles; `model_resident_bytes` from the scrape; the same bytes computed independently in the test process by loading the asset with `tch` and summing parameter and buffer sizes; physical footprint read from outside (`vmmap -summary` on macOS, `smaps_rollup` Private_Dirty on Linux) | per cycle: gauge loaded vs independent bytes; gauge after eviction; footprint after eviction vs loaded; RSS after cycle 2 and 5 over RSS after cycle 1 | gauge differs from the independent bytes by more than 1%; gauge not exactly 0 after eviction; footprint after eviction above footprint loaded; RSS after cycle 2 or cycle 5 above `T_RSS_REUSE` x RSS after cycle 1 |
| H11 | Reload is transparent and single-flight | After eviction, 50 concurrent requests; compare with the pre-eviction output | statuses, bodies, `model_loads_total{reason="reload"}` delta | any non-200; any body differs bit for bit; delta not exactly 1; `model_reloaded` not logged once |
| H12 | Drain loses nothing | Real binary, ResNet-18, `permits 2`, batching on (`inference_batch_max 8`, prepare slots 4), grace `T_GRACE`, `shutdown_timeout_ms` 5,000; 64 closed-loop clients (one connection per request, stop sending on the first 503 readiness they see) run 3 s, then SIGTERM | per request: status, full body, equality to the pre-run golden result; exit status and elapsed | any request with a response start that is not a complete 200 with its golden body; any connection reset on a connection the client opened while ready; exit not 0; elapsed above 5,000 ms; fewer than 500 requests finished before SIGTERM (load too light) |
| H13 | Readiness flips before the listener closes | Same run; a poller hits `/health/ready` every 5 ms from SIGTERM | time to first 503 with `"draining":true`; connect attempt at first-503 + 400 ms | first 503 later than `T_DRAIN_FLIP`; that connect fails (listener already closed); `/health/live` not 200 during the grace |
| H14 | Cold start is bounded by a ceiling written before the first run | `T_COLD_RUNS` (30) runs of start-to-first-200 for ResNet-18 alone and for the 3-model list. The first 30 runs are judged against `T_COLD_CEIL` (computed from those runs' median `load_ms` and `warmup_ms`); then `T_COLD` and `T_COLD_3` are frozen once as `min(ceil(1.25 x p95, to 50 ms), T_COLD_CEIL)` | per-run time; log `load_ms` + `warmup_ms`; p95 | p95 of the 30 runs above `T_COLD_CEIL` (H14 FAILED, nothing is frozen, the plan is not done); after freeze: any run above its threshold; `sum(load_ms + warmup_ms)` above `since_start_ms`; before freeze: fewer than 30 recorded runs; the fixture edited after the freeze |
| H15 | The mmap decision is evidence, not opinion | Task 9 spike: time `read` of the asset, `load`, first forward, for ResNet-18, 10 runs cold and warm page cache, recorded in `tests/fixtures/mmap_spike.json` by the test; T-LIFE-73 computes the decision from that file, from the recorded Q1 result (a test that tries to load through a reader and records pass or fail) and from `preflight.json` | the computed `decision` field against the one written in `mmap-spike.md` | the answers file states a decision different from the computed one; an answer lacks a number; mmap code or a `memmap` dependency exists while the computed decision is `not_adopted`; adoption without `T_MMAP` met, `unsafe_crate_allowed` true and Q1 pass |
| H16 | Defaults change nothing | Whole existing suite plus `alloc_baseline` with none of the new keys; a metrics-output diff of existing families; the readiness body diff; the effective shipped default `Config` (`Config::load()` with no overrides, as plan 1 leaves it) validates and the engine starts from it | exit codes; allocation counts | any existing test fails; allocation count per admitted request above baseline + `T_ALLOC`; the shipped default config fails `Config::validate` or the engine does not start (X5) |
| H17 | Decode slots are per model (X5) | the effective shipped default `Config` (`Config::load()`, no overrides, as in H4) with exactly two keys set, `inference_prepare_slots = 4` and `inference_batch_max = 8` (a documented non-default, so the decode stage is exercised whatever plan 1 ships); the effective values of every other key are printed from the engine's `admission_config` event into the proof log; A = ResNet-18 `permits 1, prepare_slots 2`, B = `engine-demo-torchscript` `permits 1, prepare_slots 2`; A flooded with classify requests carrying large images so A's decode slots stay full; B at the `T_B_SAMPLES` rate; `T_PAIRS` alternating pairs with the A/A gate | median ratio of B's p99; `model_prepare_inflight{A}` max and `{B}` max; B's shed count | A/A outside `T_AA`; median above `T_ISO`; any pair above 1.25; `model_prepare_inflight{A}` never equals 2 (stage not saturated); B sheds; control F15 (`model_limits` removed, one shared stage) does not show harm |
| H18 | Batches and batch queues never cross models (X4) | Same forced-on config; A = hold model (`T_HOLD`) `permits 1` with 5 requests keeping its permit held and its queue full; 200 sequential batched classify requests to B; debug log `batch_formed` read | every B request's latency over B's alone p50 (measured first, median of 50); the `model_id` of every `batch_formed` and the rows of each batch | any B latency above 5 x B's alone p50; any `batch_formed` carrying more than one `model_id`; the batcher of a lane still alive (a `Weak` upgrade succeeds) after the lane is dropped in T-LIFE-28; control: M9 (one shared batcher) makes this fail |
| H19 | The admission order and the release order hold, a rejecting stage leaves nothing held, and every inference entry point enters exactly once while no other route enters (X3) | (a) In-process, real `ModelAdmission` with real `EntryGate` and `DeviceGate` implementations written in the test that record `enter` and `drop` into one ordered log; `T_ORDER_N` requests with no rejection, then `T_ORDER_N` requests for each rejecting stage (3, 4, 5, 6 by an exhausted permit, 7). (b) T-LIFE-96: the real router and a registered counting `EntryGate` (a real gate that counts `enter` calls per `route` and `kind`); one real request per route of the full route table (every `.route(` literal in `api/mod.rs` and every path in `contracts/openapi.yaml`; a route absent from the test's classification table fails the test), one real WebSocket session per `/ws/*` route sending `config` then three media messages | (a) the recorded sequence per request. (b) the counting gate's count per route: inference handlers exactly 1 per request (`Unary`, `Stream`) or per session (`Session`), every other route 0 | any sequence other than enter 3, 4, 5, 6, 7 and drop 7, 6, 5, 4, 3; a rejecting stage k with any stage above k entered or any stage below k not released; a second gate for one stage accepted; `occupancy` differing from the lane pool's permits in use / total at the instant the class gate ran; M10 (device hold dropped after the permit) does not fail this test; (b) any inference route with a count other than 1, any session that enters more than once or enters before `config`, any non-inference route (health, metrics, docs, catalog, model admin, `/system*`) with a count above 0, a router route missing from the classification table, `kind` not equal to the table's (`Unary`, `Stream`, `Session`); M12 (one call site removed) does not turn T-LIFE-96 red |
| H20 | The readiness table is extensible without editing P2's rows (X6) | In-process, real `ReadinessTable` and `AppState`; rows from the table in this document are registered, then a `replace` of `audit_store` and a `register` at `order::ACCELERATOR` by test-local real `ReadinessCheck` implementations (the shapes plan 3 and plan 5 will use); over HTTP with the real router | status, `pending`, `failed` per scenario: store down, accelerator `fail`, accelerator `cpu`, draining, all clear | a registered row that fails does not produce its named check in the 503 body; a `cpu` fallback row blocks readiness; a duplicate id or order accepted; `replace` of an unknown id accepted; the order of evaluation differs from `order`; M11 (extension rows skipped) does not fail this test |

### Fault-injection matrix

Each row edits exactly one input and expects a named phase, status and exit code. The check that the instrument can fail is the row itself.

| F | Edit | Expected |
|---|---|---|
| F1 | `serve_models = ["no-such-model"]` | startup phase, exit 1, `startup_failed`, no listener ever bound |
| F2 | one listed asset's bytes changed by one byte | `/health/ready` 503 forever, `failed:["model_load"]`, slot `error_code` equal to what `POST /models/{id}/load` returns for the same asset; `model_serve_failed` once |
| F3 | one listed model's `warmup_shape` wrong for its input | 503 forever, `failed:["model_warmup"]`, `error_code` `model.warmup_failed` |
| F4 | 3 listed models, `max_loaded_models = 2` | config phase, exit 2, `config_rejected` |
| F5 | `serve_models` non-empty, `model_warmup_runs = 0` | config phase, exit 2 |
| F6 | `[model_limits.ghost]` for an id not in the registry | startup phase, exit 1 |
| F7 | `model_limits` with `permits = 0` | config phase, exit 2 |
| F8 | `model_idle_unload_ms = 500`, `model_idle_sweep_ms = 1000` | config phase, exit 2 |
| F9 | `shutdown_drain_grace_ms >= shutdown_timeout_ms` | config phase, exit 2 |
| F10 | H4 with `model_limits` removed (global pool, permits 1) | the run MUST show B shed or ratio above `T_ISO`; if it does not, the isolation instrument is broken and the test fails |
| F11 | H9 with the guard dropped before the sweep | the model IS evicted within `T_EVICT_LATE` (proves the sweeper works, so "never evicted" means something) |
| F12 | SIGTERM with a forward running 10 s and `shutdown_timeout_ms = 300` | exit 0 within 300 ms + 250 ms teardown, `drain_finished outcome=timed_out`, `abandoned_requests >= 1`, the client sees the failure (proves H12's client can see loss) |
| F13 | H13 with `shutdown_drain_grace_ms = 0` | the first-503 observation MUST fail (connection refused), proving the poller detects an early close |
| F14 | H12 client that ignores 503 and keeps opening connections | refusals are counted as `not_accepted` and never as `reset`; a reset is only counted for a connection that was established |
| F15 | H17 with `model_limits` removed (one shared decode stage, one default pool) | the run MUST show B shed or ratio above `T_ISO`; if not, the decode-isolation instrument is broken and the test fails |
| F16 | H6 with `permits 4` evaluated against the bound for `permits 2` | the client-side completion bound MUST be violated, proving the bound can fail |
| F17 | `[model_limits.a] prepare_slots = 0` while model a's effective batch rows are above 1 | config phase, exit 2, `config_rejected` |
| F18 | a second `EntryGate` for one stage, a second `DeviceGate`, a duplicate readiness row id, a duplicate order, `replace` of an unknown id | each returns `InvalidInput` at registration; none changes the table or the chain |
| F19 | H7 with the hold model replaced by a model whose forward time varies by more than 5% | the `T_HOLD` check MUST fail the run (proves the instrument is fixed, not assumed) |

Mutation checks (Task 11): M1 readiness ignores the last listed model (H1 fails); M2 warm-up forward skipped (H3 fails); M3 handlers use the default pool (H4 fails); M4 shed counter not incremented (H5 fails); M5 sweeper ignores `references` (H9 fails); M6 `draining` set after the listener future resolves (H13 fails); M7 `WaitSlot::drop` skips the gauge decrement (H6 fails); M8 lane B's decode stage replaced by lane A's (H17 fails); M9 all models share one batcher (H18 fails); M10 device hold dropped after the permit (H19 fails); M11 readiness evaluation skips rows registered after startup (H20 fails); M12 the `enter` call removed from one inference handler, `detect::detect` (T-LIFE-96 fails with count 0 for `/detect` and `/api/v1/detect`). Procedure: commit first, copy the file to the scratchpad, mutate the working copy, run the one test, restore by copying back from the scratchpad (never `git checkout` after a mutation).

### Given / When / Then

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| 3 listed models, process just spawned | a client polls readiness continuously | no 200 before the last model's `model_warm_done`; the first requests after the first 200 are warm; ready by `T_COLD_3` | FR-2, FR-14 | T-LIFE-20 |
| a listed asset is corrupt | 60 s of polling | 503 each time, `failed` names `model_load`, liveness 200 | FR-3 | T-LIFE-21 |
| a warmed model | the first request arrives (20 fresh processes) | median at most 1.20 x the next-200 p50, worst at most 1.50 | FR-4, FR-5 | T-LIFE-23 |
| A saturated at 4x, B lightly loaded, shipped defaults | both run | B p99 within 1.10x of alone (A/A gate first), B shed 0 | FR-6 | T-LIFE-40 |
| A floods decode, B decodes | both run | B p99 within 1.10x of alone, A's decode slots full | FR-16 | T-LIFE-67 |
| A's permit held and its batch queue full | B sends batched requests | B is served within 5 x its alone p50; no batch holds two models | FR-17 | T-LIFE-74 |
| 10,000 requests sent | all answered | admitted + shed equals sent; scrape equals client counts; gauges end at 0; limit gauges equal config | FR-7, FR-8 | T-LIFE-31, T-LIFE-32, T-LIFE-46 |
| a request passes stages 3 to 7 | it completes or is rejected at any stage | entered 3..7 in order, released 7..3, nothing above a rejecting stage held | FR-18 | T-LIFE-47 |
| a counting gate is registered on the real router | one request per route and one session per `/ws/*` route | each inference entry point counted exactly once, every non-inference route zero | FR-18 | T-LIFE-96 |
| rows registered by later plans | readiness is read | each failing row is named; `cpu` fallback does not block | FR-19 | T-LIFE-49 |
| a model idle for `T_IDLE` | the sweeper runs | unloaded between `T_IDLE` and `T_IDLE + 1,500 ms`, memory released as the Task 3 rule says | FR-9 | T-LIFE-54, T-LIFE-55 |
| a request holds a model | the sweeper runs 1,000 times | never unloaded | FR-10 | T-LIFE-50 |
| an evicted model, 50 concurrent requests | they arrive | one load, 50 identical results | FR-11 | T-LIFE-56 |
| SIGTERM under load | the grace elapses | readiness 503 first, all accepted requests complete, exit 0 in time | FR-12, FR-13 | T-LIFE-60, T-LIFE-61 |
| no new key set | the full existing suite runs and the shipped config starts | unchanged | FR-15 | T-LIFE-90 |

## Execution contract: one shot, nothing left open

- **Preflight gate.** Everything the run needs from Evint is listed here; if any item is missing the run prints this list and stops, and nothing is built on a guess.
  - **P1** Owner confirms the config key names and metric names in this document (plan 4 consumes them), including the naming deviation in D1 and the hook signatures in "Admission order" and "Readiness table" (plans 3, 4 and 5 are aligned to them).
  - **P2** A traced ResNet-18 TorchScript asset exists at the path the bench registry resolves (`pipelines.registry.torchscript_path(BENCH_RESNET, "plain")`); the owner exports it as `TORVIELLO_BENCH_RESNET18=<absolute path>`. If the file is missing the run stops (the tests fail loudly, they never skip).
  - **P3** libtorch cache present: `export LIBTORCH=$HOME/.cache/torviello/libtorch/torch LIBTORCH_BYPASS_VERSION_CHECK=1`.
  - **P4** Host quiet: load average checked before each Cargo run; at most 4 cores in use by these tests; `nice -n 10`, `-j 2`, no overlapping Cargo; a 10 minute incremental / 20 minute clean wall-clock limit; stop and report on timeout.
  - **P5** Owner answer (yes or no) to: may a separate crate with an `unsafe` exception (like `crates/freeze-shim`) be created if the spike shows mmap pays? Written as `unsafe_crate_allowed` in `torviello-bench/evaluations/reports/2026-12-10-model-lifecycle/preflight.json`; a missing file or key counts as false.
  - **P6** Plan 1 is merged into `manual-review` (execution order P1 -> P2, X1): plan 1's effective shipped default configuration (the `Config` that `Config::load()` returns with no overrides: its `config/perf.rs` defaults, with the matching keys left commented out in `config/default.toml`) carries a valid `inference_prepare_slots` whenever batching is on (X5; plan 1 FR-6c, T-CFG-05), and plan 1's per-model `batch_max` registry hint exists (`model.rs` and `config/model-registry.toml`, read through `ModelGuard::batch_hint`). The run prints the shipped `inference_batch_max` and `inference_prepare_slots` and records them in the proof log; if plan 1 is not merged the run stops.
  - **P7** Branch `manual-review`; the working tree may carry only `torviello-bench/evaluations/reports/2026-12-08-lever-campaign/state.json`, which this plan never touches. No push or merge without the owner's approval.
  - **P8** The benchmark host that the cold-start ceiling refers to is named in the proof log (`host_id` in `cold_start_budget.json`); all `T_COLD` runs and the `T_ISO` runs happen on it. If the host cannot be named the run stops.
- No stub, TODO, skip, xfail, placeholder, "decide later" or deferred spike. Spikes (Task 3, Task 9) end in recorded measurements, a rule written in this document before the run, and a decision computed by a test; if a hypothesis proves impossible under its rule, the run stops, the failing proof is reported with its log, and the plan is NOT done.
- By-design limits: none. The shared decode stage is replaced by FR-16, H17 and T-LIFE-27; no `TICKET-P2-<n>` id exists.
- Thresholds that need a measurement (`T_COLD`, `T_COLD_3`) are frozen ONCE from the first 30-run measurement in Task 9, only if the runs pass the pre-registered ceiling `T_COLD_CEIL`, written to `tests/fixtures/cold_start_budget.json`, and never edited afterwards (a test hashes the file against the hash recorded in the proof log).
- Done means proven: every hypothesis holds on evidence (run ids in the proof log `torviello-bench/evaluations/reports/2026-12-10-model-lifecycle/proof-log.md`, one line per H and F with the command, date, and numbers), clippy clean on 1.96.1 and 1.100.1, fmt clean, every engine test binary green with `--all-features`, `contracts.py check` and the enforcer suite green, coverage at least 99%, CI green on `manual-review`.
- If it fails partway: stop at the failing task, leave tree and processes clean (no stray engine children), report the failing proof with its log.
- Out of scope for the run: merge, production runs, plan 3, 4 and 5 work.

## Global Constraints

`-j 2`, `nice -n 10`, no overlapping Cargo runs, run from `torviello-engine/` as `nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib cargo ... -j 2`. No mocks, fakes or in-memory stand-ins: real router, real traced models, real child processes, real signals, real faults (corrupt asset, dead port); the gates and readiness rows the tests register are real implementations of the traits, not doubles of engine behaviour. Source files at most 500 lines (at most 460 before code is added); test support modules under `tests/support/` included by `#[path]`. Production logs at info. Never log content, filenames or raw errors. New behaviour sits behind keys whose defaults reproduce today's behaviour. `unsafe_code = "forbid"` stays. Each plan owns its config file (X2): this plan edits `config/lifecycle.rs` and `config/net.rs` and only adds the struct field and `validate` call in `config.rs`.

## Review Focus

1. The eviction critical section: check-and-mark in one lock, and the interleaving with `acquire` (`ModelManager::acquire`, `runtime.rs:471-481` @f32e9cd8) and `unload` (`runtime.rs:437-468` @f32e9cd8).
2. That `Ready` is set after the warm forward on every path (`load`, reload, POST `/load`).
3. That every gauge change is in a `Drop`, including the batcher's `Row` (`batch.rs:39-44` @f32e9cd8) and the decode slot.
4. The ordering in `server::run`: flag, grace, listener, drain; and the clock origin of `shutdown_timeout_ms`.
5. That `T_COLD` was frozen once, only after the ceiling check, and not edited.
6. The lane: that decode slots and the batcher really are per model (M8, M9), and that the shipped-default isolation proof is not run with prepare slots 0.
7. The hook signatures and the release order, because plans 3, 4 and 5 are written against them (H19, H20).
8. Task 3: that the RSS rule was written before the spike ran.

## Decisions (all settled)

- **D1 Metric names follow the repo convention, not the request.** The request proposed `torviello_model_queue_depth`, `torviello_model_inflight`, `torviello_model_queue_seconds`. Every existing family in `observability.rs` is unprefixed (`http_requests_total`, `inference_shed_total`, `batch_size`, `wire_requests_total`, `observability.rs:29-101` @f32e9cd8) and waits are histograms in milliseconds (`prepare_wait_ms`, `inference_permit_hold_ms`, `observability.rs:73-82,115-129` @f32e9cd8). So the names are `model_queue_depth{model_id}`, `model_inflight{model_id}`, `model_queue_wait_ms{model_id}` (histogram, milliseconds, same buckets as `millis_histogram`). Plan 4 MUST use these.
- **D2 Warm-up runs inside `load`**, so POST `/load`, startup and reload all warm, and `Ready` always means warm. Default 3 runs when a list is set (libtorch's profiling executor specializes over its first calls; H3 is the proof, and a miss stops the run rather than tuning later).
- **D3 An evicted model reloads transparently on the next request** (not an error). Reason: an error would fail one request per idle-to-busy transition, which an autoscaled fleet hits constantly; the cost is one cold load inside that request, bounded by `timeout_ms`, visible as `model_loads_total{reason="reload"}` and `model_reloaded`.
- **D4 An idle-evicted listed model counts as satisfied for readiness.** Otherwise eviction would take the replica out of rotation and nothing would ever reload the model. A model in `Failed` is never satisfied.
- **D5 Sequential startup load** in list order (see Alternatives).
- **D6 A failed listed model is never retried and never exits the process**: readiness stays 503 with a named check, liveness stays 200, restart policy belongs to the orchestrator (plan 4 sets a startup probe).
- **D7 Per-model limits replace, not add to, the global pool** for the listed models; unlisted models use the global pool and the default decode stage, but each has its own batcher. The sizing rule goes in the runbook; no hidden coupling. Two models that both have `[model_limits]` entries never share permits, decode slots or batch queues.
- **D8 Drain clock** starts at the signal; `shutdown_drain_grace_ms` is part of `shutdown_timeout_ms`. A timed-out drain still exits 0 (today's behaviour, `server.rs:54-61` @f32e9cd8) and is reported by `drain_finished outcome=timed_out`.
- **D9 mmap adoption rule** (pre-registered, so the spike cannot be bent): adopt only if the read-plus-copy share of `load_ms` is at least `T_MMAP` on ResNet-18 AND `unsafe_crate_allowed` is true AND Q1 shows `tch` can load from a reader. The rule is evaluated by T-LIFE-73 from the recorded numbers; otherwise the decision is "not adopted", with numbers, and no code ships.
- **D10 Eviction applies to every loaded model**, listed or not, when `model_idle_unload_ms > 0`.
- **D11 RSS rule (pre-registered, Task 3).** The spike measures, for ResNet-18 on the benchmark host, RSS and physical footprint at baseline, loaded, and 2 s after an `unload`. If RSS falls by at least `T_FREE` of the loaded footprint, H10 stands unchanged. If it does not (libtorch or the OS keeps the pages, which is plausible on macOS), H10 is replaced by H10' exactly as written in the table: the libtorch-sized bytes equal the independent bytes and drop to 0, the physical footprint does not rise, and later loads do not grow RSS beyond `T_RSS_REUSE`. T-LIFE-69 applies the rule to the recorded numbers, so the choice is mechanical and the criterion is not improvised after the run. Neither branch is weaker: H10' still fails on a leak, a wrong gauge, or a footprint that grows.
- **D12 Lane unit.** A lane is `{ pool, prepare: Option<PrepareStage>, batcher: Option<Batcher>, handles }`, created together per registry id and dropped together (X4). A limited model's lane owns its pool and decode share; an unlisted model's lane points at the shared default pool and default decode stage and owns only its batcher. The batcher exists whenever the model's effective batch rows exceed 1.
- **D13 Per-model decode default.** A lane's decode slots are `prepare_slots` when given, else `inference_prepare_slots` capped at `4 x permits` (the existing bound in `Config::validate`); 0 stays 0. Reason: a lane with fewer permits must not inherit a slot count the validator would refuse.
- **D14 Entry points and sessions.** Handlers, not pool sites, call `enter` (one call per handler, Entry points table). A WebSocket session enters once, at its first accepted `config`, because the model id is unknown before it; a later `config` for another model changes only the stage 6 lane of the following messages. Reason: stages 3 to 5 are tenant-level and session-level controls, and entering again would double-count the session against its tenant quota.

### Cross-plan decisions (X1..X10)

Settled by the reconciliation; not negotiable inside this plan. Those that touch P2 are stated with the mechanism in this document.

- **X1** Execution order is P1 -> P2 -> P3 -> P4 -> P5; this plan is written against the tree plan 1 leaves (preflight P6). Task 1 "make room" re-measures with `wc -l` and extracts until each file this plan grows is at most 460 lines. Citations name the symbol first and carry `@f32e9cd8` line numbers.
- **X2** Config layout: `config.rs` keeps the struct and `validate`; this plan adds its keys in `config/lifecycle.rs` (plus the `config/net.rs` extraction); plan 1 uses `config/perf.rs`, plan 3 `config/fleet.rs`, plan 5 `config/gpu.rs`. This plan edits no other plan's config file.
- **X3** Admission has ONE owner (this plan) and ONE order: 1 global rate limit -> 2 authentication -> 3 tenant rate quota (P3) -> 4 tenant concurrency permit (P3) -> 5 priority-class shed (P3) -> 6 per-model admission (P2: queue and permits are ONE stage) -> 7 device permit (P5, CUDA only) -> 8 the model's batcher -> forward; release is the reverse. P3's class-shed occupancy is permits in use / permits total of stage 6 of the TARGET model (`ModelAdmission::occupancy`). Implemented in "Admission order", FR-18, H19.
- **X4** Plan 1 keeps the single `Batcher` and adds the per-model hint `batch_max`; this plan makes the batcher per loaded model, created and dropped with the model's lane (FR-17, H18). Plan 5 places each model's batcher on its GPU behind the stage 7 permit and does not create one batcher per GPU. The hint is validated against the device's row ceiling (CPU 64; CUDA 256 added by plan 5 as a per-device constant).
- **X5** `Config::validate` rejects `inference_batch_max > 1` with `inference_prepare_slots == 0` (`config.rs:378` @f32e9cd8). Plan 1 sets a valid default prepare-slot count whenever it flips a batching default and tests that the shipped config starts; this plan makes prepare slots per model and runs the isolation proof with the SHIPPED defaults (H4) plus a forced-on proof (H17). "Shared decode stage" is no longer a by-design limit and the ticket it needed is removed.
- **X6** Readiness is one table owned by this plan and extended, never redefined: this plan's rows (draining, configuration, audit_store as it exists today, catalog, listed models, legacy loaded models); plan 3 replaces the `audit_store` probe (a store outage -> 503 naming `audit_store`, audit fails closed); plan 5 registers an `accelerator` row (unavailable under `fail` never reaches ready; under `cpu` it is ready and reports the fallback). Plan 4 consumes the combined table, reproduces it, and states the fleet consequence of each row (a store outage takes every replica out of rotation: an alert and a runbook entry, and scale-from-zero requests fail fast with 503, never hang). Implemented in "Readiness table", FR-19, H20.
- **X7** Threshold names are unique across plans. This plan keeps `T_COLD` (process start -> ready); plan 4 names its own bound plan 4's `T_COLD_K8S`.
- **X8** A threshold frozen from a first real run carries an absolute ceiling written now: `T_COLD_CEIL` (H14). The old `1.25 x p95 of 10 runs` passed by construction; evidence for replacing it: any p95 yields a threshold above itself.
- **X9** A latency ratio tighter than 1.25 has an A/A gate (`T_AA`), at least 7 paired runs and at least 1,000 samples behind every p99: applied to H4, H17, H18 (`T_ISO` 1.10). H4 and H17 use 10,000 B samples per arm. H3's ratio is a within-process first-vs-steady ratio, not an arm comparison, and uses 20 trials plus a blind-instrument control instead.
- **X10** Nothing is left for the owner to open: the shared decode stage became FR-16; no by-design limit remains, so no `TICKET-P2-<n>` id exists.

Replaced numbers (one line each, with the evidence):
- `T_COLD` was `1.25 x p95 of 10 runs`; replaced by the same formula capped at `T_COLD_CEIL` over 30 runs: a bare multiple of the worst observed passes by construction (X8).
- `T_Q` was 15 ms; replaced by `max(2 ms, 5%)` on a 200 ms controlled-hold model: 15 ms exceeds the quantity measured when waits are a few ms, and the old test had no fixed forward time.
- H4 was 5 pairs without an A/A gate; replaced by 7 pairs, the gate and 10,000 samples per arm: `T_ISO` 1.10 is tighter than 1.25 (X9).
- H4 ran with prepare slots 0 because the decode stage was shared (old Scope); replaced by the shipped defaults (X5), since the old run could not detect decode starvation.
- H3 was one process and one sample; replaced by 20 fresh processes, median and max bounds and a blind-instrument control: a single first-request ratio cannot separate warm-up from noise.
- H1's only oracle was the engine's own log; replaced by log order by `seq` plus an independent behavioural oracle, because the log is written by the code under test.
- H6's gauge was judged by the code that sets it; the client-side completion bound and F16 do not read any engine metric.
- H10 "stop and report" on a RSS miss was an incomplete outcome; replaced by the pre-registered H10' (D11).
- H15 was prose answers; replaced by a computed decision (T-LIFE-73).

## File Structure

New or changed source, with the mirrored test file (one source file, one test file; a guard test checks the mapping and the 500-line cap).

| Source | Test | Change |
|---|---|---|
| `src/config/lifecycle.rs` | `src/config/lifecycle_tests.rs` | new: `Lifecycle`, `ModelLimit` (with `prepare_slots`), parse, env, validate (including the per-model decode rule) |
| `src/config/net.rs` | `src/config/net_tests.rs` | new: `secure_url`, `is_loopback_host` moved out of `config.rs` (frees ~24 lines); `url_unit.rs` renamed to `net_tests.rs` |
| `src/config.rs` | `src/config/tests.rs` | add the `lifecycle` field and 9 file keys; must end at most 460 lines before and 500 after (guard) |
| `src/api/middleware.rs` | `src/api/middleware_tests.rs` | new (Task 1): `record_metrics`, `not_implemented`, `authorize_request`, `required_access`, `enforce_limits`, `apply_cors` moved out of `api/mod.rs` (about 270 lines), together with the inline tests that exercise them |
| `src/api/mod.rs` | contract tests | `AppState.admission`, `AppState.draining`, `AppState.readiness`; `build_state` wiring; must be at most 460 lines before and 500 after |
| `src/runtime/slot.rs` | `src/runtime/slot_tests.rs` | new: `Slot`, `SlotInner`, `ModelGuard` moved out of `runtime.rs` (about 135 lines) plus `last_used`, `evicted` |
| `src/runtime.rs` | `src/runtime/manager_tests.rs` | warm-up call in `load`, `loads_total`, `model_resident_bytes`, capacity unchanged |
| `src/runtime/warmup.rs` | `src/runtime/warmup_tests.rs` | new: `warm(runtime, runs, shape)` |
| `src/runtime/serving.rs` | `src/runtime/serving_tests.rs` | new: `load_listed`, `listed_models_check`, `announce` |
| `src/runtime/readiness.rs` | `src/runtime/readiness_tests.rs` | new: `ReadinessTable`, `ReadinessCheck`, `CheckOutcome`, `order`, the P2 rows |
| `src/runtime/admission.rs` | `src/runtime/admission_tests.rs` | new: `ModelAdmission`, `Lane`, `EntryGate`, `DeviceGate`, `Hold`, `Entered`, `ForwardAdmission`, `PoolOccupancy`, `RouteKind`, `EntryContext`, `entry_context` |
| `src/runtime/pool.rs` | `src/runtime/pool_tests.rs` | per-model gauges, `peak_in_flight`, queue wait histogram, `model_id` in the shed log; at most 460 before |
| `src/runtime/prepare.rs` | `src/runtime/prepare_tests.rs` | `model_prepare_inflight` handle, per-lane construction (`PrepareStage::for_lane`) |
| `src/runtime/batch.rs` | `src/runtime/batch_tests.rs` | one `Batcher` per lane, per-row queue mark, `model_id` on `batch_formed`; at most 460 before |
| `src/runtime/eviction.rs` | `src/runtime/eviction_tests.rs` | new: `sweep`, `evict_if_idle`, `acquire_or_reload`, `spawn_sweeper` |
| `src/observability/models.rs` | `src/observability/models_tests.rs` | new: per-model metric families and handles (eleven families) |
| `src/observability.rs` | inline tests | `mod models;`, `http_in_flight()` accessor |
| `src/model.rs` | existing `model.rs` tests | optional `warmup_shape: Option<Vec<i64>>` on `ModelRecord` |
| `src/api/health/mod.rs` | `tests/contract/test_lifecycle_contract.rs` | readiness evaluates `AppState.readiness`; `draining` field |
| `src/server.rs` | inline tests plus `tests/integration/test_drain.rs` | spawn startup load, spawn sweeper, drain order |
| handlers `classify/mod.rs`, `classify/prepared.rs`, `detect/mod.rs`, `tts/mod.rs`, `tensor/mod.rs`, `stt/mod.rs`, `ws/mod.rs` | their existing contract tests plus the new ones | `acquire_or_reload`, `admission.enter`, `admission.lane(model_id)` for decode, batcher and permit |
| `config/default.toml`, `services/engine/api/contracts/schema.json` | `tests/contract/test_config_schema.rs` | commented example keys; schema entries (`additionalProperties: false`, `schema.json:263` @f32e9cd8) |
| `contracts/openapi.yaml`, `contracts/api-inventory.md`, `contracts/events/catalog.yaml`, `specifications/` | `contracts.py check` | see Task 11 |
| `tests/support/raw_http.rs`, `prom_text.rs`, `engine_proc.rs`, `lifecycle_models.rs` | exercised by every process-level test | new support, no engine code in `prom_text.rs` or `raw_http.rs`; `lifecycle_models.rs` also builds the controlled-hold model |
| new test binaries | `tests/contract/test_admission_entry_points.rs` (T-LIFE-96), `tests/integration/test_serving_startup.rs`, `test_model_admission.rs`, `test_lane_isolation.rs`, `test_idle_eviction.rs`, `test_drain.rs`, `test_cold_start.rs`, `test_rss_spike.rs`, `tests/contract/test_lifecycle_contract.rs`, `tests/unit/test_lifecycle_file_map.rs` | registered in `Cargo.toml` as `[[test]]` entries (`required-features = ["torchscript"]` where a real traced model is needed) |

## Tasks

Every task is test-first: add the tests, run and see them FAIL, implement, run and see them PASS, commit with the exact message. Each task ends with an Acceptance line.

### Task 1: Make room (X1)
- **Tests:** T-LIFE-93 (`tests/unit/test_lifecycle_file_map.rs`, first assertion): every file this plan grows (`runtime.rs`, `config.rs`, `api/mod.rs`, `runtime/pool.rs`, `runtime/batch.rs`, `runtime/prepare.rs`, `server.rs`, `observability.rs`, `api/health/mod.rs`) has at most 460 lines. Characterization: the existing `api` contract tests and the inline tests moved with `api/middleware.rs` pass unchanged (T-LIFE-13).
- **Creates:** `src/api/middleware.rs`, `src/api/middleware_tests.rs`, `src/runtime/slot.rs`, `src/config/net.rs`. **Modifies:** `api/mod.rs`, `runtime.rs`, `config.rs`, `config/url_unit.rs` (renamed to `net_tests.rs`).
- [ ] Run `wc -l` on the nine files above and write the numbers into the proof log (the measured set on 2026-12-10 is in Gaps item 8; plan 1 changes it).
- [ ] Add T-LIFE-93; run; expect FAIL (`runtime.rs`, `config.rs`, `api/mod.rs` above 460).
- [ ] Move the code with no behaviour change: the six middleware functions to `api/middleware.rs`, `Slot`/`SlotInner`/`ModelGuard` to `slot.rs`, the two URL helpers to `net.rs`; run the characterization set; expect PASS.
- [ ] Commit: `refactor(engine): extract middleware, slot and url helpers to make room for lifecycle code`
- **Acceptance:** NFR-1 (the 460 rule); T-LIFE-13 characterization; no H changes.

### Task 2: Test support (independent instruments)
- **Tests:** T-LIFE-91 (starts failing, passes at Task 11). Self-tests: T-LIFE-01 (`prom_text` parses a hand-written exposition with labels, escapes and histograms), T-LIFE-02 (`raw_http` talks to a real `TcpListener` it spawns, gets status, headers, chunked and sized bodies, and reports a connection reset as `Reset`, a refused connect as `Refused`), T-LIFE-92 (the controlled-hold model: 30 single-client runs, median within 10% of `T_HOLD`, coefficient of variation at most 5%, a model with a 12% spread FAILS the check, F19).
- **Creates:** `tests/support/raw_http.rs` (`get(addr, path) -> Reply`, `post(addr, path, headers, body) -> Reply`, `Reply { status, headers, body, sent_at, received_at, outcome }`, one connection per request, `Connection: close`), `tests/support/prom_text.rs` (`parse(&str) -> Samples`, `Samples::value(name, &[(label, value)]) -> Option<f64>`; no `prometheus` crate, no engine code), `tests/support/engine_proc.rs` (`Engine::spawn(config_toml, env) -> Engine` running `CARGO_BIN_EXE_torviello-engine` with `TORCH_CONFIG`, stdout JSON lines captured with receive timestamps and their `seq`; `terminate()` sends SIGTERM through `kill`; `rss_kb()` runs `ps -o rss= -p`; `footprint_kb()` runs `vmmap -summary` (macOS) or reads `smaps_rollup` (Linux); `wait_exit(deadline) -> ExitStatus`), `tests/support/lifecycle_models.rs` (stages ResNet-18 from `TORVIELLO_BENCH_RESNET18`, `engine-demo-torchscript`, `engine-demo-affine` into a scratch model root and registry; returns paths and golden outputs computed by one pre-run `/classify` call; `hold_model(target_ms) -> (path, measured_ms)` builds a real traced module with `tests/support/api_traced.rs::traced` as a chain of matrix multiplications whose repeat count is calibrated until the single-thread forward matches `target_ms`).
- **Interfaces:** as listed.
- [ ] Add the four self-tests; run; expect FAIL (modules absent).
- [ ] Implement the modules; run; expect PASS.
- [ ] Commit: `test(engine): add independent process, HTTP, Prometheus-text and controlled-hold instruments for lifecycle proofs`
- **Acceptance:** T-LIFE-01, T-LIFE-02, T-LIFE-92 and T-LIFE-91 pass; the instruments they check are the ones H1 to H20 use; F14 and F19 client semantics.

### Task 3: RSS spike (first spike, before the sweeper exists)
- **Tests:** `tests/integration/test_rss_spike.rs`: T-LIFE-68 (the measurement: real binary, ResNet-18, `POST /models/{id}/load`, `POST /models/{id}/unload` (existing route, `ModelManager::unload` `runtime.rs:437-468` @f32e9cd8), RSS and physical footprint at baseline, loaded (idle 2 s) and 2 s after unload, 5 load/unload cycles, written to `tests/fixtures/rss_spike.json`); T-LIFE-69 (applies D11 mechanically to the recorded numbers and writes `h10_branch` = `h10` or `h10_prime` into the same file; fails when the file lacks any of the 15 numbers, or when `h10_branch` differs from the computed branch).
- **Creates:** `tests/integration/test_rss_spike.rs`, `tests/fixtures/rss_spike.json`. The spike uses only existing routes and changes no engine source.
- [ ] Add T-LIFE-68 and T-LIFE-69; run; expect T-LIFE-69 FAIL (no recorded file).
- [ ] Run the measurement once on the benchmark host; the recorded numbers decide the H10 branch under D11; commit the file and never edit it.
- [ ] Run T-LIFE-69; expect PASS. Task 7 (eviction and the H10 proof) builds only the branch it names; the other branch's test is a guard that reads `h10_branch` and asserts the file was not edited.
- [ ] Commit: `test(engine): record the RSS-return spike and select the eviction memory criterion`
- **Acceptance:** D11; selects H10 or H10'.

### Task 4: Config surface
- **Tests:** T-LIFE-03 .. T-LIFE-12 and T-LIFE-29 in `src/config/lifecycle_tests.rs`: defaults equal today's (all inert); TOML and env parse; env wins; `TORCH_MODEL_LIMITS` grammar (four or five fields) and a malformed entry; F4, F5, F7, F8, F9, F17 each rejected with `AppError::InvalidInput`; `model_warmup_runs` default 3 only when the list is non-empty; schema accepts the keys and `deny_unknown_fields` still rejects a typo; `config.rs` at most 500 lines. T-LIFE-29: per-model decode rule (a lane with effective batch rows above 1 and `prepare_slots` 0 is rejected; `prepare_slots` above `4 x permits` is rejected; the default share follows D13).
- **Creates:** `src/config/lifecycle.rs`. **Modifies:** `src/config.rs` (add `pub lifecycle: Lifecycle`, nine `FileConfig` keys, call `Lifecycle::assemble`, call `Lifecycle::validate` from `Config::validate`, `config.rs:346` @f32e9cd8), `schema.json`, `config/default.toml` (commented examples), and every `Config { .. }` literal: `src/runtime/test_support.rs:12`, `src/server.rs:97`, `src/config/tests.rs`, `src/acquisition/unit_tests/mod.rs`, `tests/support/engine_config.rs`, and the contract and integration tests found by `grep -rl "freeze_at_load:" src tests` get `lifecycle: Lifecycle::default()` (line numbers @f32e9cd8).
- **Interfaces:**
  - `pub struct Lifecycle { pub serve_models: Vec<String>, pub model_warmup_runs: usize, pub model_limits: BTreeMap<String, ModelLimit>, pub model_idle_unload_ms: u64, pub model_idle_sweep_ms: u64, pub shutdown_drain_grace_ms: u64 }` with `Default`.
  - `pub struct ModelLimit { pub permits: usize, pub queue_depth: usize, pub queue_wait_ms: u64, pub prepare_slots: Option<usize> }`.
  - `impl Lifecycle { pub(super) fn assemble(file: FileLifecycle) -> AppResult<Self>; pub fn validate(&self, max_loaded: usize, shutdown_timeout_ms: u64, permits_ceiling: usize) -> AppResult<()>; pub fn prepare_share(&self, model_id: &str, global_slots: usize) -> usize }` (D13).
- [ ] Add the tests and the literal-site edits that do not compile yet; run; expect FAIL.
- [ ] Implement; `cargo test -p torviello-engine config` expect PASS; run `test_config_schema` and `test_lifecycle_file_map` for the 500-line cap.
- [ ] Commit: `feat(engine): add inert model lifecycle configuration keys`
- **Acceptance:** F4, F5, F7, F8, F9, F17, H16 (defaults), FR-6 grammar.

### Task 5: Lanes, admission order, per-model metrics
- **Tests:** characterization first: the whole existing `manager_tests.rs`, `pool_tests.rs`, `batch_tests.rs`, `prepare` tests and `tests/contract/test_model_lifecycle.rs` pass unchanged against the extracted `slot.rs` (T-LIFE-13). Then T-LIFE-27 (a lane's decode stage is its own: filling lane A's slots leaves lane B's free; a model without `[model_limits]` shares the default stage), T-LIFE-28 (a lane owns its pool, decode share and batcher; two lanes never share a batcher; a `Weak` of the batcher state cannot be upgraded after the lane is dropped; a batch never contains two models), T-LIFE-30 .. T-LIFE-38, T-LIFE-46 (limit gauges equal config at the first scrape; the two alert ratios computed from a real scrape cross 0.8 and 1.0 when the lane is driven there and fall back), T-LIFE-47 (H19: order and release with real gates), T-LIFE-81, T-LIFE-85, T-LIFE-95 (events `admission_config`, `inference_shed` with `model_id`, `admission_gate_registered`), T-LIFE-48 (registration refusals F18, occupancy equals permits in use / total of the target lane at gate time, a gate error maps to its `AppError` and the existing problem+json body with no added header), T-LIFE-96 (`tests/contract/test_admission_entry_points.rs`, H19 (b): the counting gate over the full route table, one session per `/ws/*` route; M12 turns it red).
- **Creates:** `src/runtime/admission.rs`, `src/observability/models.rs`. **Modifies:** `runtime/pool.rs` (struct, `admit_wait`, `Admission` drop; takes the lane's `ModelHandles`), `runtime/prepare.rs` (`PrepareStage::for_lane`, `model_prepare_inflight`), `runtime/batch.rs` (`Row`, `flush`: the lane passes its own pool, the debug event gains `model_id`), `api/mod.rs` (`AppState.admission` built in `build_state`; `AppState.pool`, `.prepare`, `.batcher` remain as the default lane's objects for non-lane callers), the nine inference handlers of "Entry points" and `ws/mod.rs:303` (`admit_wait` -> `entry_context` + `admission.enter` once in the handler, then `lane.admit_forward`; decode through `lane.prepare()`; batching through `lane.batcher()`; line numbers @f32e9cd8).
- **Interfaces:**
  - `pub struct ModelAdmission { default: Lane, lanes: HashMap<String, Lane>, entry: Vec<Arc<dyn EntryGate>>, device: Option<Arc<dyn DeviceGate>> }`; `pub fn from_config(config: &Config, registry: &ModelRegistry) -> AppResult<Self>`; the hook methods exactly as in "Admission order"; `pub fn announce(&self)`.
  - `pub enum RouteKind { Unary, Stream, Session }`, the `kind` field of `EntryContext` and `pub fn entry_context<'a>(principal: &'a Principal, route: &'static str, kind: RouteKind, model_id: &'a str) -> EntryContext<'a>`, exactly as in "Entry points".
  - `pub struct Lane { pool: Arc<InferencePool>, prepare: Option<Arc<PrepareStage>>, batcher: Option<Arc<Batcher>>, handles: ModelHandles }`.
  - `InferencePool::for_model(model_id: &str, limit: &ModelLimit, adaptive_budget: usize) -> AppResult<Self>`; `pub fn peak_in_flight(&self) -> usize`.
  - `observability::models::handles(model_id: &str) -> ModelHandles { queue_depth, inflight, queue_wait, admitted, shed, loaded, queue_limit, permits_limit, prepare_inflight, resident_bytes }` resolved once per lane; `pub fn register_all(ids: &[String])`.
  - `pub fn http_in_flight() -> i64` in `observability.rs`.
- [ ] Move no code here (Task 1 did); add the tests; run; expect FAIL.
- [ ] Implement; expect PASS. Check line counts: `runtime.rs` at most 380, `pool.rs` at most 450, `batch.rs` at most 420, `prepare.rs` at most 200, `api/mod.rs` at most 500.
- [ ] Commit: `feat(engine): admit per model in lanes with an ordered, hookable admission chain and publish per-model metrics`
- **Acceptance:** H5, H6 (in-process half and limit gauges), H7 (unit half), H16, H19 (parts (a) and (b)), F10 mechanism, F15 mechanism, F18; FR-6, FR-8, FR-16, FR-17, FR-18.

### Task 6: Warm-up, serving list, readiness table
- **Tests:** T-LIFE-14 .. T-LIFE-26, T-LIFE-19, T-LIFE-49. `warmup_tests.rs`: warm input is built from `image_spec` for classification and detection, from `warmup_shape` otherwise; a wrong shape returns `AppError` mapped to `model.warmup_failed`; N runs happen (counted through `warmup_step` debug events). `serving_tests.rs` and `readiness_tests.rs`: the `listed_models` row table (all ready, one loading, one failed load, one failed warm-up, one evicted, empty list) -> (`Ok`, `Pending("model_load")`, `Failed("model_load")`, `Failed("model_warmup")`); T-LIFE-49 (H20): registration, ordering, duplicate id and order refused, `replace` of an unknown id refused, real extension rows of the shape plans 3 and 5 will use. Contract: T-LIFE-24 readiness body fields over HTTP (`draining` present only while draining). Process level `test_serving_startup.rs`: T-LIFE-20 (H1 with both oracles), T-LIFE-21 (H2, F2), T-LIFE-22 (every demo model in the registry warms; table of the six ids), T-LIFE-23 (H3: 20 fresh-process trials plus the `warmup 0` control), T-LIFE-25 (F1, F3, F6 exit codes), T-LIFE-26 (the listener answers 503 within 200 ms of spawn, before the first model finishes); event tests T-LIFE-80, T-LIFE-82, T-LIFE-83, T-LIFE-84, T-LIFE-94 (`serve_config`, `model_warm_done`, `model_serve_failed`, `serving_ready`, `readiness_row_registered`; T-LIFE-80 also carries the full-log redaction grep and is completed with the drain and eviction logs of Tasks 7 and 8).
- **Creates:** `src/runtime/warmup.rs`, `src/runtime/serving.rs`, `src/runtime/readiness.rs`. **Modifies:** `runtime.rs` (`load` runs `warmup::warm` in `spawn_blocking` after `load_runtime`, `runtime.rs:403-428` @f32e9cd8; on failure `slot.fail("model.warmup_failed")`; sets `model_resident_bytes`), `model.rs` (`warmup_shape`), `config/model-registry.toml` (`warmup_shape` for the tensor and audio demo models; value verified by T-LIFE-22), `api/health/mod.rs` (`readiness` evaluates `AppState.readiness`; the old `readiness_state` body becomes the P2 rows), `server.rs` (spawn `serving::load_listed` after `TcpListener::bind`, `server.rs:41` @f32e9cd8), `api/mod.rs` (`build_state` builds the table).
- **Interfaces:**
  - `pub fn warm(runtime: &dyn Runtime, record: &ModelRecord, runs: usize) -> AppResult<Duration>`.
  - `pub async fn load_listed(models: Arc<ModelManager>, listed: Vec<String>, started: Instant)`; `pub fn next_seq() -> u64` (the process-wide counter).
  - `ReadinessTable`, `ReadinessCheck`, `CheckOutcome`, `order::*` exactly as in "Readiness table".
  - `ModelManager::load_for(&self, model_id: &str, reason: LoadReason)`; `LoadReason { Api, Startup, Reload }` feeds `model_loads_total`.
- [ ] Add tests; run; expect FAIL.
- [ ] Implement; expect PASS (unit, contract, then the `serving_startup` binary).
- [ ] Commit: `feat(engine): serve a declared model list and gate readiness on an extensible readiness table`
- **Acceptance:** H1, H2, H3, H16 (readiness body), H20, F1, F2, F3, F6, F18 (readiness half); FR-1 to FR-5, FR-14, FR-19.

### Task 7: Idle eviction and transparent reload
- **Tests:** T-LIFE-50 .. T-LIFE-59, T-LIFE-86, T-LIFE-87 (`model_idle_evicted`, `model_reloaded` events). In-process `eviction_tests.rs`: T-LIFE-50 the race (H9, `T_RACE` iterations, real `ModelManager`, real reference model, sweep and idle 10 ms), a held guard for 3 x window (H9), F11 control; T-LIFE-51 sweep with `model_idle_unload_ms = 0` spawns no task; T-LIFE-52 readiness satisfied by an evicted listed model (D4) and not by a failed one; T-LIFE-53 reload single-flight (50 tasks, one load, `model_loads_total{reason="reload"}` +1). Process level `test_idle_eviction.rs`: T-LIFE-54 (H8), T-LIFE-55 (the H10 branch selected by Task 3: H10 with `ps`, or H10' with the five-cycle proof), T-LIFE-56 (H11), T-LIFE-57 (the `model_idle_evicted` and `model_reloaded` logs, redaction), T-LIFE-58 (`model_loaded` gauge 1 -> 0 -> 1, `model_resident_bytes` loaded -> 0), T-LIFE-59 (F11 control: with the guard dropped the sweeper evicts within `T_EVICT_LATE`).
- **Creates:** `src/runtime/eviction.rs`. **Modifies:** `runtime/slot.rs` (`last_used` updated in `ModelGuard::drop` under the lock already taken, `evicted` flag), handlers (`acquire` -> `acquire_or_reload`), `server.rs` (spawn the sweeper when `model_idle_unload_ms > 0`).
- **Interfaces:**
  - `impl ModelManager { pub(crate) fn evict_if_idle(&self, slot: &Arc<Slot>, window: Duration) -> bool; pub async fn sweep(&self, window: Duration) -> usize; pub async fn acquire_or_reload(&self, model_id: &str) -> AppResult<ModelGuard>; }`.
  - `pub fn spawn_sweeper(models: Arc<ModelManager>, window: Duration, period: Duration) -> tokio::task::JoinHandle<()>`.
  - `evict_if_idle` takes the slot lock once, tests `state == Ready && references == 0 && last_used.elapsed() >= window`, and sets `Draining` in the same critical section; it then clears the runtime and sets `Unloaded` plus `evicted = true`, and logs `model_idle_evicted`.
- [ ] Add tests; run; expect FAIL.
- [ ] Implement; expect PASS.
- [ ] Commit: `feat(engine): unload idle models and reload them on the next request`
- **Acceptance:** H8, H9, H10 or H10' (per Task 3), H11, F8, F11.

### Task 8: Drain
- **Tests:** T-LIFE-66 inline in `server.rs` (the existing `shutdown_gives_up_on_an_unfinished_request_after_the_grace_period`, `server.rs:182` @f32e9cd8, still passes); `test_drain.rs`: T-LIFE-60 (H12), T-LIFE-61 (H13, F13), T-LIFE-62 (the `drain_started` and `drain_finished` logs), T-LIFE-63 (F12 with a forward longer than the timeout, process still exits), T-LIFE-64 (F14 client semantics), T-LIFE-65 (readiness body has `draining: true` and `/health/live` stays 200; the `draining` row is order 0), T-LIFE-88 and T-LIFE-89 (`drain_started`, `drain_finished` events).
- **Modifies:** `server.rs` (order: signal -> `draining.store(true)` -> log `drain_started` -> sleep grace -> release the axum graceful future -> wait for in-flight with the deadline measured from the signal, `server.rs:43-63` @f32e9cd8; log `drain_finished` with `http_in_flight()` as `abandoned_requests`), `runtime/readiness.rs` (the `draining` row reads the flag), `api/mod.rs` (`AppState.draining: Arc<AtomicBool>`).
- **Interfaces:** `pub async fn drain(state: &AppState, grace: Duration, deadline: tokio::time::Instant) -> DrainOutcome`; `pub enum DrainOutcome { Completed { elapsed: Duration }, TimedOut { abandoned: i64 } }`.
- [ ] Add tests; run; expect FAIL.
- [ ] Implement; expect PASS.
- [ ] Commit: `feat(engine): fail readiness first and drain in-flight work before the listener stops`
- **Acceptance:** H12, H13, F9, F12, F13, F14; FR-12, FR-13.

### Task 9: Cold-start budget and the mmap spike
- **Tests:** `tests/integration/test_cold_start.rs`: T-LIFE-70 (30 recorded runs for ResNet-18 and for the 3-model list, phase breakdown from the log, and the ceiling check against `T_COLD_CEIL` computed from the same runs); T-LIFE-71 (enforce `T_COLD` and `T_COLD_3` from `tests/fixtures/cold_start_budget.json`, which must declare `"frozen": true`, at least 30 samples, its `ceiling_ms`, `host_id`, and a content hash equal to the one in the proof log); T-LIFE-72 (spike measurement: read, load, first forward, cold and warm page cache, 10 runs each, plus the Q1 test that tries to load ResNet-18 through a reader and records pass or fail, all into `tests/fixtures/mmap_spike.json`); T-LIFE-73 (decision rule D9 evaluated from `mmap_spike.json`, `preflight.json` and the answers file, as in H15).
- **Creates:** `tests/integration/test_cold_start.rs`, `tests/fixtures/cold_start_budget.json`, `tests/fixtures/mmap_spike.json`, `torviello-bench/evaluations/reports/2026-12-10-model-lifecycle/mmap-spike.md` (the written answers, each stating its number and the computed decision).
- [ ] Add T-LIFE-70 and T-LIFE-72; run the real first measurement; expect T-LIFE-71 FAIL (no fixture yet).
- [ ] Judge the 30 runs against `T_COLD_CEIL` first: p95 above the ceiling means H14 FAILED, nothing is frozen, stop and report (the plan is not done).
- [ ] Freeze once: write the fixture with `T_COLD = min(ceil(1.25 x p95 of the 30 runs, to 50 ms), ceiling)` for each case, `frozen_from_run_id`, `host_id`, date. Do not touch it again.
- [ ] Run T-LIFE-71; expect PASS.
- [ ] Write the spike answers, each with its number: **Q1** does `tch` 0.27 expose a load path from a reader or memory region (read `tch` source and docs through context7, then prove or disprove with a test that loads ResNet-18 through it)? **Q2** what share of `load_ms` is file read plus copy (cold and warm page cache)? **Q3** what share is deserialization plus module setup? **Q4** what is first-forward cost after load (input to D2 and H3)? T-LIFE-73 computes the decision; the file states that computed decision, and if it is "not adopted" no mmap code ships.
- [ ] Commit: `test(engine): freeze cold-start budgets and record the mmap spike answers`
- **Acceptance:** H14, H15.

### Task 10: Process-level isolation and accounting proofs
- **Tests:** `tests/integration/test_model_admission.rs`: T-LIFE-40 (H4 with the A/A gate, 7 pairs, on the effective shipped default `Config` from `Config::load()` with no overrides, never on the text of `config/default.toml`), T-LIFE-41 (F10 control: global pool must show harm), T-LIFE-42 (shed envelope per model: 429, `application/problem+json`, `rate_limited`, `Retry-After: 1`, body has no model internals), T-LIFE-43 (the shed log carries `model_id`, at most 1/s), plus the process halves of T-LIFE-31 (H5), T-LIFE-32 (H6, independent scrape every 2 ms), T-LIFE-45 (H7 with the hold model, 200 repetitions), T-LIFE-76 (H6 client-side bound and the F16 control), T-LIFE-44 (H5 and H6 over HTTP with the independent scraper). `tests/integration/test_lane_isolation.rs`: T-LIFE-67 (H17 with the F15 control), T-LIFE-74 (H18).
- [ ] Add the tests; run; expect FAIL only if Task 5 left a gap, otherwise PASS first time: in that case run each against its mutation (M3, M4, M7, M8, M9) and see it FAIL, then restore (Task 11 procedure).
- [ ] Commit: `test(engine): prove per-model isolation of permits, decode slots and batchers against the real binary`
- **Acceptance:** H4, H5, H6, H7, H17, H18, F10, F15, F16, F19.

### Task 11: Contracts, mutation checks, gates
- [ ] `contracts/openapi.yaml`: `Readiness` gains optional `draining: boolean`, the `/health/ready` description states the table and the all-listed-models rule, and `/metrics` lists the per-model families. `contracts/api-inventory.md`: a "Model lifecycle and admission" section (keys, metrics, readiness table, admission order, hook signatures). `contracts/events/catalog.yaml`: `model.evicted` reason enum gains `idle`; new events `model.warmed`, `model.reloaded`, `engine.draining`; run `contracts.py generate`. `specifications/`: ENG-006 (idle eviction, warm-up), ENG-018 (readiness table, per-model metrics), ENG-022 (per-model admission, admission order, drain order) obligations; scenarios in `model-loading.feature`, `health-and-metrics.feature`, `concurrency-and-streaming.feature`; AC-ENG-12, AC-ENG-24 and AC-ENG-28 checks gain the numbers above.
- [ ] Mutation checks M1 to M12, one at a time, each run against its single deciding test; every one must FAIL; record the failing output in the proof log; restore from the scratchpad copy.
- [ ] Run the gates, one Cargo command at a time: `cargo fmt --check`; clippy `-D warnings` on 1.96.1 and on 1.100.1; every test binary with `--all-features`; `contracts.py check`; the enforcer suite; the coverage job (99% lines, 1.96.1); T-LIFE-91 file map.
- [ ] Write the proof log (one line per H and F).
- [ ] Commit: `docs(engine): specify model lifecycle, per-model admission and drain, with proofs`; push only with the owner's approval; after any push run `gh pr checks` until green, reading failed logs and fixing causes.
- **Acceptance:** H1, H2, H3, H4, H5, H6, H7, H8, H9, H10, H10', H11, H12, H13, H14, H15, H16, H17, H18, H19, H20; F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19; mutations M1 to M12; T-LIFE-90, T-LIFE-91 and T-LIFE-96.

## Rollout and rollback

Every key is inert at its default, so shipping the code changes nothing. Staged enablement per environment: (1) `serve_models` plus warm-up in staging; (2) `model_limits`; (3) `model_idle_unload_ms`; (4) `shutdown_drain_grace_ms`. Rollback is unsetting the key and restarting; the observable triggers that mean "roll back that stage":

| Stage | Trigger (observable) |
|---|---|
| serve list | no `serving_ready` within `T_COLD_3 + 60 s`; any `model_serve_failed` |
| limits | `rate(model_shed_total) > 0` on a model whose `model_queue_depth` stays below `model_queue_limit`; a rise in B's p99 versus the week before |
| idle eviction | `increase(model_loads_total{reason="reload"}[10m]) > 3`; p99 of `request_duration_seconds` on first requests above `timeout_ms / 2` |
| drain | any `drain_finished outcome=timed_out`; 5xx during a rolling restart |

Hand-offs outside the repo, to plan 4 (owner: Evint): the exact metric names (`model_queue_depth`, `model_queue_limit`, `model_permits_limit`, `model_inflight`, `model_queue_wait_ms`, `model_shed_total`, `model_admitted_total`, `model_loaded`, `model_loads_total`, `model_prepare_inflight`, `model_resident_bytes`) and the PromQL alert expressions above; the readiness table with its rows, bodies and orders (plan 4 states the fleet consequence of each); `terminationGracePeriodSeconds` at least `shutdown_timeout_ms` + 5 s; the startup probe uses `/health/ready` with a budget of at least `T_COLD_3` x 2; the alert rules above. Hand-offs to plans 3 and 5, in this repository (no owner action): the `EntryGate`, `DeviceGate`, `ReadinessCheck` and `ReadinessTable` signatures in "Admission order" and "Readiness table" are the only extension points they use. Nothing is left for the owner to open: the per-model decode work of the earlier revision is implemented here (FR-16).

# Part 2: test specification

Conventions: engine tests run from `torviello-engine/` with `-j 2`; process-level tests need `torchscript` and `TORVIELLO_BENCH_RESNET18`. The index maps every test to its H/F/FR ids.

### `src/config/lifecycle_tests.rs`
- `T-LIFE-03 defaults_are_inert`: `Lifecycle::default()` has an empty list, 0 warm-up runs, no limits, idle 0, sweep 1000, grace 0 (FR-15).
- `T-LIFE-04 toml_and_env_parse_and_env_wins`: `TORCH_SERVE_MODELS=a,b` overrides `serve_models = ["c"]`; `TORCH_MODEL_LIMITS=a:2:8:200` and `a:2:8:200:2` override `[model_limits.a]` for `a` only.
- `T-LIFE-05 warmup_default_depends_on_the_list`: 0 with an empty list, 3 with a list.
- `T-LIFE-06 f5_explicit_zero_warmup_with_a_list_is_refused`; `T-LIFE-07 f4_list_longer_than_max_loaded_is_refused`; `T-LIFE-08 f7_zero_permits_is_refused`; `T-LIFE-09 f8_idle_below_sweep_is_refused`; `T-LIFE-10 f9_grace_not_below_timeout_is_refused`.
- `T-LIFE-11 malformed_limits_env_is_refused`: `a:2:8`, `a:x:8:1`, `a:2:8:1:y`, a duplicate id.
- `T-LIFE-12 schema_accepts_keys_and_rejects_typos`; `T-LIFE-13 characterization_runs_unchanged_against_the_extracted_files` (the existing set, listed by name in the proof log, covering `slot.rs`, `middleware.rs`, `net.rs`).
- `T-LIFE-29 per_model_decode_rule` (F17): a limit with effective batch rows above 1 and `prepare_slots = 0` is refused; `prepare_slots > 4 x permits` is refused; `prepare_share` returns `min(global, 4 x permits)` and 0 for global 0; the effective shipped default `Config` (`Config::load()`, no overrides) validates.

### `src/runtime/warmup_tests.rs`, `serving_tests.rs`, `readiness_tests.rs`
- `T-LIFE-14 classification_warm_input_comes_from_image_spec`; `T-LIFE-15 tensor_warm_input_comes_from_warmup_shape`; `T-LIFE-16 a_wrong_shape_fails_with_model_warmup_failed` (F3); `T-LIFE-17 n_runs_run_n_forwards` (counted by `warmup_step` debug events through the existing `test_support::capture`).
- `T-LIFE-18 listed_models_row_table`: rows (all `Ready`) -> `Ok`; (one `Loading`) -> `Pending("model_load")`; (one `Failed` with a load code) -> `Failed("model_load")`; (one `Failed("model.warmup_failed")`) -> `Failed("model_warmup")`; (one evicted) -> `Ok`; (empty list) -> the `loaded_models` row decides, as today.
- `T-LIFE-19 acquire_is_refused_until_warm`: a slot still warming returns `ModelNotReady` to `acquire`, never a guard.
- `T-LIFE-49 readiness_table_registration_and_extension` (H20, F18): the P2 rows evaluate in `order`; a test-local real row at `order::ACCELERATOR` returning `Failed("accelerator")` yields 503 naming it and returning `Ok` (cpu fallback) does not block; `replace("audit_store")` swaps the probe and keeps order 20; duplicate id, duplicate order and `replace` of an unknown id return `InvalidInput`; `draining` (order 0) wins over every other row; the body of a never-draining engine has no `draining` key.

### `src/runtime/prepare_tests.rs`, `src/runtime/admission_tests.rs`, `pool_tests.rs`, `batch_tests.rs`, `src/observability/models_tests.rs`
- `T-LIFE-27 decode_slots_are_per_lane` (FR-16): filling lane A's slots leaves lane B's slots free and B's `prepare` returns at once; a model without `[model_limits]` shares the default stage; `model_prepare_inflight` returns to 0 after cancel and panic.
- `T-LIFE-28 batcher_is_per_lane` (FR-17): two lanes hold different `Batcher` objects (pointer inequality); rows of two models submitted together never form one batch (`select` and `batch_formed.model_id`); a `Weak` to the batcher's state cannot be upgraded after the lane is dropped.
- `T-LIFE-30 lane_for_returns_the_model_lane_or_the_default`; `T-LIFE-31 accounting_in_process`: 10,000 requests over 64 tasks, `admitted + shed == 10,000`, scraped counters equal local counts (H5, in-process half); `T-LIFE-32 gauges_are_exact_when_scraped_independently` (parse with `prom_text`, H6); `T-LIFE-33 gauges_return_to_zero_after_cancel_and_panic`: waiter dropped mid-wait, forward panics, batch reply channel closed, `rows.clear()` path; `T-LIFE-34 queue_wait_histogram_matches_a_controlled_wait` (H7, unit half).
- `T-LIFE-35 peak_in_flight_never_exceeds_permits`; `T-LIFE-36 shed_is_problem_json_with_retry_after_one`; `T-LIFE-37 admission_adds_no_allocations` (`allocation-counter`, `T_ALLOC`, no extension gate registered).
- `T-LIFE-38 metric_families_exist_with_zero_before_any_traffic`: every registered id has all eleven families after `register_all`.
- `T-LIFE-46 limit_gauges_and_alert_ratios` (FR-8, Part D): `model_queue_limit` and `model_permits_limit` equal the configured limits at the first scrape (own lane, shared lane, batching lane); with the lane driven to 5 of 5 permits the ratio `model_inflight / model_permits_limit` is at least 1.0 and returns below it afterwards; with the wait line 4 of 5 full the ratio `model_queue_depth / model_queue_limit` exceeds 0.8 and returns below it.
- `T-LIFE-47 admission_order_and_release_order` (H19): real `EntryGate`s for stages 3, 4, 5 and a real `DeviceGate` record `enter` and `drop` into one log; `T_ORDER_N` clean requests give enter 3,4,5,6,7 and drop 7,6,5,4,3; for each rejecting stage `T_ORDER_N` requests show nothing above the stage entered and everything below released; `Entered` moved into a spawned task releases 5,4,3 when that task ends; M10 makes this fail.
- `T-LIFE-48 gate_registration_and_occupancy` (F18): a second gate for one stage and a second device gate return `InvalidInput`; stage order, not registration order, decides run order; `occupancy(model)` equals the lane pool's permits in use and total at the instant the class gate runs, for an own-pool model and for an unlisted model (shared default pool); a gate error maps to its `AppError` with the stage named in the log.

### `tests/support/` self-tests (Task 2)
- `T-LIFE-01 prom_text_parses_exposition`: a hand-written exposition with labels, escapes and histograms parses to the expected samples.
- `T-LIFE-02 raw_http_reports_status_and_failures`: against a real `TcpListener` it spawns, `raw_http` returns status, headers, chunked and sized bodies, reports a connection reset as `Reset` and a refused connect as `Refused`.

### `tests/integration/test_serving_startup.rs`
- `T-LIFE-20 readiness_never_precedes_the_last_warmup` (H1): per Acceptance; oracle A orders by `seq` and asserts polls at least `T_POLLS`, zero 200 before the last `model_warm_done` is read, ready by `T_COLD_3`, body `loaded_models == 3`; oracle B sends one classify request per model within 5 ms of the first 200 and asserts each is at most `T_WARM_MAX` x that model's steady p50.
- `T-LIFE-21 a_corrupt_asset_keeps_readiness_at_503` (H2, F2): 60 s at 20 ms; `failed` contains `model_load`; error code equals the one `POST /models/{id}/load` returns for the same asset on a second engine; log grep finds no path, file name or digest.
- `T-LIFE-22 every_demo_model_warms`: the six registry demo ids, one engine each with a one-model list; each reaches ready; a model that cannot warm stops the run.
- `T-LIFE-23 first_request_is_not_cold` (H3): 20 fresh-process trials per model, median at most `T_WARM`, max at most `T_WARM_MAX`; plus 20 trials of the `warmup_runs` 0 control (POST `/load`) whose ResNet-18 median MUST be at least `T_WARM_CTRL`, else the test fails as blind.
- `T-LIFE-24 readiness_body_fields`: `ready`, `pending`, `failed`, `loaded_models` types and presence against the OpenAPI schema; `draining` present only while draining.
- `T-LIFE-25 startup_exit_codes`: F1 and F6 exit 1 with `startup_failed` and no listener; F4, F5 and F17 exit 2 with `config_rejected`.
- `T-LIFE-26 the_listener_answers_503_before_the_first_model_loads`: first reply within 200 ms of spawn is 503 with `Retry-After`.

### `tests/integration/test_model_admission.rs`
- `T-LIFE-40 a_saturated_model_does_not_hurt_its_neighbour` (H4): the A/A gate first (7 runs, `T_AA`), then 7 alternating pairs with `T_B_SAMPLES` per arm; builds the effective shipped default `Config` with `Config::load()` and no overrides (never parsing the text of `config/default.toml`), prints its batching and prepare-slot values and compares them with the engine's `admission_config` event; checks `model_prepare_inflight{A}` reached A's slot count when the shipped prepare slots are above 0.
- `T-LIFE-41 control_global_pool_shows_harm` (F10); `T-LIFE-42 shed_envelope_per_model`; `T-LIFE-43 shed_log_names_the_model_at_most_once_a_second`; `T-LIFE-44 accounting_over_http` (H5, H6 with the independent scraper at 2 ms); `T-LIFE-45 queue_wait_over_http` (H7, hold model, 200 repetitions, `T_Q`).
- `T-LIFE-76 client_side_concurrency_bound` (H6, F16): completions against `permits x (duration / h_min) + permits` without reading any engine metric; the `permits 4` control violates the bound for 2.

### `tests/integration/test_lane_isolation.rs`
- `T-LIFE-67 decode_slots_isolate_models` (H17, F15, M8): the effective shipped default `Config` plus the two forced keys (`inference_prepare_slots = 4`, `inference_batch_max = 8`); A/A gate; 7 pairs; `model_prepare_inflight{A}` equals A's slots; the control with `model_limits` removed shows harm.
- `T-LIFE-74 batches_never_cross_models` (H18, M9): A's permit held by the hold model and its queue full; 200 sequential B requests all within 5 x B's alone p50; every `batch_formed` event carries one `model_id`.

### `tests/contract/test_admission_entry_points.rs`
- `T-LIFE-96 every_inference_entry_point_enters_once_and_no_other_route_does` (H19 (b), M12): a real `EntryGate` that counts calls per (`route`, `kind`) is registered with `register_entry_gate`; a table maps every route of the real router to `Unary`, `Stream`, `Session` or `none`, and the test fails if a `.route(` literal in `api/mod.rs` or a path in `contracts/openapi.yaml` is absent from the table; for each inference route one authenticated request with a valid body, asserts count 1 and the table's `kind`; for each `/ws/*` route one real session (upgrade, `config`, three media messages, close) asserts count 1 after `config` and still 1 at the end, and a session closed before `config` asserts count 0; for every `none` route (health, metrics, docs, catalog, model admin, `/system*`, stubs, fallback) one request asserts count 0. Mutation M12 removes the call from `detect::detect` and the test fails with count 0 on `/detect` and `/api/v1/detect`.

### `src/runtime/eviction_tests.rs`, `tests/integration/test_idle_eviction.rs`
- `T-LIFE-50 evict_never_removes_a_referenced_model` (H9, `T_RACE`); `T-LIFE-51 off_by_default_spawns_nothing`; `T-LIFE-52 evicted_listed_model_keeps_readiness`; `T-LIFE-53 reload_is_single_flight`.
- `T-LIFE-54 idle_model_unloads_on_time` (H8); `T-LIFE-55 eviction_releases_memory` (H10 or H10', whichever `rss_spike.json` names; reads `h10_branch` and runs only that proof); `T-LIFE-56 reload_is_transparent_and_identical` (H11); `T-LIFE-57 eviction_logs_are_redacted`; `T-LIFE-58 loaded_gauge_tracks_state`; `T-LIFE-59 f11_sweeper_evicts_when_nothing_holds_the_model`.

### `tests/integration/test_rss_spike.rs`
- `T-LIFE-68 record_rss_and_footprint` (D11): 15 numbers (baseline, loaded, after, for 5 cycles); `T-LIFE-69 branch_is_computed_from_the_record` (D11): recomputes the freed share, compares with `T_FREE`, writes and verifies `h10_branch`.

### `tests/integration/test_drain.rs`
- `T-LIFE-60 sigterm_under_load_loses_nothing` (H12); `T-LIFE-61 readiness_flips_before_the_listener_closes` (H13, F13); `T-LIFE-62 drain_logs`; `T-LIFE-66 existing_shutdown_grace_test_still_passes` (Task 8, the unchanged inline test in `server.rs`); `T-LIFE-63 f12_timeout_still_exits_zero_and_reports_abandoned`; `T-LIFE-64 f14_refusals_are_not_resets`; `T-LIFE-65 draining_body_and_liveness`.

### `tests/integration/test_cold_start.rs`
- `T-LIFE-70 record_thirty_cold_starts` (H14, ceiling check first); `T-LIFE-71 budget_is_enforced_and_unedited` (H14, hash of the fixture); `T-LIFE-72 spike_measurements` (H15, writes `mmap_spike.json`, includes the Q1 reader-load attempt); `T-LIFE-73 decision_is_computed_from_the_record` (H15, D9).

### Other
- `T-LIFE-80 .. T-LIFE-89`, `T-LIFE-94`, `T-LIFE-95`: one per log event in the table (`serve_config`, `admission_config`, `model_warm_done`, `model_serve_failed`, `serving_ready`, `inference_shed` with `model_id`, `model_idle_evicted`, `model_reloaded`, `drain_started`, `drain_finished`; `T-LIFE-94 readiness_row_registered_event`, `T-LIFE-95 admission_gate_registered_event`), each asserting level, fields (including `seq` on the three lifecycle events) and the redaction rule through `test_support::capture`; `T-LIFE-80` also owns the full-log redaction grep.
- `T-LIFE-90 existing_suite_alloc_baseline_and_shipped_config_unchanged` (H16): the full existing set with no new key, the readiness body diff, and the effective shipped default `Config` (`Config::load()`, no overrides) validates and the engine starts from it (X5).
- `T-LIFE-91 every_new_source_has_one_test_file_and_stays_under_500_lines` (`tests/unit/test_lifecycle_file_map.rs`): reads the File Structure pairs, asserts the test file exists and every touched source file has at most 500 lines.
- `T-LIFE-92 hold_model_is_fixed` (Task 2, F19): median within 10% of `T_HOLD`, coefficient of variation at most 5% over 30 runs; a 12% spread model fails it.
- `T-LIFE-93 files_have_room_before_growth` (Task 1): the nine files each at most 460 lines at the start of Task 5.

Test-id to hypothesis index: H1 T-LIFE-20; H2 T-LIFE-21; H3 T-LIFE-23; H4 T-LIFE-40, 41; H5 T-LIFE-31, 44; H6 T-LIFE-32, 33, 35, 44, 46, 76; H7 T-LIFE-34, 45; H8 T-LIFE-54; H9 T-LIFE-50; H10 and H10' T-LIFE-55 (branch from T-LIFE-68, 69); H11 T-LIFE-53, 56; H12 T-LIFE-60; H13 T-LIFE-61; H14 T-LIFE-70, 71; H15 T-LIFE-72, 73; H16 T-LIFE-37, 90; H17 T-LIFE-27, 67; H18 T-LIFE-28, 74; H19 T-LIFE-47, 48, 96; H20 T-LIFE-49. Fault rows: F1 T-LIFE-25; F2 T-LIFE-21; F3 T-LIFE-16, 21; F4 T-LIFE-07, 25; F5 T-LIFE-06, 25; F6 T-LIFE-25; F7 T-LIFE-08; F8 T-LIFE-09; F9 T-LIFE-10; F10 T-LIFE-41; F11 T-LIFE-59; F12 T-LIFE-63; F13 T-LIFE-61; F14 T-LIFE-64; F15 T-LIFE-67; F16 T-LIFE-76; F17 T-LIFE-29, 25; F18 T-LIFE-48, 49; F19 T-LIFE-92. Requirement index: FR-16 T-LIFE-27, 29, 67; FR-17 T-LIFE-28, 74; FR-18 T-LIFE-47, 48, 96; FR-19 T-LIFE-49.
