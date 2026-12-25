#!/usr/bin/env bash
# Checks exported stories with Tweego, the Twee compiler.
set -euo pipefail
repo_root="${1:-$(git rev-parse --show-toplevel)}"
cli="${CARGO_TARGET_DIR:-$repo_root/target}/debug/recite"
(cd "$repo_root" && cargo build --locked --quiet -p recite)
check_dir="$(mktemp -d "${TMPDIR:-/tmp}/recite-twee-export.XXXXXX")"
trap 'rm -rf "$check_dir"' EXIT
"$repo_root/scripts/download.sh" \
  https://github.com/tmedwards/tweego/releases/download/v2.1.1/tweego-2.1.1-linux-x64.zip \
  2ed11c3aa66c88ec5382b51061c7782152632b88916777428ab57a66feb7e5aa "$check_dir/tweego.zip"
unzip -q "$check_dir/tweego.zip" -d "$check_dir/tweego"
chmod +x "$check_dir/tweego/tweego"
export TWEEGO_PATH="$check_dir/tweego/storyformats"
for project in crates/recite-import/tests/fixtures/export fixtures/realistic/v1-pack \
  fixtures/realistic/team-pack fixtures/synthetic/tiny examples/godot/basic-dialogue; do
  output="$check_dir/${project//\//-}"
  "$cli" export "$repo_root/$project" --format twee --accept-partial --output "$output" \
    2>"$check_dir/export.log" || {
    cat "$check_dir/export.log" >&2
    exit 1
  }
  for story in "$output"/*.twee; do
    "$check_dir/tweego/tweego" --archive-twine2 --output "$story.html" "$story" 2>"$story.log"
    # Tweego reports problems here, and still succeeds.
    if [[ -s "$story.log" ]]; then
      cat "$story.log" >&2
      exit 1
    fi
    python3 -I "$repo_root/scripts/engines/check_twee_story.py" "$story.html"
  done
done
