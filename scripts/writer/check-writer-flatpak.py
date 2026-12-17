#!/usr/bin/env python3
"""Inspect a Flatpak export and smoke its headless Writer CLI."""

import argparse
import json
import re
import subprocess
import sys
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path

APP_ID = "io.github.plethu.recite"
ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "apps/writer/packaging/flatpak" / f"{APP_ID}.yml"
WORKFLOW = ROOT / ".github/workflows/writer-packages.yml"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def check_builder_manifest() -> None:
    manifest = json.loads(
        subprocess.check_output(
            ["flatpak-builder", "--show-manifest", str(MANIFEST)],
            text=True,
            timeout=20,
        )
    )
    require(manifest["id"] == APP_ID, "wrong application ID")
    require(manifest["command"] == "recite-writer", "wrong command")
    require(manifest["runtime"] == "org.gnome.Platform", "wrong runtime")
    require(
        {"org.freedesktop.Sdk.Extension.rust-stable"} <= set(manifest["sdk-extensions"]),
        "Rust SDK extension is required",
    )
    finish_args = set(manifest["finish-args"])
    require(
        {
            "--socket=wayland",
            "--socket=fallback-x11",
            "--device=dri",
            "--filesystem=host",
            "--talk-name=org.a11y.Bus",
            "--talk-name=org.freedesktop.Flatpak",
        }
        <= finish_args,
        "missing sandbox permissions",
    )
    writer = manifest["modules"][-1]
    require(writer["name"] == "recite-writer", "wrong writer module")
    checkout = next(source for source in writer["sources"] if source.get("type") == "dir")
    require(
        {
            ".git",
            "target",
            "apps/writer/target",
            "editors/zed/target",
            "node_modules",
            "docs-site/node_modules",
            ".venv",
        }
        <= set(checkout["skip"]),
        "source checkout must exclude build output and development caches",
    )
    env = writer["build-options"]["env"]
    require(env["CARGO_NET_OFFLINE"] == "true", "Cargo must build offline")
    require(
        any("-p recite-writer " in command for command in writer["build-commands"]),
        "manifest must build the Writer package",
    )
    require(len(manifest["modules"]) == 1, "the Writer needs no separately built modules")


def runtime_version() -> str:
    version = re.search(r'^runtime-version: "([^"]+)"$', MANIFEST.read_text(), re.MULTILINE)
    require(version is not None, "manifest has no runtime version")
    return version.group(1)


def check_workflow_runtime() -> None:
    """CI builds in Flathub's image for the manifest's GNOME runtime and installs that runtime."""
    version = runtime_version()
    workflow = WORKFLOW.read_text()
    require(
        f"flatpak-github-actions:gnome-{version}@sha256:" in workflow,
        f"the Flatpak job's build image is not the GNOME {version} one",
    )
    require(
        f"org.gnome.Platform//{version} org.gnome.Sdk//{version} " in workflow,
        f"the Flatpak job does not install the GNOME {version} runtime and SDK",
    )


def check_sources_and_metadata() -> None:
    sources = json.loads((MANIFEST.parent / "cargo-sources.json").read_text())
    cargo_lock = tomllib.loads((ROOT / "apps/writer/Cargo.lock").read_text())
    expected = {
        (
            f"https://static.crates.io/crates/{package['name']}/"
            f"{package['name']}-{package['version']}.crate",
            package["checksum"],
        )
        for package in cargo_lock["package"]
        if package.get("source", "").startswith("registry+")
    }
    actual = {
        (source["url"], source["sha256"]) for source in sources if source["type"] == "archive"
    }
    require(actual == expected, "Cargo sources must match the writer lockfile")
    # Lockfile git sources read `git+URL?rev=REV#COMMIT`; the generator records URL and COMMIT.
    expected_git = {
        (package["source"][4:].split("?")[0].split("#")[0], package["source"].rsplit("#", 1)[1])
        for package in cargo_lock["package"]
        if package.get("source", "").startswith("git+")
    }
    actual_git = {
        (source["url"], source["commit"]) for source in sources if source["type"] == "git"
    }
    require(actual_git == expected_git, "Cargo git sources must match the writer lockfile")

    desktop = (MANIFEST.parent / f"{APP_ID}.desktop").read_text()
    require("Exec=recite-writer %u" in desktop, "desktop entry must accept links")
    require(
        "MimeType=x-scheme-handler/recite;" in desktop, "desktop entry must register recite links"
    )
    metadata = ET.parse(MANIFEST.parent / f"{APP_ID}.metainfo.xml")
    require(metadata.findtext("./id") == APP_ID, "wrong AppStream ID")
    require(metadata.findtext("./launchable") == f"{APP_ID}.desktop", "wrong AppStream launchable")
    cargo_manifest = tomllib.loads((ROOT / "apps/writer/Cargo.toml").read_text())
    release = metadata.find("./releases/release")
    require(
        release is not None
        and release.get("version") == cargo_manifest["workspace"]["package"]["version"],
        "AppStream release must match the Writer workspace version",
    )


def check_export(output: Path) -> None:
    build = output / "build"
    files = build / "files"
    bundle = output / f"{APP_ID}.flatpak"
    require(bundle.is_file() and bundle.stat().st_size > 0, "bundle missing or empty")
    checksum = (output / "SHA256SUMS").read_text().strip()
    require(checksum.endswith(f"  {APP_ID}.flatpak"), "SHA256SUMS must name the relative bundle")
    subprocess.run(
        ["sha256sum", "--check", "SHA256SUMS"],
        cwd=output,
        check=True,
        stdout=subprocess.DEVNULL,
        timeout=30,
    )
    require((files / "bin/recite-writer").is_file(), "writer executable missing")
    for relative in (
        f"share/applications/{APP_ID}.desktop",
        f"share/metainfo/{APP_ID}.metainfo.xml",
        f"share/icons/hicolor/scalable/apps/{APP_ID}.svg",
        f"share/icons/hicolor/512x512/apps/{APP_ID}.png",
        f"share/licenses/{APP_ID}/LICENSE",
        f"share/licenses/{APP_ID}/LICENSE-MIT",
        f"share/licenses/{APP_ID}/LICENSE-APACHE",
        f"share/licenses/{APP_ID}/THIRD-PARTY-NOTICES.md",
        f"share/licenses/{APP_ID}/fonts/Fraunces-OFL.txt",
        f"share/licenses/{APP_ID}/fonts/Literata-OFL.txt",
        f"share/licenses/{APP_ID}/fonts/IBM-Plex-Sans-OFL.txt",
        f"share/licenses/{APP_ID}/fonts/IBM-Plex-Mono-OFL.txt",
    ):
        require((files / relative).is_file(), f"missing {relative}")
    metadata = (build / "metadata").read_text()
    require("org.freedesktop.Flatpak" in metadata, "host spawn permission missing")
    require("org.a11y.Bus=talk" in metadata, "screen-reader status permission missing")
    require(
        "x-scheme-handler/recite" in (files / f"share/applications/{APP_ID}.desktop").read_text(),
        "packaged desktop entry lost link registration",
    )
    for flag in ("--help", "--version"):
        subprocess.run(
            [
                "flatpak",
                "build",
                "--runtime",
                "--readonly",
                "--die-with-parent",
                str(build),
                "/app/bin/recite-writer",
                flag,
            ],
            check=True,
            stdout=subprocess.DEVNULL,
            timeout=20,
        )
    literal = "Recite host argv: spaces; $(literal)"
    result = subprocess.check_output(
        [
            "dbus-run-session",
            "--",
            "flatpak",
            "build",
            "--runtime",
            "--readonly",
            "--die-with-parent",
            "--talk-name=org.freedesktop.Flatpak",
            str(build),
            "/usr/bin/flatpak-spawn",
            "--host",
            "--watch-bus",
            "--directory=/tmp",
            "--",
            "/usr/bin/printf",
            "%s",
            literal,
        ],
        text=True,
        timeout=20,
    )
    require(result == literal, "host bridge altered literal argv")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("output", nargs="?", type=Path)
    parser.add_argument("--builder", action="store_true", help="also parse with flatpak-builder")
    args = parser.parse_args()
    check_sources_and_metadata()
    check_workflow_runtime()
    if args.builder or args.output is not None:
        check_builder_manifest()
    if args.output is not None:
        check_export(args.output)
    print("Writer Flatpak checks passed")


if __name__ == "__main__":
    try:
        main()
    except (
        ValueError,
        KeyError,
        StopIteration,
        OSError,
        subprocess.CalledProcessError,
        subprocess.TimeoutExpired,
        ET.ParseError,
    ) as exc:
        print(f"Writer Flatpak check failed: {exc}", file=sys.stderr)
        sys.exit(1)
