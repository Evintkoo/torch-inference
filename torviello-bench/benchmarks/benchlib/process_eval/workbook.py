# Copyright (c) 2026 Torviello.
"""Write the process inventory and its measured cost as one Excel workbook.

Sheets: Summary (method, host, caveats), Inventory (every engine process, with its
measured cost pulled from Evaluation by INDEX/MATCH), Evaluation (one row per measured
operation), Stages (engine-reported internal timings per inference route).
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

from openpyxl import Workbook
from openpyxl.styles import Alignment, Border, Font, PatternFill, Side
from openpyxl.utils import get_column_letter
from openpyxl.worksheet.table import Table, TableStyleInfo

FONT = "Arial"
HEAD_FILL = PatternFill("solid", start_color="1F3A5F")
HEAD_FONT = Font(name=FONT, bold=True, color="FFFFFF")
BODY_FONT = Font(name=FONT, size=10)
INPUT_FONT = Font(name=FONT, size=10, color="0000FF")  # measured values (hardcoded inputs)
LINK_FONT = Font(name=FONT, size=10, color="008000")  # pulled from another sheet
THIN = Side(style="thin", color="D0D0D0")

EVAL_COLUMNS = [
    ("process_id", "Eval ID", 9, None),
    ("name", "Measured operation", 44, None),
    ("area", "Area", 14, None),
    ("iterations", "N", 6, "0"),
    ("wall_ms_mean", "Wall mean (ms)", 11, "0.000"),
    ("wall_ms_p50", "Wall p50 (ms)", 11, "0.000"),
    ("wall_ms_p95", "Wall p95 (ms)", 11, "0.000"),
    ("wall_ms_p99", "Wall p99 (ms)", 11, "0.000"),
    ("wall_ms_max", "Wall max (ms)", 11, "0.000"),
    ("cpu_ms_per_op", "Engine CPU per op (ms)", 12, "0.000"),
    ("cpu_util_pct", "Engine CPU util (% of 1 core)", 12, "0.0"),
    ("rss_before_mib", "RSS before (MiB)", 11, "0.0"),
    ("rss_peak_mib", "RSS peak (MiB)", 11, "0.0"),
    ("rss_after_mib", "RSS after (MiB)", 11, "0.0"),
    ("rss_delta_mib", "RSS peak - before (MiB)", 12, "0.0"),
    ("statuses", "Result statuses", 22, None),
    ("load_avg_1m", "Host load 1m", 9, "0.0"),
    ("notes", "Notes", 60, None),
]


def _header(sheet: Any, headers: list[str], widths: list[int]) -> None:
    for column, (title, width) in enumerate(zip(headers, widths, strict=True), start=1):
        cell = sheet.cell(row=1, column=column, value=title)
        cell.font, cell.fill = HEAD_FONT, HEAD_FILL
        cell.alignment = Alignment(wrap_text=True, vertical="center")
        cell.border = Border(bottom=THIN)
        sheet.column_dimensions[get_column_letter(column)].width = width
    sheet.row_dimensions[1].height = 42
    sheet.freeze_panes = "C2"


def _table(sheet: Any, name: str, rows: int, columns: int) -> None:
    ref = f"A1:{get_column_letter(columns)}{rows + 1}"
    table = Table(displayName=name, ref=ref)
    table.tableStyleInfo = TableStyleInfo(name="TableStyleLight9", showRowStripes=True)
    sheet.add_table(table)


def _evaluation(book: Workbook, results: list[dict[str, Any]]) -> None:
    sheet = book.create_sheet("Evaluation")
    extra = [("Throughput at c=1 (ops/s)", 12, "0.0"), ("CPU share of wall", 10, "0.0%")]
    _header(
        sheet,
        [c[1] for c in EVAL_COLUMNS] + [e[0] for e in extra],
        [c[2] for c in EVAL_COLUMNS] + [e[1] for e in extra],
    )
    mean_col = get_column_letter(1 + [c[0] for c in EVAL_COLUMNS].index("wall_ms_mean"))
    cpu_col = get_column_letter(1 + [c[0] for c in EVAL_COLUMNS].index("cpu_ms_per_op"))
    for row, result in enumerate(results, start=2):
        for column, (key, _, _, fmt) in enumerate(EVAL_COLUMNS, start=1):
            value = result.get(key)
            if key == "statuses":
                value = ", ".join(f"{k}x{v}" for k, v in sorted(value.items()))
            cell = sheet.cell(row=row, column=column, value=value)
            cell.font = INPUT_FONT if fmt else BODY_FONT
            if fmt:
                cell.number_format = fmt
            if key == "notes":
                cell.alignment = Alignment(wrap_text=True, vertical="top")
        base = len(EVAL_COLUMNS)
        throughput = sheet.cell(
            row=row, column=base + 1, value=f"=IF({mean_col}{row}>0,1000/{mean_col}{row},0)"
        )
        throughput.number_format, throughput.font = "0.0", BODY_FONT
        share = sheet.cell(
            row=row,
            column=base + 2,
            value=f"=IF({mean_col}{row}>0,{cpu_col}{row}/{mean_col}{row},0)",
        )
        share.number_format, share.font = "0.0%", BODY_FONT
    _table(sheet, "Evaluation", len(results), len(EVAL_COLUMNS) + len(extra))


INV_COLUMNS = [
    ("id", "Process ID", 9),
    ("area", "Area", 14),
    ("process", "Process", 34),
    ("description", "What it does", 60),
    ("source", "Source (path:line)", 40),
    ("trigger", "How it is triggered", 40),
    ("feature_gate", "Feature gate", 12),
    ("eval_id", "Measured by (Eval ID)", 11),
    ("measurement", "Measurement kind", 22),
]
LOOKUPS = [
    ("Wall p50 (ms)", "wall_ms_p50", "0.000"),
    ("Wall p95 (ms)", "wall_ms_p95", "0.000"),
    ("Engine CPU per op (ms)", "cpu_ms_per_op", "0.000"),
    ("Engine CPU util (% of 1 core)", "cpu_util_pct", "0.0"),
    ("RSS peak (MiB)", "rss_peak_mib", "0.0"),
    ("RSS peak - before (MiB)", "rss_delta_mib", "0.0"),
]


def _inventory(book: Workbook, inventory: list[dict[str, Any]], eval_rows: int) -> None:
    sheet = book.create_sheet("Inventory", 1)
    _header(
        sheet,
        [c[1] for c in INV_COLUMNS] + [lk[0] for lk in LOOKUPS],
        [c[2] for c in INV_COLUMNS] + [12] * len(LOOKUPS),
    )
    keys = [c[0] for c in EVAL_COLUMNS]
    last = eval_rows + 1
    eval_col = get_column_letter(1 + [c[0] for c in INV_COLUMNS].index("eval_id"))
    for row, item in enumerate(inventory, start=2):
        for column, (key, _, _) in enumerate(INV_COLUMNS, start=1):
            cell = sheet.cell(row=row, column=column, value=item.get(key, ""))
            cell.font = BODY_FONT
            cell.alignment = Alignment(wrap_text=True, vertical="top")
        for offset, (_, key, fmt) in enumerate(LOOKUPS, start=len(INV_COLUMNS) + 1):
            target = get_column_letter(1 + keys.index(key))
            formula = (
                f'=IF({eval_col}{row}="","",IFERROR(INDEX(Evaluation!${target}$2:${target}${last},'
                f'MATCH({eval_col}{row},Evaluation!$A$2:$A${last},0)),""))'
            )
            cell = sheet.cell(row=row, column=offset, value=formula)
            cell.number_format, cell.font = fmt, LINK_FONT
    _table(sheet, "Inventory", len(inventory), len(INV_COLUMNS) + len(LOOKUPS))


STAGE_COLUMNS = [
    ("eval_id", "Eval ID", 9, None),
    ("route", "Route", 14, None),
    ("samples", "Samples", 9, "0"),
    ("wall_ms_p50", "Client wall p50 (ms)", 12, "0.000"),
    ("prepare_us_p50", "Decode+preprocess p50 (us)", 14, "0"),
    ("wait_us_p50", "Admitted to permit work p50 (us)", 14, "0"),
    ("run_us_p50", "Permit work p50 (us)", 12, "0"),
    ("run_us_p95", "Permit work p95 (us)", 12, "0"),
]


def _stages(book: Workbook, stages: list[dict[str, Any]]) -> None:
    sheet = book.create_sheet("Stages")
    extra = "Outside the logged stages p50 (ms): HTTP, auth, multipart/JSON parse, response"
    _header(sheet, [c[1] for c in STAGE_COLUMNS] + [extra], [c[2] for c in STAGE_COLUMNS] + [20])
    for row, stage in enumerate(stages, start=2):
        for column, (key, _, _, fmt) in enumerate(STAGE_COLUMNS, start=1):
            cell = sheet.cell(row=row, column=column, value=stage.get(key))
            cell.font = INPUT_FONT if fmt else BODY_FONT
            if fmt:
                cell.number_format = fmt
        formula = f"=MAX(0,D{row}-(N(E{row})+N(F{row})+N(G{row}))/1000)"
        cell = sheet.cell(row=row, column=len(STAGE_COLUMNS) + 1, value=formula)
        cell.number_format, cell.font = "0.000", BODY_FONT
    _table(sheet, "Stages", len(stages), len(STAGE_COLUMNS) + 1)


def _summary(book: Workbook, meta: dict[str, Any]) -> None:
    sheet = book.active
    sheet.title = "Summary"
    sheet.column_dimensions["A"].width = 30
    sheet.column_dimensions["B"].width = 110
    title = sheet.cell(row=1, column=1, value="Torviello engine: per-process time, memory and CPU")
    title.font = Font(name=FONT, bold=True, size=14)
    for row, (key, value) in enumerate(meta["summary_rows"], start=3):
        sheet.cell(row=row, column=1, value=key).font = Font(name=FONT, bold=True, size=10)
        cell = sheet.cell(row=row, column=2, value=value)
        cell.font, cell.alignment = BODY_FONT, Alignment(wrap_text=True, vertical="top")


CONC_COLUMNS = [
    ("eval_id", "Eval ID", 9, None),
    ("name", "Process", 34, None),
    ("clients", "Concurrent clients", 10, "0"),
    ("rps", "Throughput (req/s)", 12, "#,##0.0"),
    ("p50_ms", "Latency p50 (ms)", 11, "0.000"),
    ("p95_ms", "Latency p95 (ms)", 11, "0.000"),
    ("p99_ms", "Latency p99 (ms)", 11, "0.000"),
    ("ok", "2xx", 9, "#,##0"),
    ("errors", "Non-2xx / errors", 9, "#,##0"),
    ("engine_cores", "Engine CPU (cores)", 10, "0.00"),
    ("cpu_ms_per_request", "Engine CPU per request (ms)", 12, "0.000"),
    ("rss_peak_mib", "RSS peak (MiB)", 10, "0.0"),
    ("rss_delta_mib", "RSS peak - start (MiB)", 11, "0.0"),
    ("generator_busy", "Load generator busy", 10, "0%"),
    ("load_avg_1m", "Host load 1m", 9, "0.0"),
    ("statuses", "Status codes", 16, None),
    ("valid", "Valid (host load within limit)", 10, None),
    ("foreign_cores", "Other processes (cores)", 10, "0.00"),
    ("notes", "Notes", 40, None),
]
SIZE_COLUMNS = [
    ("sweep", "Sweep", 44, None),
    ("name", "Step", 16, None),
    ("size", "Size", 10, "#,##0.000"),
    ("unit", "Unit", 11, None),
    ("body_bytes", "Request bytes", 12, "#,##0"),
    ("iterations", "N", 6, "0"),
    ("wall_ms_p50", "Wall p50 (ms)", 11, "0.000"),
    ("wall_ms_p95", "Wall p95 (ms)", 11, "0.000"),
    ("cpu_ms_per_op", "Engine CPU per op (ms)", 12, "0.000"),
    ("cpu_util_pct", "Engine CPU util (% of 1 core)", 12, "0.0"),
    ("rss_peak_mib", "RSS peak (MiB)", 10, "0.0"),
    ("rss_delta_mib", "RSS peak - before (MiB)", 11, "0.0"),
    ("statuses", "Result statuses", 14, None),
]


def _rows(sheet: Any, columns: list[tuple[str, str, int, str | None]], records: list[dict[str, Any]],
          extra: list[tuple[str, int, str, Any]], name: str) -> None:  # fmt: skip
    """Write `records` under `columns`, then formula columns `extra` = (title, width, format, f(row))."""
    _header(
        sheet,
        [c[1] for c in columns] + [e[0] for e in extra],
        [c[2] for c in columns] + [e[1] for e in extra],
    )
    for row, record in enumerate(records, start=2):
        for column, (key, _, _, fmt) in enumerate(columns, start=1):
            value = record.get(key)
            if isinstance(value, dict):
                value = ", ".join(f"{k}x{v}" for k, v in sorted(value.items()))
            cell = sheet.cell(row=row, column=column, value=value)
            cell.font = INPUT_FONT if fmt else BODY_FONT
            if fmt:
                cell.number_format = fmt
        for offset, (_, _, fmt, formula) in enumerate(extra, start=len(columns) + 1):
            cell = sheet.cell(row=row, column=offset, value=formula(row, len(records) + 1))
            cell.number_format, cell.font = fmt, BODY_FONT
    _table(sheet, name, len(records), len(columns) + len(extra))


def _scaling(book: Workbook, scaling: dict[str, Any]) -> None:
    conc = book.create_sheet("Scaling - concurrency")
    # A = Eval ID, C = clients, D = throughput. Speedup = rps / rps of the same Eval ID at 1 valid client;
    # a level that closed above the host load limit (Valid = "no") gets no speedup. Runs from before the
    # host gate have no `valid` field and count as valid.
    keys = [c[0] for c in CONC_COLUMNS]
    ok = get_column_letter(1 + keys.index("valid"))
    gain = get_column_letter(len(CONC_COLUMNS) + 1)

    def speedup(r: int, last: int) -> str:
        base = f'SUMIFS($D$2:$D${last},$A$2:$A${last},A{r},$C$2:$C${last},1,${ok}$2:${ok}${last},"yes")'
        return f'=IF({ok}{r}<>"yes","",IF({base}>0,D{r}/{base},""))'

    records = [
        row | {"valid": "yes" if row.get("valid", True) else "no"} for row in scaling["concurrency"]
    ]
    _rows(conc, CONC_COLUMNS, records, [
        ("Speedup vs 1 client", 10, "0.00", speedup),
        ("Scaling efficiency (speedup / clients)", 12, "0%",
         lambda r, _: f'=IF(ISNUMBER({gain}{r}),{gain}{r}/C{r},"")'),
    ], "ScalingConcurrency")  # fmt: skip
    size = book.create_sheet("Scaling - input size")

    # A = sweep, C = size, G = wall p50, I = CPU. Ratios against the sweep's first step (MATCH finds it).
    def first(col: str, r: int, last: int) -> str:
        return f"INDEX(${col}$2:${col}${last},MATCH(A{r},$A$2:$A${last},0))"

    _rows(size, SIZE_COLUMNS, scaling["input_size"], [
        ("Size vs first step", 10, "0.00", lambda r, last: f"=IF({first('C', r, last)}>0,C{r}/{first('C', r, last)},\"\")"),
        ("Wall vs first step", 10, "0.00", lambda r, last: f"=IF({first('G', r, last)}>0,G{r}/{first('G', r, last)},\"\")"),
        ("CPU vs first step", 10, "0.00", lambda r, last: f"=IF({first('I', r, last)}>0,I{r}/{first('I', r, last)},\"\")"),
        ("CPU scaling exponent (log CPU ratio / log size ratio)", 14, "0.00",
         lambda r, _: f'=IF(AND(ISNUMBER(N{r}),ISNUMBER(P{r})),IF(AND(N{r}>1,P{r}>0),LN(P{r})/LN(N{r}),""),"")'),
    ], "ScalingInputSize")  # fmt: skip


def _charts(book: Workbook, images: list[Path]) -> None:
    """Embed the rendered charts (PNG) one under another, scaled to about 1000 px wide."""
    from openpyxl.drawing.image import Image

    sheet = book.create_sheet("Charts", 1)
    sheet.cell(
        row=1, column=1, value="Charts (rendered from this workbook's data; SVG copies in media/)"
    ).font = Font(name=FONT, bold=True, size=12)
    row = 3
    for path in images:
        picture = Image(str(path))
        scale = min(1.0, 1000 / picture.width)
        picture.width, picture.height = int(picture.width * scale), int(picture.height * scale)
        sheet.add_image(picture, f"A{row}")
        row += int(picture.height / 20) + 3  # default row height is 20 px


def build(results_path: Path, inventory_path: Path, out: Path, scaling_path: Path | None = None,
          images: list[Path] | None = None) -> None:  # fmt: skip
    results = json.loads(results_path.read_text())
    inventory = json.loads(inventory_path.read_text())
    book = Workbook()
    _summary(book, results["meta"])
    _evaluation(book, results["processes"])
    _inventory(book, inventory, len(results["processes"]))
    _stages(book, results["stages"])
    if scaling_path and scaling_path.exists():
        _scaling(book, json.loads(scaling_path.read_text()))
    if images:
        _charts(book, images)
    for sheet in book.worksheets:
        for row in sheet.iter_rows():
            for cell in row:
                if cell.font is None or cell.font.name != FONT:
                    cell.font = Font(name=FONT, size=cell.font.size if cell.font else 10)
    book.save(out)


if __name__ == "__main__":
    build(Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]))
