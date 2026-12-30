"""Release history and maintenance policy with local Git and a stubbed signature service."""

import importlib.util
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("policy", ROOT / "scripts/release/api-policy.py")
policy = importlib.util.module_from_spec(spec)
with patch.object(sys, "path", [str(ROOT / "scripts/release"), *sys.path]):
    spec.loader.exec_module(policy)


class ApiPolicyTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(tmp.name)
        git = policy.git
        git("init", "-q", "--initial-branch=main")
        git("config", "user.name", "Test")
        git("config", "user.email", "fixture@example.invalid")
        git("config", "commit.gpgsign", "false")
        git("config", "tag.gpgsign", "false")
        git("commit", "-qm", "release", "--allow-empty")
        self.release = git("rev-parse", "HEAD")
        git("tag", "-a", "v0.3.9", "-m", "release")
        git("commit", "-qm", "next release", "--allow-empty")
        self.latest = git("rev-parse", "HEAD")
        git("tag", "-a", "v0.3.10", "-m", "release")
        git("tag", "v0.3.11-rc.1")
        git("commit", "-qm", "development", "--allow-empty")
        self.development = git("rev-parse", "HEAD")
        git("commit", "-qm", "candidate", "--allow-empty")
        self.head = git("rev-parse", "HEAD")
        self.ref = {"object": {"type": "tag", "sha": git("rev-parse", "v0.3.10")}}
        self.tag = {
            "tag": "v0.3.10",
            "verification": {"verified": True},
            "object": {"sha": self.latest, "type": "commit"},
        }
        mock = patch.object(policy, "api", side_effect=self.github)
        mock.start()
        self.addCleanup(mock.stop)

    def github(self, path):
        if path == "ref/tags/v0.3.10":
            return self.ref
        if path == "tags/" + policy.git("rev-parse", "v0.3.10"):
            return self.tag
        self.fail(path)

    def test_maintenance_series_comes_from_the_target(self):
        self.assertEqual(policy.maintenance("main", self.head), "")
        self.assertEqual(policy.maintenance("release/v0-3", self.head), "v0.3.10")
        for branch in ("release/v0-2", "release/v0-03", "release/v0-3/suffix"):
            with self.subTest(branch=branch), self.assertRaises(ValueError):
                policy.maintenance(branch, self.head)

    def test_patches_and_patch_previews_require_the_newest_stable_tag(self):
        for version in ("0.3.11", "0.3.11-rc.1"):
            self.assertEqual(
                policy.candidate(version, self.latest, self.head, ""),
                ("v0.3.10", "", self.latest),
            )
            for baseline in (self.release, self.development, self.head):
                with self.subTest(baseline=baseline), self.assertRaises(ValueError):
                    policy.candidate(version, baseline, self.head, "123")
        for version in ("0.3.9", "0.4.1", "0.3.11+build", "0.3.12-rc.0"):
            with self.subTest(version=version), self.assertRaises(ValueError):
                policy.candidate(version, self.latest, self.head, "")

    def test_history_must_include_the_release(self):
        with self.assertRaises(subprocess.CalledProcessError):
            policy.maintenance("release/v0-3", self.release)

    def test_invalid_signature_ref_and_target_are_fatal(self):
        for record, field, bad in [
            (self.tag["verification"], "verified", False),
            (self.tag, "tag", "v0.3.9"),
            (self.tag["object"], "sha", self.development),
            (self.ref["object"], "sha", "0" * 40),
            (self.ref["object"], "type", "commit"),
        ]:
            with self.subTest(field=field), patch.dict(record, {field: bad}):
                with self.assertRaises(ValueError):
                    policy.maintenance("release/v0-3", self.head)

    def test_minor_records_previous_series_when_baseline_changes(self):
        with self.assertRaises(ValueError):
            policy.candidate("0.4.0", self.development, self.head, "")
        with patch.object(policy, "confirm_migration") as review:
            self.assertEqual(
                policy.candidate("0.4.0", self.development, self.head, "123"),
                ("", "v0.3.10", self.development),
            )
            review.assert_called_once_with("123", "0.4.0", self.development)
        self.assertEqual(
            policy.candidate("0.4.0", self.latest, self.head, ""), ("", "", self.latest)
        )

    def test_issue_must_match_revision_and_contain_notes(self):
        import json

        record = {
            "user": {"login": "plethu"},
            "body": f"API baseline for 0.4.0: {self.development}\n\n## Migration\n\nUse resolve.",
        }
        with patch.object(subprocess, "check_output", side_effect=lambda _: json.dumps(record)):
            policy.confirm_migration("123", "0.4.0", self.development)
            with self.assertRaises(ValueError):
                policy.confirm_migration("123", "0.4.0", self.release)
            for change in (
                {"pull_request": {}},
                {"user": {"login": "visitor"}},
                {"body": record["body"].split("Use")[0]},
            ):
                with patch.dict(record, change), self.assertRaises(ValueError):
                    policy.confirm_migration("123", "0.4.0", self.development)

    def test_only_classified_differences_can_be_recorded_as_cumulative(self):
        with patch.object(subprocess, "run") as run:
            run.return_value.returncode = 100
            policy.compare("v0.3.10", cumulative=True)
            with self.assertRaises(ValueError):
                policy.compare("v0.3.10")
            for status in (1, 2, 101, 127):
                run.return_value.returncode = status
                with self.assertRaises(ValueError):
                    policy.compare("v0.3.10", cumulative=True)

    def test_patch_consumers_run_even_when_the_tag_is_the_pr_base(self):
        with (
            patch.object(policy, "compare") as compare,
            patch.object(policy, "consumers") as clients,
        ):
            policy.pr_check(self.latest, "v0.3.10")
            compare.assert_called_once_with(self.latest, cumulative=False)
            clients.assert_called_once_with(self.latest, "v0.3.10")
            compare.reset_mock()
            policy.pr_check(self.development, "v0.3.10")
            self.assertEqual(
                [call.args[0] for call in compare.call_args_list], [self.development, self.latest]
            )

    def test_migration_only_allows_reported_main_breaks_for_an_unreleased_minor(self):
        Path("CHANGELOG.md").write_text("- **Breaking in 0.4.0.** Use the replacement.\n")
        policy.git("add", "CHANGELOG.md")
        policy.git("commit", "-qm", "add migration")
        with patch.object(policy, "compare") as compare, patch.object(policy, "consumers"):
            policy.pr_check(self.latest, "")
            compare.assert_called_once_with(self.latest, cumulative=True)
            compare.reset_mock()
            policy.pr_check(self.latest, "v0.3.10")
            compare.assert_called_once_with(self.latest, cumulative=False)
            Path("CHANGELOG.md").write_text("- **Breaking in 0.3.0.** Use the replacement.\n")
            policy.git("commit", "-am", "wrong series", "-q")
            with self.assertRaises(ValueError):
                policy.pr_check(self.latest, "")
