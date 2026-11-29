"""Keep job containers digest-pinned, and every workflow on one CI image."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = sorted((ROOT / ".github/workflows").glob("*.yml"))
RECITE_CI = re.compile(r"ghcr\.io/plethu/recite-ci[^\s'\"]*")
# Registry references inside a job's `image:` value, including conditional expressions.
IMAGE_LINE = re.compile(r"^\s+image:\s*(.+)$", re.MULTILINE)
IMAGE_REFERENCE = re.compile(r"[a-z0-9.-]+\.[a-z]{2,}/[^\s'\"]+")


class CiImageTests(unittest.TestCase):
    def test_workflows_share_one_digest_pinned_image(self):
        references = {
            (path.name, match.group())
            for path in WORKFLOWS
            if path.name != "ci-image.yml"
            for match in RECITE_CI.finditer(path.read_text())
        }
        self.assertTrue(references, "no workflow runs in the CI image")
        pins = {reference for _, reference in references}
        self.assertEqual(len(pins), 1, f"workflows pin different CI images: {sorted(references)}")
        (pin,) = pins
        self.assertRegex(pin, r"^ghcr\.io/plethu/recite-ci:latest@sha256:[0-9a-f]{64}$")

    def test_every_job_container_is_digest_pinned(self):
        images = [
            (path.name, reference)
            for path in WORKFLOWS
            for line in IMAGE_LINE.findall(path.read_text())
            for reference in IMAGE_REFERENCE.findall(line)
        ]
        self.assertGreaterEqual(len({reference for _, reference in images}), 2)
        unpinned = [item for item in images if not re.search(r"@sha256:[0-9a-f]{64}$", item[1])]
        self.assertEqual(unpinned, [])


if __name__ == "__main__":
    unittest.main()
