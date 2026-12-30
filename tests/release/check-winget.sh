#!/usr/bin/env bash
set -euo pipefail

# Release publication writes winget manifests from the release's checksums; this
# checks the generator against winget's pinned JSON schemas, away from any secret.
repo_root="$(git -C "${1:-.}" rev-parse --show-toplevel)"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
winget="$repo_root/scripts/release/winget.sh"
version=0.2.0
cli_dir="manifests/p/Plethu/Recite/$version"
lsp_dir="manifests/p/Plethu/ReciteLanguageServer/$version"
cli_zip=recite-x86_64-pc-windows-msvc.zip
lsp_zip=recite-lsp-x86_64-pc-windows-msvc.zip
cli_sum="$(printf '%064x  %s' 10 "$cli_zip")"
lsp_sum="$(printf '%064x *%s' 11 "$lsp_zip")"
printf '%s\n%064x  recite-x86_64-unknown-linux-gnu.tar.xz\n' "$cli_sum" 12 >"$work/single"
printf '%s\n%s\n' "$lsp_sum" "$cli_sum" >"$work/dual"
printf '%064x  recite-writer-macos-arm64-preview-Recite Writer_aarch64.dmg\n' 13 | tee -a "$work/single" >>"$work/dual"

check_package() {
  local out="$1" dir="$2" identifier="$3" command="$4" zip="$5" hash="$6"
  local base="$out/$dir/$identifier"
  grep -Fxq '# yaml-language-server: $schema=https://aka.ms/winget-manifest.version.1.28.0.schema.json' "$base.yaml"
  grep -Fxq '# yaml-language-server: $schema=https://aka.ms/winget-manifest.defaultLocale.1.28.0.schema.json' "$base.locale.en-US.yaml"
  grep -Fxq '# yaml-language-server: $schema=https://aka.ms/winget-manifest.installer.1.28.0.schema.json' "$base.installer.yaml"
  grep -Fxq "  - RelativeFilePath: $command.exe" "$base.installer.yaml"
  grep -Fxq "    PortableCommandAlias: $command" "$base.installer.yaml"
  grep -Fxq "  InstallerUrl: https://github.com/plethu/recite/releases/download/v$version/$zip" "$base.installer.yaml"
  grep -Fxq "  InstallerSha256: \"$(printf '%064X' "$hash")\"" "$base.installer.yaml"
}

"$winget" manifests "$version" "$work/single" "$work/new" >/dev/null
"$winget" validate "$work/new"
test "$(find "$work/new" -name '*.yaml' | wc -l)" -eq 3
check_package "$work/new" "$cli_dir" Plethu.Recite recite "$cli_zip" 10

"$winget" manifests "$version" "$work/dual" "$work/old" >/dev/null
"$winget" validate "$work/old"
test "$(find "$work/old" -name '*.yaml' | wc -l)" -eq 6
check_package "$work/old" "$cli_dir" Plethu.Recite recite "$cli_zip" 10
check_package "$work/old" "$lsp_dir" Plethu.ReciteLanguageServer recite-lsp "$lsp_zip" 11

mkdir "$work/bin"
cat >"$work/bin/gh" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"$WINGET_GH_LOG"
[[ $# -eq 3 && "$1" == api && "$2" == repos/microsoft/winget-pkgs/contents/* && "$3" == --silent ]]
EOF
chmod +x "$work/bin/gh"
check_submit_selection() {
  local dir
  : >"$work/gh.log"
  PATH="$work/bin:$PATH" WINGET_GH_LOG="$work/gh.log" "$winget" submit "$version" "$work/old" >/dev/null
  for dir in "$@"; do
    printf 'api repos/microsoft/winget-pkgs/contents/%s --silent\n' "$dir"
  done | diff -u - "$work/gh.log"
}
check_submit_selection "$cli_dir" "$lsp_dir"
"$winget" manifests "$version" "$work/single" "$work/old" >/dev/null
test -f "$work/old/$lsp_dir/Plethu.ReciteLanguageServer.installer.yaml"
check_submit_selection "$cli_dir"

reject_checksums() {
  local diagnostic="$1"
  shift
  printf '%s\n' "$@" >"$work/invalid"
  if "$winget" manifests "$version" "$work/invalid" "$work/rejected" >"$work/error" 2>&1; then
    echo "accepted invalid checksums: $*" >&2
    exit 1
  fi
  grep -Fq "$diagnostic" "$work/error"
  test ! -e "$work/rejected"
}
reject_checksums "no checksum for $cli_zip" "$lsp_sum"
reject_checksums "duplicate checksum for $cli_zip" "$cli_sum" "$cli_sum"
reject_checksums "duplicate checksum for $lsp_zip" "$cli_sum" "$lsp_sum" "$lsp_sum"
reject_checksums 'malformed checksum' "abc  $cli_zip"
reject_checksums 'malformed checksum' "$cli_sum" "${lsp_sum/b/z}"
reject_checksums 'malformed checksum' "$cli_sum" "$lsp_sum extra"

echo 'winget manifests passed'
