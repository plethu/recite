set working-directory := '../..'
set shell := ["bash", "-euo", "pipefail", "-c"]
set default-list

# Real host conformance and clean package consumers remain correctness checks.
check:
    scripts/engines/generate-ffi-header.sh
    scripts/engines/check-ffi-header.sh
    just engines unity
    just engines godot
    cargo fetch --locked
    just engines bevy
    just engines workflow

# Run the copyable CLI project and Bevy companion together.
workflow:
    cargo build --locked -p recite
    python3 scripts/check-workflow.py --recite target/debug/recite
    python3 scripts/check-team-workflow.py --recite target/debug/recite
    cargo test --locked -p recite-bevy --test integration workflow_project::

# Run Bevy App tests and a clean consumer of local packages.
bevy:
    cargo nextest run --locked -p recite-bevy
    scripts/engines/check-bevy-package.sh

# Exercise the Godot addon in its pinned native host.
godot:
    mise -E godot install godot
    mise -E godot exec -- scripts/engines/check-godot-host.sh

# Check the Unity package and managed/native bridge.
unity:
    scripts/engines/check-unity-adapter.sh
