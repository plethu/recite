"""Exercise the release API check without building Rust."""

import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = Path("scripts/release/check-rust-api.sh")
DEFAULT_CRATES = ("core", "parser", "compiler", "runtime", "build", "config", "adapter", "bevy")
CHECKS = [
    *((crate, ["--default-features"]) for crate in DEFAULT_CRATES),
    ("config", ["--only-explicit-features"]),
    ("adapter", ["--default-features", "--features", "typescript"]),
]


class ReleaseApiTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        for path in (SCRIPT, Path(".config/just/release.just")):
            (self.root / path.parent).mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / path, self.root / path)
        (self.root / "justfile").write_text("mod release '.config/just/release.just'\n")

        for crate in DEFAULT_CRATES:
            manifest = self.root / "crates" / f"recite-{crate}" / "Cargo.toml"
            manifest.parent.mkdir(parents=True)
            manifest.write_text(f'[package]\nname = "recite-{crate}"\n')

        binaries = self.root / "bin"
        binaries.mkdir()
        mise = binaries / "mise"
        mise.write_text(
            """#!/usr/bin/env python3
import json
import os
import sys
from pathlib import Path

args = sys.argv[1:]
log = Path('calls.json')
calls = json.loads(log.read_text()) if log.exists() else []
calls.append(args)
log.write_text(json.dumps(calls))
baseline = Path(args[args.index('--baseline-root') + 1])
assert (baseline / 'Cargo.toml').is_file(), baseline
print(f'check {len(calls)} output')
print(f'check {len(calls)} diagnostics', file=sys.stderr)
raise SystemExit(json.loads(os.environ.get('SEMVER_STATUSES', '{}')).get(str(len(calls)), 0))
"""
        )
        mise.chmod(0o755)
        self.environment = {**os.environ, "PATH": f"{binaries}{os.pathsep}{os.environ['PATH']}"}
        self.calls_log = self.root / "calls.json"

        self.git("init", "-q", "--initial-branch=main")
        self.git("config", "user.name", "Release fixture")
        self.git("config", "user.email", "release@example.invalid")
        self.git("config", "commit.gpgsign", "false")
        self.git("config", "tag.gpgsign", "false")
        self.git("add", ".")
        self.git("commit", "-qm", "baseline")
        self.baseline = self.git("rev-parse", "HEAD")
        self.git("commit", "--allow-empty", "-qm", "candidate")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, text=True).strip()

    def run_command(self, command, **environment):
        return subprocess.run(
            command,
            cwd=self.root,
            env={**self.environment, **environment},
            capture_output=True,
            text=True,
            timeout=10,
        )

    def check_api(self, *args, expected, **environment):
        result = self.run_command(["bash", str(SCRIPT), *args], **environment)
        self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
        return result

    def assert_all_checks_ran(self, result):
        calls = json.loads(self.calls_log.read_text())
        self.assertEqual(len(calls), len(CHECKS))
        for index in range(1, len(CHECKS) + 1):
            self.assertIn(f"check {index} output\n", result.stdout)
            self.assertIn(f"check {index} diagnostics\n", result.stderr)
        return calls

    def test_supported_features_and_fixed_release_type(self):
        result = self.check_api(self.baseline[:12], expected=0)
        self.assertIn(f"API baseline: {self.baseline}", result.stdout)
        calls = self.assert_all_checks_ran(result)
        first_call = calls[0]
        archive = Path(first_call[first_call.index("--baseline-root") + 1]).parents[1]
        for args, (crate, features) in zip(calls, CHECKS, strict=True):
            crate_root = Path("crates") / f"recite-{crate}"
            self.assertEqual(
                args,
                [
                    "-E",
                    "release",
                    "exec",
                    "--",
                    "cargo",
                    "semver-checks",
                    "--manifest-path",
                    str(crate_root / "Cargo.toml"),
                    "--baseline-root",
                    str(archive / crate_root),
                    "--release-type",
                    "minor",
                    *features,
                ],
            )
        self.assertFalse(archive.exists())

    def test_initial_release_requires_no_release_tags(self):
        result = self.check_api("initial", expected=0)
        self.assertIn("compatibility is unmeasured", result.stdout)
        self.git("tag", "v0.1.0", self.baseline)
        result = self.check_api("initial", expected=2)
        self.assertIn("A release baseline exists", result.stderr)
        self.assertFalse(self.calls_log.exists())

    def test_rejects_invalid_baselines_before_running_checks(self):
        self.git("checkout", "-qb", "unrelated", self.baseline)
        self.git("commit", "--allow-empty", "-qm", "different history")
        unrelated = self.git("rev-parse", "HEAD")
        self.git("checkout", "-q", "main")
        for baseline in ("HEAD", "absent-revision", "--help", unrelated):
            with self.subTest(baseline=baseline):
                self.check_api(baseline, expected=2)
        self.assertFalse(self.calls_log.exists())

    def test_previous_series_report_can_compare_a_sibling_maintenance_tag(self):
        self.git("checkout", "-qb", "maintenance", self.baseline)
        self.git("commit", "--allow-empty", "-qm", "maintenance fix")
        self.git("tag", "v0.3.2")
        self.git("checkout", "-q", "main")
        self.check_api("v0.3.2", expected=2)
        result = self.check_api("--previous-series", "refs/tags/v0.3.2", expected=0)
        self.assert_all_checks_ran(result)

    def test_usage_and_archive_setup_errors(self):
        for args in ((), ("",), (self.baseline, "extra")):
            with self.subTest(args=args):
                result = self.check_api(*args, expected=2)
                self.assertIn("Usage:", result.stderr)
        self.check_api(self.baseline, expected=2, TMPDIR=str(self.root / "missing"))
        self.assertFalse(self.calls_log.exists())

    def test_collects_all_failures_and_prioritizes_tool_errors(self):
        for statuses, expected in (
            ({1: 100, 9: 100}, 100),
            ({2: 101}, 2),
            ({1: 100, 2: 101, 9: 100}, 2),
            ({2: 127, 10: 100}, 2),
        ):
            with self.subTest(statuses=statuses):
                result = self.check_api(
                    self.baseline, expected=expected, SEMVER_STATUSES=json.dumps(statuses)
                )
                self.assert_all_checks_ran(result)
                for index, status in statuses.items():
                    crate, features = CHECKS[index - 1]
                    label = f"recite-{crate} ({' '.join(features)})"
                    if status == 100:
                        self.assertIn(f"API incompatibility in {label}", result.stderr)
                    else:
                        self.assertIn(f"API check error for {label}, exit {status}", result.stderr)
                self.calls_log.unlink()

    def test_release_workflow_records_diagnostics_and_preserves_failure(self):
        workflow = (ROOT / ".github/workflows/release.yml").read_text()
        step = re.search(
            r"      - name: Check and record Rust API compatibility\n(.*?)(?=      -)",
            workflow,
            re.S,
        ).group(1)
        self.assertIn("        shell: bash\n", step)
        pipeline = re.search(r"        run: (.+)", step).group(1)
        (self.root / "target").mkdir()
        result = self.run_command(
            ["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", pipeline],
            API_BASELINE=self.baseline,
            SEMVER_STATUSES='{"1": 100}',
        )
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        report = (self.root / "target/candidate-api-compatibility.txt").read_text()
        self.assertIn("API incompatibility in recite-core", report)
        self.assertIn("check 10 diagnostics", report)
        self.assertEqual(len(json.loads(self.calls_log.read_text())), len(CHECKS))
