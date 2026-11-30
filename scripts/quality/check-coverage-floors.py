#!/usr/bin/env python3
"""Enforce per-package production line-coverage floors from one llvm-cov summary.

A file belongs to the workspace member whose directory most closely contains it, which is how
`cargo llvm-cov report --package` attributes files; reading one summary replaces a report pass per
package.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path


def package_dirs(manifest_path):
    command = ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"]
    if manifest_path:
        command += ["--manifest-path", manifest_path]
    metadata = json.loads(subprocess.run(command, check=True, capture_output=True).stdout)
    return {
        package["name"]: Path(package["manifest_path"]).parent
        for package in metadata["packages"]
        if package["id"] in metadata["workspace_members"]
    }


def owner(filename, dirs):
    path = Path(filename)
    owners = [(len(root.parts), name) for name, root in dirs.items() if path.is_relative_to(root)]
    return max(owners)[1] if owners else None


def line_totals(summary, dirs):
    totals = {name: [0, 0] for name in dirs}
    for file in summary["data"][0]["files"]:
        if (name := owner(file["filename"], dirs)) is not None:
            lines = file["summary"]["lines"]
            totals[name][0] += lines["covered"]
            totals[name][1] += lines["count"]
    return totals


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("summary", type=Path, help="llvm-cov JSON summary for the whole workspace")
    parser.add_argument("floors", nargs="+", metavar="PACKAGE:PERCENT")
    parser.add_argument("--manifest-path")
    parser.add_argument("--output", type=Path, help="write the per-package results as JSON")
    args = parser.parse_args()

    dirs = package_dirs(args.manifest_path)
    totals = line_totals(json.loads(args.summary.read_text()), dirs)
    results, failures = {}, []
    for entry in args.floors:
        name, floor = entry.rsplit(":", 1)
        if name not in totals:
            parser.error(f"{name} is not a workspace member")
        covered, count = totals[name]
        if count == 0:
            failures.append(f"{name}: no production lines were measured")
            continue
        percent = 100 * covered / count
        results[name] = {
            "covered": covered,
            "count": count,
            "percent": percent,
            "floor": float(floor),
        }
        print(f"{name}: {percent:.2f}% of {count} lines (floor {floor}%)")
        if percent < float(floor):
            failures.append(f"{name}: {percent:.2f}% is under the {floor}% floor")
    if args.output:
        args.output.write_text(json.dumps(results, indent=2, sort_keys=True) + "\n")
    if failures:
        print("\n".join(failures), file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
