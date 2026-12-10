# Copyright (c) 2026 Torviello.
"""The lane's live paths: they start engines, rivals and `oha` and need a quiet host (FR-1..14).

Every decision they take is made by a function of `lane_plan` or `lane`, which are unit-tested.
"""

from __future__ import annotations

import dataclasses
import http.client
import json
import logging
import sys
import tempfile
from collections.abc import Callable, Mapping, Sequence
from dataclasses import replace
from pathlib import Path
from typing import TYPE_CHECKING, Any

from benchlib import frozen, hostgate
from benchlib.contenders.base import Config
from benchlib.lane import (
    CROSSCHECK_CONCURRENCIES,
    EXIT_FAILED,
    LANE_CONCURRENCIES,
    LANE_ENGINE_ENV,
    LANE_RUNS,
    MIN_CELL_S,
    CellVerdict,
    LaneStopped,
    RunCell,
    lane_line,
    lane_verdict,
    parse_shed_total,
    require_zero,
    run_preflight,
    run_round,
    workload_class,
)
from benchlib.lane_plan import (
    AA_CLIENTS,
    CONTROL_CLIENTS,
    SLOWED_ARMS,
    SLOWER_ENV,
    Plan,
    aa_block,
    calibrate,
    cell_line,
    control_check,
    durations_for,
    exit_code,
    freeze_values,
    frozen_plan,
    graded_env,
    graded_record,
    load_sources,
    missing_workloads,
    resolve_workloads,
    run_aa_gate,
    slowed_check,
    verdict_line,
)
from benchlib.loadgen import LoadSpec, generator_threads_for, run_load
from benchlib.stats import latin_square, median

if TYPE_CHECKING:
    from benchlib.workloads import Workload

LOG = logging.getLogger(__name__)


# ---- live paths (start engines, rivals and oha; need a quiet host; not unit-tested) ---------


def shed_total(handle: Any) -> int:
    connection = http.client.HTTPConnection("127.0.0.1", handle.port, timeout=5)
    try:
        connection.request("GET", "/metrics")
        return parse_shed_total(connection.getresponse().read().decode("utf-8", "replace"))
    finally:
        connection.close()


def measure_one(
    contender: Any, handle: Any, workload: Workload, clients: int, seconds: int
) -> RunCell:
    """One cell for one contender; the engine also reports its shed delta."""
    # imported here: the harness's torch-side modules are absent from the enforcer test env
    from benchlib.measure import ContenderFailed, path_for
    from benchlib.workloads import request_for

    request = request_for(workload, 0)
    spec = LoadSpec(
        handle.base_url + path_for(contender, request.route),
        request.body,
        request.content_type,
        clients,
        warmup_s=2,
        measure_s=seconds,
        headers=dict(handle.headers),
        generator_threads=generator_threads_for(clients),
    )
    is_engine = contender.id.startswith("engine")
    before = shed_total(handle) if is_engine else 0
    result = run_load(spec)
    if handle.process.poll() is not None:
        raise ContenderFailed(f"{handle.name} exited during {workload.id} c={clients}")
    shed = shed_total(handle) - before if is_engine else 0
    return RunCell(
        result.rps, result.p50_ms, result.p95_ms, result.p99_ms, result.ok, result.errors, shed
    )


def collect_round(
    arms: Mapping[str, Any],
    tuned: Mapping[str, Config],
    workload: Workload,
    run: int,
    seconds: Mapping[int, int],
    golden: Any,
    concurrencies: Sequence[int] = LANE_CONCURRENCIES,
    log: Callable[[str], None] = LOG.info,
) -> dict[tuple[str, int], RunCell]:
    """One paired run: every arm in Latin-square order, a fresh process each, one cell per client.

    Each cell is logged as a `lane_cell` line.
    """
    from benchlib.measure import parity_gate

    cells: dict[tuple[str, int], RunCell] = {}
    for name in latin_square(sorted(arms), run):
        with tempfile.TemporaryDirectory() as directory:
            handle = arms[name].start(Path(directory), tuned[name], [workload.model_id])
            try:
                gate = parity_gate(arms[name], handle, workload, golden)
                if gate.verdict != "pass":
                    raise LaneStopped(f"{name} {workload.id} refused: {gate.reason}", "parity")
                for clients in concurrencies:
                    cells[name, clients] = measure_one(
                        arms[name], handle, workload, clients, seconds[clients]
                    )
                    log(cell_line(workload.id, name, clients, run, cells[name, clients]))
            finally:
                arms[name].stop(handle)
    return cells


def burn_in(
    arms: Mapping[str, Any],
    tuned: Mapping[str, Config],
    workload: Workload,
    golden: Any,
    concurrencies: Sequence[int] = LANE_CONCURRENCIES,
    names: Sequence[str] | None = None,
) -> Plan:
    """One discarded round (FR-1); its slowest-contender rps sets the cell lengths."""
    seconds = dict.fromkeys(concurrencies, MIN_CELL_S)
    quiet: Callable[[str], None] = lambda _: None  # noqa: E731  (the burn-in is discarded)
    burn = run_round(
        lambda: collect_round(arms, tuned, workload, 0, seconds, golden, concurrencies, quiet)
    )  # fmt: skip
    return durations_for(
        burn, concurrencies, names or [n for n in arms if n != "engine"], workload.id
    )


def lane_workload(
    arms: Mapping[str, Any],
    tuned: Mapping[str, Config],
    workload: Workload,
    golden: Any,
    plan: Plan,
    runs: int = LANE_RUNS,
    concurrencies: Sequence[int] = LANE_CONCURRENCIES,
) -> dict[int, CellVerdict]:
    """`runs` paired runs at the planned lengths, then a verdict per concurrency."""
    seconds = {k: plan[k][0] for k in concurrencies}
    series: dict[tuple[str, int], list[RunCell]] = {}
    for run in range(1, runs + 1):
        done = run_round(
            lambda r=run: collect_round(arms, tuned, workload, r, seconds, golden, concurrencies)
        )
        for key, cell in done.items():
            series.setdefault(key, []).append(cell)
        require_zero(done)
    cls = workload_class(workload.id)
    verdicts = {
        clients: lane_verdict(
            cls,
            series["engine", clients],
            {n: series[n, clients] for n in arms if n != "engine"},
            p95=plan[clients][1],
            informational=runs != LANE_RUNS,
        )
        for clients in concurrencies
    }
    for clients, found in verdicts.items():
        LOG.info(verdict_line(workload.id, clients, found))
    return verdicts


def engine_arms(compete: Any, env: Mapping[str, str] = {}) -> dict[str, Any]:  # noqa: B006
    """The engine (queue limits pinned, FR-5, plus `env`) and every rival."""
    from benchlib.contenders.engine import Engine

    return {"engine": Engine(extra_env=LANE_ENGINE_ENV | dict(env))} | {
        rival: compete.FACTORIES[rival]() for rival in compete.RIVALS
    }


def pair_arms(second_env: Mapping[str, str] = {}) -> dict[str, Any]:  # noqa: B006
    """Two engines for an A/A block; `second_env` slows the second (the F15 control)."""
    from benchlib.contenders.engine import Engine

    return {
        "engine": Engine(extra_env=LANE_ENGINE_ENV),
        "engine-b": Engine(extra_env=LANE_ENGINE_ENV | dict(second_env)),
    }


def measure_aa(
    compete: Any, tuned: Mapping[str, Mapping[str, Config]], workload: Workload,
    plan: Plan, concurrencies: Sequence[int], second_env: Mapping[str, str] = {},
) -> Callable[[int], dict[tuple[str, int], RunCell]]:  # fmt: skip
    arms = pair_arms(second_env)
    by_id = dict.fromkeys(arms, tuned["engine"][workload.id])
    seconds = {k: plan[k][0] for k in concurrencies}
    return lambda run: collect_round(
        arms, by_id, workload, run, seconds, compete.golden, concurrencies, lambda _: None
    )


def crosscheck_workload(engine: Any, tuned: Config, workload: Workload, golden: Any) -> None:
    """H11a: oha and the independent generator agree within T_XCHECK on ResNet-18 (median of 7)."""
    from benchlib.crosscheck import agree, independent_rps
    from benchlib.measure import parity_gate, path_for
    from benchlib.workloads import request_for

    request = request_for(workload, 0)
    with tempfile.TemporaryDirectory() as directory:
        handle = engine.start(Path(directory), tuned, [workload.model_id])
        try:
            if parity_gate(engine, handle, workload, golden).verdict != "pass":
                raise LaneStopped("engine refused by the parity gate", "parity")
            url = handle.base_url + path_for(engine, request.route)
            for clients in CROSSCHECK_CONCURRENCIES:
                spec = LoadSpec(url, request.body, request.content_type, clients, 2, MIN_CELL_S)
                spec = replace(spec, generator_threads=generator_threads_for(clients))
                oha = [run_load(spec).rps for _ in range(LANE_RUNS)]
                other = [
                    independent_rps(url, request.body, request.content_type, clients, MIN_CELL_S)
                    for _ in range(LANE_RUNS)
                ]
                if not agree(median(oha), median(other), log=LOG.error):
                    raise LaneStopped(f"generators disagree at c={clients}", "crosscheck")
        finally:
            engine.stop(handle)


def run_control(compete: Any, tuned: Any, kind: str, out: Path) -> int:
    """T-LANE-10: engine vs engine at w2 c=2, 8, 32; `slowed` (F15) must read out of band."""
    (resnet,) = compete.select_workloads(["w2-classify-resnet18"])
    arms = pair_arms(SLOWER_ENV if kind == "slowed" else {})
    by_id = dict.fromkeys(arms, tuned["engine"][resnet.id])
    plan = burn_in(arms, by_id, resnet, compete.golden, CONTROL_CLIENTS, list(arms))
    measure = measure_aa(
        compete, tuned, resnet, plan, CONTROL_CLIENTS, SLOWER_ENV if kind == "slowed" else {}
    )
    results = aa_block(measure, resnet.id, CONTROL_CLIENTS)
    found = control_check(results, expect_in_band=kind == "same")
    (out / f"control_{kind}.json").write_text(
        json.dumps({str(k): dataclasses.asdict(v) for k, v in results.items()}, indent=2),
        encoding="utf-8",
    )
    for problem in found:
        LOG.error(lane_line("lane_fail", phase="control", reason=problem[:40]))
    return EXIT_FAILED if found else 0


def run_slowed(compete: Any, tuned: Any, kind: str, sources: Sequence[Mapping[str, Any]]) -> int:
    """T-LANE-06: the slowed engine against the rivals at w2, judged by the lane's own rule."""
    env, clients = SLOWED_ARMS[kind]
    env = env or graded_env(sources)
    (resnet,) = compete.select_workloads(["w2-classify-resnet18"])
    arms = engine_arms(compete, env)
    by_id = {name: tuned[name][resnet.id] for name in arms}
    plan = burn_in(arms, by_id, resnet, compete.golden, (clients,))
    verdict = lane_workload(arms, by_id, resnet, compete.golden, plan, LANE_RUNS, (clients,))[
        clients
    ]
    found = slowed_check(kind, verdict)
    for problem in found:
        LOG.error(lane_line("lane_fail", phase="verdict", reason=problem[:40]))
    return EXIT_FAILED if found else 0


def run_calibration(compete: Any, tuned: Any, out: Path) -> None:
    """Task 3: measure the tuned engine and the grid at w2 c=2; freeze the 1.15x arm once."""
    (resnet,) = compete.select_workloads(["w2-classify-resnet18"])
    seconds = {2: MIN_CELL_S}

    def rounds(
        arms: Mapping[str, Any], by_id: Mapping[str, Config]
    ) -> list[dict[tuple[str, int], RunCell]]:
        return [
            run_round(
                lambda r=run: collect_round(arms, by_id, resnet, r, seconds, compete.golden, (2,))
            )
            for run in range(1, LANE_RUNS + 1)
        ]  # fmt: skip

    arms = engine_arms(compete)
    base = rounds(arms, {name: tuned[name][resnet.id] for name in arms})
    tuned_cells = [r["engine", 2] for r in base]
    rivals = {n: [r[n, 2] for r in base] for n in arms if n != "engine"}
    r_tuned = lane_verdict("compute", tuned_cells, rivals).ratio_median

    def measure(env: Mapping[str, str]) -> list[RunCell]:
        solo = {"engine": engine_arms(compete, env)["engine"]}
        return [r["engine", 2] for r in rounds(solo, {"engine": tuned["engine"][resnet.id]})]

    arm = calibrate(measure, tuned_cells, r_tuned)
    frozen.write_frozen(out / "frozen.json", graded_record(arm, tuned_cells, r_tuned))


def cmd_lane(args: Any) -> None:
    from benchlib import compete, tuning

    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(name)s %(message)s")
    code = run_preflight(hostgate.HostLimits.from_env())
    if args.preflight or code:
        sys.exit(code)
    out = compete.report_dir(args.report)
    own = out / "frozen.json"
    try:
        sources = load_sources([*([own] if own.exists() else []), *(
            compete.REPORTS / n / "frozen.json" for n in args.frozen_from)])  # fmt: skip
        sys.exit(_dispatch(args, compete, tuning, out, sources))
    except LaneStopped as stopped:
        LOG.error(lane_line("lane_fail", phase=stopped.phase))
        sys.exit(stopped.exit_code)


def mode_of(args: Any) -> str:
    """Which live path the flags select (the parser allows only one)."""
    if args.calibrate_graded:
        return "calibrate"
    return next((m for m in ("crosscheck", "control", "slowed") if getattr(args, m)), "lane")


def _dispatch(
    args: Any, compete: Any, tuning: Any, out: Path, sources: list[dict[str, Any]]
) -> int:
    mode = mode_of(args)
    tuned = tuning.load(out / "tuned.json")
    if mode == "calibrate":
        run_calibration(compete, tuned, out)
    elif mode == "crosscheck":
        (resnet,) = compete.select_workloads(["w2-classify-resnet18"])
        engine = engine_arms(compete)["engine"]
        crosscheck_workload(engine, tuned["engine"][resnet.id], resnet, compete.golden)
    elif mode == "control":
        return run_control(compete, tuned, args.control, out)
    elif mode == "slowed":
        return run_slowed(compete, tuned, args.slowed, sources)
    else:
        return run_lane(args, compete, tuned, out, sources)
    return 0


def run_lane(args: Any, compete: Any, tuned: Any, out: Path, sources: list[dict[str, Any]]) -> int:
    """Burn-in, frozen durations, the A/A gate, then the runs and the verdicts per workload."""
    ids = resolve_workloads(args.workloads, [w.id for w in compete.WORKLOADS])
    chosen = {w.id: w for w in compete.select_workloads(ids)}
    arms = engine_arms(compete)
    by_id = {w: {name: tuned[name][w] for name in arms} for w in chosen}
    plans: dict[str, Plan] = {}
    for workload in chosen.values():
        measured = burn_in(arms, by_id[workload.id], workload, compete.golden)
        plans[workload.id] = frozen_plan(workload.id, sources) or measured
    new = missing_workloads(list(chosen), sources)
    if new:
        if (out / "frozen.json").exists():  # never rewritten: a workload cannot be added later
            raise LaneStopped(f"frozen.json does not cover {', '.join(new)}", "freeze")
        frozen.write_frozen(out / "frozen.json", freeze_values({w: plans[w] for w in new}))
    results: dict[str, dict[int, CellVerdict]] = {}
    for workload in chosen.values():
        if args.runs == LANE_RUNS:  # fewer runs make no claim, so the gate has nothing to guard
            measure = measure_aa(compete, tuned, workload, plans[workload.id], (AA_CLIENTS,))
            run_aa_gate(measure, workload.id, AA_CLIENTS)
        results[workload.id] = lane_workload(
            arms, by_id[workload.id], workload, compete.golden, plans[workload.id], args.runs
        )
    payload = {
        w: {str(k): dataclasses.asdict(v) for k, v in per.items()} for w, per in results.items()
    }
    (out / "lane_results.json").write_text(json.dumps(payload, indent=2), encoding="utf-8")
    compete.emit(f"wrote {out / 'lane_results.json'}")
    return exit_code(results)
