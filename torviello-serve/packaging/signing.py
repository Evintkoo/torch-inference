# Copyright (c) 2026 Torviello.
"""Signs the two programs of a download with the system's own tools, when the
certificates are there; says that they are not signed when they are not.

The certificates come as environment variables named like the repository
secrets. A secret is never printed: a failing tool is reported by the step's
name and its last line, with every secret taken out of it.
"""

from __future__ import annotations

import base64
import json
import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path
from secrets import token_hex

SECRETS = {
    "apple": (
        "MACOS_CERTIFICATE_P12",
        "MACOS_CERTIFICATE_PASSWORD",
        "APPLE_API_KEY_P8",
        "APPLE_API_KEY_ID",
        "APPLE_API_ISSUER_ID",
    ),
    "windows": ("WINDOWS_CERTIFICATE_PFX", "WINDOWS_CERTIFICATE_PASSWORD"),
}
TIMESTAMP = "http://timestamp.digicert.com"


class SigningError(Exception):
    """Raised when a download was to be signed and could not be."""


def system_of(target: str) -> str:
    return "apple" if "apple" in target else "windows" if "windows" in target else "linux"


def take(environment) -> dict[str, str]:
    """Removes the secrets from `environment`, so that nothing started later
    has them; gives those that are not empty."""
    names = [name for system in SECRETS.values() for name in system]
    found = {name: environment.pop(name, "") for name in names}
    return {name: value for name, value in found.items() if value}


def decide(target: str, given: dict[str, str]) -> str | None:
    """Why the programs stay unsigned, or `None` when they are to be signed."""
    system = system_of(target)
    if system == "linux":
        return "Linux programs carry no code signature; the release's checksums are signed with cosign"
    missing = [name for name in SECRETS[system] if not given.get(name)]
    if not missing:
        return None
    if len(missing) < len(SECRETS[system]):
        # A half-set certificate is a mistake, not a wish for unsigned files.
        raise SigningError(f"some signing secrets are set and these are not: {', '.join(missing)}")
    return f"the secrets are not set: {', '.join(missing)}"


def run(step: str, command: list, given: dict[str, str]) -> str:
    result = subprocess.run([str(part) for part in command], capture_output=True, text=True,  # noqa: S603
                            errors="replace", check=False)
    if result.returncode == 0:
        return result.stdout
    lines = (result.stderr.strip() or result.stdout.strip()).splitlines()
    last = lines[-1] if lines else ""
    for value in given.values():
        last = last.replace(value, "***")
    raise SigningError(f"{step} failed (exit {result.returncode}): {last}")


def sign_macos(programs: list[Path], identity: str, keychain: Path | None = None) -> None:
    """With the hardened runtime, which notarisation asks for. `-` is the ad-hoc
    identity, which has no certificate and no time stamp."""
    command = ["codesign", "--force", "--options", "runtime", "--sign", identity]
    if identity != "-":
        command.append("--timestamp")
    if keychain:
        command += ["--keychain", keychain]
    for program in programs:
        run("codesign", [*command, program], {})


def verify_macos(programs: list[Path]) -> None:
    for program in programs:
        run("codesign verify", ["codesign", "--verify", "--strict", "--all-architectures", "--verbose=2", program], {})


def secret_file(work: Path, name: str, data: bytes) -> Path:
    path = work / name
    with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as out:
        out.write(data)
    return path


def notarise(programs: list[Path], given: dict[str, str], work: Path) -> None:
    """Apple keeps a ticket for each program; a bare program cannot have it
    stapled to it, so macOS asks Apple when the program is first started."""
    packed = work / "notarise.zip"
    with zipfile.ZipFile(packed, "w") as archive:
        for program in programs:
            archive.write(program, program.name)
    key = secret_file(work, "key.p8", given["APPLE_API_KEY_P8"].encode())
    try:
        answer = run("notarytool", [
            "xcrun", "notarytool", "submit", packed, "--key", key,
            "--key-id", given["APPLE_API_KEY_ID"], "--issuer", given["APPLE_API_ISSUER_ID"],
            "--wait", "--timeout", "30m", "--output-format", "json"], given)
    finally:
        key.unlink()
    status = json.loads(answer).get("status")
    if status != "Accepted":
        raise SigningError(f"notarisation ended with {status!r}: read `notarytool log` for the submission")


def apple(programs: list[Path], given: dict[str, str], work: Path) -> dict:
    """In a keychain of its own, removed again whatever happens."""
    keychain = work / "signing.keychain-db"
    password = token_hex(24)
    hidden = {**given, "keychain": password}
    certificate = secret_file(work, "certificate.p12", base64.b64decode(given["MACOS_CERTIFICATE_P12"]))
    listed = None
    try:
        run("create-keychain", ["security", "create-keychain", "-p", password, keychain], hidden)
        run("unlock-keychain", ["security", "unlock-keychain", "-p", password, keychain], hidden)
        run("import", ["security", "import", certificate, "-k", keychain, "-f", "pkcs12",
                       "-P", given["MACOS_CERTIFICATE_PASSWORD"], "-T", "/usr/bin/codesign"], hidden)
        run("set-key-partition-list", ["security", "set-key-partition-list", "-S", "apple-tool:,apple:",
                                       "-s", "-k", password, keychain], hidden)
        found = run("find-identity", ["security", "find-identity", "-v", "-p", "codesigning", keychain], hidden)
        identities = [line.split()[1] for line in found.splitlines() if "Developer ID Application" in line]
        if not identities:
            raise SigningError("the certificate holds no valid Developer ID Application identity")
        before = run("list-keychains", ["security", "list-keychains", "-d", "user"], hidden)
        listed = [line.strip().strip('"') for line in before.splitlines() if line.strip()]
        run("list-keychains", ["security", "list-keychains", "-d", "user", "-s", keychain, *listed], hidden)
        sign_macos(programs, identities[0], keychain)
        verify_macos(programs)
        notarise(programs, given, work)
    finally:
        certificate.unlink()
        if listed is not None:
            run("list-keychains", ["security", "list-keychains", "-d", "user", "-s", *listed], hidden)
        if keychain.exists():
            run("delete-keychain", ["security", "delete-keychain", keychain], hidden)
    return {"notarized": True, "how": "Developer ID, hardened runtime, notarised (not stapled)"}


def signtool() -> str:
    found = shutil.which("signtool")
    if found:
        return found
    kits = Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "Windows Kits/10/bin"
    versions = sorted(kits.glob("*/x64/signtool.exe"),
                      key=lambda path: [int(part) for part in path.parts[-3].split(".") if part.isdigit()])
    if not versions:
        raise SigningError("signtool.exe was not found: the Windows SDK is not installed")
    return str(versions[-1])


def windows(programs: list[Path], given: dict[str, str], work: Path) -> dict:
    certificate = secret_file(work, "certificate.pfx", base64.b64decode(given["WINDOWS_CERTIFICATE_PFX"]))
    tool = signtool()
    try:
        run("signtool sign", [tool, "sign", "/fd", "sha256", "/tr", TIMESTAMP, "/td", "sha256",
                              "/f", certificate, "/p", given["WINDOWS_CERTIFICATE_PASSWORD"], *programs], given)
    finally:
        certificate.unlink()
    run("signtool verify", [tool, "verify", "/pa", "/all", *programs], given)
    return {"notarized": False, "how": "Authenticode with a time stamp"}


def apply(target: str, programs: list[Path], given: dict[str, str], work: Path, *, signers=None) -> dict:
    """Signs or leaves the programs, says which in the job's summary, and gives
    what the manifest records."""
    reason = decide(target, given)
    if reason:
        record = {"signed": False, "notarized": False, "how": reason}
        said = f"NOT signed: {reason}"
    else:
        signers = signers or {"apple": apple, "windows": windows}
        record = {"signed": True, **signers[system_of(target)](programs, given, work)}
        said = f"signed: {record['how']}"
    line = f"Torviello Serve for {target} is {said}."
    sys.stdout.write(line + "\n")
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with Path(summary).open("a", encoding="utf-8") as out:
            out.write(f"{line}\n\n")
    return record
