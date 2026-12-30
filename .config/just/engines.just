set working-directory := '../..'
set shell := ["bash", "-euo", "pipefail", "-c"]
set default-list

# Real host conformance and clean package consumers remain correctness checks. CI runs the C ABI
# hosts (ffi), the Rust hosts (rust) and the WebAssembly package (wasm) as parallel jobs.
check part="all":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ part }}" in all | ffi | rust | wasm) ;; *) echo 'Expected all, ffi, rust or wasm' >&2; exit 2 ;; esac
    if [[ "{{ part }}" == all || "{{ part }}" == ffi ]]; then
        scripts/engines/generate-ffi-header.sh
        scripts/engines/check-ffi-header.sh
        just engines unity
        just engines yarn
        just engines ink
        just engines twee
    fi
    if [[ "{{ part }}" == all || "{{ part }}" == rust ]]; then
        just engines godot
        cargo fetch --locked
        just engines bevy
        just engines workflow
    fi
    if [[ "{{ part }}" == all || "{{ part }}" == wasm ]]; then
        just wasm test
    fi

# Run the copyable CLI project and Bevy companion together.
workflow:
    cargo build --locked -p recite
    python3 scripts/check-workflow.py --recite "${CARGO_TARGET_DIR:-target}/debug/recite"
    python3 scripts/check-team-workflow.py --recite "${CARGO_TARGET_DIR:-target}/debug/recite"
    cargo test --locked -p recite-bevy --test integration workflow_project::

# Run Bevy App tests, a clean consumer of local packages, and lint the visual example, which is
# its own workspace so other builds don't compile Bevy's renderer.
bevy:
    cargo nextest run --locked -p recite-bevy
    # Release builds leave reloading out.
    cargo test --locked -p recite-bevy --test integration \
        --config 'profile.dev.package.recite-bevy.debug-assertions=false'
    scripts/engines/check-bevy-package.sh
    cargo fmt --manifest-path examples/bevy/visual-dialogue/Cargo.toml -- --check
    cargo clippy --locked --manifest-path examples/bevy/visual-dialogue/Cargo.toml --all-targets -- -D warnings

# Exercise the Godot addon in its pinned native host.
godot:
    mise -E godot install godot
    mise -E godot exec -- scripts/engines/check-godot-host.sh

# Check the Unity package and managed/native bridge.
unity:
    scripts/engines/check-unity-adapter.sh

# Compile and play exported projects with Ink.
ink:
    scripts/engines/check-ink-export.sh

# Compile exported stories with Tweego.
twee:
    scripts/engines/check-twee-export.sh

# Compile exported projects with Yarn Spinner.
yarn:
    scripts/engines/check-yarn-export.sh
