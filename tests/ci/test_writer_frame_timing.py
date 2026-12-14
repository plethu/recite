"""Writer's typing probe judges paint latency, not how the runner delivered the keys."""

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/writer-native"))
import frame_timing  # noqa: E402

DELAY_MS = 60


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
    return frame_timing.timings(events, 0, keys[-1] + 1, DELAY_MS)


class TypingLatencyTests(unittest.TestCase):
    def test_keys_delivered_together_after_a_stall_share_a_frame(self):
        # A stall holds the third key, then the third and fourth arrive at once and paint together.
        result = typing([0, 65, 127, 256, 256.05, 320], [6, 71, 254, 265, 325])
        self.assertEqual(result["key_presses"], 6)
        self.assertEqual(result["unpainted_presses"], 0)
        self.assertEqual(result["late_presses"], 0)

    def test_a_key_painted_after_the_next_paced_key_is_late(self):
        result = typing([0, 65, 130], [6, 135, 140])
        self.assertEqual(result["late_presses"], 1)

    def test_a_key_with_no_frame_is_unpainted(self):
        result = typing([0, 65], [6])
        self.assertEqual(result["unpainted_presses"], 1)


if __name__ == "__main__":
    unittest.main()
