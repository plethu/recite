#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage:
  publish-crates.sh plan              Print the publishable crates in dependency order
  publish-crates.sh publish VERSION   Publish them to crates.io (needs CARGO_REGISTRY_TOKEN)

Publishes every workspace crate whose manifest allows crates.io, after the
workspace crates it depends on. A version crates.io already has is skipped, so
a run stopped by a failure can simply be repeated. When crates.io's limit on new
crates is reached, it waits until the time crates.io gives and continues. Every
crate must carry VERSION, apart from recite-ffi, which has its own version line.
EOF
}

user_agent='recite-release (https://github.com/plethu/recite)'

plan() {
  cargo metadata --locked --no-deps --format-version 1 | jq -r '
    [.packages[] | select(.publish == null)
      | {name, version,
         # A dev-dependency with a version stays in the published manifest, so it must
         # be on crates.io first; a path-only one is dropped when packaging.
         deps: [.dependencies[] | select(.path != null and (.kind != "dev" or .req != "*")) | .name]}] as $pkgs
    | ($pkgs | map(.name)) as $names
    | {done: [], left: $pkgs}
    | until(.left | length == 0;
        .done as $done
        | ([.left[] | select(all(.deps[] | select(IN($names[])); IN($done[])))] | map(.name) | sort) as $ready
        | if ($ready | length) == 0 then error("dependency cycle among: \(.left | map(.name))") else . end
        | .done += $ready
        | .left |= map(select(.name | IN($ready[]) | not)))
    | .done as $order
    | $order[] as $name | $pkgs[] | select(.name == $name) | "\(.name) \(.version)"'
}

on_crates_io() {
  local status
  status="$(curl -sS -o /dev/null -w '%{http_code}' -A "$user_agent" "https://crates.io/api/v1/crates/$1/$2")"
  case "$status" in
    200) return 0 ;;
    404) return 1 ;;
    *)
      echo "crates.io answered $status for $1 $2" >&2
      exit 1
      ;;
  esac
}

# crates.io names the time a rate-limited upload may retry; fall back to ten minutes.
retry_delay() {
  local after
  after="$(grep -oE 'try again after [^.]*(GMT|UTC)' <<<"$1" | sed 's/^try again after //' | head -n 1)"
  if [[ -n "$after" ]] && retry_at="$(date -u -d "$after" +%s 2>/dev/null)"; then
    echo $((retry_at - $(date -u +%s) + 30))
  else
    echo 600
  fi
}

publish() {
  local expected="$1" rows name version output delay
  test -n "${CARGO_REGISTRY_TOKEN:-}" || {
    echo 'CARGO_REGISTRY_TOKEN is required' >&2
    exit 2
  }
  # Plan completely before publishing anything, so a planning failure stops the run.
  rows="$(plan)"
  while read -r name version; do
    if [[ "$version" != "$expected" && "$name" != recite-ffi ]]; then
      echo "$name is $version, not the release version $expected" >&2
      exit 1
    fi
  done <<<"$rows"
  while read -r name version; do
    if on_crates_io "$name" "$version"; then
      echo "$name $version is already on crates.io"
      continue
    fi
    while true; do
      if output="$(cargo publish --locked -p "$name" 2>&1)"; then
        echo "published $name $version"
        break
      fi
      if grep -qiE 'too many|rate limit|status 429' <<<"$output"; then
        delay="$(retry_delay "$output")"
        ((delay > 0)) || delay=30
        echo "crates.io rate limit reached at $name; waiting ${delay}s"
        sleep "$delay"
      elif on_crates_io "$name" "$version"; then
        # The upload landed but cargo's wait for the index did not finish.
        echo "published $name $version (index confirmed separately)"
        break
      else
        printf '%s\n' "$output" >&2
        exit 1
      fi
    done
  done <<<"$rows"
}

case "${1:-}" in
  plan) plan ;;
  publish)
    [[ $# -eq 2 ]] || {
      usage >&2
      exit 2
    }
    publish "$2"
    ;;
  -h | --help | help) usage ;;
  *)
    usage >&2
    exit 2
    ;;
esac
