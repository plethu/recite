#!/usr/bin/env bash
# Package the VS Code extension, the Godot addon and the Unity package for a release candidate, the
# engine packages carrying native libraries built for each distribution target.
# Usage: package-integrations.sh LIBRARIES OUTPUT
#   LIBRARIES/<target triple>/ holds that target's recite-godot and recite-ffi libraries.
set -euo pipefail

repo_root="$(git rev-parse --show-toplevel)"
libraries="$(cd "$1" && pwd)"
mkdir -p "$2"
output="$(cd "$2" && pwd)"
version="$(cargo metadata --locked --no-deps --format-version 1 --manifest-path "$repo_root/Cargo.toml" \
  | jq -r '.packages[] | select(.name == "recite") | .version')"
work="$(mktemp -d "${TMPDIR:-/tmp}/recite-integrations.XXXXXX")"
trap 'rm -rf "$work"' EXIT

# The extension finds recite-lsp on the PATH, so one package serves every platform.
(cd "$repo_root/editors/vscode" && bun run package)
mv "$repo_root"/editors/vscode/recite-vscode-*.vsix "$output/"

RECITE_GODOT_LIBRARIES="$libraries" "$repo_root/scripts/engines/package-godot-addon.sh" "$work/godot" >/dev/null
# Fixed timestamps and no extra attributes keep the archive the same for the same inputs.
find "$work/godot/addons" "$work/godot/examples" -exec touch -h -d @0 {} +
(cd "$work/godot" && find addons examples -print | LC_ALL=C sort \
  | zip -X -q -@ "$output/recite-godot-addon-$version.zip")

unity="$(RECITE_UNITY_LIBRARIES="$libraries" CARGO_TARGET_DIR="$work/unity-target" \
  "$repo_root/scripts/engines/unity/build-upm.sh" "$repo_root" | tail -n 1)"
mv "$unity" "$output/"

ls -l "$output"
