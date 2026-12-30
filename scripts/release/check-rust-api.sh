#!/usr/bin/env bash
set -Eeuo pipefail
trap 'exit 2' ERR

previous_series=false
if [[ ${1:-} == --previous-series ]]; then
  previous_series=true
  shift
fi
if [[ $# != 1 || -z "$1" ]]; then
  echo 'Usage: bash scripts/release/check-rust-api.sh BASELINE' >&2
  exit 2
fi

candidate=$(git rev-parse --verify HEAD)
echo "API candidate: $candidate"
if [[ "$1" == initial ]]; then
  release_tags=$(git tag --list 'v[0-9]*')
  if [[ -n "$release_tags" ]]; then
    echo 'A release baseline exists; supply its revision.' >&2
    exit 2
  fi
  echo 'Initial release: no published API baseline; compatibility is unmeasured.'
  exit 0
fi

baseline=$(git rev-parse --verify --end-of-options "$1^{commit}")
# A signed maintenance release can be on a sibling branch of the next minor.
if [[ "$baseline" == "$candidate" ]] || { ! "$previous_series" && ! git merge-base --is-ancestor "$baseline" "$candidate"; }; then
  echo 'API baseline must precede the candidate.' >&2
  exit 2
fi
echo "API baseline: $baseline; candidate: $candidate; additive-only budget"

archive=$(mktemp -d "${TMPDIR:-/tmp}/recite-api-baseline.XXXXXX")
trap 'rm -rf -- "$archive" || exit 2' EXIT
git archive "$baseline" | tar -xf - -C "$archive"

status=0
check_api() {
  local crate="$1" result
  shift
  echo "Checking $crate ($*)"
  # Explicit crate roots avoid duplicate package names in editor-parity fixtures.
  if mise -E release exec -- cargo semver-checks \
    --manifest-path "crates/$crate/Cargo.toml" --baseline-root "$archive/crates/$crate" \
    --release-type minor "$@"; then
    return
  else
    result=$?
  fi
  # The pinned cargo-semver-checks reserves 100 for completed checks with lint violations.
  if ((result == 100)); then
    echo "API incompatibility in $crate ($*)" >&2
    if ((status == 0)); then
      status=100
    fi
  else
    echo "API check error for $crate ($*), exit $result" >&2
    status=2
  fi
}

for crate in core parser compiler runtime build config adapter bevy; do
  check_api "recite-$crate" --default-features
done
check_api recite-config --only-explicit-features
check_api recite-adapter --default-features --features typescript
exit "$status"
