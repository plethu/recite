#!/usr/bin/env bash
# Downloads a pinned file, retrying interrupted transfers. FILE only appears once its checksum matches.
set -euo pipefail

if (($# != 3)); then
  echo "Usage: scripts/download.sh URL SHA256 FILE" >&2
  exit 2
fi
url="$1"
expected="$2"
file="$3"
partial="$file.partial"
trap 'rm -f "$partial"' EXIT

# curl doubles its wait after each attempt, from one second.
curl --fail --location --silent --show-error \
  --connect-timeout 30 --speed-limit 1024 --speed-time 60 \
  --retry 7 --retry-all-errors --output "$partial" "$url"

if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum <"$partial")"
else
  actual="$(shasum -a 256 <"$partial")"
fi
actual="${actual%% *}"
if [[ "$actual" != "$expected" ]]; then
  echo "checksum mismatch for $url: expected $expected, got $actual" >&2
  exit 1
fi
mv "$partial" "$file"
