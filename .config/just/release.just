set working-directory := '../..'
set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments
set default-list

# Provision only the pinned release tools in addition to the checkout toolchain.
setup:
    mise -E release install github:crate-ci/cargo-release aqua:axodotdev/cargo-dist github:obi1kenobi/cargo-semver-checks

# Validate the CLI/LSP distribution graph without constructing release binaries.
plan:
    mise -E release exec -- dist plan

# Preview a version change to the product crates, or with --writer to Writer's own preview version,
# which moves only when Writer changes ship. --apply writes it on a release branch, including
# Writer's installers and AppStream metadata; Git stays maintainer-owned.
version version *flags:
    #!/usr/bin/env bash
    set -euo pipefail
    version="$1"
    shift
    writer=false
    apply=()
    for flag in "$@"; do
        case "$flag" in
            --writer) writer=true ;;
            --apply) apply=(--execute --no-confirm) ;;
            *) echo 'Expected --writer or --apply' >&2; exit 2 ;;
        esac
    done
    cargo run --locked -p recite-release -- version "$version"
    if [[ "$writer" == true ]]; then
        mise -E release exec -- cargo release version "$version" --manifest-path apps/writer/Cargo.toml --workspace --isolated --config "$PWD/release.toml" "${apply[@]}"
        if (( ${#apply[@]} )); then
            mise -E release exec -- cargo release replace --manifest-path apps/writer/Cargo.toml --package recite-writer --isolated --config "$PWD/apps/writer/packaging/release.toml" --execute --no-confirm
            # recite-perf follows Writer's model crate by path; record its version in the root lockfile.
            cargo metadata --quiet --format-version 1 > /dev/null
            mise -E quality exec -- dprint fmt apps/writer/packaging/common.json
        fi
    else
        mise -E release exec -- cargo release version "$version" --workspace --exclude recite-ffi --exclude recite-release --exclude recite-perf --isolated --config release.toml "${apply[@]}"
        # Writer, the fuzz crate and the Bevy visual example follow the core crates by path; record
        # their new version in their own lockfiles. The npm package ships with the core version.
        if (( ${#apply[@]} )); then
            for manifest in apps/writer/Cargo.toml fuzz/Cargo.toml examples/bevy/visual-dialogue/Cargo.toml; do
                cargo metadata --quiet --manifest-path "$manifest" --format-version 1 > /dev/null
            done
            (cd crates/recite-wasm/package && npm pkg set version="$version")
            mise -E quality exec -- dprint fmt crates/recite-wasm/package/package.json
            mise -E release exec -- cargo release replace --package recite --isolated --config "$PWD/docs-site/release.toml" --execute --no-confirm
        fi
    fi

# `just deps` fails on unmaintained direct dependencies only; record these in the release issue.
# List unmaintained advisories anywhere in the root, Zed and Writer graphs; fails while any remain.
audit:
    #!/usr/bin/env bash
    set -euo pipefail
    config=$(mktemp "${TMPDIR:-/tmp}/recite-deny.XXXXXX")
    trap 'rm -f -- "$config"' EXIT
    sed 's/^unmaintained = "workspace"$/unmaintained = "all"/' .cargo/deny.toml > "$config"
    grep -qx 'unmaintained = "all"' "$config" || { echo 'The dependency policy changed; update this review.' >&2; exit 1; }
    status=0
    for manifest in Cargo.toml editors/zed/Cargo.toml apps/writer/Cargo.toml; do
        echo "Reviewing $manifest"
        cargo deny --locked --manifest-path "$manifest" --all-features --config "$config" check advisories || status=1
    done
    exit "$status"

# Write the third-party licence notices each CLI/LSP archive includes.
notices:
    for pair in recite:recite-cli recite-lsp:recite-lsp; do \
      package="${pair%%:*}"; \
      scripts/release/third-party-notices.sh "target/notices/$package/THIRD-PARTY-NOTICES.md" "crates/${pair#*:}/Cargo.toml" "$package"; \
    done

# Write the shell completion scripts each CLI archive includes, from this checkout's recite.
completions:
    mkdir -p target/completions
    for shell in bash zsh fish powershell elvish; do \
      cargo run --quiet --locked -p recite -- completions "$shell" > "target/completions/recite.$shell"; \
    done

# Produce local CLI/LSP artifacts using cargo-dist's archive and checksum machinery.
build target: notices completions
    mkdir -p target/distrib
    mise -E release exec -- dist build --artifacts=local --target "$1" --output-format=json > "target/$1-dist-manifest.json"
    mv "target/$1-dist-manifest.json" target/distrib/

# Check the default-feature public Rust API against an explicitly accepted revision.
# "initial" records the absence of a published baseline; it makes no compatibility claim.
api baseline:
    #!/usr/bin/env bash
    set -euo pipefail
    echo "API candidate: $(git rev-parse HEAD)"
    if [[ "$1" == initial ]]; then
        test -z "$(git tag --list 'v[0-9]*')" || { echo 'A release baseline exists; supply its revision.' >&2; exit 1; }
        echo 'Initial release: no published API baseline; compatibility is unmeasured.'
        exit 0
    fi
    baseline=$(git rev-parse --verify --end-of-options "$1^{commit}")
    test "$baseline" != "$(git rev-parse HEAD)" || { echo 'API baseline must precede the candidate.' >&2; exit 1; }
    git merge-base --is-ancestor "$baseline" HEAD
    echo "API baseline: $baseline; candidate: $(git rev-parse HEAD); default features; additive-only budget"
    # Explicit crate roots avoid duplicate package names in editor-parity fixtures.
    archive=$(mktemp -d "${TMPDIR:-/tmp}/recite-api-baseline.XXXXXX")
    trap 'rm -rf -- "$archive"' EXIT
    git archive "$baseline" | tar -x -C "$archive"
    for crate in core parser compiler runtime build config adapter bevy; do
        mise -E release exec -- cargo semver-checks --manifest-path "crates/recite-$crate/Cargo.toml" --baseline-root "$archive/crates/recite-$crate" --release-type minor --default-features
    done
