# Module Ownership

Copyright (c) 2026 Torviello.

| Area | Path | Owner | Responsibility |
|---|---|---|---|
| API | `torviello-engine/services/engine/src/api/` | engine-api | routes, errors, limits |
| Auth | `torviello-engine/services/engine/src/auth.rs` | engine-security | identity, roles, audit |
| Domain | `torviello-engine/services/engine/src/domain.rs` | engine-core | inference policy |
| Models | `torviello-engine/services/engine/src/model.rs` | engine-models | registry, integrity |
| Persistence | `torviello-engine/services/engine/src/persistence.rs` | engine-data | migrations, retention |
| Observability | `torviello-engine/services/engine/src/observability.rs` | engine-ops | logs, metrics, traces |
| Web | `torviello-landing/web/console/src` | web-team | operator console |
| Packaging | `torviello-engine/packaging/` | release-team | install and rollback |

Review ownership is recorded in [CODEOWNERS](../../CODEOWNERS). A change that
crosses two areas needs review from both owners.
