"""Software-rendering edit-to-paint for typing, and step-to-paint for stepping between beats.

The client's own Wayland protocol log times each key press against the next main-surface commit
that attaches a buffer. These are client frame-readiness timings, not input-to-photon latency.
Writer presents only frames whose contents changed, so the interval between presented frames
follows the input rather than the display; it is recorded, not budgeted.
"""

import json
import os
import re
import shutil
import statistics
import subprocess
import tempfile
import time
import traceback
from contextlib import contextmanager
from datetime import datetime, timedelta
from pathlib import Path

from native_window import attach
from scheduling import sample, usage

ROOT = Path(__file__).resolve().parents[2]
TEXT = "The quick brown fox jumps over the lazy dog"
KEY_DELAY_MS = 60
# Budgets for the optimized probe build presenting through softbuffer, rasterising with Vello
# CPU. Every typed key paints before the next key arrives. Stepping to another beat scrolls it
# into view and repaints the whole window.
EDIT_TO_PAINT_P50_BUDGET_MS = 80.0
STEP_TO_PAINT_P50_BUDGET_MS = 30.0
# Beats stepped down and back up with Primary+arrows, spaced so each step is timed on its own.
STEPS = 8
STEP_DELAY_MS = 150
LINE = re.compile(
    r"^\[\s*(?:(?P<clock>\d+:\d+:\d+\.\d+)|(?P<ms>\d+\.\d+))\]\s+(?:\{[^}]*\}\s+)?"
    r"(?P<request>->\s+)?(?P<interface>[a-z_0-9]+)[@#](?P<id>\d+)\.(?P<message>[a-z_0-9]+)\((?P<args>.*)\)"
)
# The xilem fork logs this only when it presents through softbuffer.
PRESENTER = re.compile(r'Selected Masonry presenter presenter="([^"]+)" reason=(\w+)')
ANSI = re.compile(r"\x1b\[[0-9;]*m")
# libwayland before 1.24 stamps CLOCK_REALTIME microseconds modulo 2**32, printed as milliseconds,
# and names objects interface@id. Later releases print local wall-clock time, read back into the
# same modulus, and name objects interface#id.
WRAP_MS = 2**32 / 1000


@contextmanager
def protocol_log(output):
    """Writer's log, kept in memory while Writer runs and saved beside the receipt afterwards.

    Writer's threads write every protocol message here, so a busy disk would hold up the painting
    being timed.
    """
    with tempfile.NamedTemporaryFile("w", dir="/dev/shm", prefix="recite-writer-") as log:
        try:
            yield log
        finally:
            shutil.copyfile(log.name, output.with_suffix(".writer.log"))


def wayland_ms():
    return (time.time_ns() // 1000 % 2**32) / 1000


def stamp_ms(match):
    if match["ms"]:
        return float(match["ms"])
    hours, minutes, seconds = match["clock"].split(":")
    now = datetime.now()
    clock = now.replace(hour=int(hours), minute=int(minutes), second=0, microsecond=0)
    if clock > now + timedelta(hours=12):
        clock -= timedelta(days=1)
    micros = int(clock.timestamp()) * 1_000_000 + round(float(seconds) * 1_000_000)
    return micros % 2**32 / 1000


def unwrap(value, base):
    while value < base - WRAP_MS / 2:
        value += WRAP_MS
    return value


def protocol_events(log):
    events, base = [], None
    for raw in log.splitlines():
        match = LINE.match(raw)
        if not match:
            continue
        stamp = stamp_ms(match)
        base = stamp if base is None else base
        events.append(
            {
                "t": unwrap(stamp, base),
                "request": bool(match["request"]),
                "interface": match["interface"],
                "id": int(match["id"]),
                "message": match["message"],
                "args": match["args"],
            }
        )
    return events


def summary(values):
    if not values:
        return {"count": 0}
    ordered = sorted(values)

    def pick(fraction):
        return round(ordered[min(len(ordered) - 1, round(fraction * (len(ordered) - 1)))], 2)

    return {
        "count": len(values),
        "p50": pick(0.5),
        "p95": pick(0.95),
        "max": round(ordered[-1], 2),
        "mean": round(statistics.fmean(values), 2),
    }


def timings(events, start, end):
    commits = {}
    for event in events:
        if event["request"] and event["interface"] == "wl_surface" and event["message"] == "commit":
            commits[event["id"]] = commits.get(event["id"], 0) + 1
    surface = max(commits, key=commits.get) if commits else None
    frames, attached = [], False
    for event in events:
        if not event["request"] or event["interface"] != "wl_surface" or event["id"] != surface:
            continue
        if event["message"] == "attach":
            attached = True
        elif event["message"] == "commit" and attached:
            attached = False
            frames.append(event["t"])
    # Writer binds two wl_keyboard objects, so each keystroke arrives once on each with the same
    # serial; the later delivery is the keystroke.
    keystrokes = {}
    for e in events:
        if (
            not e["request"]
            and e["interface"] == "wl_keyboard"
            and e["message"] == "key"
            and e["args"].rstrip().endswith(", 1")
            and start <= e["t"] <= end
        ):
            keystrokes[e["args"].split(",", 1)[0]] = e["t"]
    presses = sorted(keystrokes.values())
    painted = [t for t in frames if start <= t]
    latencies, unpainted, late = [], 0, []
    for index, (press, following) in enumerate(zip(presses, presses[1:] + [None])):
        frame = next((t for t in painted if t >= press), None)
        if frame is None:
            unpainted += 1
        else:
            latencies.append(frame - press)
            if following is not None and frame > following:
                late.append({"key": index, "paint_ms": round(frame - press, 2)})
    window = [t for t in painted if t <= end]
    return {
        "key_presses": len(presses),
        "unpainted_presses": unpainted,
        "late_presses": late,
        "edit_to_paint_ms": summary(latencies),
        "frame_interval_ms": summary([b - a for a, b in zip(window, window[1:])]),
    }


def project(temporary):
    root = Path(temporary) / "project"
    (root / "src").mkdir(parents=True)
    (root / "schema").mkdir()
    (root / "recite.project.toml").write_text(
        'format_version=1\n[project]\ncontent_set="relay-hub"\nschema="schema/writer_examples.json"\n'
        '[discovery]\nsource_roots=["src"]\n'
    )
    shutil.copyfile(
        ROOT / "fixtures/schema/valid/writer_examples.json",
        root / "schema/writer_examples.json",
    )
    shutil.copyfile(
        ROOT / "fixtures/recite/valid/writer_examples/relay_hub.recite",
        root / "src/relay_hub.recite",
    )
    return root


def run(api, bus, registry, binary, output):
    results = {
        "scope": "typing into Mara's inline line in the Relay Hub Script view",
        "text": TEXT,
        "key_delay_ms": KEY_DELAY_MS,
        "steps": STEPS * 2,
        "step_delay_ms": STEP_DELAY_MS,
        "budgets_ms": {
            "edit_to_paint_p50": EDIT_TO_PAINT_P50_BUDGET_MS,
            "step_to_paint_p50": STEP_TO_PAINT_P50_BUDGET_MS,
        },
    }
    process = None
    try:
        with tempfile.TemporaryDirectory(prefix="recite-frames-", dir="/tmp") as temporary:
            root = project(temporary)
            config = Path(temporary) / "config.toml"
            config.write_text(
                "config_version=1\n[writer]\nconfirm_exit=false\n"
                "[writer.presentation]\nui_scale=100\nsplit=false\n"
            )
            environment = dict(os.environ, RECITE_CONFIG=str(config), WAYLAND_DEBUG="client")
            environment.pop("RUST_LOG", None)
            route = "recite://writer/write?scene=src/relay_hub.recite&view=script"
            with protocol_log(output) as log:
                process = subprocess.Popen(
                    [str(binary), "--project", str(root), "--document", "src/relay_hub.recite"]
                    + ["--route", route],
                    env=environment,
                    stdout=log,
                    stderr=subprocess.STDOUT,
                )
                window = attach(api, bus, registry, process)
                window.wait(
                    lambda: window.find_text("If you're here", prefix=True, contains=True),
                    "Relay Desk line",
                )
                time.sleep(1.5)
                before = sample(process.pid)
                start = wayland_ms()
                subprocess.run(
                    ["wtype", "-d", str(KEY_DELAY_MS), "--", TEXT], check=True, timeout=60
                )
                end = wayland_ms()
                results["scheduling"] = {"typing": usage(before, sample(process.pid))}
                time.sleep(1.0)
                # Stepping between beats scrolls the galley, so most of the window repaints.
                before = sample(process.pid)
                step_start = wayland_ms()
                for direction in ["Down"] * STEPS + ["Up"] * STEPS:
                    subprocess.run(
                        ["wtype", "-M", "ctrl", "-k", direction, "-m", "ctrl"],
                        check=True,
                        timeout=10,
                    )
                    time.sleep(STEP_DELAY_MS / 1000)
                step_end = wayland_ms()
                results["scheduling"]["stepping"] = usage(before, sample(process.pid))
                time.sleep(1.0)
                process.terminate()
                process.wait(timeout=10)
                process = None
        text = output.with_suffix(".writer.log").read_text(errors="replace")
        events = protocol_events(text)
        base = events[0]["t"]
        results.update(timings(events, unwrap(start, base), unwrap(end, base)))
        stepping = timings(events, unwrap(step_start, base), unwrap(step_end, base))
        results["stepping"] = {
            "steps": stepping["key_presses"],
            "unpainted_steps": stepping["unpainted_presses"],
            "step_to_paint_ms": stepping["edit_to_paint_ms"],
        }
        presenter = PRESENTER.search(ANSI.sub("", text))
        results["presenter"] = presenter.group(1) if presenter else "wgpu"
        results["presenter_reason"] = presenter.group(2) if presenter else None
        failures = []
        requested = os.environ["MASONRY_PRESENTER"]
        if results["presenter"] != requested:
            failures.append(f"Writer presented through {results['presenter']}, not {requested}")
        if results["key_presses"] != len(TEXT) or results["unpainted_presses"]:
            failures.append("every typed key must be followed by a painted frame")
        if results["late_presses"]:
            late = ", ".join(
                f"key {press['key']} ({TEXT[press['key']]!r}) took {press['paint_ms']} ms"
                for press in results["late_presses"]
            )
            failures.append(f"typed keys painted after the next key: {late}")
        latency = results["edit_to_paint_ms"].get("p50")
        if latency is None or latency > EDIT_TO_PAINT_P50_BUDGET_MS:
            failures.append(f"edit-to-paint p50 {latency} ms exceeds its budget")
        stepped = results["stepping"]
        if stepped["steps"] < STEPS * 2 or stepped["unpainted_steps"]:
            failures.append("every beat step must be followed by a painted frame")
        step = stepped["step_to_paint_ms"].get("p50")
        if step is None or step > STEP_TO_PAINT_P50_BUDGET_MS:
            failures.append(f"step-to-paint p50 {step} ms exceeds its budget")
        if failures:
            results["error"] = "; ".join(failures)
    except Exception as error:
        results["error"], results["error_traceback"] = repr(error), traceback.format_exc()
    finally:
        if process is not None:
            process.terminate()
            process.wait(timeout=10)
    output.write_text(json.dumps(results, ensure_ascii=False, indent=2) + "\n")
    return "error" not in results
