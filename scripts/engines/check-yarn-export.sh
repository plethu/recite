#!/usr/bin/env bash
# Checks exported projects with Yarn Spinner's own compiler and markup reader.
set -euo pipefail
repo_root="${1:-$(git rev-parse --show-toplevel)}"
cli="${CARGO_TARGET_DIR:-$repo_root/target}/debug/recite"
(cd "$repo_root" && cargo build --locked --quiet -p recite)
check_dir="$(mktemp -d "${TMPDIR:-/tmp}/recite-yarn-export.XXXXXX")"
trap 'rm -rf "$check_dir"' EXIT
export DOTNET_CLI_HOME="$check_dir/dotnet-home"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_SKIP_FIRST_TIME_EXPERIENCE=1
dotnet build "$repo_root/tests/yarn-export/YarnExport.csproj" -p:RestoreLockedMode=true \
  --artifacts-path "$check_dir/artifacts" --disable-build-servers --nologo -v:quiet
for project in crates/recite-import/tests/fixtures/export fixtures/realistic/v1-pack \
  fixtures/realistic/team-pack fixtures/synthetic/tiny examples/godot/basic-dialogue; do
  output="$check_dir/${project//\//-}"
  "$cli" export "$repo_root/$project" --format yarn --accept-partial --output "$output" \
    2>"$check_dir/export.log" || {
    cat "$check_dir/export.log" >&2
    exit 1
  }
  echo -n "$project: "
  dotnet "$check_dir/artifacts/bin/YarnExport/debug/YarnExport.dll" "$output"/*.yarnproject \
    "$output.transcript"
done
# What the first project plays, which the others are too long to keep. Copy the new file over the
# old one when a difference is meant.
diff -u "$repo_root/tests/yarn-export/transcript.txt" \
  "$check_dir/crates-recite-import-tests-fixtures-export.transcript"
