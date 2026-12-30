"""Coverage selection contracts, including real Git rename and merge-base diffs."""

import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/ci"))
spec = importlib.util.spec_from_file_location("ci_scope", ROOT / "scripts/ci/ci-scope.py")
scope = importlib.util.module_from_spec(spec)
spec.loader.exec_module(scope)


def selected(*paths):
    return {
        lane
        for lane, run in scope.select_lanes([scope.Change(path, path) for path in paths]).items()
        if run
    }


class ScopeTests(unittest.TestCase):
    def test_maintainability_exceptions_select_policy_and_docs(self):
        self.assertEqual(
            selected("scripts/quality/maintainability/exceptions.toml"), {"docs", "maintainability"}
        )

    def test_core_and_dependencies_keep_contracts_without_distribution(self):
        for crate in ("runtime", "playground"):
            self.assertEqual(
                selected(f"crates/recite-{crate}/src/lib.rs"),
                scope.RUST
                | {"docs", "site", "rust-api"}
                | ({"workflow-performance"} if crate == "runtime" else set()),
            )
        for path in ("Cargo.lock", "apps/writer/Cargo.lock", "crates/recite-core/src/lib.rs"):
            with self.subTest(path=path):
                lanes = selected(path)
                self.assertTrue(scope.RUST <= lanes)
                self.assertFalse(scope.DISTRIBUTION & lanes)

    def test_lsp_tooling_package_and_environment_select_their_consumers(self):
        for path in (
            "scripts/lsp/lsp.py",
            "scripts/lsp/lsp_tools/client.py",
            ".config/mise/config.lsp.toml",
            "pyproject.toml",
            "uv.lock",
        ):
            self.assertEqual(selected(path), {"benchmark-smoke", "lsp-sessions", "maintainability"})

    def test_workflow_regression_checks_follow_measured_inputs(self):
        for path in (
            ".config/just/perf.just",
            ".config/just/stress.just",
            ".config/mise/config.perf.toml",
            "scripts/perf/check-workflow-performance.sh",
            "tools/recite-perf/benches/workflows.rs",
            "crates/recite-core/src/text/interpolation.rs",
            "crates/recite-benchmarks/src/preview.rs",
            "apps/writer/crates/authoring/src/script.rs",
            "crates/recite-lsp/src/server.rs",
            "crates/recite-ui/src/args.rs",
            "crates/recite-adapter/src/catalog/import.rs",
            "crates/recite-cli/src/migration/project/build.rs",
            "crates/recite-import/src/dialogue/read.rs",
        ):
            with self.subTest(path=path):
                self.assertIn("workflow-performance", selected(path))
        for path in (
            "docs/profiling-and-optimisation.md",
            "apps/writer/src/app.rs",
            "scripts/lsp/lsp_tools/client.py",
            "editors/vscode/src/extension.ts",
        ):
            with self.subTest(path=path):
                self.assertNotIn("workflow-performance", selected(path))

    def test_shared_tree_sitter_inputs_check_writer_and_editor_consumers(self):
        for path in (
            "editors/recite-tree-sitter/grammar.js",
            "editors/recite-tree-sitter/src/parser.c",
            "editors/recite-tree-sitter/queries/highlights.scm",
        ):
            with self.subTest(path=path):
                self.assertEqual(
                    selected(path), {"writer", "editor-native", "editor", "maintainability"}
                )

    def test_lsp_measurement_changes_select_benchmark_lane(self):
        for path in (
            "scripts/lsp/check-lsp-performance.sh",
            "scripts/lsp/lsp-performance-policy.json",
            "scripts/perf/benchmark-smoke.sh",
        ):
            with self.subTest(path=path):
                self.assertEqual(selected(path), {"benchmark-smoke", "maintainability"})

    def test_session_matrix_is_scoped_and_cannot_disable_pr_coverage(self):
        self.assertEqual(
            selected(".github/workflows/lsp-sessions.yml"),
            {"lsp-sessions", "maintainability", "rust-api"},
        )
        for path in ("crates/recite-lsp/src/server.rs", "crates/recite-compiler/src/lib.rs"):
            self.assertIn("lsp-sessions", selected(path))
        for path in (
            "scripts/download.sh",
            "scripts/editors/download-vscode.sh",
            "scripts/editors/vscode-release.sh",
        ):
            with self.subTest(path=path):
                self.assertEqual(selected(path), {"lsp-sessions", "maintainability"})
        self.assertEqual(
            {
                lane
                for lane, value in scope.event_scope(
                    "workflow_dispatch", {"inputs": {"lsp_sessions_only": "true"}}
                ).items()
                if value
            },
            {"lsp-sessions"},
        )
        schedule = scope.event_scope("schedule", {"inputs": {"lsp_sessions_only": "true"}})
        self.assertEqual(
            {lane for lane, run in schedule.items() if run}, scope.LANES - scope.PR_ONLY
        )
        with patch.object(
            scope,
            "changed_files",
            return_value=[
                scope.Change("crates/recite-lsp/src/server.rs", "crates/recite-lsp/src/server.rs")
            ],
        ):
            selection = scope.event_scope(
                "pull_request",
                {
                    "inputs": {"lsp_sessions_only": "true"},
                    "pull_request": {
                        "base": {"sha": "base", "ref": "main"},
                        "head": {"sha": "head"},
                    },
                },
            )
        self.assertTrue(selection["rust"] and selection["lsp-sessions"])

    def test_writer_keeps_ui_and_accessibility_without_packaging(self):
        for path in (
            "apps/writer/crates/xilem/src/app.rs",
            "tests/writer-native/check.py",
            "tests/writer-native/atspi.py",
            "tools/ast-grep/rules/rust-writer-palette.yml",
            "tools/ast-grep/tests/rust-writer-palette-test.yml",
            "tools/ast-grep/rules/rust-writer-protocol.yml",
            "tools/ast-grep/tests/rust-writer-protocol-test.yml",
            "tools/ast-grep/rules/rust-writer-view-state.yml",
            "tools/ast-grep/tests/rust-writer-view-state-test.yml",
        ):
            expected = {"writer", "maintainability"}
            if path.endswith(".rs"):
                expected.add("rust-api")
            self.assertEqual(selected(path), expected)

    def test_editor_and_schema_consumers(self):
        self.assertIn("editor", selected("crates/recite-lsp/src/lib.rs"))
        self.assertEqual(
            selected("editors/vscode/src/extension.ts"),
            {"editor", "maintainability", "lsp-sessions"},
        )
        self.assertEqual(
            selected("tests/editor-hosts/vscode/latency-probe.cjs"),
            {"editor", "maintainability", "lsp-sessions"},
        )
        self.assertTrue({"docs", "rust", "editor"} <= selected("schemas/manifest.json"))
        self.assertTrue({"docs", "rust", "editor"} <= selected("fixtures/schema/valid/test.json"))
        self.assertIn("rust", selected("fixtures/recite/markdown-input.md"))
        self.assertIn(
            "docs",
            selected("crates/recite-import/tests/snapshots/integration__export__json_project.snap"),
        )

    def test_engine_companions_select_the_rust_adapter_gate(self):
        for path in (
            "crates/recite-adapter/src/lib.rs",
            "crates/recite-bevy/src/lib.rs",
            "crates/recite-godot/src/lib.rs",
        ):
            with self.subTest(path=path):
                self.assertEqual(
                    selected(path),
                    scope.RUST
                    | {"rust-api"}
                    | (
                        {"workflow-performance"}
                        if path.startswith("crates/recite-adapter/")
                        else set()
                    ),
                )
        for path in (
            "addons/com.recite.dialogue/plugin.cfg",
            "Packages/com.recite.dialogue/Runtime/ReciteDialogueService.cs",
            "examples/godot/basic-dialogue/project.godot",
            "examples/bevy/visual-dialogue/src/main.rs",
            "tests/godot-host/run_tests.gd",
            "tests/unity-project/Packages/manifest.json",
            "scripts/engines/check-godot-host.sh",
            "scripts/engines/check-unity-adapter.sh",
            "scripts/engines/check-bevy-package.sh",
        ):
            with self.subTest(path=path):
                expected = scope.ENGINE | ({"rust-api"} if path.startswith("examples/") else set())
                self.assertEqual(selected(path), expected)
        # The engine packagers also build the release's integration packages in the CLI package
        # lane, which an ordinary contribution checks through its package configuration.
        for path in (
            "scripts/engines/package-godot-addon.sh",
            "scripts/engines/unity/build-upm.sh",
        ):
            with self.subTest(path=path):
                self.assertEqual(selected(path), scope.ENGINE | {"package-config"})
        for path in (
            "scripts/release/package-integrations.sh",
            "scripts/release/build-engine-libraries.sh",
        ):
            with self.subTest(path=path):
                self.assertEqual(selected(path), {"package-config", "maintainability", "rust-api"})
        for path in (
            "addons/recite/README.md",
            "Packages/com.recite.dialogue/README.md",
            "examples/godot/basic-dialogue/README.md",
        ):
            with self.subTest(path=path):
                expected = scope.ENGINE | {"docs"}
                if path.startswith("examples/"):
                    expected |= {"rust-api"}
                self.assertEqual(selected(path), expected)

    def test_packaging_owners_select_only_their_distribution_family(self):
        for path, lane in (
            ("flake.nix", "nix-packages"),
            ("flake.lock", "nix-packages"),
            ("nix/packages.nix", "nix-packages"),
            ("apps/writer/packaging/flatpak/manifest.json", "flatpak-packages"),
            ("scripts/writer/package-writer-flatpak.sh", "flatpak-packages"),
            ("scripts/writer/check-writer-flatpak.py", "flatpak-packages"),
            ("apps/writer/packaging/icons/recite-writer.svg", "flatpak-packages"),
            ("scripts/writer/package-writer.py", "packages"),
            ("scripts/writer/check-writer-desktop-links.py", "packages"),
            ("scripts/writer/writer_desktop_launcher.py", "packages"),
            (".config/mise/config.packaging.toml", "packages"),
            ("scripts/writer/check-writer-package-windows.ps1", "packages"),
            ("tests/writer-packaging/check.py", "packages"),
            ("apps/writer/packaging/common.json", "packages"),
            ("apps/writer/packaging/icons/recite-writer.ico", "packages"),
            ("assets/identity/recite.png", "packages"),
        ):
            with self.subTest(path=path):
                self.assertEqual(selected(path), {"package-config", "maintainability", "docs"})
        for path in (".config/mise/config.toml", ".github/workflows/ci.yml"):
            self.assertEqual(selected(path), scope.LANES - scope.COMPLETE_ONLY)

    def test_release_owners_validate_plans_and_shared_rust_workflow_validates_callers(self):
        for path, builds_archives in {
            "dist-workspace.toml": True,
            ".config/mise/config.release.toml": True,
            ".config/just/release.just": True,
            ".github/workflows/cli-packages.yml": True,
            "release.toml": False,
            ".github/workflows/release.yml": False,
            ".github/workflows/publish-release.yml": False,
            "tools/recite-release/Cargo.toml": False,
            "tools/recite-release/src/main.rs": False,
        }.items():
            expected = {"rust", "rust-api", "release-plan", "maintainability", "docs"}
            if builds_archives:
                expected.add("package-config")
            with self.subTest(path=path):
                self.assertEqual(selected(path), expected)
        self.assertEqual(
            selected(".github/workflows/rust-checks.yml"),
            {"rust", "rust-api", "hosts", "writer", "editor-native", "maintainability"},
        )

    def test_ci_policy_changes_select_api_and_contract_checks(self):
        for path in (
            "scripts/ci/ci-scope.py",
            "scripts/ci/ci_scope_config.py",
            "scripts/ci/check-ci-results.py",
            "tests/ci/test_scope.py",
        ):
            with self.subTest(path=path):
                self.assertEqual(selected(path), {"maintainability", "rust-api"})

    def test_shared_distribution_inputs_and_wordmarks_select_all_consumers(self):
        for path, extra in {
            ".github/workflows/writer-packages.yml": {"rust-api"},
            "LICENSE-MIT": set(),
        }.items():
            self.assertEqual(selected(path), {"package-config", "maintainability", "docs"} | extra)
        self.assertEqual(
            selected("apps/writer/packaging/icons/recite-writer.png"),
            {"package-config", "writer", "maintainability", "docs"},
        )
        for path in (
            "assets/identity/recite-wordmark.svg",
            "assets/identity/recite-wordmark-reversed.svg",
        ):
            with self.subTest(path=path):
                self.assertEqual(
                    selected(path),
                    {"package-config", "writer", "maintainability", "docs", "site"},
                )

    def test_unknown_inputs_are_conservative_and_changes_union(self):
        self.assertEqual(
            selected("new-build-system/config.json"), scope.LANES - scope.COMPLETE_ONLY
        )
        self.assertEqual(
            selected("docs/serialization-compatibility.md", "crates/recite-cli/src/lib.rs"),
            {"docs", "rust-api"} | scope.RUST,
        )
        self.assertEqual(selected(), {"maintainability"})

    def test_full_events_and_initial_push(self):
        for event in ("schedule", "workflow_dispatch", "push"):
            payload = {"before": "0" * 40, "after": "head"} if event == "push" else {}
            lanes = scope.event_scope(event, payload)
            self.assertEqual(
                {lane for lane, run in lanes.items() if run}, scope.LANES - scope.PR_ONLY
            )
        with self.assertRaises(ValueError):
            scope.event_scope("pull_request_target", {})
        with self.assertRaises(KeyError):
            scope.event_scope("pull_request", {})

    def test_event_uses_pr_heads_and_direct_push_range(self):
        with patch.object(
            scope, "changed_files", return_value=[scope.Change("README.md", "README.md")]
        ) as diff:
            scope.event_scope(
                "pull_request",
                {
                    "pull_request": {
                        "base": {"sha": "base", "ref": "main"},
                        "head": {"sha": "head"},
                    }
                },
            )
            diff.assert_called_once_with("base", "head", pull_request=True)
        with patch.object(scope, "changed_files", return_value=[]) as diff:
            scope.event_scope("push", {"before": "old", "after": "new"})
            diff.assert_called_once_with("old", "new", pull_request=False)

    def test_pull_requests_run_the_fast_set(self):
        for draft in (True, False):
            event = {"pull_request": {"draft": draft, "base": {"sha": "b"}, "head": {"sha": "h"}}}
            self.assertEqual(scope.event_depth("pull_request", event), "fast")
        for event in ("push", "schedule", "workflow_dispatch"):
            self.assertEqual(scope.event_depth(event, {}), "full")

        everything = {lane: True for lane in scope.LANES}
        fast = scope.at_depth(everything, "fast")
        self.assertEqual({lane for lane, run in fast.items() if not run}, scope.COMPARISONS)
        self.assertEqual(scope.at_depth(everything, "full"), everything)
        # Depth only removes lanes; it never adds an unaffected one.
        self.assertFalse(any(scope.at_depth(dict.fromkeys(scope.LANES, False), "fast").values()))


class GitDiffTests(unittest.TestCase):
    def test_complete_diff_includes_deletions_rename_sources_and_unusual_names(self):
        cli = str(ROOT / "scripts/ci/ci-scope.py")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)

            def git(*args):
                return subprocess.check_output(["git", "-C", directory, *args], text=True).strip()

            git("init", "--quiet", "--initial-branch=main")
            git("config", "user.name", "CI fixtures")
            git("config", "user.email", "ci@example.invalid")
            git("config", "commit.gpgsign", "false")
            (root / "crates").mkdir()
            (root / "crates/old.rs").write_text("fn old() {}\n")
            git("add", ".")
            git("commit", "--quiet", "-m", "base")
            base = git("rev-parse", "HEAD")
            git("switch", "--quiet", "-c", "topic")
            (root / "docs").mkdir()
            (root / "crates/old.rs").rename(root / "docs/old.md")
            unusual = "docs/space and\nnewline.md"
            (root / unusual).write_text("text\n")
            # Exceed hosted path-filter limits without relying on their ordering.
            for index in range(3100):
                (root / "docs" / f"page-{index}.md").touch()
            git("add", ".")
            git("commit", "--quiet", "-m", "rename and docs")
            head = git("rev-parse", "HEAD")
            git("switch", "--quiet", "main")
            (root / "base-only.txt").write_text("main advanced\n")
            git("add", ".")
            git("commit", "--quiet", "-m", "main update")
            original = Path.cwd()
            try:
                os.chdir(directory)
                changes = scope.changed_files("main", head, pull_request=True)
                paths = {path for change in changes for path in change if path is not None}
                self.assertIn("crates/old.rs", paths)
                self.assertIn("docs/old.md", paths)
                self.assertIn(unusual, paths)
                self.assertNotIn("base-only.txt", paths)
                self.assertEqual(len(paths), 3103)
                self.assertIn("rust", selected(*paths))
                self.assertIn(
                    "base-only.txt",
                    {
                        path
                        for change in scope.changed_files(base, "main", pull_request=False)
                        for path in change
                    },
                )
                event = root / "event.json"
                event.write_text(
                    json.dumps(
                        {
                            "pull_request": {
                                "base": {"sha": git("rev-parse", "main"), "ref": "main"},
                                "head": {"sha": head},
                            }
                        }
                    )
                )

                def run_event(name):
                    output, summary = root / f"{name}-outputs.txt", root / f"{name}-summary.md"
                    subprocess.run(
                        [sys.executable, cli],
                        check=True,
                        stdout=subprocess.PIPE,
                        env={
                            **os.environ,
                            "GITHUB_EVENT_NAME": "pull_request",
                            "GITHUB_EVENT_PATH": str(event),
                            "GITHUB_OUTPUT": str(output),
                            "GITHUB_STEP_SUMMARY": str(summary),
                        },
                    )
                    lines = output.read_text().splitlines()
                    return dict(line.split("=") for line in lines), summary.read_text()

                decisions, summary = run_event("pull-request")
                self.assertEqual(decisions["rust"], "true")
                self.assertEqual(decisions["rust-api"], "true")
                self.assertEqual(decisions["packages"], "false")
                self.assertEqual(decisions["docs"], "true")
                self.assertEqual(decisions["depth"], "fast")
                self.assertIn("packages: not affected", summary)
                self.assertIn("Why these checks?", summary)
                deferred = {lane for lane in scope.COMPARISONS if f"{lane}: after merge" in summary}
                self.assertTrue(deferred)
                for lane in deferred:
                    self.assertEqual(decisions[lane], "false")
                self.assertIn("The rest runs after merge.", summary)
                explained = subprocess.run(
                    [sys.executable, cli, base, head, "--explain"],
                    check=True,
                    capture_output=True,
                    text=True,
                )
                self.assertTrue(json.loads(explained.stdout)["rust"])
                reasons = json.loads(explained.stderr)
                self.assertIn("crates/old.rs", reasons["rust"]["inputs"][0])
                self.assertLessEqual(len(reasons["docs"]["inputs"]), 8)
                missing = subprocess.run(
                    [sys.executable, cli, "--base", "missing-ref", "--head", head],
                    capture_output=True,
                    text=True,
                )
                self.assertNotEqual(missing.returncode, 0)
                self.assertIn("missing-ref", missing.stderr)
            finally:
                os.chdir(original)


if __name__ == "__main__":
    unittest.main()
