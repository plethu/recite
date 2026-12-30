#!/usr/bin/env bash
set -euo pipefail

stage="$(git rev-parse --show-toplevel)/scripts/release/stage-homebrew.sh"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/assets"
cd "$work/assets"
echo cli >recite.rb
echo server >recite-lsp.rb
sha256sum recite.rb recite-lsp.rb >SHA256SUMS
"$stage" . ../tap
cmp recite.rb ../tap/Formula/recite.rb
cmp recite-lsp.rb ../tap/Formula/recite-lsp.rb
touch ../tap/Formula/other.rb

rm recite-lsp.rb
echo unified >recite.rb
if "$stage" . ../tap; then
  echo 'accepted a damaged formula' >&2
  exit 1
fi
test -f ../tap/Formula/recite-lsp.rb
grep -Fxq cli ../tap/Formula/recite.rb

sha256sum recite.rb >SHA256SUMS
"$stage" . ../tap
"$stage" . ../tap
cmp recite.rb ../tap/Formula/recite.rb
test ! -e ../tap/Formula/recite-lsp.rb
test -f ../tap/Formula/other.rb
