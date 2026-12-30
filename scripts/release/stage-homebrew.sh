#!/usr/bin/env bash
set -euo pipefail

assets="${1:?expected the verified release assets directory}"
tap="${2:?expected a checkout of the Homebrew tap}"
# A rerun for a release with two products must still publish both formulae.
formulas=(recite.rb)
if [[ -f "$assets/recite-lsp.rb" ]] || grep -Fq "  recite-lsp.rb" "$assets/SHA256SUMS"; then
  formulas+=(recite-lsp.rb)
fi
(
  cd "$assets"
  for formula in "${formulas[@]}"; do
    awk -v name="$formula" '$2 == name { print; count++ } END { exit count != 1 }' SHA256SUMS | sha256sum -c -
  done
)
mkdir -p "$tap/Formula"
for formula in "${formulas[@]}"; do
  cp "$assets/$formula" "$tap/Formula/"
done
if [[ ${#formulas[@]} == 1 ]]; then
  rm -f -- "$tap/Formula/recite-lsp.rb"
fi
