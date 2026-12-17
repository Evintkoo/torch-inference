# Spike 2: where the engine's CPU goes on E50 (POST /classify demo 32x32, 1 image)

Method: the base engine source built with symbols (`CARGO_PROFILE_RELEASE_STRIP=none`, line tables; same source as
`89114de5`), driven with E50 for 20 s (91,609 requests) and sampled with macOS `sample` (`spike2_sample.py`,
`spike2-e50-sym.txt`). 98% of the samples are idle threads; the 5,383 on-CPU samples are the data. Sample shares are
approximate (frames are counted by instruction offset), so they say where to look, not how much a fix will gain; the
paired instrument measures the gain.

| Cost on E50 (on-CPU samples) | Share | Where |
|---|---|---|
| malloc / free | about 33% | spread; the largest callers below |
| Cloning and dropping `AppState`, `Config`, `AccessControl`, boxed tower services (`Vec::clone`, `drop_in_place<Config>`, `clone_box`) | up to about 20% (upper bound: frames counted by offset) | every extractor and layer takes a `State<AppState>` clone and `AppState.config` was a plain `Config` |
| libtorch forward | about 15% | the model itself (E50 demo model) |
| `writev` and thread wake-ups | about 15% | socket and tokio |
| `memmove`, `memset` | about 11% | copies; `Preprocessor::push` and PNG unfilter are the engine's own share |
| clock reads (`mach_absolute_time`, `gettimeofday`) | about 5% | step timing and spans |
| `getentropy` | about 4% | `observability::correlation_id()` (`Uuid::new_v4()` per request) |

**Decision (plan H4, floor 10% of the row):** the state clone qualifies (T-REQ-6 measured 18 allocations and 440 bytes
per clone, several clones per request). `getentropy` (about 4%) and the clock reads (about 5%) are below the floor and
stay as they are. Fix 1: `AppState.config: Arc<Config>` (commit `450fb71e`), test first: T-REQ-6 failed with
18 allocations against the budget 0 before the change and passes after. The red run before the change is the mutation
check for this test (the old code is the mutant).

**Result of fix 1** (paired, two blocks, fix1 against final and against base; table in `proof-log.md`): E30 and E31
13% faster, E41 8% to 22% faster, E50 6% to 8%, E51 6%, E60 and E63 6% to 9%, E61 2% to 3%, E52 unchanged. The sample's
"up to 20%" was an upper bound; the measured gain is 6% to 13% on the small rows.
