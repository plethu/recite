#!/usr/bin/env bash
# Writes the licence notices for one package's normal dependency graph with default features.
# Usage: third-party-notices.sh OUTPUT MANIFEST NAME
set -euo pipefail

output="$1"
manifest="$2"
name="$3"
repo_root="$(git rev-parse --show-toplevel)"
mkdir -p "$(dirname "$output")"
cargo about generate --locked --fail --manifest-path "$manifest" --config "$repo_root/about.toml" \
  --name "$name" --output-file "$output" "$repo_root/about.hbs"
test -s "$output"
