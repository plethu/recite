"""Exercise the repository's native Mise cache policy across real Git checkouts."""

import json
import os
import shutil
import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROFILE = ROOT / ".config/mise/config.checks.toml"


@unittest.skipUnless(
    shutil.which("mise") and shutil.which("typos"), "requires Mise and pinned tools"
)
class NativeCacheTests(unittest.TestCase):
    def test_working_copies_failures_environment_and_tool_binding(self):
        with tempfile.TemporaryDirectory() as temporary:
            base = Path(temporary)
            root = base / "source"
            configs = root / ".config/mise"
            configs.mkdir(parents=True)
            scripts = root / "scripts"
            scripts.mkdir()
            tools = tomllib.loads((ROOT / ".config/mise/config.toml").read_text())["tools"]
            manager = json.loads((ROOT / "package.json").read_text())["packageManager"]
            (configs / "config.toml").write_text(
                "[tools]\n"
                + "\n".join(
                    f"{name!r} = {tools[name]!r}"
                    for name in ["typos", "python", "aqua:BurntSushi/ripgrep"]
                )
                + f'\nbun = "{manager.split("@")[1]}"\n'
                # Stands in for the toolchain the rust backend exports for rustup proxies.
                + '\n[env]\nRUSTUP_TOOLCHAIN = "pinned-probe"\n'
            )
            profile = PROFILE.read_text().replace(
                'run = "typos"', 'run = "python3 scripts/probe.py"'
            )
            profile = profile.replace('"DOTNET_ROOT",', '"DOTNET_ROOT", "PROBE_*",')
            tracked = tomllib.loads(PROFILE.read_text())["tasks"]["check:lint-other"]["cache"][
                "command_inputs"
            ][0]
            (configs / PROFILE.name).write_text(
                profile
                + '\n[tasks."check:late"]\ndepends = ["check:spelling"]\nrun = "exit 9"\n'
                + '\n[tasks."check:tracked"]\nextends = "cached-check"\n'
                + 'run = "python3 scripts/probe.py"\n'
                + "cache = {enabled=true, command_inputs=["
                + json.dumps(tracked)
                + ', "python3 scripts/runtime.py"]}\n'
            )
            shutil.copy(ROOT / "bunfig.toml", root / "bunfig.toml")
            (root / ".gitignore").write_text("/target/\n/node_modules/\n.env\n")
            (root / ".env").write_text("SHELLCHECK_OPTS=--exclude=SC2154\n")
            (root / "nested").mkdir()
            (root / "nested/.env").write_text("SHELLCHECK_OPTS=--exclude=SC2154\n")
            (root / "nested/package.json").write_text(
                json.dumps({"scripts": {"probe": "python3 ../scripts/environment.py"}})
            )
            (scripts / "environment.py").write_text(
                "import os\nassert 'SHELLCHECK_OPTS' not in os.environ\n"
            )
            (root / "text.txt").write_text("hello world\n")
            (scripts / "probe.py").write_text(
                "from pathlib import Path\nimport os, subprocess\n"
                "assert os.environ.get('RUSTUP_TOOLCHAIN') == 'pinned-probe'\n"
                "assert not any(k in os.environ for k in "
                "['SHELLCHECK_OPTS','DPRINT_CONFIG_DISCOVERY','RIPGREP_CONFIG_PATH'])\n"
                "assert 'wrong-tool' not in subprocess.check_output(['rg','--version'],text=True)\n"
                "p=Path('target/probe/runs');p.parent.mkdir(parents=True,exist_ok=True)\n"
                "p.write_text((p.read_text() if p.exists() else '')+'run\\n')\n"
                "subprocess.run(['bun','run','--no-env-file','--cwd','nested','probe'],check=True)\n"
                "for raw in subprocess.check_output(['git','ls-files','-z','*.just','*.gd']).split(b'\\0'):\n"
                "    if raw: assert 'BAD_TRACKED' not in Path(os.fsdecode(raw)).read_text()\n"
                "raise SystemExit(subprocess.call(['typos']))\n"
            )
            (scripts / "runtime.py").write_text(
                "from pathlib import Path\nimport os\n"
                "p=Path(os.environ['PROBE_RUNTIME']);p.write_text((p.read_text() if p.exists() else '')+'probe\\n')\n"
                "print('stable-runtime')\n"
            )
            shadow = base / "shadow"
            shadow.mkdir()
            (shadow / "rg").write_text("#!/bin/sh\necho wrong-tool\n")
            (shadow / "rg").chmod(0o755)
            environment = {
                **os.environ,
                "PATH": str(shadow) + os.pathsep + os.environ["PATH"],
                "MISE_TRUSTED_CONFIG_PATHS": temporary,
                "MISE_ENV": "",
                "MISE_TASK_CACHE_DIR": str(base / "artifacts"),
                "MISE_CACHE_DIR": str(base / "cache"),
                "MISE_STATE_DIR": str(base / "state"),
                "PROBE_RUNTIME": str(base / "runtime-count"),
                "SHELLCHECK_OPTS": "--exclude=SC2154",
                "DPRINT_CONFIG_DISCOVERY": "global",
                "RIPGREP_CONFIG_PATH": "/absent/ambient-config",
                "RUSTUP_TOOLCHAIN": "ambient",
            }

            def git(*args):
                return subprocess.check_output(["git", *args], cwd=root, env=environment, text=True)

            git("init", "-q", "--initial-branch=main")
            git("config", "user.name", "Cache fixture")
            git("config", "user.email", "cache@example.invalid")
            git("add", ".")
            git("-c", "commit.gpgsign=false", "commit", "-qm", "base")

            def invoke(directory=root, task="check:spelling", *, success=True, extra=None):
                result = subprocess.run(
                    ["mise", "-E", "checks", "run", task],
                    cwd=directory,
                    env={**environment, **(extra or {})},
                    text=True,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.STDOUT,
                    timeout=30,
                )
                self.assertEqual(result.returncode == 0, success, result.stdout)
                p = directory / "target/probe/runs"
                return len(p.read_text().splitlines()) if p.exists() else 0

            invoke(task="check:late", success=False)
            self.assertEqual(invoke(), 1)  # Successful dependency survives a later failure.
            self.assertEqual(invoke(), 1)
            (root / "target/ignored.txt").write_text("generated output\n")
            self.assertEqual(invoke(), 1)
            self.assertEqual(invoke(extra={"ImageVersion": "different-image"}), 2)
            self.assertEqual(invoke(), 2)
            self.assertEqual(
                invoke(extra={"MISE_TASK_CACHE": "off", "ImageVersion": "uncached"}), 3
            )
            self.assertEqual(
                invoke(extra={"MISE_TASK_CACHE": "off", "ImageVersion": "uncached"}), 4
            )
            self.assertEqual(invoke(extra={"ImageVersion": "uncached"}), 5)
            self.assertEqual(invoke(), 5)

            # Content changes must invalidate even if size and timestamps are preserved.
            source = root / "text.txt"
            original = source.stat()
            source.write_text("hello there\n")
            os.utime(source, ns=(original.st_atime_ns, original.st_mtime_ns))
            self.assertEqual(invoke(), 6)
            source.write_text("hello world\n")
            os.utime(source, ns=(original.st_atime_ns, original.st_mtime_ns))
            self.assertEqual(invoke(), 6)

            # A native tool override changes identity without editing any source.
            def key(disable=False):
                command = ["mise", "-E", "checks", "run", "--dry-run", "--task-cache-explain-json"]
                result = subprocess.check_output(
                    [*command, "check:spelling"],
                    cwd=root,
                    env={**environment, **({"MISE_DISABLE_TOOLS": "typos"} if disable else {})},
                    text=True,
                )
                return json.loads(result.splitlines()[0])["cache_key"]

            self.assertNotEqual(key(), key(disable=True))
            worktree = base / "worktree"
            git("worktree", "add", "--detach", str(worktree), "HEAD")
            self.assertEqual(invoke(worktree), 0)
            (worktree / "text.txt").write_text("hello there\n")
            self.assertEqual(invoke(worktree), 0)  # The root already checked these bytes.
            (worktree / "text.txt").write_text("hello mate\n")
            self.assertEqual(invoke(worktree), 1)
            (worktree / "text.txt").write_text("hello world\n")
            self.assertEqual(invoke(worktree), 1)
            bad = worktree / "new-directory/untracked.txt"
            bad.parent.mkdir()
            bad.write_text("t" + "eh\n")
            self.assertEqual(invoke(worktree, success=False), 2)
            self.assertEqual(invoke(worktree, success=False), 3)
            bad.unlink()
            self.assertEqual(invoke(worktree), 3)

            # The same bytes acquire a new check when Git starts tracking the file.
            (root / "new.just").write_text("# BAD_TRACKED\n")
            self.assertEqual(invoke(task="check:tracked"), 7)
            git("add", "new.just")
            self.assertEqual(invoke(task="check:tracked", success=False), 8)
            git("reset", "-q", "HEAD", "--", "new.just")
            (root / "new.just").unlink()

            # Fixed source volume: runtime probes remain bounded per invocation.
            fixed = root / "fixed-input"
            fixed.mkdir()
            for index in range(384):
                (fixed / f"source-{index}.txt").write_text("hello world\n")
            counter = Path(environment["PROBE_RUNTIME"])
            before = len(counter.read_text().splitlines())
            self.assertEqual(invoke(task="check:tracked"), 9)
            after = len(counter.read_text().splitlines())
            self.assertEqual(after - before, 1)
            self.assertGreater(after, before)
            shutil.rmtree(fixed)

            # Independent checkout receives only CAS, never task execution state.
            clone = base / "fresh"
            subprocess.run(["git", "clone", "-q", "--no-local", str(root), str(clone)], check=True)
            shutil.copytree(base / "artifacts", base / "portable")
            self.assertEqual(
                invoke(
                    clone,
                    extra={
                        "MISE_TASK_CACHE_DIR": str(base / "portable"),
                        "MISE_STATE_DIR": str(base / "fresh-state"),
                        "MISE_CACHE_DIR": str(base / "fresh-cache"),
                    },
                ),
                0,
            )
