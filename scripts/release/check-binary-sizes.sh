#!/usr/bin/env bash
# Report the CLI and LSP binary sizes for one target, and fail if one exceeds its recorded ceiling.
# Usage: check-binary-sizes.sh TARGET CLI_BINARY LSP_BINARY
set -euo pipefail

target="$1"
ceilings="$(dirname "$0")/binary-size-ceilings.txt"
status=0
report="| Binary | Bytes | Ceiling |\n| --- | ---: | ---: |\n"
for binary in "$2" "$3"; do
  name="$(basename "$binary" .exe)"
  size="$(wc -c < "$binary" | tr -d ' ')"
  ceiling="$(awk -v target="$target" -v name="$name" '$1 == target && $2 == name { print $3 }' "$ceilings")"
  report+="| $name | $size | ${ceiling:-none} |\n"
  if [[ -n "$ceiling" ]] && (( size > ceiling )); then
    echo "$name for $target is $size bytes, over its $ceiling-byte ceiling in $ceilings" >&2
    status=1
  fi
done
printf "### Binary sizes for %s\n\n$report" "$target" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
exit "$status"
