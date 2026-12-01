#!/usr/bin/env bash
# Writes Writer's third-party notices where the installers and Flatpak manifest read them.
set -euo pipefail

repo=$(cd "$(dirname "$0")/../.." && pwd -P)
"$repo/scripts/release/third-party-notices.sh" \
  "$repo/target/notices/recite-writer/THIRD-PARTY-NOTICES.md" \
  "$repo/apps/writer/crates/xilem/Cargo.toml" recite-writer
