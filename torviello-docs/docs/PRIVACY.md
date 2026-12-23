# Privacy and Data Minimization

Copyright (c) 2026 Torviello.

Torviello Engine processes inference payloads locally. Request content is not
used to train models and is not sent to a remote service. The assistant proxy
route is not implemented.

## Data classes

| Class | Retention | Access |
|---|---|---|
| Request payload | memory only | request owner |
| Diagnostic log | set by the log collector | operator |
| Model metadata | until model removal | registry owner |
| Audit event (builds with persistence) | `retention_max_age_days`, 7 by default; oldest removed sooner above `max_size_bytes` | security owner |

Logs redact authorization headers, cookies, API keys, and model paths.
The engine writes diagnostic logs to stdout. The container runtime or systemd
journal collects, rotates, and deletes them. The API to read or clear them
(`/system/logs`) is not implemented.
The privacy owner handles data-subject requests and records them in the
assurance register.
