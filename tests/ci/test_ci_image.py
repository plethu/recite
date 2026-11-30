"""Keep job containers digest-pinned on one CI image, with Bash as their step shell."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = sorted((ROOT / ".github/workflows").glob("*.yml"))
RECITE_CI = re.compile(r"ghcr\.io/plethu/recite-ci[^\s'\"]*")
# Registry references inside a job's `image:` value, including conditional expressions.
IMAGE_LINE = re.compile(r"^\s+image:\s*(.+)$", re.MULTILINE)
IMAGE_REFERENCE = re.compile(r"[a-z0-9.-]+\.[a-z]{2,}/[^\s'\"]+")
# A two-space key under `jobs:` starts a job block.
JOB = re.compile(r"^  ([A-Za-z0-9_-]+):\n", re.MULTILINE)
BASH_DEFAULT = "    defaults:\n      run:\n        shell: bash\n"


def jobs(text):
    body = text.split("\njobs:\n", 1)[1]
    starts = list(JOB.finditer(body))
    for start, end in zip(starts, starts[1:] + [None]):
        yield start.group(1), body[start.start() : end.start() if end else len(body)]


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

    def test_container_jobs_run_steps_under_bash(self):
        # Without a job default, container steps run under sh: `[[` is missing and a failing
        # command before `| tee` passes.
        containers = [
            (path.name, name, BASH_DEFAULT in block)
            for path in WORKFLOWS
            for name, block in jobs(path.read_text())
            if "\n    container:\n" in block
        ]
        self.assertGreaterEqual(len(containers), 2)
        self.assertEqual([job for *job, bash in containers if not bash], [])


if __name__ == "__main__":
    unittest.main()
