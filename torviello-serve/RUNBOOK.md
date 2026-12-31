# Deploying the engine on your own cloud

Copyright (c) 2026 Torviello.

This is self-hosted deployment support. Torviello runs no service for you, and
nothing here creates cloud resources. Requirements:
[specifications/cloud-deployment.md](specifications/cloud-deployment.md).

## Choose a path

| | Private (default) | Public |
| --- | --- | --- |
| Auth | shared secret (HS256) | your OIDC provider |
| Engine bind | loopback | all interfaces, behind TLS |
| Access | SSH tunnel or `kubectl port-forward` | HTTPS |
| VM | `containers/compose.yaml` | `containers/compose.public.yaml` |
| Kubernetes | `kubernetes/base` | `kubernetes/overlays/ingress` |

The engine refuses shared-secret auth on a non-loopback address. Do not work
around that with a proxy.

Commands run from the repository root unless a step says otherwise.

## Generic Linux VM

Needs Docker with Compose, 2 CPUs, 4 GB of memory and about 10 GB of disk to
build. The first build compiles the engine and takes several minutes. It uses
two build jobs.

### Private

```sh
export TORCH_AUTH_JWT_SECRET="$(openssl rand -hex 32)"   # keep it in your secret store
docker compose -f torviello-serve/containers/compose.yaml up --build -d
curl http://127.0.0.1:8000/health/live
```

From your workstation: `ssh -L 8000:127.0.0.1:8000 you@vm`.
This file uses host networking, so it is for Linux hosts.

### Public

Point a DNS name at the VM and open ports 80 and 443. Register an API audience
with your OIDC provider. Tokens need `iss`, `aud`, `sub`, `exp`, `nbf`, a `kid`
header, an ES256, RS256 or PS256 signature, and the roles or scopes the route
needs.

```sh
export TORVIELLO_DOMAIN=engine.example.com
export TORCH_OIDC_ISSUER=https://issuer.example
export TORCH_OIDC_AUDIENCE=torviello-engine
export TORCH_OIDC_JWKS_URL=https://issuer.example/.well-known/jwks.json
docker compose -f torviello-serve/containers/compose.public.yaml up --build -d
```

Caddy obtains the certificate and accepts TLS 1.3 only.

## Kubernetes

Needs Kubernetes 1.30 or later and a default StorageClass. Build the image and
make it available to the cluster: import it into the nodes, or push it to a
registry you own and point the manifests at it with a kustomize `images:` entry.

```sh
docker build -f torviello-serve/containers/Dockerfile -t torviello/engine-serve:1.4.0 .
```

Build for the node architecture (`--platform linux/amd64` for x86_64 nodes).
Check the rendered objects before you apply them, and check which cluster
`kubectl config current-context` names.

### Private

```sh
kubectl create namespace torviello
kubectl -n torviello create secret generic torviello-auth \
  --from-literal=TORCH_AUTH_JWT_SECRET="$(openssl rand -hex 32)"
kubectl -n torviello apply -k torviello-serve/kubernetes/base
kubectl -n torviello port-forward deploy/torviello-engine 8000:8000
```

The pod stays `0/1` ready until a model is loaded. Port-forward works anyway.

### Public

Needs an ingress controller and a TLS certificate. Edit the host in
`kubernetes/overlays/ingress/ingress.yaml`. Set the controller to TLS 1.3; that
setting differs per controller.

```sh
kubectl create namespace torviello
kubectl -n torviello create secret tls torviello-tls --cert=tls.crt --key=tls.key
kubectl -n torviello create secret generic torviello-oidc \
  --from-literal=TORCH_OIDC_ISSUER=https://issuer.example \
  --from-literal=TORCH_OIDC_AUDIENCE=torviello-engine \
  --from-literal=TORCH_OIDC_JWKS_URL=https://issuer.example/.well-known/jwks.json
kubectl -n torviello apply -k torviello-serve/kubernetes/overlays/ingress
```

Until a model is loaded the Service has no endpoint. Load the first model
through `kubectl port-forward` with an operator token.

## Call it and load a model

Private path only, with the same secret the engine has:

```sh
TOKEN="$(python3 torviello-engine/services/engine-py/torviello_engine/mint_token.py)"
curl -H "Authorization: Bearer $TOKEN" http://127.0.0.1:8000/models
```

A model is an entry in the model registry plus its asset. The image carries
`config/model-registry.toml`, whose demo source URLs do not resolve. Add your
own entries, mount the registry file and set `TORCH_MODEL_REGISTRY`. Put the
asset at `/var/lib/torviello/models/<id>/asset.bin` with its `manifest.json`,
or download it from a host in `TORCH_MODEL_SOURCE_ALLOWLIST`. On the VM, copy a
directory named `<id>` into the volume:

```sh
docker run --rm --user 10001:10001 --entrypoint cp \
  -v torviello_torviello-state:/state -v "$PWD/<id>:/in/<id>:ro" \
  torviello/engine-serve:1.4.0 -r /in/<id> /state/models/
```

On Kubernetes, `kubectl cp` the directory to the same path in the pod. Then:

```sh
curl -X POST -H "Authorization: Bearer $TOKEN" http://127.0.0.1:8000/models/<id>/load
curl http://127.0.0.1:8000/health/ready   # 200
```

## Operate

- **Stop:** SIGTERM drains requests for up to `shutdown_timeout_ms` (15 s).
- **Upgrade:** one replica, so expect a gap. Load models again afterwards.
- **Roll back:** redeploy the previous image tag, then load models and check
  `/health/ready`.
- **Back up:** the `torviello-state` volume.
- **Published routes:** the ingress serves the model, inference and WebSocket
  routes only. Health, metrics, docs and `/system` answer inside the VM or pod
  network. An outside uptime check needs a client route and a token.
- **Metrics:** `/metrics` is open on the engine's own port. Scrape it from the same VM or pod network only. Prometheus
  config and alerts are in [monitoring/](monitoring/README.md). The
  `EngineNotReady` alert tests `up`, which shows reachability, not readiness.
- **Rate limit:** 120 requests a minute for all authenticated callers together,
  and a separate 120 for anonymous and bad-token requests, so a flood of those
  cannot lock out a valid token. It is not per client. Probes are exempt. Raise
  `TORCH_RATE_LIMIT_PER_MINUTE` before real traffic.
- **Outbound:** OIDC needs the issuer's JWKS URL; downloads need the allowlisted
  hosts.

## Local app

From version 1.4.0. To install, update and remove it,
see the [install guide](../torviello-docs/docs/INSTALL.md#torviello-serve).

`torviello-serve [--no-open] [--data-dir <folder>] [--port <first port>]
[--engine <program>]`, with a first port of 1024 or more. The engine is the
`torviello-engine` beside the program, and must be built with `--features onnx,turbojpeg`
(cmake, and nasm on x86): the catalog's models ask for Pillow's preparation,
which needs libjpeg-turbo.

It listens on `127.0.0.1`, on port 8421 or the next free one up to ten later,
prints its address and opens it. One Serve runs for each data folder: a second
start opens the first and ends. Every program and every logged-in user of this
computer can use Serve while it runs, so on a computer with several users treat
its models and settings as shared.

| System | Data folder |
| --- | --- |
| macOS | `~/Library/Application Support/Torviello Serve` |
| Windows | `%LOCALAPPDATA%\Torviello Serve` |
| Linux | `$XDG_DATA_HOME/Torviello Serve`, else `~/.local/share/Torviello Serve` |

The folder holds `serve.log` (one JSON line per event, at most three files of
10 MB), `serve.json` (the port of the running Serve), `serve.lock`, `models/`
and `engine/` (the files the engine is started with, written anew each time, and
no secret). Nothing
needs to be removed after a crash. `RUST_LOG=debug` adds a line per step.

| Line or message | Meaning | Do |
| --- | --- | --- |
| `request_refused`, `host` | a request used another name than `127.0.0.1` or `localhost` | open the printed address |
| `request_refused`, `origin` | another web page asked Serve for something (`Origin` or `Sec-Fetch-Site`) | close that page |
| `request_refused`, `route` | a call under `/engine/` that Serve does not pass on | use a listed call |
| `engine_exited` with `restarting: true` | the engine ended and is started again | read the Logs screen for its last lines |
| `engine_unresponsive` | the engine ran but gave no answer to six health checks in a row (about half a minute); it is ended and treated as a crash | read the Logs screen for its last lines |
| `engine_gave_up`, `hung` | it stopped answering twice within a minute | read its lines, then "Start the engine again" |
| `engine_gave_up`, `crashed_and_hung` | within a minute it ended by itself once and stopped answering once | read its lines, then "Start the engine again" |
| `engine_gave_up`, `crashed_twice` | it ended twice within a minute | read its lines, then "Start the engine again" |
| `engine_gave_up`, `not_ready` | it was started again and never answered; a start gets 60 s | read its lines, then "Start the engine again" |
| `engine_call_failed` | the engine did not answer a call, which got a 502 | read the engine's lines around that time |
| `download_failed` | a model could not be downloaded; `reason` is `network` (no connection to the model's server), `status` (it answered with an error), `timeout` (it sent nothing for 30 s), `engine_exited` (the engine ended in the middle), `digest`, `disk`, `size` or `other` (a download that passed the hour is one) | check the connection, or the free space, and download it again |
| `model_import_refused` | "Add your own" was refused; `reason` is a fixed word. The page showed the sentence | do what the page said |
| `model_import_failed` | the engine refused an added model: the `step` (`register`, `load` or `trial`), the HTTP `status` and the engine's `code` | read the engine's lines around that time |
| `engine_load_failed` | the engine could not load a model: `stage` and `error_code`, and the runtime's `ort_code` when it refused the file; no id | the engine's lines on the Logs screen name the model |
| `engine_start_failed` | the engine program is missing (`not_found`), cannot be run, is older than Serve (`too_old`) or does not say its version (`no_version`) | put the `torviello-engine` of the same download beside Serve, or pass `--engine` |
| `engine_start_failed`, `model_folder_unreachable` | the folder set as "Model folder" cannot be reached | connect its drive, or choose another folder in Settings, then restart the engine |
| `engine_start_failed`, `model_folder_taken` | another Torviello Serve uses the same model folder | stop that one, or choose another folder in Settings, then restart the engine |
| `serve_started` with `data_dir_ok: false` | the record, or the log, could not be written; without a log the line is on standard error only | check the folder's rights and free space |
| `serve_start_failed`, `no_free_port` | all eleven ports are taken | pass `--port` |
| `serve_start_failed`, `catalog` | the built-in model catalog cannot be read: a fault in this build | install another build |
| `serve_start_failed`, `engine_files` | `engine/` in the data folder cannot be written | check what is there and the folder's rights |
| `serve_start_failed`, `other_serve_silent` | a Serve holds the folder and does not answer | end that process |
| `stderr_lines_dropped` | standard error is not read; `serve.log` still has every line | read it, or close it |

### Log events

Every line has `at` (milliseconds since 1970), `level` and `event`, and these fields:

| Event | Level | Fields | Rate |
|---|---|---|---|
| `serve_started` | info | version, port, engine_version, data_dir_ok | once |
| `serve_start_failed` | error | reason | once |
| `engine_started` | info | pid, start_ms | per start |
| `engine_ready` | info | pid, start_ms | per start |
| `engine_start_failed` | error | reason | per failed start |
| `engine_exited` | warn | code, uptime_ms, restarting | per exit |
| `engine_unresponsive` | warn | checks | per hang |
| `engine_gave_up` | error | exits_in_minute, reason | per stop |
| `engine_call_failed` | warn | route, reason | per failed call |
| `engine_load_failed` | warn | source, stage, ort_code, error_code | per failed load |
| `download_failed` | warn | model, reason | per failed download |
| `model_imported` | info | bytes, ms | per import |
| `model_import_refused` | warn | reason | per refused import |
| `model_import_failed` | warn | step, status, code | per failed import |
| `model_import_left_over` | error | none | per refused model that stays |
| `settings_saved` | info | none | per save |
| `settings_partly_used` | warn | refused (names), unknown (count) | once a start |
| `settings_unreadable` | warn | none | once a start |
| `request_refused` | warn | reason (`host`, `origin`, `route`) | at most 1 per second |
| `stderr_lines_dropped` | warn | none | once |
| `step` | debug | step | per step |

### When something goes wrong

| What you see | What to do |
| --- | --- |
| "Engine stopped" | read the Logs screen, then press "Start the engine again" (in Settings the button is "Restart the engine"). |
| a download ends with "no connection to the model's server" | check the internet connection and download it again. |
| a download ends with "did not match" | the file that arrived is not the one Serve expects, and nothing was installed. Download again. If it repeats, report it. |
| a download ends for lack of disk space | free some space and download again. The partial file is already gone. |
| "Add your own" is refused | the message says why. Your own file is not changed. |
| Serve or the computer stopped while you added a model | the next start removes the half-added model. Add it again from your own file. |
| you chose a new port and the address is the same | stop Serve and start it again. If another program holds that port, Serve takes the next free one and Settings says so. |
| there is a `.serve-upload` folder in a model folder you used before | stop Serve, then delete that folder. It holds only a copy of a file you were adding. |
