#!/usr/bin/env bash
# Report the shipped binary's size and enforce the target's recorded ceiling.
set -euo pipefail

if [[ $# != 2 || ! "$1" =~ ^[[:alnum:]_]+(-[[:alnum:]_]+)*$ || -z "$2" ]]; then
  echo 'Usage: check-binary-sizes.sh TARGET RECITE_BINARY' >&2
  exit 2
fi

target="$1"
binary="$2"
case "${binary##*/}" in
  recite | recite.exe) ;;
  *)
    echo "Expected a recite or recite.exe binary: $binary" >&2
    exit 2
    ;;
esac
if [[ ! -f "$binary" ]]; then
  echo "Binary file not found: $binary" >&2
  exit 2
fi

ceilings="$(dirname "$0")/binary-size-ceilings.txt"
size="$(wc -c <"$binary" | tr -d '[:space:]')"
ceiling="$(awk -v target="$target" '$1 == target && $2 == "recite" { print $3 }' "$ceilings")"
printf '### Binary sizes for %s\n\n| Binary | Bytes | Ceiling |\n| --- | ---: | ---: |\n| recite | %s | %s |\n' \
  "$target" "$size" "${ceiling:-none}" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
if [[ -n "$ceiling" ]] && ((size > ceiling)); then
  echo "recite for $target is $size bytes, over its $ceiling-byte ceiling in $ceilings" >&2
  exit 1
fi
