set working-directory := '../..'
set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments
set default-list

# Install the scoped runner and sync the locked Python 3.12 environment; --regression instead
# installs the pinned native regression runner (Valgrind is an external host tool).
setup *args:
    #!/usr/bin/env bash
    set -euo pipefail
    case "${1:-}" in
        --regression) mise -E perf install cargo:gungraun-runner ;;
        "") mise -E lsp exec -- uv sync --locked --python "$(mise which python)" --no-python-downloads ;;
        *) echo 'Expected no argument or --regression' >&2; exit 2 ;;
    esac

# Run LSP harness and CI contract tests; quality owns formatting and linting.
check:
    mise -E checks,lsp run check:ci-contracts
    cargo test --locked -p recite-perf

# Compare fixed instruction/heap workloads; full adds the medium corpus.
regression base scope="pr" output="target/workflow-performance":
    mise -E perf exec -- scripts/perf/check-workflow-performance.sh "$1" "$2" "$3"

# Inspect the same changed-path selection used by GitHub Actions.
scope *args:
    mise -E lsp exec -- uv run --locked python scripts/ci/ci-scope.py --base origin/main "$@"

# Measure a Criterion target on selected fixture scales; trailing arguments go to Criterion.
bench target scales="tiny,small" *args:
    case "$1" in compiler|runtime|preview|lsp|sessions) ;; *) echo 'Expected compiler, runtime, preview, lsp, or sessions' >&2; exit 2 ;; esac
    RECITE_BENCH_SCALES="$2" cargo bench --locked -p recite-benchmarks --bench "$1" -- "${@:3}"

# Check benchmark execution without collecting timing baselines.
smoke:
    scripts/perf/benchmark-smoke.sh

# Report allocations: session (default) for warm adapter choice and preview replay at bounded
# history sizes, ffi for the C ABI sessions.
allocations target="session":
    case "$1" in \
      session) cargo run --locked --release -p recite-benchmarks --example session_allocations ;; \
      ffi) cargo run --locked --release -p recite-ffi --example ffi_session_allocations ;; \
      *) echo 'Expected session or ffi' >&2; exit 2 ;; \
    esac

# Measure the real C ABI: registry lookup, callbacks, rollback and host encoding.
ffi *args:
    cargo bench --locked -p recite-ffi --bench sessions -- "$@"

# Build the process probes' server and fixture generator before measurement.
build:
    cargo build --locked --release -p recite-lsp -p recite-fixturegen

# Build and compare release LSP revisions, including bounded session probes.
compare base:
    scripts/lsp/check-lsp-performance.sh "$1"

# Run the same fixed-set/churn repetitions as CI (build first with perf build).
sessions *args:
    mise -E lsp exec -- uv run --locked python scripts/lsp/lsp.py matrix "$@"

# Run one external LSP probe or report check; use --help to list commands.
lsp *args:
    mise -E lsp exec -- uv run --locked python scripts/lsp/lsp.py "$@"
