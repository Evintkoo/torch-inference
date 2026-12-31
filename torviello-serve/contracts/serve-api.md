# Serve's own API (controller's decision; the page and the server both follow it)
All under `http://127.0.0.1:<port>`. JSON, `snake_case`, times in ms since 1970, sizes in bytes, durations in ms. `null` means "not known", never 0.
Errors: `application/problem+json` as the engine sends them (`title`, `status`, `code`, `detail`); the page shows `detail` as text.

Serve answers its own page and programs on this computer. 403 `forbidden`: a `Host` or `Origin` that is not Serve's own; on `/api` and `/engine`, a `Sec-Fetch-Site` other than `same-origin` or `none` (another port of 127.0.0.1 is `same-site`); on the page's addresses, such a request unless it is a link being followed (`GET`, `Sec-Fetch-Mode: navigate`, `Sec-Fetch-Dest: document`). One of these headers sent twice is refused.

`/engine/<route>` forwards to the engine's listed routes unchanged: `POST /engine/classify`, `POST /engine/detect`, `POST /engine/models/{id}/download`, `DELETE /engine/models/{id}/download`, `POST /engine/models/{id}/load`, `POST /engine/models/{id}/unload`, `DELETE /engine/api/v1/models/{id}`. Bodies and answers: `torviello-engine/contracts/openapi.yaml`. One exception: `POST /engine/models/{id}/download` takes no body from the page; Serve writes the engine's `DownloadRequest` itself from the catalog entry (address, revision, sha256). A body that is sent is not used. An id that is not in the catalog answers 404.

| Call | Answer |
|---|---|
| `GET /api/status` | `{serve_version, port, serve_started_at, engine: {state: "starting"\|"running"\|"restarting"\|"stopped", version, device, memory_bytes, started_at, reason}}`; `reason` is plain text when stopped |
| `POST /api/engine/restart` | 202 |
| `GET /api/models` | `{models: [Model], disk_free_bytes, computer_memory_bytes, available_memory_bytes}`; `available_memory_bytes` is what the system says can be used now. While the engine does not answer, the person's own models stay listed: as last heard if it is running, else from disk, `ready` when the file is there |
| `POST /api/models/import` | multipart `file`, `name`, `task` ("classification"\|"detection"), `size` (input side), `preparation` (JSON: `resize_shorter, resize_filter, image_mean, image_std, detector_output`), `labels` (one per line); 201 with a `Model`; 422 with the reason and nothing kept |
| `GET /api/activity?minutes=60&model=` | `{now, points: [{at, rps, p50_ms, p99_ms, errors, memory_bytes, queue}], models: [{id, requests, errors, p50_ms, p99_ms}]}`; `model` empty = all. `rps` and `errors` are `null` for a point that ends before Serve started |
| `GET /api/logs?after=<seq>&level=&model=` | `{lines: [{seq, at, level: "error"\|"warn"\|"info"\|"debug", event, model, text}], next}`; `seq` is unique and rises; `level` means this level and worse |
| `GET /api/requests?after=<seq>&limit=200` | `{requests: [{seq, at, request_id, model, task, ms, error}], next}`, oldest first; the newest `limit` ones when `after` is missing. One entry per answered `classify` or `detect`, from any program, through Serve; `error` is the plain reason, at most 200 characters, or `null`. Kept in memory only, never the content of a request |
| `GET /api/settings` | `{settings, active, limits, port_given}`; `port_given` is `true` when Serve was started with `--port`, which then stands in place of the saved port; `settings = {model_dir, port, neural_engine, sessions, threads, max_upload_mb, max_loaded_models}`; `active` holds the values in use, so a difference means "needs a restart"; `limits = {<name>: {min, max}}`; `neural_engine` is `null` where the computer has none |
| `PUT /api/settings` | body `settings`; 200 like GET; 422 `{..., errors: {<name>: text}}` and nothing changes |

Only catalog entries that passed their check are listed, downloaded or counted as "the catalog".

`Model = {id, name, task, description, source: "catalog"\|"user", size_bytes, licence: {name, url, note}\|null, memory_bytes, speed_ms, measured_on, recommended, state: "absent"\|"downloading"\|"ready"\|"loading"\|"loaded"\|"failed", downloaded_bytes, error, runs_on}`. `error` is set only for `failed`: whole sentences, which the page shows as they are (a download that reached no server says so and asks to check the connection). `ready` = on disk, not loaded. `runs_on` is what a loaded model runs on (`"cpu"`, `"coreml"`, …), `null` when it is not loaded; models need not share one, so it is per model. The page polls `/api/models` every second while something is downloading or loading, otherwise every 5 seconds, and not while the tab is hidden.
