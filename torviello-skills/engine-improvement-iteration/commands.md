# Commands for an engine improvement iteration

Run from the repository root unless a `cd` is shown. Bench commands run from `torviello-bench/benchmarks`, where
`P=../evaluations/reports/<date>-<topic>-proofs`.

## Bench environment prefix

```sh
cd torviello-bench/benchmarks
bench() { PYTHONPATH=.:contenders/_shared uv run -q --project contenders/_shared \
  --with psutil --with websockets --with openpyxl --with matplotlib python -m "$@"; }
P=../evaluations/reports/<date>-<topic>-proofs
```

Every `benchlib.process_eval.*` command below runs with that prefix from `torviello-bench/benchmarks`.

## Ticket (GOV-11)

```sh
uv run --directory torviello-roles python -m torviello_roles brief
uv run --directory torviello-roles python -m torviello_roles new "<outcome>" --owner engineer --priority P1
uv run --directory torviello-roles python -m torviello_roles start <id>
uv run --directory torviello-roles python -m torviello_roles log <id> "<dated evidence>"
```

## Build and save a binary (bounded CPU: check load first, never overlap Cargo)

```sh
uptime   # stop if load1 > 20 (2 × logical CPUs)
cd torviello-engine && LIBTORCH=~/.cache/torviello/libtorch/torch DYLD_LIBRARY_PATH=~/.cache/torviello/libtorch/torch/lib \
  nice -n 10 cargo build --release --locked --no-default-features --features torchscript -j 2
cp target/release/torviello-engine ~/.cache/torviello/candidate/torviello-engine-$(shasum -a 256 target/release/torviello-engine | cut -c1-8)
```

The old binary lives in `~/.cache/torviello/baseline/torviello-engine-<sha8>`. Check the libtorch cache path against
the memory note on libtorch 2.15 before building.

## Evaluate, interleaved (each run refuses a busy host with exit 3; wait and rerun that run)

```sh
BUILD="cargo build --release --locked --no-default-features --features torchscript -j 2 at <commit>"
bench benchlib.process_eval.run --binary <old> --out $P/after/old-1 --build "$BUILD"
bench benchlib.process_eval.run --binary <new> --out $P/after/new-1 --build "$BUILD"
# … old-2, new-2, old-3, new-3, in that order
bench benchlib.process_eval.scaling --binary <old> --out $P/after/scaling-old
bench benchlib.process_eval.scaling --binary <new> --out $P/after/scaling-new
```

## Compare

```sh
bench benchlib.process_eval.compare band <baseline-a> <baseline-b> $P/band.json   # Task 0 only, then frozen
bench benchlib.process_eval.compare verdict $P/band.json $P/after/new-1 $P/after/new-2 $P/verdict.json
bench benchlib.process_eval.compare verdict $P/band.json $P/after/old-1 $P/after/old-2 $P/verdict-old-control.json
bench benchlib.process_eval.compare interleaved $P/interleaved.json --old $P/after/old-1 $P/after/old-2 $P/after/old-3 \
  --new $P/after/new-1 $P/after/new-2 $P/after/new-3
```

`interleaved` exits 1 when any row is a separated regression; that is a finding to investigate, not a tool error.

## Report A: new evaluation, same structure

```sh
bench benchlib.process_eval.compare typical $P/after/new-1 $P/after/new-2 $P/after/new-3   # prints the run to present
python3 -c "import json,sys; rows=json.load(open(sys.argv[1])); [r.pop(k, None) for r in rows for k in ('eval_id','measurement')]; json.dump(rows, open(sys.argv[2],'w'), indent=1)" \
  ../evaluations/reports/<last eval>/inventory.json /tmp/inventory-raw.json   # then edit the rows whose behavior changed
D=../evaluations/reports/<date>-engine-process-eval
mkdir -p $D && cp $P/after/<typical new run>/{results.json,engine-phase-a.log} $D/ && cp $P/after/scaling-new/scaling.json $D/
bench benchlib.process_eval.report $D /tmp/inventory-raw.json
uv run --python 3.12 --with openpyxl python <anthropic-skills:xlsx skill dir>/scripts/recalc.py $D/engine-process-evaluation.xlsx 180
```

## Report B: marked comparison

```sh
bench benchlib.process_eval.compare_charts $P
bench benchlib.process_eval.compare_report $P --title "<title>" \
  --head $P/results-head.md --out results.md
```

Look at every chart before sending it (labels, legends, clipped ranges).

## Gates

```sh
cd torviello-engine && cargo fmt --all --check
cd torviello-engine && nice -n 10 cargo clippy --workspace --all-targets -j 2 -- -D warnings
cd torviello-engine && nice -n 10 cargo clippy --workspace --all-targets --no-default-features --features torchscript -j 2 -- -D warnings
cd torviello-engine && nice -n 10 cargo clippy --workspace --all-targets --all-features -j 2 -- -D warnings
cd torviello-engine && nice -n 10 cargo test --workspace --locked -j 2
just coverage                                               # ≥ 99% lines
PYTHONPATH=torviello-bench/benchmarks:torviello-bench/benchmarks/contenders/_shared uv run -q \
  --project torviello-bench/benchmarks/contenders/_shared --with psutil --with websockets --with openpyxl \
  --with matplotlib --with pytest pytest -q -c /dev/null --rootdir . torviello-bench/benchmarks/tests/test_process_eval.py
```

## Publish to the landing page (after a competitive report, spec LP-23)

```sh
just bench-publish torviello-bench/evaluations/reports/<date>-competitive-cpu/results.json   # branch + PR, never merges
```

The landing's `benchmark-fresh` test fails until the newest competitive report is the one on the pages.
