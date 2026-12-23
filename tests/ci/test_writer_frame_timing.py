"""Writer's typing probe counts every key painted after the next one arrives."""

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/writer-native"))
import frame_timing  # noqa: E402


def key(t, serial):
    return {
        "t": t,
        "request": False,
        "interface": "wl_keyboard",
        "id": 9,
        "message": "key",
        "args": f"{serial}, {int(t)}, 30, 1",
    }


def frame(t):
    return [
        {"t": t, "request": True, "interface": "wl_surface", "id": 3, "message": m, "args": ""}
        for m in ("attach", "commit")
    ]


def typing(keys, frames):
    events = [key(t, serial) for serial, t in enumerate(keys)]
    events += [event for t in frames for event in frame(t)]
    events.sort(key=lambda event: event["t"])
    return frame_timing.timings(events, 0, keys[-1] + 1)


class TypingLatencyTests(unittest.TestCase):
    def test_keys_painted_before_the_next_are_on_time(self):
        result = typing([0, 65, 130], [6, 71, 136])
        self.assertEqual(result["key_presses"], 3)
        self.assertEqual(result["unpainted_presses"], 0)
        self.assertEqual(result["late_presses"], [])

    def test_keys_read_together_after_a_pause_are_late(self):
        # Writer stops reading, then reads the second and third keys at once.
        result = typing([0, 130, 130.05, 195], [6, 139, 201])
        self.assertEqual(result["late_presses"], [{"key": 1, "paint_ms": 9}])

    def test_a_key_painted_after_the_next_key_is_late(self):
        result = typing([0, 65, 130], [6, 135, 140])
        self.assertEqual(result["late_presses"], [{"key": 1, "paint_ms": 70}])

    def test_a_key_with_no_frame_is_unpainted(self):
        result = typing([0, 65], [6])
        self.assertEqual(result["unpainted_presses"], 1)


if __name__ == "__main__":
    unittest.main()
