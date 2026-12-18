//! Compares what each shipped artifact links with what is listed for it: every first-party crate,
//! and every external crate pinned to the artifacts meant to carry it. An internal crate such as
//! `recite-benchmarks`, a benchmark harness, or another copy of a large embedded payload then
//! can't reach a release through a transitive dependency.
//!
//! Each build resolves features for only the packages it builds together, as `cargo tree -p` does
//! for the packages it names. The resolve in `cargo metadata` merges every workspace member's
//! features, so it would list crates a release never links.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

/// External crates that only the artifacts listing them may link. Harper embeds its dictionary;
/// the rest are engine bindings, the renderer stack and test or benchmark harnesses.
const PINNED: &[&str] = &[
    "criterion",
    "godot",
    "gungraun",
    "harper-core",
    "proptest",
    "vello",
    "wgpu",
];

pub(crate) struct Shipped {
    pub(crate) package: &'static str,
    /// First-party crates the artifact links, other than its own.
    pub(crate) first_party: &'static [&'static str],
    /// The crates from `PINNED` that the artifact links.
    pub(crate) pinned: &'static [&'static str],
}

/// A Cargo workspace whose artifacts are checked. Manifest paths are relative to `root`.
pub(crate) struct Workspace<'a> {
    pub(crate) root: &'a Path,
    pub(crate) manifest: &'a str,
    /// Workspaces whose members count as first-party.
    pub(crate) first_party_workspaces: &'a [&'a str],
    /// Every target triple an artifact of this workspace is released for.
    pub(crate) targets: &'a [String],
}

/// Each difference between what the packages of each build link, resolved together as that
/// build resolves them, and what `shipped` lists for them.
pub(crate) fn differences(
    workspace: &Workspace<'_>,
    builds: &[&[&str]],
    shipped: &[Shipped],
) -> Vec<String> {
    let members: BTreeSet<String> = workspace
        .first_party_workspaces
        .iter()
        .flat_map(|manifest| workspace_members(workspace, manifest))
        .collect();
    let pinned = names(PINNED);
    let mut differences = Vec::new();
    for build in builds {
        for (package, linked) in linked(workspace, build) {
            let Some(artifact) = shipped.iter().find(|artifact| artifact.package == package) else {
                differences.push(format!("{package} is built but not listed"));
                continue;
            };
            let first_party = linked.intersection(&members).cloned().collect();
            differences.extend(compare(
                &package,
                "first-party",
                &first_party,
                artifact.first_party,
            ));
            let pinned = linked.intersection(&pinned).cloned().collect();
            differences.extend(compare(&package, "pinned", &pinned, artifact.pinned));
        }
    }
    let unbuilt = shipped
        .iter()
        .filter(|artifact| !builds.iter().any(|build| build.contains(&artifact.package)))
        .map(|artifact| format!("{} is listed but in no build", artifact.package));
    differences.extend(unbuilt);
    differences
}

/// How the crates of one `kind` that `package` links differ from those listed for it.
fn compare(package: &str, kind: &str, linked: &BTreeSet<String>, listed: &[&str]) -> Vec<String> {
    let listed = names(listed);
    let unlisted = linked
        .difference(&listed)
        .map(|name| format!("{package} links {kind} crate {name}"));
    let gone = listed.difference(linked).map(|name| {
        format!("{package} is listed with {kind} crate {name}, which it no longer links")
    });
    unlisted.chain(gone).collect()
}

/// Runs cargo in `root` and returns its standard output, failing the test if cargo fails.
pub(crate) fn cargo(root: &Path, args: &[&str]) -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(cargo)
        .current_dir(root)
        .args(args)
        .output()
        .expect("run cargo");
    assert!(
        output.status.success(),
        "cargo {} failed:\n{}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("cargo output")
}

fn workspace_members(workspace: &Workspace<'_>, manifest: &str) -> BTreeSet<String> {
    let metadata: Value = serde_json::from_str(&cargo(
        workspace.root,
        &[
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--no-deps",
            "--manifest-path",
            manifest,
        ],
    ))
    .expect("cargo metadata output");
    metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .map(|package| package["name"].as_str().expect("package name").to_owned())
        .collect()
}

/// For each package of a build, the names of the other packages it links on any released target.
fn linked(workspace: &Workspace<'_>, build: &[&str]) -> BTreeMap<String, BTreeSet<String>> {
    let mut args = vec!["tree", "--locked", "--manifest-path", workspace.manifest];
    for package in build {
        args.extend(["--package", package]);
    }
    for target in workspace.targets {
        args.extend(["--target", target]);
    }
    // Without `--no-dedupe`, a subtree printed under one package is elided under the next.
    args.extend([
        "--edges",
        "normal",
        "--no-dedupe",
        "--prefix",
        "depth",
        "--format",
        "{p}",
    ]);

    let mut trees: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut root = None;
    for line in cargo(workspace.root, &args).lines() {
        let entry = line.trim_start_matches(|c: char| c.is_ascii_digit());
        let Some(name) = entry.split_whitespace().next() else {
            continue;
        };
        let name = name.to_owned();
        if &line[..line.len() - entry.len()] == "0" {
            trees.insert(name.clone(), BTreeSet::new());
            root = Some(name);
        } else {
            let root = root
                .as_ref()
                .expect("cargo tree prints a package before its dependencies");
            trees.entry(root.clone()).or_default().insert(name);
        }
    }
    assert_eq!(
        trees.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        build.iter().copied().collect(),
        "cargo tree printed a tree for each package of the build"
    );
    trees
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}
