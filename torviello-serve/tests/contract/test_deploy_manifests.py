# Copyright (c) 2026 Torviello.
"""Deployment artifacts must agree with the engine configuration (SRV-DEP-*).

Kubernetes manifests are rendered with `kubectl kustomize`, which never contacts
a cluster.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import tomllib
from pathlib import Path

import pytest
import yaml

SERVE = Path(__file__).resolve().parents[2]
ENGINE = SERVE.parent / "torviello-engine"
SOURCES = ENGINE / "services" / "engine" / "src"
CONFIG = tomllib.loads((ENGINE / "config" / "default.toml").read_text())
PACKAGING = tomllib.loads((ENGINE / "packaging" / "packaging.toml").read_text())
DOCKERFILE = (SERVE / "containers" / "Dockerfile").read_text()
RUNTIME_STAGE = DOCKERFILE[DOCKERFILE.rindex("\nFROM ") :]
COMPOSE_FILES = ("compose.yaml", "compose.public.yaml")
OVERLAYS = ("base", "overlays/ingress")
LOOPBACK = {"127.0.0.1", "localhost", "::1"}
STATE_DIR = "/var/lib/torviello"


def engine_env_names() -> set[str]:
    text = "".join(path.read_text() for path in SOURCES.rglob("*.rs"))
    pattern = r'(?:env::var|env_parse|env_bool|env_allowlist)\(\s*"([A-Z0-9_]+)"'
    return set(re.findall(pattern, text))


def image_env() -> dict[str, str]:
    joined = RUNTIME_STAGE.replace("\\\n", " ")
    env: dict[str, str] = {}
    for line in re.findall(r"^ENV (.+)$", joined, re.MULTILINE):
        env.update(item.split("=", 1) for item in line.split())
    return env


def compose(name: str) -> dict:
    return yaml.safe_load((SERVE / "containers" / name).read_text())


def compose_engine(name: str) -> dict:
    return compose(name)["services"]["engine"]


def render(overlay: str) -> dict[str, dict]:
    kubectl = shutil.which("kubectl")
    assert kubectl, "kubectl is needed to render the manifests"
    output = subprocess.run(  # noqa: S603 - fixed argv, no shell
        [kubectl, "kustomize", str(SERVE / "kubernetes" / overlay)],
        check=True,
        capture_output=True,
        text=True,
        env={**os.environ, "KUBECONFIG": os.devnull},
    ).stdout
    return {doc["kind"]: doc for doc in yaml.safe_load_all(output) if doc}


def pod(overlay: str) -> dict:
    return render(overlay)["Deployment"]["spec"]["template"]["spec"]


def container(overlay: str) -> dict:
    (only,) = pod(overlay)["containers"]
    return only


def deployed_environments() -> dict[str, dict]:
    """Effective environment of every deployment variant, image defaults first."""
    result = {}
    for name in COMPOSE_FILES:
        result[name] = {**image_env(), **compose_engine(name)["environment"]}
    for overlay in OVERLAYS:
        env = {e["name"]: e.get("value", e.get("valueFrom")) for e in container(overlay)["env"]}
        result[overlay] = {**image_env(), **env}
    return result


VARIANTS = [*COMPOSE_FILES, *OVERLAYS]


@pytest.mark.parametrize("variant", VARIANTS)
def test_every_variable_is_one_the_engine_reads(variant):
    assert set(deployed_environments()[variant]) - engine_env_names() == set()


def test_image_builds_the_packaged_engine_profile():
    features = ",".join(PACKAGING["profiles"]["engine"]["features"])
    assert f"ARG CARGO_FEATURES={features}\n" in DOCKERFILE
    assert "CARGO_BUILD_JOBS=2" in DOCKERFILE


def test_image_is_multi_stage_and_runs_as_a_fixed_non_root_uid():
    assert len(re.findall(r"^FROM ", DOCKERFILE, re.MULTILINE)) == 2
    assert re.search(r"^USER 10001:10001$", RUNTIME_STAGE, re.MULTILINE)


def test_image_layout_holds_the_paths_the_config_file_names():
    assert "\nWORKDIR /opt/torviello\n" in RUNTIME_STAGE
    assert image_env()["TORCH_CONFIG"] == "/opt/torviello/torviello-engine/config/default.toml"
    assert "torviello-engine/config ./torviello-engine/config" in RUNTIME_STAGE
    assert CONFIG["model_registry"].startswith("torviello-engine/config/")
    assert f"./{CONFIG['schema']}" in RUNTIME_STAGE


@pytest.mark.parametrize("variant", VARIANTS)
def test_models_and_database_live_on_the_persistent_volume(variant):
    env = deployed_environments()[variant]
    assert env["TORCH_MODEL_ROOT"].startswith(f"{STATE_DIR}/")
    assert env["TORCH_DATABASE_URL"].startswith(f"sqlite://{STATE_DIR}/")


@pytest.mark.parametrize("name", COMPOSE_FILES)
def test_compose_mounts_a_named_volume_at_the_state_directory(name):
    volumes = compose_engine(name)["volumes"]
    assert f"torviello-state:{STATE_DIR}" in volumes
    assert "torviello-state" in compose(name)["volumes"]


@pytest.mark.parametrize("overlay", OVERLAYS)
def test_kubernetes_mounts_a_claim_at_the_state_directory(overlay):
    mounts = {m["mountPath"]: m["name"] for m in container(overlay)["volumeMounts"]}
    volumes = {v["name"]: v for v in pod(overlay)["volumes"]}
    claim = volumes[mounts[STATE_DIR]]["persistentVolumeClaim"]["claimName"]
    assert claim == render(overlay)["PersistentVolumeClaim"]["metadata"]["name"]
    assert pod(overlay)["securityContext"]["fsGroup"] == 10001


@pytest.mark.parametrize("variant", VARIANTS)
def test_auth_is_on_and_local_auth_never_leaves_loopback(variant):
    env = deployed_environments()[variant]
    assert str(env.get("TORCH_AUTH_ENABLED", "true")).lower() == "true"
    if env.get("TORCH_AUTH_MODE", CONFIG["auth_mode"]) == "local":
        assert env["TORCH_HOST"] in LOOPBACK
        assert env["TORCH_AUTH_JWT_SECRET"]
    else:
        assert env["TORCH_AUTH_MODE"] == "oidc"
        assert "TORCH_AUTH_JWT_SECRET" not in env
        for key in ("TORCH_OIDC_ISSUER", "TORCH_OIDC_AUDIENCE", "TORCH_OIDC_JWKS_URL"):
            assert env[key]


@pytest.mark.parametrize("variant", VARIANTS)
def test_no_secret_or_identity_value_is_written_in_a_file(variant):
    env = deployed_environments()[variant]
    for key, value in env.items():
        if "SECRET" not in key and not key.startswith("TORCH_OIDC_"):
            continue
        if isinstance(value, dict):
            assert "secretKeyRef" in value, key
        else:
            required = re.escape("${" + key + ":?") + r"[^}]*\}"
            assert re.fullmatch(required, value), key


@pytest.mark.parametrize("overlay", OVERLAYS)
def test_no_secret_object_is_committed(overlay):
    assert "Secret" not in render(overlay)


CLIENT_ROUTES = (
    "/models",
    "/models/{id}/load",
    "/infer",
    "/classify",
    "/detect",
    "/stt",
    "/tts",
    "/tts/stream",
    "/ws/audio",
    "/api/v1/models",
    "/api/v1/classify",
    "/api/v1/tts/stream",
)


def assert_publishes_only_client_routes(covers):
    for route in CLIENT_ROUTES:
        assert covers(route), f"{route} is not published"
    for route in CONFIG["access_control"]["public_routes"]:
        assert not covers(route), f"anonymous route {route} is published"


def test_compose_public_exposure_is_only_through_the_tls_proxy():
    services = compose("compose.public.yaml")["services"]
    assert "ports" not in services["engine"]
    assert "443:443" in services["proxy"]["ports"]
    caddyfile = (SERVE / "containers" / "Caddyfile").read_text()
    (matcher,) = re.findall(r"^\s*@client path (.+)$", caddyfile, re.MULTILINE)
    proxy = rf"handle @client \{{\s*reverse_proxy engine:{CONFIG['port']}\s*\}}"
    assert re.search(proxy, caddyfile)
    assert re.search(r"handle \{\s*respond 404\s*\}", caddyfile)
    assert caddyfile.count("reverse_proxy") == 1
    patterns = matcher.split()
    assert_publishes_only_client_routes(
        lambda route: any(
            route.startswith(p[:-1]) if p.endswith("/*") else route == p for p in patterns
        )
    )


@pytest.mark.parametrize("name", COMPOSE_FILES)
def test_compose_is_hardened_and_gives_shutdown_time_to_finish(name):
    engine = compose_engine(name)
    assert engine["read_only"] is True
    assert engine["cap_drop"] == ["ALL"]
    assert "no-new-privileges:true" in engine["security_opt"]
    assert engine["mem_limit"] and engine["cpus"]
    assert int(engine["stop_grace_period"].rstrip("s")) * 1000 > CONFIG["shutdown_timeout_ms"]


@pytest.mark.parametrize("overlay", OVERLAYS)
def test_grace_period_covers_the_engine_drain_and_the_pre_stop_pause(overlay):
    pause = container(overlay).get("lifecycle", {}).get("preStop", {}).get("sleep", {})
    drain = CONFIG["shutdown_timeout_ms"] / 1000 + pause.get("seconds", 0)
    assert pod(overlay)["terminationGracePeriodSeconds"] > drain


@pytest.mark.parametrize("overlay", OVERLAYS)
def test_probes_call_public_health_routes_from_inside_the_pod(overlay):
    target = container(overlay)
    public = CONFIG["access_control"]["public_routes"]
    for probe, path in (
        ("startupProbe", "/health/live"),
        ("livenessProbe", "/health/live"),
        ("readinessProbe", "/health/ready"),
    ):
        command = target[probe]["exec"]["command"]
        assert command[0] == "curl"
        assert command[-1] == f"http://127.0.0.1:{CONFIG['port']}{path}"
        assert path in public
        assert "--fail" in command


@pytest.mark.parametrize("overlay", OVERLAYS)
def test_pod_has_limits_and_a_restricted_security_context(overlay):
    target = container(overlay)
    for kind in ("requests", "limits"):
        assert set(target["resources"][kind]) >= {"cpu", "memory"}
    assert pod(overlay)["securityContext"]["runAsNonRoot"] is True
    assert pod(overlay)["securityContext"]["runAsUser"] == 10001
    assert pod(overlay)["automountServiceAccountToken"] is False
    security = target["securityContext"]
    assert security["readOnlyRootFilesystem"] is True
    assert security["allowPrivilegeEscalation"] is False
    assert security["capabilities"]["drop"] == ["ALL"]


def test_private_base_exposes_no_service():
    assert not {"Service", "Ingress"} & set(render("base"))


def test_ingress_terminates_tls_and_publishes_only_client_routes():
    objects = render("overlays/ingress")
    ingress = objects["Ingress"]["spec"]
    assert ingress["tls"][0]["secretName"]
    (rule,) = ingress["rules"]
    assert ingress["tls"][0]["hosts"] == [rule["host"]]
    paths = rule["http"]["paths"]
    assert {p["pathType"] for p in paths} == {"Prefix"}
    # Prefix matches whole segments, and "/" would match everything.
    assert_publishes_only_client_routes(
        lambda route: any(
            route == p["path"] or route.startswith(p["path"].rstrip("/") + "/") for p in paths
        )
    )
    (port,) = objects["Service"]["spec"]["ports"]
    assert port["port"] == CONFIG["port"]


def test_unit_commits_no_shell_script():
    assert [p for p in SERVE.rglob("*") if p.suffix in {".sh", ".bash", ".zsh"}] == []


def test_runbook_mints_tokens_with_a_script_that_exists():
    runbook = (SERVE / "RUNBOOK.md").read_text()
    (script,) = re.findall(r"python3 (\S+mint_token\.py)", runbook)
    assert (SERVE.parent / script).is_file()
