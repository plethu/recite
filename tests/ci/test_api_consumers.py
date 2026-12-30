"""Check fixture provenance and Cargo patch resolution without network access."""

import hashlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location(
    "api_consumers", ROOT / "scripts/release/check-api-consumers.py"
)
consumers = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(consumers)


class BaselineTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.enterContext(patch.object(consumers, "ROOT", self.repo))
        self.git("init", "-q")
        self.git("config", "user.name", "Consumer fixture")
        self.git("config", "user.email", "consumer@example.invalid")
        self.git("config", "commit.gpgsign", "false")
        (self.repo / "Cargo.toml").touch()
        self.git("add", "Cargo.toml")
        self.git("commit", "-qm", "parent before fixtures")
        self.parent = self.git("rev-parse", "HEAD")
        self.fixtures = self.repo / consumers.FIXTURES
        shutil.copytree(ROOT / consumers.FIXTURES, self.fixtures)
        self.git("add", ".")
        self.git("commit", "-qm", "add fixtures")
        self.base = self.git("rev-parse", "HEAD")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.repo, text=True).strip()

    def test_both_clients_use_archived_source(self):
        relative = Path("consumer/src/main.rs")
        original = (self.fixtures / relative).read_bytes()
        (self.fixtures / relative).write_text("edited in the candidate\n", encoding="utf-8")
        checked = []

        def check(client, target):
            self.assertEqual((client / "src/main.rs").read_bytes(), original)
            manifest = (client / "Cargo.toml").read_text(encoding="utf-8")
            self.assertEqual(manifest.count("{ path = "), len(consumers.CRATES))
            checked.append(manifest)

        with (
            patch.object(consumers, "metadata", return_value={"target_directory": "shared"}),
            patch.object(consumers, "check_client", side_effect=check),
        ):
            consumers.run(self.base, None)
        self.assertEqual(len(checked), 2)
        self.assertIn("/baseline-source/crates/recite-core", checked[0])
        self.assertIn(f"{self.repo}/crates/recite-core", checked[1])

    def test_bootstrap_only_before_the_fixtures_have_ever_existed(self):
        archived = consumers.archive_baseline(self.parent, self.root)
        snapshot = consumers.baseline_fixtures(self.parent, archived, self.root)
        self.assertEqual(
            (snapshot / "patch/src/main.rs").read_bytes(),
            (self.fixtures / "patch/src/main.rs").read_bytes(),
        )
        self.git("rm", "-qr", str(consumers.FIXTURES))
        self.git("commit", "-qm", "remove fixtures")
        removed = self.git("rev-parse", "HEAD")
        with self.assertRaisesRegex(ValueError, "missing consumer fixtures"):
            consumers.baseline_fixtures(removed, archived, self.root)

    def test_missing_source_does_not_fall_back(self):
        (self.fixtures / "consumer/src/main.rs").unlink()
        with self.assertRaisesRegex(ValueError, "missing consumer fixture"):
            consumers.run(self.base, None)

        self.git("add", "-u")
        self.git("commit", "-qm", "delete source")
        incomplete = self.git("rev-parse", "HEAD")
        archived = consumers.archive_baseline(incomplete, self.root)
        with self.assertRaisesRegex(ValueError, "missing consumer fixture"):
            consumers.baseline_fixtures(incomplete, archived, self.root)

    def test_rejects_symbolic_and_non_ancestor_revisions(self):
        with self.assertRaisesRegex(ValueError, "full Git commit hash"):
            consumers.archive_baseline("HEAD", self.root)
        self.git("checkout", "-q", "--detach", self.parent)
        with self.assertRaisesRegex(ValueError, "commit ancestor"):
            consumers.archive_baseline(self.base, self.root)


def publish_fixture(registry, name, version, dependency=None):
    """Write the package and index entry for a Cargo local registry."""
    package = f"{name}-{version}"
    cargo_toml = f'[package]\nname = "{name}"\nversion = "{version}"\nedition = "2024"\n'
    deps = []
    source = "pub struct SourceFile;\n"
    if dependency:
        cargo_toml += f'[dependencies]\nrecite-core = "{dependency}"\n'
        deps.append(
            {
                "name": "recite-core",
                "req": dependency,
                "features": [],
                "optional": False,
                "default_features": True,
                "target": None,
                "kind": "normal",
            }
        )
        source = "pub fn parse() -> recite_core::SourceFile { recite_core::SourceFile }\n"
    archive = registry / f"{package}.crate"
    with tarfile.open(archive, "w:gz") as crate:
        for path, contents in (("Cargo.toml", cargo_toml), ("src/lib.rs", source)):
            data = contents.encode()
            entry = tarfile.TarInfo(f"{package}/{path}")
            entry.size = len(data)
            crate.addfile(entry, io.BytesIO(data))

    index = registry / "index" / name[:2] / name[2:4] / name
    index.parent.mkdir(parents=True, exist_ok=True)
    record = {
        "name": name,
        "vers": version,
        "deps": deps,
        "cksum": hashlib.sha256(archive.read_bytes()).hexdigest(),
        "features": {},
        "yanked": False,
    }
    with index.open("a", encoding="utf-8") as entries:
        entries.write(json.dumps(record) + "\n")


class PatchGraphTests(unittest.TestCase):
    def test_same_version_patch_and_mixed_version_registry_fallback(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            registry = root / "registry"
            registry.mkdir()
            publish_fixture(registry, "recite-core", "0.3.1")
            publish_fixture(registry, "recite-core", "0.4.0")
            publish_fixture(registry, "recite-parser", "0.3.1", "^0.3.1")
            publish_fixture(registry, "recite-parser", "0.3.2", "^0.4.0")

            core = root / "crates/recite-core"
            (core / "src").mkdir(parents=True)
            manifest = core / "Cargo.toml"
            manifest.write_text(
                '[package]\nname = "recite-core"\nversion = "0.3.1"\nedition = "2024"\n',
                encoding="utf-8",
            )
            (core / "src/lib.rs").write_text("pub struct SourceFile;\n", encoding="utf-8")
            cargo_home = root / "cargo-home"
            cargo_home.mkdir()
            (cargo_home / "config.toml").write_text(
                '[source.crates-io]\nreplace-with = "fixture"\n'
                f'[source.fixture]\nlocal-registry = "{registry}"\n',
                encoding="utf-8",
            )
            fixtures = root / "fixtures"
            source = fixtures / "patch/src"
            source.mkdir(parents=True)
            (source / "main.rs").write_text(
                "fn main() { let _: recite_core::SourceFile = recite_parser::parse(); }\n",
                encoding="utf-8",
            )
            candidate = {"version": "0.3.1", "manifest_path": str(manifest)}
            with (
                patch.dict(
                    os.environ, {"CARGO_HOME": str(cargo_home), "CARGO_NET_OFFLINE": "true"}
                ),
                patch.object(consumers, "ROOT", root),
            ):
                consumers.check_patch(fixtures, root / "same", root / "target", "0.3.1", candidate)
                with self.assertRaisesRegex(ValueError, "resolved recite-core.*0.4.0"):
                    consumers.check_patch(
                        fixtures, root / "mixed", root / "target", "0.3.2", candidate
                    )


if __name__ == "__main__":
    unittest.main()
