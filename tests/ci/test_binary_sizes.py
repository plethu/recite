"""Exercise the release size check against one shipped executable."""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "scripts/release/check-binary-sizes.sh"
MEASURED_TARGET = "x86_64-unknown-linux-gnu"


class BinarySizeTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.script = Path(shutil.copy(SCRIPT, self.root))
        self.summary = self.root / "step summary.md"
        self.summary.write_text("Existing summary\n")
        (self.root / "binary-size-ceilings.txt").write_text(
            f"{MEASURED_TARGET} recite-lsp 1\n{MEASURED_TARGET} recite 4\n"
        )

    def binary(self, name, size):
        path = self.root / name
        path.write_bytes(bytes(size))
        path.chmod(0o755)
        return path

    def check_size(self, *args, status):
        original_summary = self.summary.read_text()
        result = subprocess.run(
            [self.script, *args],
            cwd=self.root,
            env={**os.environ, "GITHUB_STEP_SUMMARY": str(self.summary)},
            capture_output=True,
            text=True,
            timeout=10,
        )
        self.assertEqual(result.returncode, status, result.stdout + result.stderr)
        self.assertEqual(self.summary.read_text(), original_summary + result.stdout)
        return result

    def assert_size_row(self, result, size, ceiling):
        rows = [
            [cell.strip() for cell in line.strip("|").split("|")]
            for line in result.stdout.splitlines()
            if line.startswith("|")
        ]
        self.assertEqual(rows[2:], [["recite", str(size), str(ceiling)]])

    def test_measured_target_accepts_the_recite_ceiling_for_both_filenames(self):
        for name in ("recite", "recite.exe"):
            with self.subTest(name=name):
                result = self.check_size(MEASURED_TARGET, self.binary(name, 4), status=0)
                self.assert_size_row(result, 4, 4)

    def test_measured_target_rejects_an_oversized_binary_and_reports_it(self):
        result = self.check_size(MEASURED_TARGET, self.binary("recite", 5), status=1)
        self.assert_size_row(result, 5, 4)
        self.assertTrue(result.stderr)

    def test_unmeasured_target_reports_without_enforcing_another_targets_ceiling(self):
        result = self.check_size("aarch64-apple-darwin", self.binary("recite", 5), status=0)
        self.assert_size_row(result, 5, "none")

    def test_rejects_malformed_arguments_and_missing_or_incorrect_binary(self):
        cli = self.binary("recite", 4)
        alias = self.binary("recite-lsp", 4)
        wrong_name = self.binary("another-tool.exe", 4)
        directory = self.root / "recite.exe"
        directory.mkdir()
        for args in (
            (),
            (MEASURED_TARGET,),
            (MEASURED_TARGET, cli, alias),
            ("", cli),
            ("--help", cli),
            ("invalid target", cli),
            (MEASURED_TARGET, ""),
            (MEASURED_TARGET, alias),
            (MEASURED_TARGET, wrong_name),
            (MEASURED_TARGET, self.root / "missing" / "recite"),
            (MEASURED_TARGET, directory),
        ):
            with self.subTest(args=args):
                result = self.check_size(*args, status=2)
                self.assertFalse(result.stdout)
                self.assertTrue(result.stderr)
