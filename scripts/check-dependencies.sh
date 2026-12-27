#!/usr/bin/env bash
set -euo pipefail

repo_root="$(git rev-parse --show-toplevel)"
if ! command -v cargo-deny >/dev/null 2>&1; then
  echo "missing required tool: cargo-deny; run mise install" >&2
  exit 2
fi
cd "$repo_root"
cargo deny --locked --all-features \
  check --allow advisory-not-detected advisories bans licenses sources
cargo deny --locked --manifest-path editors/zed/Cargo.toml --all-features \
  check --allow advisory-not-detected advisories bans licenses sources
# Writer locks every crate that the shared config's advisory ignores name, so this run fails when one
# stops matching. The other runs allow unmatched ignores.
cargo deny --locked --manifest-path apps/writer/Cargo.toml --all-features check advisories bans licenses sources
cargo deny --locked --manifest-path fuzz/Cargo.toml --all-features \
  check --allow advisory-not-detected advisories bans licenses sources
cargo deny --locked --manifest-path examples/bevy/visual-dialogue/Cargo.toml --all-features \
  check --allow advisory-not-detected advisories bans licenses sources
