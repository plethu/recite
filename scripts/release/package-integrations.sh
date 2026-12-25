#!/usr/bin/env bash
# Package the VS Code extension, the Godot addon, the Unity package and the npm runtime for a release
# candidate, the engine packages carrying native libraries built for each distribution target.
# Usage: package-integrations.sh LIBRARIES OUTPUT
#   LIBRARIES/<target triple>/ holds the libraries build-engine-libraries.sh wrote for that target;
#   macOS has one universal-apple-darwin directory.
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
(cd "$repo_root/editors/vscode" && bun run package:check)
mv "$repo_root"/editors/vscode/recite-vscode-*.vsix "$output/"

RECITE_GODOT_LIBRARIES="$libraries" "$repo_root/scripts/engines/package-godot-addon.sh" "$work/godot" >/dev/null
# Fixed timestamps and no extra attributes keep the archive the same for the same inputs.
find "$work/godot/addons" "$work/godot/examples" -exec touch -h -d @0 {} +
(cd "$work/godot" && find addons examples -print | LC_ALL=C sort \
  | zip -X -q -@ "$output/recite-godot-addon-$version.zip")

unity="$(RECITE_UNITY_LIBRARIES="$libraries" CARGO_TARGET_DIR="$work/unity-target" \
  "$repo_root/scripts/engines/unity/build-upm.sh" "$repo_root" | tail -n 1)"
mv "$unity" "$output/"

# Every platform must be present: Linux x86_64 and Arm64, universal macOS and Windows for Godot;
# Unity has no Linux Arm64 Editor.
godot_entries="$(unzip -p "$output/recite-godot-addon-$version.zip" addons/recite/recite.gdextension \
  | grep -c '^[a-z]*\.release')"
unity_plugins="$(tar -tzf "$output/$(basename "$unity")" | grep -Ec '^package/Runtime/Plugins/.+\.(so|dylib|dll)$')"
if [[ "$godot_entries" -ne 4 || "$unity_plugins" -ne 3 ]]; then
  echo "Expected 4 Godot release entries and 3 Unity plugins, found $godot_entries and $unity_plugins" >&2
  exit 1
fi
# The npm runtime carries its own WebAssembly, so one package serves every platform.
npm_package="$repo_root/crates/recite-wasm/package"
(cd "$repo_root" && just wasm setup && just wasm build)
cp "$repo_root/LICENSE-MIT" "$repo_root/LICENSE-APACHE" "$npm_package/"
npm_tarball="$(cd "$npm_package" && npm pack --silent --pack-destination "$output")"
npm_files="$(tar -tzf "$output/$npm_tarball" | LC_ALL=C sort | tr '\n' ' ')"
expected_npm_files="package/LICENSE-APACHE package/LICENSE-MIT package/README.md package/dist/calls.d.ts package/dist/calls.js package/dist/index.d.ts package/dist/index.js package/dist/recite_wasm.d.ts package/dist/recite_wasm.js package/dist/recite_wasm_bg.wasm package/dist/recite_wasm_bg.wasm.d.ts package/dist/session.d.ts package/dist/session.js package/package.json "
if [[ "$npm_tarball" != "plethu-recite-runtime-$version.tgz" || "$npm_files" != "$expected_npm_files" ]]; then
  echo "Unexpected npm package $npm_tarball holding: $npm_files" >&2
  exit 1
fi

ls -l "$output"
