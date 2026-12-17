"""Whether a timed window had the CPU it needed, so a slow result can be told apart from a busy host.

Each Writer thread's scheduler accounting gives the time it ran and the time it was ready but waited
for a CPU. The main thread is reported on its own; the process total also covers the renderer's
worker threads, which paint while the main thread waits for them. The host's `/proc/stat` gives how
busy every CPU was and how much time the hypervisor took back (steal).
"""

import os
import time
from pathlib import Path

NS_PER_MS = 1_000_000


def threads(pid):
    """Each thread's CPU time and run-queue wait in nanoseconds, and timeslices, by thread id."""
    accounting = {}
    for task in Path(f"/proc/{pid}/task").glob("*"):
        try:
            values = tuple(int(value) for value in (task / "schedstat").read_text().split())
        except (OSError, ValueError):
            continue
        # A kernel without scheduler accounting reports zeros for every thread.
        if any(values):
            accounting[int(task.name)] = values
    return accounting


def host():
    """Busy, idle and steal ticks across every CPU."""
    # user nice system idle iowait irq softirq steal; guest time is already counted in user.
    ticks = [int(value) for value in Path("/proc/stat").read_text().split("\n", 1)[0].split()[1:9]]
    idle = ticks[3] + ticks[4]
    return sum(ticks) - idle, idle, ticks[7]


def sample(pid):
    return {
        "pid": pid,
        "threads": threads(pid),
        "host": host(),
        "monotonic_ns": time.monotonic_ns(),
    }


def accounted(before, after, suffix=""):
    cpu, waited, slices = (after[index] - before[index] for index in range(3))
    return {
        f"cpu_ms{suffix}": round(cpu / NS_PER_MS, 1),
        f"run_delay_ms{suffix}": round(waited / NS_PER_MS, 1),
        "timeslices": slices,
    }


def usage(before, after):
    """What Writer's threads and the host did between two samples."""
    result = {"window_ms": round((after["monotonic_ns"] - before["monotonic_ns"]) / NS_PER_MS, 1)}
    # Threads that started or ended inside the window are left out of the total.
    kept = before["threads"].keys() & after["threads"].keys()
    main = before["pid"]
    if main in kept:
        result["main_thread"] = accounted(before["threads"][main], after["threads"][main])
    if kept:
        totals = [
            tuple(sum(source["threads"][tid][index] for tid in kept) for index in range(3))
            for source in (before, after)
        ]
        result["process"] = {"threads": len(kept), **accounted(*totals, "_all_threads")}
    busy, idle, steal = (b - a for a, b in zip(before["host"], after["host"]))
    total = busy + idle
    result["host"] = {
        "cpus": os.cpu_count(),
        "busy_percent": round(100 * busy / total, 1) if total else None,
        "steal_percent": round(100 * steal / total, 1) if total else None,
    }
    return result
