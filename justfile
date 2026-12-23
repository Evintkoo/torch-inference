# Copyright (c) 2026 Torviello.
set shell := ["bash", "-uc"]

verify:
    cd torviello-engine && cargo fmt --all --check
    cd torviello-engine && cargo clippy --workspace --all-targets -- -D warnings
    cd torviello-engine && cargo test --workspace --locked
    cd torviello-engine && cargo build --locked --no-default-features
    cd torviello-engine && cargo build --locked --features full
    npm --prefix torviello-landing/web/console ci
    npm --prefix torviello-landing/web/console run lint
    npm --prefix torviello-landing/web/console run build
    npm --prefix torviello-landing/web/console test
    uv sync --locked --project torviello-enforcer
    uv run --project torviello-enforcer python torviello-engine/packaging/torviello_package.py validate
    uv run --project torviello-enforcer python torviello-engine/contracts/tools/contracts.py check
    uv run --project torviello-enforcer python torviello-engine/contracts/tools/status_tester.py
    cd torviello-enforcer && uv run --locked pytest
    uv run --project torviello-enforcer ruff check --config torviello-enforcer/ruff.toml .

coverage:
    cd torviello-engine && cargo +1.96.1 llvm-cov --workspace --all-features --fail-under-lines 99 --summary-only

release features="engine":
    cd torviello-engine && cargo build --release --locked --no-default-features --features {{features}}

# Bench-env tests: need torch and the shared pipelines, so they are not part of the enforcer suite (CI does not run them).
test-bench-env:
    PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared nice -n 10 uv run --project torviello-bench/benchmarks/contenders/_shared pytest -c /dev/null --rootdir . torviello-bench/benchmarks/tests_bench_env

bench:
    cd torviello-engine && cargo build --release --locked --no-default-features --features torchscript
    uv run --project torviello-enforcer python torviello-bench/benchmarks/classify_bench.py --requests 1000 --warmup 30 --idle-seconds 3 --budget torviello-bench/benchmarks/budgets/classify-cpu.json

# Competitive CPU benchmark (LOCAL-ONLY, needs a quiet host on AC power; about 15 min of measuring plus a 1 min soak).
# Steps: release build, versions lock, frozen tuning, interleaved campaign, raw floors, faults, report.
bench-compete report="":
    cd torviello-engine && cargo build --release --locked -j 2 --no-default-features --features torchscript
    nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared uv run --project torviello-bench/benchmarks/contenders/_shared python -m benchlib.compete {{ if report == "" { "" } else { "--report " + report } }} manifest
    nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared uv run --project torviello-bench/benchmarks/contenders/_shared python -m benchlib.compete {{ if report == "" { "" } else { "--report " + report } }} tune
    nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared uv run --project torviello-bench/benchmarks/contenders/_shared python -m benchlib.compete {{ if report == "" { "" } else { "--report " + report } }} campaign
    nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared uv run --project torviello-bench/benchmarks/contenders/_shared python -m benchlib.compete {{ if report == "" { "" } else { "--report " + report } }} runtimes
    nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared uv run --project torviello-bench/benchmarks/contenders/_shared python -m benchlib.compete {{ if report == "" { "" } else { "--report " + report } }} soak
    nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared uv run --project torviello-bench/benchmarks/contenders/_shared python -m benchlib.compete {{ if report == "" { "" } else { "--report " + report } }} faults
    nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared uv run --project torviello-bench/benchmarks/contenders/_shared python -m benchlib.compete {{ if report == "" { "" } else { "--report " + report } }} report

# Engine lever arms (ticket 0065): waits for a quiet host (load1 < 5), builds, tunes, runs the paired campaign, writes lever-verdicts.json. Rerun to resume.
bench-levers report="2026-12-08-lever-campaign" max_wait_hours="24":
    nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared uv run --project torviello-bench/benchmarks/contenders/_shared python -m benchlib.compete --report {{report}} lever-campaign --max-wait-hours {{max_wait_hours}}

# Same run inside Docker with kernel-enforced 2 vCPU / 4 GiB caps (separate report, labelled as a container lane).
bench-compete-container report="2026-12-03-competitive-cpu":
    uv run --project torviello-bench/benchmarks/contenders/_shared python -c "import sys; sys.path[:0]=['torviello-bench/benchmarks','torviello-bench/benchmarks/contenders/_shared']; from benchlib import container; container.build_image(); container.run_lane('{{report}}', ['manifest', 'tune', 'campaign', 'runtimes', 'soak', 'faults', 'report'])"

package profile="engine":
    uv run --project torviello-enforcer python torviello-engine/packaging/torviello_package.py build --profile {{profile}} --offline

# After a competitive run: validate the report, put it on a bench-sync branch, push it and open a PR that
# resyncs the landing and benchmark pages (spec LP-23). Never merges; the repository gates decide.
bench-publish report:
    PYTHONPATH=torviello-bench/benchmarks uv run --project torviello-enforcer python -m benchlib.publish_landing {{report}}

package-prepare profile="engine":
    uv run --project torviello-enforcer python torviello-engine/packaging/torviello_package.py prepare --profile {{profile}}

package-verify manifest:
    uv run --project torviello-enforcer python torviello-engine/packaging/torviello_package.py verify {{manifest}}

docs:
    mdbook build torviello-docs/docs

docs-serve:
    mdbook serve torviello-docs/docs
