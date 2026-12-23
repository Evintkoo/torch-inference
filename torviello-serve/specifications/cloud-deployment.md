# Self-hosted cloud deployment

Copyright (c) 2026 Torviello.

Deployment support for running the engine on the operator's own machines. It is
not a managed offering. Tests are in
[`tests/contract/test_deploy_manifests.py`](../tests/contract/test_deploy_manifests.py).

| ID | Requirement | Checked by |
| --- | --- | --- |
| SRV-DEP-001 | Every environment variable a deployment artifact sets MUST be one the engine reads. | `test_every_variable_is_one_the_engine_reads` |
| SRV-DEP-002 | The image MUST build the Cargo features of the packaged `engine` profile, with two build jobs. | `test_image_builds_the_packaged_engine_profile` |
| SRV-DEP-003 | The image MUST be multi-stage and run as UID and GID 10001. | `test_image_is_multi_stage_and_runs_as_a_fixed_non_root_uid` |
| SRV-DEP-004 | The image MUST hold the files at the paths `config/default.toml` names. | `test_image_layout_holds_the_paths_the_config_file_names`; image run |
| SRV-DEP-005 | Models and the database path MUST be on a persistent volume at `/var/lib/torviello`. | `test_models_and_database_live_on_the_persistent_volume`, the two mount tests |
| SRV-DEP-006 | Auth MUST stay on. Local (shared-secret) auth MUST bind loopback only; any other bind MUST use OIDC. | `test_auth_is_on_and_local_auth_never_leaves_loopback` |
| SRV-DEP-007 | No committed file MAY hold a secret or identity-provider value, or a Secret object. | `test_no_secret_or_identity_value_is_written_in_a_file`, `test_no_secret_object_is_committed` |
| SRV-DEP-008 | A public deployment MUST reach the engine only through a TLS ingress that publishes the client routes and no route the engine serves without auth. The default Kubernetes path MUST create no Service. | the public-exposure, ingress and private-base tests |
| SRV-DEP-009 | The stop grace period MUST exceed `shutdown_timeout_ms` plus any pre-stop pause. | the two grace-period tests; `docker stop` on the image |
| SRV-DEP-010 | Probes MUST fail on an error status: liveness and startup on `/health/live`, readiness on `/health/ready`. The engine exempts them from rate limiting (ENG-018). | `test_probes_call_public_health_routes_from_inside_the_pod`; engine test `probes_and_metrics_are_never_rate_limited` |
| SRV-DEP-011 | Containers MUST have CPU and memory limits, a read-only root filesystem, no added privileges and no capabilities. | the hardening and security-context tests |
| SRV-DEP-012 | The unit MUST commit no shell script (GOV-13). | `test_unit_commits_no_shell_script` |

## Limits

- One replica. Loaded models are held in the process and the volume is
  `ReadWriteOnce`.
- After a restart no model is loaded, so the engine is not ready until an
  operator loads one.
- The rate limit (`rate_limit_per_minute`, default 120) is per process, not per
  client: one budget for all authenticated callers and another for everyone
  else. Health and metrics are exempt while they are public.
- The default profile has no persistence feature, so no database is written.
