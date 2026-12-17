#!/usr/bin/env python3
"""Validate the three package contracts before an expensive native build."""

import importlib.util
import json
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/writer"))

spec = importlib.util.spec_from_file_location(
    "package_writer", ROOT / "scripts/writer/package-writer.py"
)
package_writer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(package_writer)
check_spec = importlib.util.spec_from_file_location(
    "check_writer_package", ROOT / "scripts/writer/check-writer-package.py"
)
package_check = importlib.util.module_from_spec(check_spec)
check_spec.loader.exec_module(package_check)
flatpak_spec = importlib.util.spec_from_file_location(
    "check_writer_flatpak", ROOT / "scripts/writer/check-writer-flatpak.py"
)
flatpak_check = importlib.util.module_from_spec(flatpak_spec)
flatpak_spec.loader.exec_module(flatpak_check)


class PackageConfigTests(unittest.TestCase):
    def test_native_packages_keep_app_identity_and_cached_build_output(self):
        with tempfile.TemporaryDirectory() as temporary:
            base = Path(temporary)
            release = base / "target/release"
            release.mkdir(parents=True)
            built = release / "recite-writer.exe"
            built.write_bytes(b"Writer binary")
            packaged = []

            notices = base / "THIRD-PARTY-NOTICES.md"
            notices.write_text("Notices.")

            def run(command, **_):
                if command[:2] == ["cargo", "build"]:
                    self.assertEqual(command[command.index("-p") + 1], "recite-writer")
                else:
                    self.assertEqual(command[:2], ["cargo", "packager"])
                    config = json.loads(Path(command[-1]).read_text())
                    staged = Path(config["binariesDir"]) / "recite-writer.exe"
                    self.assertEqual(staged.read_bytes(), b"Writer binary")
                    self.assertEqual(config["identifier"], "io.github.plethu.recite")
                    self.assertIn(
                        "licenses/THIRD-PARTY-NOTICES.md",
                        [resource["target"] for resource in config["resources"]],
                    )
                    self.assertNotEqual(staged.parent, release)
                    packaged.append(staged)

            argv = [
                "package-writer.py",
                "--target-dir",
                str(base / "target"),
                "--output-dir",
                str(base / "packages"),
            ]
            with (
                patch.object(sys, "argv", argv),
                patch.object(package_writer, "NOTICES", notices),
                patch.object(package_writer, "host_platform", return_value="windows"),
                patch.object(
                    package_writer.subprocess,
                    "check_output",
                    return_value=f"cargo-packager {package_writer.PACKAGER_VERSION}\n",
                ),
                patch.object(package_writer.subprocess, "run", side_effect=run),
            ):
                self.assertEqual(package_writer.main(), 0)
            self.assertEqual(len(packaged), 1)
            self.assertEqual(built.read_bytes(), b"Writer binary")

    def test_numbered_prereleases_preserve_app_identity_and_debian_upgrade_order(self):
        versions = ["0.2.0-beta.1", "0.2.0-beta.2", "0.2.0-rc.1", "0.2.0"]
        templates = package_writer.CONFIG
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            config = root / "apps/writer/packaging"
            config.mkdir(parents=True)
            common = json.loads((templates / "common.json").read_text())
            for platform in ("linux", "macos", "windows"):
                shutil.copyfile(templates / f"{platform}.json", config / f"{platform}.json")
            with (
                patch.object(package_writer, "ROOT", root),
                patch.object(package_writer, "CONFIG", config),
            ):
                for version in versions:
                    with self.subTest(version=version):
                        common["version"] = version
                        (config / "common.json").write_text(json.dumps(common))
                        (root / "apps/writer/Cargo.toml").write_text(
                            f'[workspace.package]\nversion="{version}"\nlicense="MIT OR Apache-2.0"\n'
                        )
                        self.assertEqual(package_writer.writer_version(), version)
                        for platform in ("linux", "macos", "windows"):
                            prepared = package_writer.load_config(
                                platform, root / "target", root / "packages"
                            )
                            expected = (
                                version.replace("-", "~", 1) if platform == "linux" else version
                            )
                            self.assertEqual(prepared["version"], expected)
        if shutil.which("dpkg"):
            for older, newer in zip(versions, versions[1:]):
                subprocess.run(
                    [
                        "dpkg",
                        "--compare-versions",
                        package_writer.debian_version(older),
                        "lt",
                        package_writer.debian_version(newer),
                    ],
                    check=True,
                )

    def test_platform_formats_and_registration(self):
        with tempfile.TemporaryDirectory() as temporary:
            base = Path(temporary)
            for target, formats in (
                ("linux", ["deb"]),
                ("macos", ["app", "dmg"]),
                ("windows", ["nsis"]),
            ):
                with self.subTest(target=target):
                    config = package_writer.load_config(target, base, base)
                    self.assertEqual(config["formats"], formats)
                    expected = package_writer.writer_version()
                    if target == "linux":
                        expected = package_writer.debian_version(expected)
                    self.assertEqual(config["version"], expected)
                    self.assertEqual(config["identifier"], "io.github.plethu.recite")
                    self.assertEqual(config["binaries"], [{"path": "recite-writer", "main": True}])
                    self.assertEqual(bool(config.get("deepLinkProtocols")), target == "linux")
                    self.assertEqual("licenseFile" in config, target != "macos")
                    self.assertEqual(
                        {Path(resource["src"]).name for resource in config["resources"]},
                        {"LICENSE", "LICENSE-MIT", "LICENSE-APACHE", "OFL.txt"},
                    )
                    targets = [resource["target"] for resource in config["resources"]]
                    self.assertEqual(len(targets), len(set(targets)), "licence targets collide")
                    for icon in config["icons"]:
                        self.assertTrue(Path(icon).is_file(), icon)
                    for resource in config["resources"]:
                        self.assertTrue(Path(resource["src"]).is_file())

    def test_windows_gpu_crates_share_one_windows_crate(self):
        # wgpu-hal hands D3D12 types to gpu-allocator, so both must resolve one `windows` crate.
        # A re-resolve can move gpu-allocator back onto an older one that another dependency keeps
        # in the lockfile, and the mismatch only shows when the Windows package is built.
        metadata = json.loads(
            subprocess.run(
                ["cargo", "metadata", "--locked", "--format-version", "1"]
                + ["--manifest-path", str(ROOT / "apps/writer/Cargo.toml")]
                + ["--filter-platform", "x86_64-pc-windows-msvc"],
                check=True,
                capture_output=True,
                encoding="utf-8",
            ).stdout
        )
        names = {package["id"]: package["name"] for package in metadata["packages"]}
        nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}

        def dependency(node, name):
            return next((d["pkg"] for d in node["deps"] if names[d["pkg"]] == name), None)

        hals = [node for node_id, node in nodes.items() if names[node_id] == "wgpu-hal"]
        checked = 0
        for hal in hals:
            allocator = dependency(hal, "gpu-allocator")
            if allocator is None:
                continue
            checked += 1
            self.assertEqual(
                dependency(nodes[allocator], "windows"), dependency(hal, "windows"), hal["id"]
            )
        self.assertGreater(checked, 0, "no wgpu-hal on Windows uses gpu-allocator")

    def test_linux_receives_one_url(self):
        desktop = (ROOT / "apps/writer/packaging/recite-writer.desktop.hbs").read_text()
        self.assertIn("Exec={{exec}} %u", desktop)
        self.assertIn("MimeType=x-scheme-handler/recite;", desktop)

    def test_flatpak_workflow_builds_for_the_manifest_runtime(self):
        flatpak_check.check_workflow_runtime()
        workflow = flatpak_check.WORKFLOW.read_text()
        version = flatpak_check.runtime_version()
        with tempfile.TemporaryDirectory() as temporary:
            for old, new in (
                (f"gnome-{version}@", "gnome-0@"),
                (f"org.gnome.Sdk//{version} ", "org.gnome.Sdk//0 "),
            ):
                drifted = Path(temporary) / "writer-packages.yml"
                drifted.write_text(workflow.replace(old, new))
                with self.subTest(old=old), patch.object(flatpak_check, "WORKFLOW", drifted):
                    with self.assertRaises(ValueError):
                        flatpak_check.check_workflow_runtime()

    def test_icons_have_native_file_headers(self):
        icons = ROOT / "apps/writer/packaging/icons"
        self.assertTrue((icons / "recite-writer.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n"))
        ico = (icons / "recite-writer.ico").read_bytes()
        self.assertEqual(ico[:4], b"\x00\x00\x01\x00")
        icns = (icons / "recite-writer.icns").read_bytes()
        self.assertEqual(icns[:4], b"icns")
        self.assertEqual(struct.unpack(">I", icns[4:8])[0], len(icns))

    def test_smoke_staging_preserves_cargo_release_binary(self):
        with tempfile.TemporaryDirectory() as temporary:
            target_dir = Path(temporary) / "target"
            release = target_dir / "release" / "recite-writer"
            release.parent.mkdir(parents=True)
            release.write_bytes(b"cargo release sentinel")
            source = Path(temporary) / "debug-writer"
            source.write_bytes(b"smoke binary")
            config = package_writer.load_config("linux", target_dir, Path(temporary))
            staged = package_writer.stage_binary(
                config, target_dir / "writer-package/fixture/smoke", "linux", source
            )
            self.assertEqual(staged.read_bytes(), b"smoke binary")
            self.assertEqual(release.read_bytes(), b"cargo release sentinel")
            self.assertEqual(Path(config["binariesDir"]), staged.parent)
            self.assertNotEqual(Path(config["binariesDir"]), release.parent)

    @unittest.skipUnless(
        sys.platform.startswith("linux")
        and shutil.which("cc")
        and shutil.which("readelf")
        and (shutil.which("dpkg-deb") or (shutil.which("ar") and shutil.which("bsdtar"))),
        "Debian fixture needs cc, readelf, and archive tools",
    )
    def test_debian_inspection_fixture(self):
        with tempfile.TemporaryDirectory() as temporary:
            base = Path(temporary)
            payload = base / "payload"
            (payload / "DEBIAN").mkdir(parents=True)
            control = payload / "DEBIAN/control"
            binary = payload / "usr/bin/recite-writer"
            binary.parent.mkdir(parents=True)
            source = base / "writer.c"
            source.write_text(
                "#include <stdio.h>\n#include <string.h>\n"
                'int main(int argc, char **argv) { if (argc > 1 && !strcmp(argv[1], "--help")) '
                '{ puts("--project"); return 0; } if (argc > 1 && !strcmp(argv[1], "--version")) '
                f'{{ puts("recite-writer {package_writer.writer_version()}"); return 0; }} return 1; }}\n'
            )
            subprocess.run(["cc", str(source), "-o", str(binary)], check=True, capture_output=True)
            abi = package_writer.linux_abi(binary)
            (base / "runtime-abi.json").write_text(json.dumps(abi))
            control.write_text(
                f"Package: recite-writer\nVersion: {package_writer.debian_version(package_writer.writer_version())}\nArchitecture: amd64\n"
                "Maintainer: Recite contributors <noreply@example.invalid>\n"
                f"Depends: libc6 (>= {abi['minimumGlibc']}), libxkbcommon-x11-0, libvulkan1, libwayland-client0\nDescription: test fixture\n"
            )
            desktop = payload / "usr/share/applications/recite-writer.desktop"
            desktop.parent.mkdir(parents=True)
            desktop.write_text(
                "[Desktop Entry]\nExec=recite-writer %u\nMimeType=x-scheme-handler/recite;\n"
            )
            licenses = payload / "usr/lib/recite-writer/licenses"
            licenses.mkdir(parents=True)
            for name in package_writer.LICENCE_FILES:
                (licenses / name).write_text("fixture\n")
            artifact = base / "recite-writer.deb"
            self.build_deb_fixture(payload, artifact)
            package_check.check_linux(base)
            complete_control = control.read_text()
            control.write_text(complete_control.replace(", libxkbcommon-x11-0", ""))
            self.build_deb_fixture(payload, artifact)
            with self.assertRaisesRegex(ValueError, "libxkbcommon-x11-0"):
                package_check.check_linux(base)
            control.write_text(complete_control)
            desktop.write_text("[Desktop Entry]\nExec=recite-writer\n")
            self.build_deb_fixture(payload, artifact)
            with self.assertRaisesRegex(ValueError, "one URL"):
                package_check.check_linux(base)
            desktop.write_text(
                "[Desktop Entry]\nExec=recite-writer %u\nMimeType=x-scheme-handler/recite;\n"
            )
            control.write_text(
                f"Package: recite-writer\nVersion: {package_writer.debian_version(package_writer.writer_version())}\nArchitecture: amd64\n"
                "Maintainer: Recite contributors <noreply@example.invalid>\n"
                "Depends: libc6 (>= 2.1), libxkbcommon-x11-0, libvulkan1, libwayland-client0\nDescription: test fixture\n"
            )
            self.build_deb_fixture(payload, artifact)
            with self.assertRaisesRegex(ValueError, "below the packaged ELF requirement"):
                package_check.check_linux(base)
            control.write_text(
                f"Package: recite-writer\nVersion: {package_writer.debian_version(package_writer.writer_version())}\nArchitecture: amd64\n"
                "Maintainer: Recite contributors <noreply@example.invalid>\n"
                "Description: test fixture\n"
            )
            self.build_deb_fixture(payload, artifact)
            with self.assertRaisesRegex(ValueError, "runtime dependencies"):
                package_check.check_linux(base)

    def test_foreign_platform_inspection_is_rejected(self):
        foreign = "windows" if sys.platform.startswith("linux") else "linux"
        result = subprocess.run(
            [
                sys.executable,
                str(ROOT / "scripts/writer/check-writer-package.py"),
                "--platform",
                foreign,
                ".",
            ],
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("matching host OS", result.stderr)

    @staticmethod
    def build_deb_fixture(payload, artifact):
        if shutil.which("dpkg-deb"):
            subprocess.run(
                ["dpkg-deb", "--build", str(payload), str(artifact)],
                check=True,
                capture_output=True,
            )
            return
        control = payload.parent / "control.tar.gz"
        data = payload.parent / "data.tar.gz"
        with tarfile.open(control, "w:gz") as archive:
            archive.add(payload / "DEBIAN/control", arcname="control")
        with tarfile.open(data, "w:gz") as archive:
            archive.add(payload / "usr", arcname="usr")
        (payload.parent / "debian-binary").write_text("2.0\n")
        artifact.unlink(missing_ok=True)
        subprocess.run(
            ["ar", "rcs", str(artifact), "debian-binary", control.name, data.name],
            cwd=payload.parent,
            check=True,
            capture_output=True,
        )


if __name__ == "__main__":
    unittest.main()
