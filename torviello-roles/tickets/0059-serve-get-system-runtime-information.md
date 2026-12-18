+++
id = "0059"
title = "Serve GET /system runtime information"
status = "review"
priority = "P1"
owner = "engineer"
created = "2026-11-24"
updated = "2026-11-24"
requirements = ["ENG-019"]
controls = ["GOV-06", "GOV-07", "GOV-08", "GOV-09", "GOV-10"]
depends_on = ["0058"]
labels = ["engine", "system"]
+++
## Outcome

GET /system (getSystemInfo) returns version, build profile, backend, device, precision, uptime, model summaries, and configured limits to an admin; secrets and host paths are never disclosed; unauthenticated requests get 401 and non-admin credentials 403. Spec: system-introspection.feature, ENG-019, AC-ENG-25.

## Acceptance

- [x] H1 an admin bearer token gets 200 with every SystemInfo field and limits that equal the running configuration
- [x] H2 a request without a token gets 401 and a token without the admin role gets 403 against the real engine process
- [x] H3 neither the JWT secret nor any host path (model root, registry, database, temp dir) appears in the body
- [x] H4 a loaded model changes backend, precision, and load_state in the response
- [x] fmt, clippy -D warnings, workspace tests, contract check, status_tester, and the pytest subset pass

## Log

- 2026-11-24 — created
- 2026-11-24 — evidence 2026-11-24: tests first (red): tests/contract/test_system.rs 3 of 7 failed against the 501 stub (501 vs 200, missing limits, null backend). Implemented src/api/system/mod.rs (SystemInfo: version, build_profile, backend, device, precision, uptime_ms, models, limits) behind the existing authorize_request middleware (admin role or engine.admin scope; 401 without credential, 403 for a non-admin). Contract: /system 501 replaced by 200/401/403/500 in openapi.yaml and added with SystemInfo, ModelSummary and Forbidden to openapi.first-slice.yaml; schemas regenerated (getSystemInfo.501 -> .403); api-inventory, contracts README (36 ops, 31 implemented, 5 reserved) and engine README updated. Green: system contract 7/7, system_access 2/2 (real engine process, real HS256 tokens: 401, 403, 200, secret and path redaction), cargo fmt --check, clippy --workspace --all-targets -D warnings, cargo test --workspace --locked -j 2, contracts.py check, status_tester (31 implemented, 5 reserved), pytest subset (contract artifacts, engine documentation assurance, requirement quality, ticket store, api tests, GOV-08, GOV-09, roles) 61 passed. Not run: full enforcer corpus, torchscript/persistence/telemetry feature builds.
- 2026-11-24 — status -> review
