#!/usr/bin/env bash
# The current Rust harness drives both revisions; Gungraun owns measurement and budgets.
set -euo pipefail
if [[ $# -lt 1 || $# -gt 3 ]]; then
  echo 'Usage: check-workflow-performance.sh BASE_COMMIT [pr|full|workflows|writer|authoring] [OUTPUT_DIRECTORY]' >&2
  exit 2
fi
scope="${2:-pr}"
# CI runs these as two jobs, so between them they must name every bench target.
workflows=(workflows writer bound_text prose)
authoring=(authoring)
case "$scope" in
  pr)
    fixtures=small,realistic:v1-pack
    parameters=(small realistic)
    benches=("${workflows[@]}" "${authoring[@]}")
    ;;
  workflows)
    fixtures=small,realistic:v1-pack
    parameters=(small realistic)
    benches=("${workflows[@]}")
    ;;
  full)
    fixtures=small,medium,realistic:v1-pack
    parameters=(small realistic medium)
    benches=("${workflows[@]}" "${authoring[@]}")
    ;;
  writer)
    fixtures=small,realistic:v1-pack
    parameters=()
    benches=(writer)
    ;;
  authoring)
    fixtures=small
    parameters=()
    benches=("${authoring[@]}")
    ;;
  *)
    echo 'Expected pr, full, workflows, writer, or authoring scope' >&2
    exit 2
    ;;
esac
repo_root="$(git rev-parse --show-toplevel)"
cd "$repo_root"
base="$(git rev-parse --verify "${1}^{commit}")"
output="${3:-$repo_root/target/workflow-performance-$scope}"
[[ ! -e "$output" ]] || {
  echo 'Choose a fresh evidence directory' >&2
  exit 2
}
mkdir -p "$output/evidence"
output="$(cd "$output" && pwd)"
evidence="$output/evidence"
selected() { [[ " ${benches[*]} " == *" $1 "* ]]; }
if [[ "$scope" != writer ]]; then
  cargo metadata --locked --no-deps --format-version 1 >"$evidence/candidate-workspace.json"
  jq -S '[.packages[] | select(.name == "recite-perf") | .targets[] | select(.kind | index("bench")) | .name] | sort' "$evidence/candidate-workspace.json" >"$evidence/declared-benches.json"
  printf '%s\n' "${workflows[@]}" "${authoring[@]}" | jq -Rs 'split("\n")[:-1] | sort' >"$evidence/listed-benches.json"
  diff -u "$evidence/declared-benches.json" "$evidence/listed-benches.json"
fi
build_root="${RECITE_PERF_BUILD_DIR:-$output}"
mkdir -p "$build_root"
build_root="$(cd "$build_root" && pwd)"
control="$output/control-source"
mkdir -p "$control"
trap 'rm -rf "$control"' EXIT
git archive "$base" | tar -x -C "$control"
# A control that predates trailing stable IDs (#234) can neither compile the
# current harness nor read its fixtures. This waiver expires once every
# comparison base has the new format.
if [[ ! -f "$control/crates/recite-core/src/statement_header.rs" ]]; then
  echo "Base $base predates the trailing stable-ID source format; skipping the base comparison."
  printf '{"status":"waived","reason":"control predates the trailing stable-ID source format (#234)","control":"%s"}\n' \
    "$base" >"$evidence/waiver.json"
  exit 0
fi
# A control that predates the single-owner language types (#349) names the
# removed runtime enums, so the current harness cannot compile against it. This
# waiver expires once every comparison base has `recite_core::lexical`.
if [[ ! -f "$control/crates/recite-core/src/lexical.rs" ]]; then
  echo "Base $base predates the single-owner language types; skipping the base comparison."
  printf '{"status":"waived","reason":"control predates the single-owner language types (#349)","control":"%s"}\n' \
    "$base" >"$evidence/waiver.json"
  exit 0
fi
# The harness compiles through `CompileRequest` (#354), which a control from
# before that consolidation lacks. This waiver expires the same way.
if ! grep -q 'pub struct CompileRequest' "$control/crates/recite-compiler/src/compile/api.rs"; then
  echo "Base $base predates CompileRequest; skipping the base comparison."
  printf '{"status":"waived","reason":"control predates the CompileRequest entry point (#354)","control":"%s"}\n' \
    "$base" >"$evidence/waiver.json"
  exit 0
fi
# Fetch both locked graphs before the overlay needs offline resolution. A clean
# runner may lack dependencies unused by the harness helper binary.
cp "$control/Cargo.lock" "$evidence/control-original-Cargo.lock"
cargo fetch --locked --manifest-path "$control/Cargo.toml"
cargo fetch --locked --manifest-path "$repo_root/Cargo.toml"
# The generator travels with the fixture summaries it must reproduce.
harness=(tools/recite-perf crates/recite-benchmarks crates/recite-fixturegen fixtures
  crates/recite-lsp/src/bench_support/driver.rs
  crates/recite-compiler/src/bench_support.rs)
# On a pre-flat control, stage the same cases through its own compiler output
# and loader. Keep those codec-facing harness files from the control itself.
control_codec=()
if ! grep -q 'pub fn asset_bytes(' "$control/crates/recite-compiler/src/compile/api.rs"; then
  control_codec=(
    crates/recite-compiler/src/bench_support.rs
    crates/recite-benchmarks/examples/compiler_allocations.rs
    crates/recite-benchmarks/src/memory_profiles
    crates/recite-benchmarks/src/report/fixture.rs
    crates/recite-benchmarks/src/report/project_root.rs
    crates/recite-benchmarks/src/runtime.rs
    crates/recite-benchmarks/src/runtime_allocations/mod.rs
    tools/recite-perf/benches/support/import_project.rs
    tools/recite-perf/benches/support/mod.rs
    tools/recite-perf/benches/support/project_build.rs
    tools/recite-perf/benches/workflows.rs
  )
fi
for path in "${harness[@]}"; do
  rm -rf "${control:?}/$path"
  mkdir -p "$control/$(dirname "$path")"
  cp -R "$repo_root/$path" "$control/$path"
done
if ((${#control_codec[@]})); then
  git archive "$base" -- "${control_codec[@]}" | tar -x -C "$control"
fi
cargo build --locked --release -p recite-perf
checker="${CARGO_TARGET_DIR:-$repo_root/target}/release/recite-perf"
# Cases the control is too old to run are measured on the candidate alone.
"$checker" prepare "$repo_root" "$control" >"$evidence/new-cases"
cp "$control/crates/recite-lsp/src/bench_support/driver.rs" "$evidence/control-lsp-driver.rs"
cp "$control/tools/recite-perf/benches/support/completion.rs" "$evidence/control-completion.rs"
# Preserve the base lock; resolve only the current harness's additions offline.
CARGO_TARGET_DIR="$build_root/control-target" cargo metadata --offline --manifest-path "$control/Cargo.toml" --format-version 1 >"$evidence/control-metadata.json"
cp "$control/Cargo.lock" "$evidence/control-Cargo.lock"
cp "$repo_root/Cargo.lock" "$evidence/candidate-Cargo.lock"
{
  printf 'control=%s\ncandidate=%s\nscope=%s\n' "$base" "$(git -C "$repo_root" rev-parse HEAD)" "$scope"
  printf 'valgrind_command=%s\n' "${GUNGRAUN_VALGRIND_BIN:-valgrind}"
  printf 'build_root=%s\n' "$build_root"
  rustc -Vv
  uname -a
  lscpu
  valgrind --version
  gungraun-runner --version
  git -C "$repo_root" status --short
} >"$evidence/environment.txt"
git -C "$repo_root" diff --binary HEAD >"$evidence/candidate.patch"
git ls-files --others --exclude-standard -z -- '*.rs' '*.toml' '*.sh' '*.just' >"$evidence/untracked-source-files"
tar --null -czf "$evidence/untracked-sources.tar.gz" --files-from "$evidence/untracked-source-files"
tar -czf "$evidence/harness.tar.gz" "${harness[@]}"
cp .config/mise/config.perf.toml scripts/perf/check-workflow-performance.sh "$evidence/"
binaries=("${benches[@]}")
targets=(-p recite-perf --features recite-perf/writer)
for bench in "${benches[@]}"; do targets+=(--bench "$bench"); done
if selected workflows; then
  binaries+=(source_reads compiler_allocations workflow_evidence)
  targets+=(--example source_reads -p recite-benchmarks --example compiler_allocations --example workflow_evidence)
fi
for side in control candidate; do
  root="$repo_root"
  [[ "$side" != control ]] || root="$control"
  # Each revision needs its own target: in a shared one, Cargo takes the control's crates for the
  # candidate's and the comparison passes whatever changed.
  CARGO_TARGET_DIR="$build_root/$side-target" cargo build --locked --profile bench --manifest-path "$root/Cargo.toml" "${targets[@]}" --message-format=json >"$evidence/$side-build.jsonl"
  for name in "${binaries[@]}"; do
    binary="$(jq -er --arg target "$name" 'select(.reason == "compiler-artifact" and .target.name == $target and .executable != null) | .executable' "$evidence/$side-build.jsonl")"
    cp "$binary" "$output/$side-$name"
  done
done
: >"$evidence/binaries.sha256"
for bench in "${benches[@]}"; do
  sha256sum "$output/control-$bench" "$output/candidate-$bench" >>"$evidence/binaries.sha256"
done
# Both binaries and fixtures are ready. No Cargo builds run in this measurement window.
export RECITE_BENCH_SCALES="$fixtures"
# A pull request's sources can use syntax its base can't read. Those cases have no control, so they
# are measured on the candidate alone. The candidate must read every source.
shared_fixtures='[]'
if selected workflows; then
  for side in control candidate; do
    "$output/$side-source_reads" >"$evidence/$side-source-reads.jsonl"
  done
  jq -r 'select(.refusal != null) | "The base cannot read \(.source), so \(.bench)::\(.case) has no comparison: \(.refusal)"' "$evidence/control-source-reads.jsonl"
  jq -r 'select(.refusal != null) | "This revision cannot read \(.source): \(.refusal)"' "$evidence/candidate-source-reads.jsonl" >"$evidence/unread-sources"
  [[ ! -s "$evidence/unread-sources" ]] || {
    cat "$evidence/unread-sources" >&2
    exit 1
  }
  shared_fixtures="$(jq -sc '[.[] | select(.bench == "workflows" and .refusal == null) | .source]' "$evidence/control-source-reads.jsonl")"
fi
# The filters for the cases of one bench whose source the control read.
control_filters() {
  jq -r --arg bench "$1" 'select(.bench == $bench and .refusal == null) | "*::" + .case' "$evidence/control-source-reads.jsonl"
}
limit_missed=3
failure=0
for side in control candidate; do
  for bench in "${benches[@]}"; do
    # Whole targets run at once: a newly declared case must reach the fail-closed coverage checker
    # even when its expected-case list was not updated.
    filters=('*')
    if [[ "$bench" == workflows ]]; then
      filters=("${parameters[@]/#/*::}" '*::sources_400' '*::scrollback_short' '*::scrollback_long')
    fi
    if [[ "$side" == control ]]; then
      case "$bench" in
        workflows)
          mapfile -t filters < <(control_filters workflows && echo '*::sources_400')
          if [[ -f "$control/crates/recite-adapter/src/scrollback/mod.rs" ]]; then
            filters+=('*::scrollback_short' '*::scrollback_long')
          fi
          ;;
        bound_text) mapfile -t filters < <(control_filters bound_text) ;;
      esac
    fi
    : >"$evidence/$side-$bench.jsonl"
    baseline=(--save-baseline=control)
    [[ "$side" != candidate ]] || baseline=(--baseline=control)
    for filter in "${filters[@]}"; do
      "$output/$side-$bench" --test=false --parallel=auto --home "$evidence/profiles" "${baseline[@]}" --output-format=json --save-summary=json "$filter" >>"$evidence/$side-$bench.jsonl" || {
        status=$?
        # The control is measured against the candidate's ceilings, which it may be too slow to meet.
        [[ "$side" == control && "$status" == "$limit_missed" ]] || failure=$status
      }
    done
  done
  if selected workflows; then
    readable="$fixtures"
    [[ "$side" != control ]] || readable="$(jq -r 'join(",")' <<<"$shared_fixtures")"
    if [[ -n "$readable" ]]; then
      RECITE_BENCH_SCALES="$readable" "$output/$side-compiler_allocations" >"$evidence/$side-compiler-allocations.json"
      RECITE_BENCH_SCALES="$readable" "$output/$side-workflow_evidence" >"$evidence/$side-preview.json"
    else
      echo '[]' | tee "$evidence/$side-compiler-allocations.json" >"$evidence/$side-preview.json"
    fi
    shared='[.[] | select(.fixture | IN($shared[]))] | sort_by(.fixture)'
    jq -S --argjson shared "$shared_fixtures" "$shared | map({fixture, asset_hash, inspection_json_hash})" "$evidence/$side-compiler-allocations.json" >"$evidence/$side-assets.json"
    jq -S --argjson shared "$shared_fixtures" "$shared" "$evidence/$side-preview.json" >"$evidence/$side-events.json"
  fi
done
uncompared=(--new-cases "$evidence/new-cases")
if selected workflows; then
  uncompared+=(--source-reads "$evidence/control-source-reads.jsonl")
  diff -u "$evidence/control-assets.json" "$evidence/candidate-assets.json"
  diff -u "$evidence/control-events.json" "$evidence/candidate-events.json"
  corpus="pr"
  [[ "$scope" != full ]] || corpus="full"
  "$checker" check "$corpus" "$evidence/candidate-workflows.jsonl" "${uncompared[@]}" \
    --compiler-allocations "$evidence/candidate-compiler-allocations.json"
fi
for bench in "${benches[@]}"; do
  [[ "$bench" != workflows ]] || continue
  "$checker" check "${bench/_/-}" "$evidence/candidate-$bench.jsonl" "${uncompared[@]}"
done
exit "$failure"
