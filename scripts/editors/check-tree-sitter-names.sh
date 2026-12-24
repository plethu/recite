#!/usr/bin/env bash
set -euo pipefail

repo_root="$(git -C "${1:-.}" rev-parse --show-toplevel)"
grammar_dir="$repo_root/editors/recite-tree-sitter"
if [[ -z "${XDG_CACHE_HOME:-}" ]]; then
  export XDG_CACHE_HOME="$repo_root/target/tree-sitter-cache"
fi

scratch="$(mktemp -d "${TMPDIR:-/tmp}/recite-tree-sitter-names.XXXXXX")"
cleanup() { rm -rf "$scratch"; }
trap cleanup EXIT

echo "== names in any script =="
names_fixture="$repo_root/fixtures/editor-parity/names.json"
names_source="$scratch/names.recite"
names_output="$scratch/names.captures"
jq -r '
  ":: start default",
  (.names[] | ":if \(.)()", "  > @a", "    Hello, {\(.)}."),
  "> @b",
  (.tags[] | "  [\(.)]Wait[/\(.)]."),
  (.text[] | "  He wrote \(.).")
' "$names_fixture" >"$names_source"
(
  cd "$grammar_dir"
  tree-sitter query --grammar-path . --captures queries/highlights.scm "$names_source"
) >"$names_output"
captured() { sed -n "s/.* - $1, start: .*, text: \`\(.*\)\`$/\1/p" "$names_output"; }
diff -u <(jq -r '.names[]' "$names_fixture") <(captured function.call)
diff -u <(jq -r '.names[]' "$names_fixture") <(captured variable.parameter)
diff -u <(jq -r '.tags[] | ., .' "$names_fixture") <(captured tag)
