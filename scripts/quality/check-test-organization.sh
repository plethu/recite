#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage:
  check-test-organization.sh [repo-root]

Checks Recite Rust test layout conventions:
  - production source may conditionally declare only external `mod tests;`
    sidecars, optionally with `pub(super)` or `pub(crate)` visibility;
  - private source-side tests must live in module-local `tests.rs` sidecars;
  - Zed extension source follows the same sidecar rule under `editors/zed/src/`;
  - source-side `*_test.rs` and `*_tests.rs` files are not allowed;
  - crate behavior tests should live under `crates/<crate>/tests/`.

The check reads tracked files and unignored local additions from git so ignored
build output does not affect PR gates.
EOF
}

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" || "${1:-}" == "help" ]]; then
  usage
  exit 0
fi

input_root="${1:-}"
if [[ -n "$input_root" ]]; then
  if ! repo_root="$(git -C "$input_root" rev-parse --show-toplevel 2>/dev/null)"; then
    echo "repo root is not a git checkout: $input_root" >&2
    exit 2
  fi
else
  if ! repo_root="$(git rev-parse --show-toplevel 2>/dev/null)"; then
    echo "unable to resolve git repo root from current directory" >&2
    exit 2
  fi
fi

failures=0

fail() {
  echo "$*" >&2
  failures=$((failures + 1))
}

while IFS= read -r file; do
  [[ -f "$repo_root/$file" ]] || continue

  basename="${file##*/}"
  if [[ "$basename" == *_test.rs || ("$basename" == *_tests.rs && "$basename" != "tests.rs") ]]; then
    fail "${file}: source-side test files must be named tests.rs"
  fi

  if [[ "$basename" != "tests.rs" ]]; then
    while IFS= read -r match; do
      fail "${match}: #[test] belongs in tests.rs or crates/<crate>/tests/"
    done < <(grep -Hn '#\[test\]' "$repo_root/$file" || true)
  fi

  while IFS= read -r match; do
    fail "${match}: inline mod tests blocks are not allowed; use #[cfg(test)] mod tests;"
  done < <(grep -HnE '^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?mod tests[[:space:]]*\{' "$repo_root/$file" || true)

  while IFS= read -r match; do
    fail "$match"
  done < <(
    awk '
      /^[[:space:]]*#\[cfg\(test\)\][[:space:]]*$/ {
        line = NR
        if ((getline next_line) <= 0 || next_line !~ /^[[:space:]]*(pub\((crate|super)\)[[:space:]]+)?mod tests;[[:space:]]*$/) {
          printf "%s:%d: #[cfg(test)] is only allowed before an external tests sidecar declaration\n", FILENAME, line
        }
      }
    ' "$repo_root/$file"
  )
done < <(
  git -C "$repo_root" ls-files --cached --others --exclude-standard -- \
    'crates/*/src/*.rs' \
    'crates/*/src/**/*.rs' \
    'editors/zed/src/*.rs' \
    'editors/zed/src/**/*.rs' \
    'apps/*/crates/*/src/*.rs' \
    'apps/*/crates/*/src/**/*.rs' \
    'tools/*/src/*.rs' \
    'tools/*/src/**/*.rs'
)

# Crates that build their integration tests as one binary set `autotests = false`,
# so a test file that is neither a module of it nor its own target never runs.
while IFS= read -r root; do
  crate="${root%/tests/integration.rs}"
  while IFS= read -r file; do
    name="${file##*/}"
    [[ "$name" == integration.rs ]] && continue
    if ! grep -Fqx "#[path = \"${name}\"]" "$repo_root/$root" \
      && ! grep -Fqx "path = \"tests/${name}\"" "$repo_root/$crate/Cargo.toml"; then
      fail "${file}: add it as a module of ${root} or as its own [[test]] target"
    fi
  done < <(git -C "$repo_root" ls-files --cached --others --exclude-standard -- "$crate/tests/*.rs" | grep -v '/tests/.*/')
done < <(
  git -C "$repo_root" ls-files --cached --others --exclude-standard -- \
    'crates/*/tests/integration.rs' \
    'apps/*/crates/*/tests/integration.rs' \
    'tools/*/tests/integration.rs'
)

if ((failures > 0)); then
  echo
  echo "Found ${failures} Recite test organization violation(s)." >&2
  exit 1
fi

echo "Recite test organization check passed."
