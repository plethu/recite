"""Keep the development comparison separate from the signed patch baseline."""

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

from api_review import migration

VERSION = r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"
REPO = "plethu/recite"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def commit(revision):
    return git("rev-parse", "--verify", "--end-of-options", f"{revision}^{{commit}}")


def ancestor(base, head):
    subprocess.run(["git", "merge-base", "--is-ancestor", base, head], check=True)


def stable_tags():
    tags = {}
    for tag in git("tag", "--list", "v*").splitlines():
        if match := re.fullmatch("v" + VERSION, tag):
            tags[tuple(map(int, match.groups()))] = tag
    return tags


def api(path):
    return json.loads(subprocess.check_output(["gh", "api", f"repos/{REPO}/git/{path}"]))


def verify(tag):
    oid = git("rev-parse", "--verify", f"refs/tags/{tag}^{{tag}}")
    target = commit(f"refs/tags/{tag}")
    remote = api(f"ref/tags/{tag}")["object"]
    signed = api(f"tags/{oid}")
    if not (
        remote["sha"] == oid
        and remote["type"] == "tag"
        and signed["verification"]["verified"] is True
        and signed["tag"] == tag
        and signed["object"]["type"] == "commit"
        and signed["object"]["sha"] == target
    ):
        raise ValueError(f"{tag} does not match a verified annotated release tag")
    return target


def maintenance(branch, base):
    if branch == "main":
        return ""
    if not (match := re.fullmatch(r"release/v(0|[1-9][0-9]*)-(0|[1-9][0-9]*)", branch)):
        raise ValueError(f"unexpected PR target {branch}")
    series = tuple(map(int, match.groups()))
    tags = stable_tags()
    releases = [key for key in tags if key[:2] == series]
    if not releases:
        raise ValueError(f"no stable tag on {branch}")
    tag = tags[max(releases)]
    ancestor(verify(tag), base)
    return tag


def confirm_migration(issue, version, accepted):
    if not re.fullmatch(r"[1-9][0-9]*", issue):
        raise ValueError("a changed minor baseline needs a release issue with migration notes")
    record = json.loads(subprocess.check_output(["gh", "api", f"repos/{REPO}/issues/{issue}"]))
    notes = record.get("body") or ""
    if (
        "pull_request" in record
        or record["user"]["login"] != REPO.split("/")[0]
        or f"API baseline for {version}: {accepted}" not in notes.splitlines()
        or not re.search(r"^## Migration\s*\n(?!#)\S", notes, re.MULTILINE)
    ):
        raise ValueError("release issue lacks maintainer acceptance or migration notes")


def candidate(version, baseline, head, issue):
    if not (match := re.fullmatch(VERSION + r"(?:-(?:alpha|beta|rc)\.[1-9][0-9]*)?", version)):
        raise ValueError("invalid candidate version")
    if not re.fullmatch(r"[0-9a-f]{40}", head) or commit(head) != head:
        raise ValueError("expected a full candidate commit")
    number = tuple(map(int, match.groups()))
    tags = stable_tags()
    if not tags:
        if baseline != "initial":
            raise ValueError("no stable release exists")
        return "", "", "initial"
    same = [key for key in tags if key[:2] == number[:2]]
    if same:
        latest = max(same)
        if number <= latest:
            raise ValueError("candidate must follow the latest release in its series")
    else:
        latest = max(tags)
        if number[2] or number < latest:
            raise ValueError("no stable baseline for that patch series")
    tag = tags[latest]
    released = verify(tag)
    accepted = commit(baseline)
    ancestor(accepted, head)
    if head == accepted:
        raise ValueError("a candidate cannot be its own API baseline")
    if same:
        if accepted != released:
            raise ValueError(f"patch must compare with {tag} ({released})")
        return tag, "", released
    if accepted != released:
        confirm_migration(issue, version, accepted)
    return "", tag if accepted != released else "", accepted


def output(**values):
    with Path(os.environ["GITHUB_OUTPUT"]).open("a") as stream:
        for name, value in values.items():
            print(f"{name}={value}", file=stream)


def compare(base, *, cumulative=False):
    args = ["bash", str(Path(__file__).with_name("check-rust-api.sh"))]
    if cumulative and base.startswith("refs/tags/"):
        args.append("--previous-series")
    result = subprocess.run([*args, base])
    if result.returncode == 100 and cumulative:
        print("Breaking differences from the previous series recorded for review.", flush=True)
    elif result.returncode:
        raise ValueError(f"Rust API comparison failed against {base}")


def consumers(base, patch_tag):
    script = Path(__file__).with_name("check-api-consumers.py")
    args = [sys.executable, str(script), base]
    if patch_tag:
        args.extend(["--patch", patch_tag.removeprefix("v")])
    subprocess.run(args, check=True)


def pr_check(base, patch_tag):
    if not re.fullmatch(r"[a-f0-9]{40}", base):
        raise ValueError("missing PR base commit")
    ancestor(base, "HEAD")
    notice = migration(base, "HEAD") if not patch_tag else None
    if notice:
        series = tuple(map(int, notice.groups()))
        if series <= max(stable_tags())[:2]:
            raise ValueError("breaking changes must target a new series")
        print(f"Review required for migration to {series[0]}.{series[1]}.0", flush=True)
    compare(base, cumulative=notice is not None)
    if patch_tag:
        released = commit(f"refs/tags/{patch_tag}")
        if base != released:
            compare(released)
    consumers(base, patch_tag)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(required=True, dest="mode")
    pr = modes.add_parser("pr-baseline")
    pr.add_argument("--base", required=True)
    pr.add_argument("--branch", required=True)
    check = modes.add_parser("pr-check")
    check.add_argument("--base", required=True)
    check.add_argument("--patch-tag", required=True)
    release = modes.add_parser("candidate-baseline")
    release.add_argument("--version", required=True)
    release.add_argument("--commit", required=True)
    release.add_argument("--baseline", required=True)
    release.add_argument("--issue", default="")
    evidence = modes.add_parser("candidate-evidence")
    evidence.add_argument("--accepted", required=True)
    evidence.add_argument("--patch-tag", required=True)
    evidence.add_argument("--previous", required=True)
    args = parser.parse_args()
    if args.mode == "pr-baseline":
        output(patch_tag=maintenance(args.branch, args.base))
    elif args.mode == "pr-check":
        pr_check(args.base, args.patch_tag)
    elif args.mode == "candidate-baseline":
        patch, previous, accepted = candidate(args.version, args.baseline, args.commit, args.issue)
        output(patch_tag=patch, previous=previous, accepted=accepted)
    elif args.accepted != "initial":
        if args.previous:
            compare(f"refs/tags/{args.previous}", cumulative=True)
        consumers(args.accepted, args.patch_tag)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(f"API policy failed: {error}")
