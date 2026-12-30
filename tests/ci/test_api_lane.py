"""Required Rust API coverage and the coordinator's workflow interface."""

import re
import unittest
from unittest.mock import patch

from test_results import fixture, results
from test_scope import ROOT, scope, selected


class ApiLaneTests(unittest.TestCase):
    def test_api_inputs_select_the_lane(self):
        for path in (
            "crates/recite-core/src/lib.rs",
            "crates/recite-bevy/Cargo.toml",
            "Cargo.toml",
            "Cargo.lock",
            ".cargo/config.toml",
            "rust-toolchain.toml",
            "examples/bevy/visual-dialogue/src/main.rs",
            "fixtures/recite/valid/sample.recite",
            "scripts/release/api-policy.py",
            ".config/mise/config.release.toml",
            ".config/just/release.just",
            "tools/recite-release/src/main.rs",
            ".github/workflows/ci.yml",
            "scripts/ci/ci-scope.py",
            ".github/required-status-checks.json",
            "scripts/check-trusted-pr-policy.sh",
        ):
            with self.subTest(path=path):
                self.assertIn("rust-api", selected(path))

    def test_maintenance_prs_require_api_coverage_even_without_rust_changes(self):
        for branch, expected in (
            ("main", False),
            ("release/v0-3", True),
            ("release/v12-34", True),
            ("release/v0-3-preview", False),
        ):
            event = {
                "pull_request": {
                    "base": {"sha": "base", "ref": branch},
                    "head": {"sha": "head"},
                }
            }
            for changes in ([], [scope.Change("README.md", "README.md")]):
                with (
                    self.subTest(branch=branch, changes=changes),
                    patch.object(scope, "changed_files", return_value=changes),
                ):
                    lanes = scope.at_depth(scope.event_scope("pull_request", event), "fast")
                    self.assertEqual(lanes["rust-api"], expected)
                    self.assertFalse(lanes["rust"])

    def test_push_and_non_pr_complete_runs_skip_api_coverage(self):
        events = (
            ("push", {"before": "base", "after": "head"}),
            ("push", {"before": "0" * 40, "after": "head"}),
            ("schedule", {}),
            ("workflow_dispatch", {}),
            ("workflow_dispatch", {"inputs": {"lsp_sessions_only": "true"}}),
            ("workflow_dispatch", {"inputs": {"commit": "candidate", "version": "0.4.0"}}),
        )
        with patch.object(scope, "changed_files", return_value=[scope.Change(None, "Cargo.toml")]):
            for name, event in events:
                with self.subTest(name=name, event=event):
                    self.assertFalse(scope.event_scope(name, event)["rust-api"])

    def test_required_rollup_rejects_a_selected_api_lane_that_skips(self):
        needs = fixture()
        self.assertEqual(results.failures(needs), [])
        needs["changes"]["outputs"]["rust-api"] = "true"
        self.assertEqual(results.failures(needs), ["rust-api: expected success, got skipped"])
        needs["rust-api"]["result"] = "success"
        self.assertEqual(results.failures(needs), [])

    def test_job_uses_merge_commit_and_limits_token_to_baseline_step(self):
        workflow = (ROOT / ".github/workflows/ci.yml").read_text()
        job = re.search(r"^  rust-api:\n(.*?)(?=^  [\w-]+:|\Z)", workflow, re.M | re.S)[1]
        self.assertIn(
            "if: needs.changes.outputs.rust-api == 'true' && github.event_name == 'pull_request'",
            job,
        )
        base, merge = job.split("ref: ${{ github.sha }}")
        self.assertIn("ref: ${{ github.event.pull_request.base.sha }}", base)
        self.assertIn(
            "scripts/release/{api-policy.py,api_review.py,check-api-consumers.py,check-rust-api.sh}",
            base,
        )
        self.assertIn('test "$BASE_REF" = main', base)
        self.assertIn('git log -1 --format=%H "$BASE_SHA"', base)
        self.assertIn('python3 "$policy"/api-policy.py pr-check', merge)
        self.assertNotIn("GH_TOKEN", merge)
        self.assertIn("fetch-depth: 0", job)
        self.assertIn("persist-credentials: false", job)
        self.assertIn("MISE_ENV: release", job)
        install = re.search(r"install_args: ([^\n]+)", job)[1].split()
        self.assertCountEqual(
            install,
            (
                "rust",
                "python",
                "just",
                "aqua:cli/cli",
                "aqua:jqlang/jq",
                "github:obi1kenobi/cargo-semver-checks",
            ),
        )
        baseline, check = job.split("      - name: Check PR Rust API compatibility\n")
        self.assertIn("permissions:\n  contents: read\n", workflow)
        self.assertNotIn("permissions:", job)
        self.assertEqual(job.count("github.token"), 1)
        self.assertIn("id: api_policy", baseline)
        self.assertIn("GH_TOKEN: ${{ github.token }}", baseline[baseline.index("id: api_policy") :])
        self.assertNotIn("GH_TOKEN", check)
        for step in (baseline, check):
            self.assertIn("BASE_SHA: ${{ github.event.pull_request.base.sha }}", step)
        self.assertIn("BASE_REF: ${{ github.event.pull_request.base.ref }}", baseline)
        self.assertIn('api-policy.py pr-baseline --base "$BASE_SHA" --branch "$BASE_REF"', baseline)
        self.assertIn("PATCH_TAG: ${{ steps.api_policy.outputs.patch_tag }}", check)
        self.assertIn('api-policy.py pr-check --base "$BASE_SHA" --patch-tag "$PATCH_TAG"', check)
