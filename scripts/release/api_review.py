"""Inspect PR objects and review metadata without running contributor code."""

import argparse
import json
import re
import subprocess
import sys

# The trusted job reads these paths from Git objects, including deletions and renames.
POLICY = (
    ".github/workflows/ci.yml",
    ".github/workflows/trusted-policy.yml",
    ".github/workflows/release.yml",
    ".config/mise/config.release.toml",
    ".config/mise/config.toml",
    ".config/just/release.just",
    "scripts/check-trusted-pr-policy.sh",
    "scripts/ci/ci-scope.py",
    "scripts/ci/ci_scope_*.py",
    "scripts/ci/check-ci-results.py",
    "scripts/release/api*",
    "scripts/release/check-*api*",
    "tests/release/api-consumers",
)


def migration(base, head):
    diff = subprocess.check_output(
        ["git", "diff", "--no-ext-diff", "--no-textconv", "-U0", base, head, "--", "CHANGELOG.md"],
        text=True,
    )
    return re.search(r"^\+- \*\*Breaking in (\d+)\.(\d+)\.0\.\*\* [^\s].+", diff, re.MULTILINE)


def reviewed(repository, number, head, same_repository):
    def api(path):
        return json.loads(subprocess.check_output(["gh", "api", f"repos/{repository}/{path}"]))

    owner = repository.split("/")[0]
    if same_repository:
        commit = api(f"commits/{head}")
        signer = commit.get("committer") or {}
        if (
            commit["sha"] == head
            and signer.get("login") == owner
            and commit["commit"]["verification"]["verified"] is True
        ):
            return True
    pages = json.loads(
        subprocess.check_output(
            [
                "gh",
                "api",
                "--paginate",
                "--slurp",
                f"repos/{repository}/pulls/{number}/reviews?per_page=100",
            ]
        )
    )
    decisions = [
        review["state"]
        for page in pages
        for review in page
        if review["user"]["login"] == owner
        and review["commit_id"] == head
        and review["state"] != "COMMENTED"
    ]
    return bool(decisions and decisions[-1] == "APPROVED")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repository")
    parser.add_argument("number")
    parser.add_argument("base")
    parser.add_argument("head")
    parser.add_argument("fork", choices=("0", "1"))
    args = parser.parse_args()
    common = subprocess.check_output(["git", "merge-base", args.base, args.head], text=True).strip()
    paths = subprocess.check_output(
        ["git", "diff", "--name-only", "--no-renames", common, args.head, "--", *POLICY]
    )
    if (paths or migration(common, args.head)) and not reviewed(
        args.repository, args.number, args.head, args.fork == "0"
    ):
        sys.exit("API policy edits and breaking migrations need maintainer approval of this head")


if __name__ == "__main__":
    main()
