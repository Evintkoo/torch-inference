# Copyright (c) 2026 Torviello.
"""Wait for a quiet Mac (the competitive limits: load1 < 5, CPU busy < 40%), then run accel.py."""

import sys

from benchlib import accel, hostgate

accel.GATE = hostgate.HostLimits(max_load1=5.0, max_cpu_busy_pct=40.0, allow_battery=True)
sys.exit(accel.main())
