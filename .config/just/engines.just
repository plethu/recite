set working-directory := '../..'
set shell := ["bash", "-euo", "pipefail", "-c"]
set default-list

# Real host conformance and clean package consumers remain correctness checks. CI runs the C ABI
# hosts (ffi) and the hosts built on the Rust crates directly, JavaScript included (rust), as
# parallel jobs.
check part="all":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ part }}" in all | ffi | rust) ;; *) echo 'Expected all, ffi or rust' >&2; exit 2 ;; esac
    if [[ "{{ part }}" != rust ]]; then
        scripts/engines/generate-ffi-header.sh
        scripts/engines/check-ffi-header.sh
        just engines unity
    fi
    if [[ "{{ part }}" != ffi ]]; then
        just engines godot
        cargo fetch --locked
        just engines bevy
        just engines workflow
        just wasm test
    fi

# Run the copyable CLI project and Bevy companion together.
workflow:
    cargo build --locked -p recite
    python3 scripts/check-workflow.py --recite target/debug/recite
    python3 scripts/check-team-workflow.py --recite target/debug/recite
    cargo test --locked -p recite-bevy --test integration workflow_project::

# Run Bevy App tests, a clean consumer of local packages, and lint the visual example, which is
# its own workspace so other builds don't compile Bevy's renderer.
bevy:
    cargo nextest run --locked -p recite-bevy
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
