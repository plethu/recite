//! The Writer binary links only the first-party and pinned crates listed here.

#[path = "../../../../../tests/support/shipped_dependencies.rs"]
mod dependency_support;

use dependency_support::{Shipped, Workspace, differences};
use std::path::Path;

const WRITER: Shipped = Shipped {
    package: "recite-writer",
    first_party: &[
        "recite-build",
        "recite-compiler",
        "recite-config",
        "recite-core",
        "recite-fixture",
        "recite-import",
        "recite-parser",
        "recite-prose",
        "recite-protocol",
        "recite-runtime",
        "recite-ui",
        "recite-writer-app",
        "recite-writer-model",
        "recite-writer-session",
    ],
    pinned: &["harper-core", "vello", "wgpu"],
};

/// The targets of Writer's Flatpak, Nix and native installer builds.
const TARGETS: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "x86_64-apple-darwin",
    "aarch64-apple-darwin",
    "x86_64-pc-windows-msvc",
];

#[test]
fn writer_links_only_the_crates_listed_for_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    let targets: Vec<String> = TARGETS.iter().map(|target| (*target).to_owned()).collect();
    let workspace = Workspace {
        root: &root,
        manifest: "apps/writer/Cargo.toml",
        first_party_workspaces: &["apps/writer/Cargo.toml", "Cargo.toml"],
        targets: &targets,
    };
    let found = differences(&workspace, &[&["recite-writer"]], &[WRITER]);
    assert!(
        found.is_empty(),
        "Writer's crates differ from its list:\n  {}",
        found.join("\n  ")
    );
}
