#!/usr/bin/env python3
"""Compile the baseline's standalone Cargo consumers against both revisions."""

import argparse
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = Path("tests/release/api-consumers")
FIXTURE_FILES = (
    "consumer/src/main.rs",
    "consumer/recite.project.toml",
    "consumer/dialogue/start.recite",
    "patch/src/main.rs",
)
CRATES = (
    "recite-core",
    "recite-parser",
    "recite-compiler",
    "recite-runtime",
    "recite-build",
    "recite-config",
    "recite-adapter",
    "recite-bevy",
)
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


def archive_baseline(base, scratch):
    if not re.fullmatch(r"[0-9a-f]{40}", base):
        raise ValueError("BASE_SHA must be a full Git commit hash")
    ancestor = subprocess.run(["git", "merge-base", "--is-ancestor", base, "HEAD"], cwd=ROOT)
    if ancestor.returncode:
        raise ValueError(f"BASE_SHA {base} must be a commit ancestor of HEAD")

    archive = scratch / "baseline.tar"
    subprocess.run(["git", "archive", "-o", archive, base], cwd=ROOT, check=True)
    baseline = scratch / "baseline-source"
    baseline.mkdir()
    with tarfile.open(archive) as contents:
        contents.extractall(baseline, filter="data")
    archive.unlink()
    return baseline


def require_fixtures(fixtures):
    for relative in FIXTURE_FILES:
        path = fixtures / relative
        if not path.is_file():
            raise ValueError(f"missing consumer fixture: {path}")


def baseline_fixtures(base, baseline, scratch):
    fixtures = baseline / FIXTURES
    if not fixtures.exists():
        prior = subprocess.check_output(
            ["git", "log", "-1", "--format=%H", base, "--", str(FIXTURES)], cwd=ROOT
        )
        if prior:
            raise ValueError("missing consumer fixtures after their introduction")
        print(f"Bootstrapping consumers from the checkout for {base}", flush=True)
        fixtures = scratch / "bootstrap-fixtures"
        shutil.copytree(ROOT / FIXTURES, fixtures)
    require_fixtures(fixtures)
    return fixtures


def prepare_client(fixtures, name, destination, dependencies):
    shutil.copytree(fixtures / name, destination)
    manifest = (
        '[package]\nname = "recite-api-consumer"\nversion = "0.0.0"\n'
        'edition = "2024"\npublish = false\n\n[workspace]\n\n'
    )
    (destination / "Cargo.toml").write_text(manifest + dependencies, encoding="utf-8")
    return destination


def path_dependency(root, crate):
    return "{ path = " + json.dumps(str(root / "crates" / crate), ensure_ascii=False) + " }"


def metadata(directory, *args):
    data = subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", *args], cwd=directory
    )
    return json.loads(data)


def check_client(directory, target, *args):
    subprocess.run(["cargo", "check", "--target-dir", target, *args], cwd=directory, check=True)


def verify_patch_graph(graph, version, local_manifest):
    packages = {package["id"]: package for package in graph["packages"]}
    nodes = {node["id"]: node["dependencies"] for node in graph["resolve"]["nodes"]}
    root = graph["resolve"]["root"]
    parsers = [packages[dep] for dep in nodes[root] if packages[dep]["name"] == "recite-parser"]
    if len(parsers) != 1 or parsers[0]["version"] != version or parsers[0]["source"] != CRATES_IO:
        raise ValueError(f"expected the client to select crates.io recite-parser = {version}")

    cores = [
        packages[dep] for dep in nodes[parsers[0]["id"]] if packages[dep]["name"] == "recite-core"
    ]
    if (
        len(cores) != 1
        or cores[0]["source"] is not None
        or Path(cores[0]["manifest_path"]).resolve() != local_manifest.resolve()
    ):
        selected = ", ".join(core["id"] for core in cores) or "none"
        raise ValueError(
            f"crates.io recite-parser {version} resolved recite-core to {selected}. "
            f"Expected {local_manifest}"
        )


def check_patch(fixtures, destination, target, version, candidate_core):
    # Force the candidate version into the resolution even if a newer registry core exists.
    dependencies = (
        f'[dependencies]\nrecite-parser = "={version}"\n'
        f'recite-core = "={candidate_core["version"]}"\n\n'
        f"[patch.crates-io]\nrecite-core = {path_dependency(ROOT, 'recite-core')}\n"
    )
    print(f"Checking crates.io recite-parser {version} against current core", flush=True)
    client = prepare_client(fixtures, "patch", destination, dependencies)
    graph = metadata(client, "--filter-platform", "host-tuple")
    verify_patch_graph(graph, version, Path(candidate_core["manifest_path"]))
    check_client(client, target, "--locked")


def run(base, patch):
    with tempfile.TemporaryDirectory(prefix="recite-api-consumers-") as directory:
        scratch = Path(directory)
        baseline = archive_baseline(base, scratch)
        require_fixtures(ROOT / FIXTURES)
        fixtures = baseline_fixtures(base, baseline, scratch)
        workspace = metadata(ROOT, "--no-deps")
        target = workspace["target_directory"]

        # Older baselines without the Bevy derives can exercise the parser consumer.
        legacy = (
            not (baseline / FIXTURES).exists()
            and not (baseline / "crates/recite-bevy-macros/Cargo.toml").is_file()
        )
        for label, root in (("baseline", baseline), ("current", ROOT)):
            print(f"Checking standalone consumer against {label}", flush=True)
            dependencies = "[dependencies]\n" + "".join(
                f"{crate} = {path_dependency(root, crate)}\n" for crate in CRATES
            )
            client = prepare_client(
                fixtures, "patch" if legacy else "consumer", scratch / label, dependencies
            )
            check_client(client, target)

        if patch:
            candidate_core = next(
                package for package in workspace["packages"] if package["name"] == "recite-core"
            )
            check_patch(fixtures, scratch / "patch", target, patch, candidate_core)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", metavar="BASE_SHA", help="full Git commit hash of the baseline")
    parser.add_argument("--patch", metavar="VERSION", help="also check this published parser")
    args = parser.parse_args()
    stable_version = r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}"
    if args.patch is not None and not re.fullmatch(stable_version, args.patch):
        parser.error("--patch must be a stable X.Y.Z version")
    try:
        run(args.base, args.patch)
    except (ValueError, OSError, tarfile.TarError, subprocess.CalledProcessError) as error:
        print(f"API consumers: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
