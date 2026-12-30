set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

# Site development and documentation.
mod web 'docs-site/justfile'
# The runtime-only npm package for JavaScript hosts.
mod wasm 'crates/recite-wasm/justfile'
# Native writer development and performance.
mod writer 'apps/writer/justfile'
# Editor extensions and installed-host checks.
mod editor 'editors/justfile'
# Engine companion and end-to-end workflow checks.
mod engines '.config/just/engines.just'
# Expensive CLI stress checks.
mod stress '.config/just/stress.just'
# Deep generated-program properties and fuzzing of untrusted inputs.
mod fuzz '.config/just/fuzz.just'
# Criterion, LSP process measurements and tooling checks.
mod perf '.config/just/perf.just'
# Formatting and linting across maintained source languages.
mod quality '.config/just/quality.just'
# Release preparation, distribution planning and candidate verification.
mod release '.config/just/release.just'

default:
    @just --list

# Screenshot the human CLI and play TUI in a terminal emulator, per theme and colour setting.
screens output="target/terminal-gallery" only="" scale="2":
    cargo build --locked -p recite
    bun tools/terminal-gallery/capture.ts --binary target/debug/recite --out "$1" --only "$2" --scale "$3"

# Install JavaScript workspace dependencies from the committed lockfile.
setup:
    just quality setup
    scripts/install-js-dependencies.sh
    just perf setup

# Format every maintained source language; --check only reports what would change.
fmt *args:
    #!/usr/bin/env bash
    set -euo pipefail
    case "${1:-}" in
        --check) mise -E checks,quality run check:fmt ;;
        "")
            cargo fmt --all
            just editor zed fmt
            just quality fmt
            ;;
        *) echo 'Expected no argument or --check' >&2; exit 2 ;;
    esac

lint:
    just quality lint
    just clippy

clippy:
    just editor zed clippy
    just _clippy

[private]
_clippy:
    cargo clippy --workspace --locked --all-targets --all-features -- -D warnings -D clippy::excessive_nesting
    # Assertion-heavy scenarios distort cognitive complexity; nesting covers all targets.
    cargo clippy --workspace --locked --all-features --lib --bins -- -D warnings -D clippy::cognitive_complexity -D clippy::excessive_nesting

# Gates by scope: all (default) is the complete local gate, fast the everyday formatting, lint,
# test and docs gate, and core its Rust core lane. Engines, editors and Writer own their checks.
# CI runs the core lane's tests and lints as parallel jobs: `just check core tests|lints`.
check scope="all" part="all":
    #!/usr/bin/env bash
    set -euo pipefail
    case "$1" in
        all) mise -E maintainability exec -- just _verify ;;
        fast)
            just fmt --check
            just _core
            ;;
        core) just _core "$2" ;;
        *) echo 'Expected all, fast or core' >&2; exit 2 ;;
    esac

# Core semantics and Rust APIs; host and Writer checks run independently in CI.
[private]
_core part="all":
    #!/usr/bin/env bash
    set -euo pipefail
    case "$1" in all | tests | lints) ;; *) echo 'Expected all, tests or lints' >&2; exit 2 ;; esac
    if [[ "$1" != lints ]]; then
        just test
        just test --doc
    fi
    if [[ "$1" != tests ]]; then
        cargo fmt --all -- --check
        just _clippy
        just fuzz check
        RUSTDOCFLAGS=-Dwarnings cargo doc --locked --workspace --all-features --no-deps
    fi

# Run workspace tests with nextest; --doc runs the doctests instead.
test *args:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ "${1:-}" == --doc ]]; then
        cargo test --workspace --locked --doc "${@:2}"
    else
        cargo nextest run --workspace --locked "$@"
    fi

# Play a fixture project, or any project folder or compiled asset, built in memory.
play fixture="realistic/v1-pack" *args:
    #!/usr/bin/env bash
    set -euo pipefail
    target="$1"
    [[ -e "$target" ]] || target="fixtures/$1"
    cargo run --quiet --locked -p recite -- play "$target" "${@:2}"

# Enforce production line coverage per owner; tests, examples and benches are not production.
coverage:
    cargo llvm-cov clean --workspace
    cargo llvm-cov nextest --workspace --locked --all-features --test-threads 4 --no-fail-fast --no-report
    mkdir -p target/coverage
    cargo llvm-cov report --json --summary-only --ignore-filename-regex '/(tests|benches|examples)/' --output-path target/coverage/workspace.json
    scripts/quality/check-coverage-floors.py target/coverage/workspace.json --output target/coverage/floors.json \
        recite-core:90 recite-parser:95 recite-compiler:90 recite-runtime:90 recite-lsp:90 recite:80 \
        recite-config:80 recite-adapter:85 recite-build:80 recite-import:85 recite-ui:90 recite-prose:90 \
        recite-ffi:75 recite-bevy:85

# All viable critical mutations must be caught; retain the baseline and downstream consumers.
mutants *args:
    #!/usr/bin/env bash
    set -euo pipefail
    for arg in "$@"; do
        case "$arg" in
            --shard | --jobs | --build-timeout) ;;
            *) [[ "$arg" =~ ^[0-9]+(/[0-9]+)?$ ]] || { echo 'just mutants accepts only --shard, --jobs and --build-timeout; use cargo mutants for scope experiments.' >&2; exit 2; } ;;
        esac
    done
    critical="$(cargo metadata --locked --no-deps --format-version 1 | jq -ce '.metadata.recite.critical_mutation_files | if type == "array" and length > 0 and all(.[]; type == "string") then . else error("Missing or invalid critical mutation file list") end')"
    file_args=()
    while IFS= read -r file; do file_args+=(--file "$file"); done < <(jq -r '.[]' <<< "$critical")
    mkdir -p target/mutation
    cargo mutants --workspace --list --json "${file_args[@]}" > target/mutation/critical-mutants.json
    jq -e --argjson expected "$critical" '($expected - ([.[].file] | unique)) as $missing | if ($missing | length) == 0 then true else error("No mutation candidates for: " + ($missing | join(", "))) end' target/mutation/critical-mutants.json > /dev/null
    # cargo-mutants' baseline omits configured downstream consumers; check them first.
    cargo nextest run --locked -p recite-core -p recite-compiler -p recite-lsp -p recite-runtime --cargo-profile mutants --test-threads 4
    # Keep each mutation checkout's build cache inside that checkout.
    env -u CARGO_TARGET_DIR cargo mutants --workspace --output target/mutation "${file_args[@]}" "$@"

# Enforce dependency policy and report unused dependencies.
deps:
    scripts/check-dependencies.sh
    cargo machete crates tools editors/zed apps/writer/crates

spelling:
    mise -E checks run check:spelling

# Check source size, structural rules and lint-suppression regressions.
maintainability:
    mise -E maintainability exec -- scripts/quality/check-source-policy.sh
    mise -E maintainability exec -- ast-grep test --config tools/ast-grep/sgconfig.yml --skip-snapshot-tests
    mise -E maintainability exec -- ast-grep scan --config tools/ast-grep/sgconfig.yml

[private]
_verify:
    just _quality
    just deps
    just perf setup
    just perf check
    scripts/check-git-policy.sh
    bash tests/git-policy/check-integration.sh
    mise -E maintainability exec -- bash tests/trusted-policy/check.sh
    bash tests/contribution-gate/check.sh
    bash tests/release/check-homebrew.sh
    bash tests/release/check-winget.sh
    bash tests/editor-parity/check.sh
    scripts/editors/check-vscode.sh
    scripts/editors/check-helix.sh
    tests/editor-hosts/helix/check.sh
    scripts/check-project-gates.sh
    scripts/docs/check-docs.sh
    just perf smoke
    just coverage
    just writer coverage
    just mutants --jobs 2 --build-timeout 600

# Shared local and CI quality lane; commands have one owner.
[private]
_quality:
    scripts/install-js-dependencies.sh
    just quality setup
    mise -E checks,quality run --jobs 1 check:quality
    python3 tests/maintainability/config-discovery.py
    python3 tests/maintainability/tooling-checks.py
    tests/maintainability/check.sh
    tests/maintainability/format-replay.sh
    tests/ast-grep/check.sh
    tests/test-organization/check.sh
    just maintainability
    tests/lint-suppressions/check.sh
