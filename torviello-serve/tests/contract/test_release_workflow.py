# Copyright (c) 2026 Torviello.
"""What release.yml must hold to for Serve's downloads."""

import importlib.util
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
import yaml

ROOT = Path(__file__).resolve().parents[3]
RELEASE = yaml.safe_load((ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8"))
JOBS = RELEASE["jobs"]


def steps(*jobs):
    return [step for job in jobs for step in JOBS[job]["steps"]]


def ignored(path: str) -> bool:
    check = ["git", "check-ignore", "-q", "--no-index", path]
    return subprocess.run(check, cwd=ROOT, check=False).returncode == 0


def test_serve_jobs_leave_the_checkout_clean():
    """A file that git does not ignore makes every manifest say `dirty`."""
    written = []
    for step in steps("serve-page", "build-serve", "sign-serve", "test-serve"):
        run = step.get("run", "")
        written += re.findall(r"(?:--out|--dest)[ =]+(\S+)", run)
        written += re.findall(r"-m zipfile -e \S+ (\S+)", run)
    assert written
    for path in written:
        # the slash says it is a folder: git cannot see that of one not made yet
        path = path.strip("\"'").rstrip("/") + "/"
        assert path.startswith("$RUNNER_TEMP") or ignored(path), path


def test_only_a_pushed_tag_publishes():
    """A run started by hand on a tag must build and publish nothing."""
    conditions = [JOBS["release"]["if"]]
    for step in steps("container"):
        conditions += [str(step[key]) for key in ("if",) if key in step]
        conditions += [str(step["with"]["push"])] if "push" in step.get("with", {}) else []
    publishing = [c for c in conditions if "refs/tags/v" in c]
    assert len(publishing) == 5
    for condition in publishing:
        assert "github.event_name == 'push'" in condition, condition


def test_the_browser_test_has_a_time_limit_of_its_own():
    (step,) = [s for s in steps("test-serve") if "test:package" in s.get("run", "")]
    assert step["timeout-minutes"] <= 20


def test_the_packaging_notes_name_scripts_that_exist():
    notes = (ROOT / "torviello-serve/packaging/README.md").read_text(encoding="utf-8")
    scripts = json.loads((ROOT / "torviello-serve/web/package.json").read_text(encoding="utf-8"))[
        "scripts"
    ]
    named = re.findall(r"bun run ([\w:]+)", notes)
    assert named and set(named) <= set(scripts), named


ALLOWED = (
    "(github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')) || "
    "(github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main')"
)


def signing_module():
    spec = importlib.util.spec_from_file_location(
        "serve_signing", ROOT / "torviello-serve/packaging/signing.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def flat(text: str) -> str:
    return " ".join(text.split())


def test_only_the_signing_job_sees_a_secret():
    for name, job in JOBS.items():
        found = set(re.findall(r"secrets\.(\w+)", yaml.safe_dump(job, width=1000))) - {
            "GITHUB_TOKEN"
        }
        assert found == (
            set(signing_module().SECRETS["apple"]) if name == "sign-serve" else set()
        ), name
    triggers = RELEASE[True]  # YAML reads the key `on` as true
    assert set(triggers) == {"push", "workflow_dispatch"} and set(triggers["push"]) == {"tags"}
    job = JOBS["sign-serve"]
    assert flat(job["env"]["SIGNING_ALLOWED"]) == f"${{{{ {ALLOWED} }}}}"
    assert (
        flat(job["environment"])
        == f"${{{{ ({ALLOWED}) && 'release-signing' || 'release-unsigned' }}}}"
    )
    (step,) = [s for s in job["steps"] if "env" in s]
    for name in signing_module().SECRETS["apple"]:
        assert step["env"][name] == (
            "${{ env.SIGNING_ALLOWED == 'true' && runner.os == 'macOS' "
            f"&& secrets.{name} || '' }}}}"
        )


def test_the_signing_job_runs_no_dependency_code():
    for step in JOBS["sign-serve"]["steps"]:
        if "uses" in step:
            assert re.match(
                r"actions/(checkout|download-artifact|upload-artifact)@[0-9a-f]{40}$", step["uses"]
            )
        else:
            run = flat(step["run"])
            packs = run.startswith(
                "${{ matrix.python }} -I torviello-serve/packaging/package_serve.py pack "
            )
            checks = run.startswith(
                ('${{ matrix.python }} -c "import sys; sys.exit(', "git merge-base --is-ancestor")
            )
            assert packs or checks, run


def test_what_is_published_is_what_was_tested():
    """The signed archive comes from the signing job; its test runs elsewhere,
    and nothing is signed for release or published unless that test passed."""
    uploads = {
        name
        for name, job in JOBS.items()
        for s in job["steps"]
        if "upload-artifact" in s.get("uses", "")
        and s["with"]["name"].startswith("torviello-serve-")
    }
    assert uploads == {"sign-serve"}
    assert "sign-serve" in JOBS["test-serve"]["needs"] and "environment" not in JOBS["test-serve"]
    assert {"sign-serve", "test-serve"} <= set(JOBS["sign"]["needs"])
    assert "sign" in JOBS["release"]["needs"]
    tested = " ".join(s.get("run", "") for s in JOBS["test-serve"]["steps"])
    for needed in ["package_serve.py check", "test_package_serve.py", "test:package"]:
        assert needed in tested, needed


@pytest.mark.skipif(not shutil.which("bash"), reason="the step is run by bash")
def test_a_commit_that_is_not_on_main_is_not_signed(tmp_path):
    def git(*args):
        command = [
            "git",
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@localhost",
            "-c",
            "commit.gpgsign=false",
            *args,
        ]
        subprocess.run(command, cwd=tmp_path, check=True, capture_output=True)

    (checkout,) = [s for s in JOBS["sign-serve"]["steps"] if "checkout" in s.get("uses", "")]
    assert checkout["with"]["fetch-depth"] == 0
    (step,) = [s for s in JOBS["sign-serve"]["steps"] if "merge-base" in s.get("run", "")]
    assert step["if"] == "env.SIGNING_ALLOWED == 'true'"

    def passes():
        return (
            subprocess.run(
                ["bash", "-e", "-c", step["run"]], cwd=tmp_path, check=False, capture_output=True
            ).returncode
            == 0
        )

    git("init", "-q")
    git("commit", "-q", "--allow-empty", "-m", "one")
    git("commit", "-q", "--allow-empty", "-m", "two")
    git("update-ref", "refs/remotes/origin/main", "HEAD")
    assert passes()
    git("checkout", "-q", "HEAD~1")
    assert passes(), "an earlier commit of main"
    git("commit", "-q", "--allow-empty", "-m", "aside")
    assert not passes()


def test_these_tests_leave_the_jobs_summary_and_outputs_alone(tmp_path):
    """test-serve runs them on a runner, where both files are real."""
    summary, output = tmp_path / "summary.md", tmp_path / "output"
    summary.touch()
    output.touch()
    command = [
        sys.executable,
        "-m",
        "pytest",
        "-q",
        "-p",
        "no:cacheprovider",
        "tests/contract/test_package_serve.py",
        "tests/contract/test_signing.py",
    ]
    environment = {**os.environ, "GITHUB_STEP_SUMMARY": str(summary), "GITHUB_OUTPUT": str(output)}
    subprocess.run(
        command, cwd=ROOT / "torviello-serve", env=environment, check=True, capture_output=True
    )
    assert summary.read_text() == "" and output.read_text() == ""


SYSTEMS = ["linux", "macos", "windows"]


def test_the_signed_archive_is_pinned_from_job_to_job():
    job = JOBS["sign-serve"]
    assert job["outputs"] == {
        f"sha256_{s}": f"${{{{ steps.pack.outputs.sha256_{s} }}}}" for s in SYSTEMS
    }
    (packing,) = [s for s in job["steps"] if s.get("id") == "pack"]
    assert "package_serve.py pack" in packing["run"]

    tested = JOBS["test-serve"]
    assert sorted(row["system"] for row in tested["strategy"]["matrix"]["include"]) == SYSTEMS
    runs = [flat(s.get("run", "")) for s in tested["steps"]]
    (first,) = [n for n, run in enumerate(runs) if "package_serve.py expect dist" in run]
    assert all("package_serve.py check" not in run and "pytest" not in run for run in runs[:first])
    assert tested["steps"][first]["env"]["DIGEST"] == (
        "${{ needs.sign-serve.outputs[format('sha256_{0}', matrix.system)] }}"
    )

    for name in ("sign", "release"):
        assert "sign-serve" in JOBS[name]["needs"], name
        runs = [flat(s.get("run", "")) for s in JOBS[name]["steps"]]
        (before,) = [n for n, run in enumerate(runs) if "package_serve.py expect artifacts" in run]
        assert all(
            "sha256sum" not in run and "cosign" not in run and "gh release" not in run
            for run in runs[:before]
        ), name
        for system in SYSTEMS:
            assert (
                f"{system}=${{{{ needs.sign-serve.outputs.sha256_{system} }}}}" in runs[before]
            ), name

    # `release` publishes: everything is checked before that, in this order.
    runs = [flat(s.get("run", "")) for s in JOBS["release"]["steps"]]
    order = [
        next(n for n, run in enumerate(runs) if needed in run)
        for needed in (
            "expect artifacts",
            "cosign verify-blob",
            "sha256sum -c",
            "gh release create",
        )
    ]
    assert order == sorted(order), runs
    verify = runs[order[1]]
    assert (
        '--certificate-identity "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY'
        '/.github/workflows/release.yml@$GITHUB_REF"'
        in verify
    )
    assert "--certificate-oidc-issuer https://token.actions.githubusercontent.com" in verify
    assert "--bundle artifacts/checksums.txt.bundle artifacts/checksums.txt" in verify


@pytest.mark.skipif(not shutil.which("sha256sum"), reason="the step is run with sha256sum")
def test_release_refuses_an_archive_that_is_changed_missing_or_not_listed(tmp_path):
    (step,) = [s for s in JOBS["release"]["steps"] if "sha256sum -c" in s.get("run", "")]
    folder = tmp_path / "artifacts"
    folder.mkdir()
    archives = ["a.tar.gz", "b.zip", "c.msi"]
    for name in archives:
        (folder / name).write_text(name)

    def bash(script):
        return subprocess.run(
            ["bash", "-e", "-o", "pipefail", "-c", script],
            cwd=tmp_path,
            check=False,
            capture_output=True,
        ).returncode

    (sums,) = [
        s["run"] for s in JOBS["sign"]["steps"] if "> artifacts/checksums.txt" in s.get("run", "")
    ]
    assert bash(sums) == 0
    # What a release holds that the list cannot: itself, its bundle and the rest.
    for name in [
        "checksums.txt.bundle",
        "a.tar.gz.sha256",
        "a.tar.gz.manifest.json",
        "sbom.cdx.json",
    ]:
        (folder / name).write_text("not listed")
    assert bash(step["run"]) == 0
    (folder / "a.tar.gz").write_text("changed")
    assert bash(step["run"]) != 0
    (folder / "a.tar.gz").write_text("a.tar.gz")
    (folder / "b.zip").unlink()
    assert bash(step["run"]) != 0
    (folder / "b.zip").write_text("b.zip")
    (folder / "d.zip").write_text("never listed")
    assert bash(step["run"]) != 0


def test_a_failed_system_hides_no_other_by_hand_and_blocks_a_tag():
    for name, needed in [("sign-serve", "build-serve"), ("test-serve", "sign-serve")]:
        assert flat(JOBS[name]["if"]) == (
            f"${{{{ !cancelled() && needs.{needed}.result != 'skipped' && "
            f"(github.event_name != 'push' || needs.{needed}.result == 'success') }}}}"
        )
    # No status function here: any failure above skips them.
    for name in ("sign", "release", "container"):
        condition = str(JOBS[name].get("if", ""))
        assert not re.search(r"always\(|cancelled\(|failure\(", condition), name


def test_the_signing_job_says_when_its_python_is_too_old():
    runs = [s.get("run", "") for s in JOBS["sign-serve"]["steps"]]
    (check,) = [n for n, run in enumerate(runs) if "version_info" in run]
    assert all("package_serve.py" not in run for run in runs[:check])
    command = runs[check].replace("${{ matrix.python }}", shlex.quote(sys.executable))
    assert (
        subprocess.run(["bash", "-e", "-c", command], check=False, capture_output=True).returncode
        == 0
    )


def test_a_run_by_hand_proves_the_signature_check():
    """`release` never runs by hand, so `sign` runs the same command."""
    signing_runs = [flat(s.get("run", "")) for s in JOBS["sign"]["steps"]]
    (signed,) = [n for n, run in enumerate(signing_runs) if "cosign sign-blob" in run]
    (checked,) = [
        flat(s["run"]) for s in JOBS["release"]["steps"] if "cosign verify-blob" in s.get("run", "")
    ]
    assert signing_runs[signed + 1] == checked
    assert "if" not in JOBS["sign"]["steps"][signed + 1]
