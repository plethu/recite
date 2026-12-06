#!/usr/bin/env bash
set -euo pipefail

repo_root="$(git -C "${1:-.}" rev-parse --show-toplevel)"
gate="$repo_root/scripts/contribution-gate.sh"
fixtures="$repo_root/tests/contribution-gate"
failures=0

while IFS= read -r case_json; do
  [[ -n "$case_json" ]] || continue
  name="$(jq -r .name <<<"$case_json")"
  expected="$(jq -c .expect <<<"$case_json")"
  actual="$(jq -c .input <<<"$case_json" | "$gate" decide)"
  if [[ "$actual" != "$expected" ]]; then
    echo "decision '$name': expected $expected, got $actual" >&2
    failures=$((failures + 1))
  fi
done <"$fixtures/decisions.jsonl"

while IFS=$'\t' read -r expected title body; do
  [[ -z "$expected" || "$expected" == \#* ]] && continue
  actual="$(jq -n -c --arg title "$title" --arg body "$(printf '%b' "$body")" '{title: $title, body: $body}' | "$gate" links)"
  if [[ "$actual" != "$expected" ]]; then
    echo "links '$title' / '$body': expected $expected, got $actual" >&2
    failures=$((failures + 1))
  fi
done <"$fixtures/links.tsv"

# Every login the gate exempts must be an exact GitHub login.
while IFS= read -r login; do
  [[ "$login" =~ ^(#|$) ]] && continue
  if [[ ! "$login" =~ ^[A-Za-z0-9](-?[A-Za-z0-9])*(\[bot\])?$ ]]; then
    echo "maintainers.txt has a malformed login: $login" >&2
    failures=$((failures + 1))
  fi
done <"$repo_root/.github/maintainers.txt"

if ((failures > 0)); then
  echo "contribution gate fixtures failed: $failures" >&2
  exit 1
fi
echo 'contribution gate fixtures passed'
