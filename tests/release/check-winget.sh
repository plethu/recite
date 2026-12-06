#!/usr/bin/env bash
set -euo pipefail

# Release publication writes winget manifests from the release's checksums; this
# checks the generator against winget's pinned JSON schemas, away from any secret.
repo_root="$(git -C "${1:-.}" rev-parse --show-toplevel)"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
printf '%064d  recite-x86_64-pc-windows-msvc.zip\n%064d  recite-lsp-x86_64-pc-windows-msvc.zip\n' 1 2 >"$work/SHA256SUMS"
"$repo_root/scripts/release/winget.sh" manifests 0.2.0 "$work/SHA256SUMS" "$work/out" >/dev/null
"$repo_root/scripts/release/winget.sh" validate "$work/out"
test "$(find "$work/out" -name '*.yaml' | wc -l)" -eq 6
grep -q 'RelativeFilePath: recite.exe' "$work/out/manifests/p/Plethu/Recite/0.2.0/Plethu.Recite.installer.yaml"
grep -q 'InstallerUrl: https://github.com/plethu/recite/releases/download/v0.2.0/recite-lsp-x86_64-pc-windows-msvc.zip' \
  "$work/out/manifests/p/Plethu/ReciteLanguageServer/0.2.0/Plethu.ReciteLanguageServer.installer.yaml"
echo 'winget manifests passed'
