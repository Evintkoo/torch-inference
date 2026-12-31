# Copyright (c) 2026 Torviello.
"""T-PKG-2: a download is signed when the certificates are there, and says that
it is not when they are not. The signed branch is run with macOS's ad-hoc
signature; no certificate exists here."""

import importlib.util
import subprocess
import sys
from pathlib import Path

import pytest

PACKAGING = Path(__file__).resolve().parents[2] / "packaging"
SPEC = importlib.util.spec_from_file_location("serve_signing", PACKAGING / "signing.py")
signing = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(signing)

MACOS, WINDOWS, LINUX = "aarch64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"
on_macos = pytest.mark.skipif(sys.platform != "darwin", reason="codesign is macOS's")


@pytest.fixture(autouse=True)
def not_the_jobs_own_files(monkeypatch):
    """A runner that runs these has a real summary and real outputs."""
    monkeypatch.delenv("GITHUB_STEP_SUMMARY", raising=False)
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)


def secrets() -> dict[str, str]:
    return {name: f"value-of-{name}" for name in signing.SECRETS["apple"]}


def test_all_secrets_sign_none_do_not_and_some_stop_the_build():
    assert signing.decide(MACOS, secrets()) is None
    reason = signing.decide(MACOS, {})
    assert "not set" in reason and all(name in reason for name in signing.SECRETS["apple"])
    some = dict(list(secrets().items())[1:])
    with pytest.raises(signing.SigningError, match=signing.SECRETS["apple"][0]):
        signing.decide(MACOS, some)


def test_a_run_that_may_not_sign_says_so_and_not_that_nothing_is_set():
    reason = signing.decide(MACOS, {}, allowed=False)
    assert "may not use" in reason and "not set" not in reason


def test_windows_and_linux_programs_are_never_signed():
    """No certificate authority issues a certificate as a file since June 2023,
    and no signing service is chosen yet."""
    assert set(signing.SECRETS) == {"apple"}
    assert "not set up" in signing.decide(WINDOWS, secrets())
    assert "Linux" in signing.decide(LINUX, secrets())


def test_a_rejected_notarisation_names_the_submission():
    signing.accepted('{"id": "1234-abcd", "status": "Accepted"}')
    for answer in ['{"id": "1234-abcd", "status": "Invalid"}', '{"id": "1234-abcd"}']:
        with pytest.raises(signing.SigningError, match="1234-abcd"):
            signing.accepted(answer)
    with pytest.raises(signing.SigningError, match="unknown"):
        signing.accepted("no json")


def test_the_secrets_are_taken_out_of_the_environment():
    """Nothing that is started afterwards, the programs under test included,
    may see them."""
    environment = {"PATH": "p", **secrets(), "APPLE_API_KEY_ID": ""}
    assert signing.take(environment) == {
        k: v for k, v in secrets().items() if k != "APPLE_API_KEY_ID"
    }
    assert environment == {"PATH": "p"}


def program(folder: Path) -> Path:
    """A real program of this system to sign."""
    copy = folder / "program"
    # one architecture of a system program, so that a changed byte is in the code
    subprocess.run(["lipo", "/bin/ls", "-thin", "x86_64", "-output", copy], check=True)
    copy.chmod(0o755)
    subprocess.run(["codesign", "--remove-signature", copy], check=True)
    return copy


@on_macos
def test_with_the_secrets_the_programs_are_signed_and_verified(tmp_path, monkeypatch):
    signed = program(tmp_path)
    summary = tmp_path / "summary.md"
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(summary))
    with pytest.raises(signing.SigningError, match="verify"):
        signing.verify_macos([signed])

    def adhoc(programs, _secrets, _work):
        signing.sign_macos(programs, "-")
        return {"notarized": False, "how": "ad-hoc"}

    record = signing.apply(MACOS, [signed], secrets(), tmp_path, signers={"apple": adhoc})
    assert record == {"signed": True, "notarized": False, "how": "ad-hoc"}
    signing.verify_macos([signed])
    shown = subprocess.run(
        ["codesign", "-dv", signed], capture_output=True, text=True, check=True
    ).stderr
    assert "runtime" in shown, shown
    assert "signed" in summary.read_text()
    # A check that cannot fail proves nothing: one byte of the code changed.
    data = bytearray(signed.read_bytes())
    data[len(data) // 3] ^= 0xFF
    signed.write_bytes(data)
    with pytest.raises(signing.SigningError, match="verify"):
        signing.verify_macos([signed])


def test_without_the_secrets_nothing_changes_and_it_is_said(tmp_path, monkeypatch):
    plain = tmp_path / "program"
    plain.write_bytes(b"not signed")
    summary = tmp_path / "summary.md"
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(summary))

    def never(*_):
        raise AssertionError("signed without secrets")

    for target in (MACOS, WINDOWS, LINUX):
        record = signing.apply(target, [plain], {}, tmp_path, signers={"apple": never})
        assert record["signed"] is False and record["how"]
    assert plain.read_bytes() == b"not signed"
    assert summary.read_text().count("NOT signed") == 3


def test_a_failing_tool_never_shows_a_secret():
    echo = "import sys; sys.exit('bad password ' + sys.argv[1])"
    with pytest.raises(signing.SigningError) as failed:
        signing.run(
            "import", [sys.executable, "-c", echo, "s3cret-value"], {"PASSWORD": "s3cret-value"}
        )
    assert "s3cret-value" not in str(failed.value) and "bad password" in str(failed.value)


@on_macos
def test_a_certificate_that_cannot_be_read_fails_without_its_password(tmp_path):
    given = {
        **secrets(),
        "MACOS_CERTIFICATE_P12": "bm90IGEgY2VydGlmaWNhdGU=",
        "MACOS_CERTIFICATE_PASSWORD": "s3cret-value",
    }
    with pytest.raises(signing.SigningError) as failed:
        signing.apply(MACOS, [program(tmp_path)], given, tmp_path)
    assert "import" in str(failed.value) and "s3cret-value" not in str(failed.value)
    listed = subprocess.run(
        ["security", "list-keychains"], capture_output=True, text=True, check=True
    ).stdout
    assert str(tmp_path) not in listed


def test_the_ticket_names_every_secret():
    (ticket,) = (PACKAGING.parents[1] / "torviello-roles/tickets").glob("*-sign-*.md")
    text = ticket.read_text(encoding="utf-8")
    assert 'status = "blocked"' in text
    for needed in ["release-signing", "team key", "Account Holder", "Artifact Signing"]:
        assert needed in text, needed
    for names in signing.SECRETS.values():
        for name in names:
            assert name in text, name
