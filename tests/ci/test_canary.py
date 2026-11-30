"""Keep the main-branch alert attached to the workflow that owns the weekly schedule.

This checks wiring only; the issue open/comment/close script is exercised by hand.
"""

import re
import unittest
from pathlib import Path

WORKFLOWS = Path(__file__).resolve().parents[2] / ".github/workflows"


def top_level(text, key):
    return re.search(rf"^{key}:\s*(.+)$", text, re.MULTILINE).group(1).strip()


class CanaryTests(unittest.TestCase):
    def test_canary_follows_the_scheduled_ci_workflow(self):
        ci = (WORKFLOWS / "ci.yml").read_text()
        canary = (WORKFLOWS / "ci-canary.yml").read_text()
        self.assertRegex(ci, r"\n  schedule:\n    - cron: ")
        followed = re.search(r"^    workflows: \[(.+)\]$", canary, re.MULTILINE).group(1)
        self.assertEqual([name.strip() for name in followed.split(",")], [top_level(ci, "name")])
        self.assertIn("github.event.workflow_run.event == 'schedule' ||", canary)
        self.assertIn("github.event.workflow_run.head_branch == 'main'", canary)


if __name__ == "__main__":
    unittest.main()
