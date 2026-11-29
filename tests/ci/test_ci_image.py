"""Keep every workflow on one digest-pinned CI image."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REFERENCE = re.compile(r"ghcr\.io/plethu/recite-ci[^\s'\"]*")


class CiImageTests(unittest.TestCase):
    def test_workflows_share_one_digest_pinned_image(self):
        references = {
            (path.name, match.group())
            for path in sorted((ROOT / ".github/workflows").glob("*.yml"))
            if path.name != "ci-image.yml"
            for match in REFERENCE.finditer(path.read_text())
        }
        self.assertTrue(references, "no workflow runs in the CI image")
        pins = {reference for _, reference in references}
        self.assertEqual(len(pins), 1, f"workflows pin different CI images: {sorted(references)}")
        (pin,) = pins
        self.assertRegex(pin, r"^ghcr\.io/plethu/recite-ci:latest@sha256:[0-9a-f]{64}$")


if __name__ == "__main__":
    unittest.main()
