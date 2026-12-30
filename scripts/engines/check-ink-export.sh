#!/usr/bin/env bash
# Checks exported projects, and the stories that the import's tests play, with Ink's own compiler and
# runtime.
set -euo pipefail
repo_root="${1:-$(git rev-parse --show-toplevel)}"
cli="${CARGO_TARGET_DIR:-$repo_root/target}/debug/recite"
(cd "$repo_root" && cargo build --locked --quiet -p recite)
check_dir="$(mktemp -d "${TMPDIR:-/tmp}/recite-ink-export.XXXXXX")"
trap 'rm -rf "$check_dir"' EXIT
export DOTNET_CLI_HOME="$check_dir/dotnet-home"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_SKIP_FIRST_TIME_EXPERIENCE=1
"$repo_root/scripts/download.sh" \
  https://github.com/inkle/ink/releases/download/v1.2.1/inklecate_linux.zip \
  1997ff5bca618c90003ecd5fecb286e7468abb955005a2a185042949642f8fb5 "$check_dir/ink.zip"
unzip -q "$check_dir/ink.zip" ink_compiler.dll ink-engine-runtime.dll -d "$check_dir/ink"
dotnet build "$repo_root/tests/ink-export/InkExport.csproj" -p:InkFolder="$check_dir/ink" \
  --artifacts-path "$check_dir/artifacts" --disable-build-servers --nologo -v:quiet
for project in crates/recite-import/tests/fixtures/export fixtures/realistic/v1-pack \
  fixtures/realistic/team-pack fixtures/synthetic/tiny examples/godot/basic-dialogue; do
  output="$check_dir/${project//\//-}"
  "$cli" export "$repo_root/$project" --to ink --accept-partial --output "$output" \
    2>"$check_dir/export.log" || {
    cat "$check_dir/export.log" >&2
    exit 1
  }
  echo -n "$project: "
  dotnet "$check_dir/artifacts/bin/InkExport/debug/InkExport.dll" "$output/main.ink" \
    "$output.transcript"
done
# What the first project plays, which the others are too long to keep. Copy the new file over the
# old one when a difference is meant.
diff -u "$repo_root/tests/ink-export/transcript.txt" \
  "$check_dir/crates-recite-import-tests-fixtures-export.transcript"

# The stories that the import's tests play, which have to match what Ink plays.
stories="crates/recite-import/tests/fixtures/ink"
mkdir "$check_dir/played"
dotnet "$check_dir/artifacts/bin/InkExport/debug/InkExport.dll" --stories "$repo_root/$stories" \
  "$check_dir/played"
for transcript in "$repo_root/$stories"/*.txt; do
  # Locked rows and effect requests describe the Recite side of the import.
  diff -u --label "$transcript" <(sed '/^LOCKED /d; /^EFFECT /d; /^ECHO /d' "$transcript") \
    "$check_dir/played/${transcript##*/}"
done

# The code that --game writes, compiled as Unity would and used by a small game.
exported="$check_dir/exported-game"
"$cli" export "$repo_root/crates/recite-import/tests/fixtures/export" --to ink --game unity \
  --accept-partial --output "$exported" 2>"$check_dir/export.log" || {
  cat "$check_dir/export.log" >&2
  exit 1
}
dotnet build "$repo_root/tests/exported-game/ink/InkGame.csproj" -p:InkFolder="$check_dir/ink" \
  -p:ExportFolder="$exported" --artifacts-path "$check_dir/game" --disable-build-servers --nologo \
  -v:quiet
dotnet "$check_dir/game/bin/InkGame/debug/InkGame.dll" "$exported/main.ink" "$exported/transcript.txt"
diff -u "$repo_root/tests/exported-game/ink/transcript.txt" "$exported/transcript.txt"
