# Copyright (c) 2026 Torviello.
"""Colours and the "about the same" band shared by the old-vs-new charts."""

from benchlib.process_eval.charts import SERIES

OLD, NEW = "#a8a8a8", SERIES[0]
OLD_2, NEW_2 = "#f8c3a4", SERIES[1]  # the CPU series of the input-size chart: old light, new full
GOOD, BAD = "#0a7d33", "#c62f2f"
BAND = 0.05  # a level or step within ±5% of old is "about the same"
