//! The CLI, the language server, the engine libraries and the WASM packages link only the crates
//! listed here. Writer is checked in its own workspace.

use crate::dependency_support::{Shipped, Workspace, differences};
use std::path::Path;

const RUNTIME: &[&str] = &["recite-adapter", "recite-core", "recite-runtime"];

const SHIPPED: &[Shipped] = &[
    Shipped {
        package: "recite",
        first_party: &[
            "recite-adapter",
            "recite-build",
            "recite-compiler",
            "recite-config",
            "recite-core",
            "recite-fixture",
            "recite-import",
            "recite-lsp",
            "recite-parser",
            "recite-prose",
            "recite-protocol",
            "recite-runtime",
            "recite-ui",
        ],
        pinned: &["harper-core"],
    },
    Shipped {
        package: "recite-lsp",
        first_party: &[
            "recite-build",
            "recite-compiler",
            "recite-config",
            "recite-core",
            "recite-parser",
            "recite-prose",
            "recite-runtime",
            "recite-ui",
        ],
        pinned: &["harper-core"],
    },
    Shipped {
        package: "recite-ffi",
        first_party: RUNTIME,
        pinned: &[],
    },
    Shipped {
        package: "recite-godot",
        first_party: RUNTIME,
        pinned: &["godot"],
    },
    Shipped {
        package: "recite-wasm",
        first_party: RUNTIME,
        pinned: &[],
    },
    // The docs site's playground runs the language server without Harper.
    Shipped {
        package: "recite-playground",
        first_party: &[
            "recite-compiler",
            "recite-config",
            "recite-core",
            "recite-lsp",
            "recite-parser",
            "recite-prose",
            "recite-runtime",
            "recite-ui",
        ],
        pinned: &[],
    },
];

/// cargo-dist and the engine and WASM builds build each artifact alone; Nix builds the CLI and
/// the language server together.
const BUILDS: &[&[&str]] = &[
    &["recite"],
    &["recite-lsp"],
    &["recite-ffi"],
    &["recite-godot"],
    &["recite-wasm"],
    &["recite-playground"],
    &["recite", "recite-lsp"],
];

/// The WASM packages' target.
const WASM: &str = "wasm32-unknown-unknown";

/// cargo-dist's release targets, and the WASM target.
fn release_targets(root: &Path) -> Vec<String> {
    let manifest = std::fs::read_to_string(root.join("dist-workspace.toml")).expect("read dist");
    let dist: toml::Table = manifest.parse().expect("parse dist-workspace.toml");
    let targets = dist["dist"]["targets"].as_array().expect("dist targets");
    targets
        .iter()
        .map(|target| target.as_str().expect("a target triple").to_owned())
        .chain([WASM.to_owned()])
        .collect()
}

#[test]
fn shipped_artifacts_link_only_the_crates_listed_for_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let workspace = Workspace {
        root: &root,
        manifest: "Cargo.toml",
        first_party_workspaces: &["Cargo.toml"],
        targets: &release_targets(&root),
    };
    let found = differences(&workspace, BUILDS, SHIPPED);
    assert!(
        found.is_empty(),
        "shipped artifacts differ from their lists:\n  {}",
        found.join("\n  ")
    );
}
