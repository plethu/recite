//! A crate the release publishes reaches only crates.io and other published workspace crates
//! through its normal and build dependencies.
//!
//! `cargo publish` takes a dependency that names both `version` and `git` from crates.io, and
//! drops the workspace's `[patch]` tables, without an error. A crate that builds here against a
//! fork or a pinned revision would build from upstream once published. Forks and pins belong in
//! crates with `publish = false`.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

/// How `cargo metadata` names crates.io, over the git and sparse protocols.
const CRATES_IO: &[&str] = &[
    "registry+https://github.com/rust-lang/crates.io-index",
    "sparse+https://index.crates.io/",
];

struct Package<'a> {
    name: &'a str,
    source: Option<&'a str>,
    member: bool,
    published: bool,
}

impl Package<'_> {
    /// Why a published crate can't reach this one, or `None` if it can.
    fn problem(&self) -> Option<String> {
        if self.member {
            return (!self.published).then(|| "is not published".to_owned());
        }
        match self.source {
            Some(source) if CRATES_IO.iter().any(|index| source.starts_with(index)) => None,
            Some(source) => Some(format!("comes from {source}")),
            None => Some("comes from a path outside the workspace".to_owned()),
        }
    }
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| item.as_str().expect("a string"))
}

/// Each way a published workspace crate reaches something crates.io won't give it.
fn violations(metadata: &Value) -> Vec<String> {
    let members: BTreeSet<&str> = strings(&metadata["workspace_members"]).collect();
    let packages: BTreeMap<&str, Package<'_>> = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .map(|package| {
            let id = package["id"].as_str().expect("package id");
            let entry = Package {
                name: package["name"].as_str().expect("package name"),
                source: package["source"].as_str(),
                member: members.contains(id),
                // The same rule as `scripts/release/publish-crates.sh plan`: a manifest without
                // `publish` is published to crates.io.
                published: package["publish"].is_null(),
            };
            (id, entry)
        })
        .collect();
    let edges: BTreeMap<&str, Vec<&str>> = metadata["resolve"]["nodes"]
        .as_array()
        .expect("resolve nodes")
        .iter()
        .map(|node| {
            let shipped = node["deps"]
                .as_array()
                .expect("node deps")
                .iter()
                .filter(|dep| {
                    dep["dep_kinds"]
                        .as_array()
                        .expect("dep kinds")
                        .iter()
                        .any(|kind| kind["kind"].is_null() || kind["kind"] == "build")
                })
                .map(|dep| dep["pkg"].as_str().expect("dep id"))
                .collect();
            (node["id"].as_str().expect("node id"), shipped)
        })
        .collect();

    let mut found = BTreeSet::new();
    for root in members.iter().filter(|id| packages[*id].published) {
        let mut seen = BTreeSet::new();
        let mut pending = edges[root].clone();
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            // A crates.io crate is walked too: `[patch]` can swap what it depends on.
            match packages[id].problem() {
                Some(why) => {
                    found.insert(format!(
                        "{} reaches {}, which {why}",
                        packages[root].name, packages[id].name
                    ));
                }
                None => pending.extend(&edges[id]),
            }
        }
    }
    found.into_iter().collect()
}

#[test]
fn published_crates_reach_only_crates_io() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(cargo)
        .current_dir(root)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--all-features",
            "--locked",
            "--offline",
        ])
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata = serde_json::from_slice(&output.stdout).expect("cargo metadata output");
    let found = violations(&metadata);
    assert!(
        found.is_empty(),
        "published crates that would build differently from crates.io:\n  {}",
        found.join("\n  ")
    );
}

const FORK: &str = "git+https://github.com/plethu/xilem?rev=04a67ab";

fn package(id: &str, source: Option<&str>, publish: Option<&[&str]>) -> Value {
    json!({ "id": id, "name": id, "source": source, "publish": publish })
}

fn from_crates_io(id: &str) -> Value {
    package(id, Some(CRATES_IO[0]), None)
}

fn from_fork(id: &str) -> Value {
    package(id, Some(FORK), None)
}

/// A workspace crate, or a path dependency outside the workspace.
fn local(id: &str) -> Value {
    package(id, None, None)
}

fn unpublished(id: &str) -> Value {
    package(id, None, Some(&[]))
}

/// A workspace as `cargo metadata` describes it, with edges `(from, to, kind)`.
fn workspace(members: &[&str], packages: &[Value], edges: &[(&str, &str, Option<&str>)]) -> Value {
    let nodes: Vec<Value> = packages
        .iter()
        .map(|package| {
            let id = &package["id"];
            let deps: Vec<Value> = edges
                .iter()
                .filter(|(from, ..)| id == from)
                .map(|(_, to, kind)| json!({ "pkg": to, "dep_kinds": [{ "kind": kind }] }))
                .collect();
            json!({ "id": id, "deps": deps })
        })
        .collect();
    json!({ "workspace_members": members, "packages": packages, "resolve": { "nodes": nodes } })
}

#[test]
fn a_fork_reached_directly_through_a_build_script_or_through_a_patch_is_caught() {
    let metadata = workspace(
        &["base"],
        &[
            local("base"),
            from_fork("xilem"),
            from_crates_io("accesskit"),
            from_fork("accesskit_consumer"),
            from_fork("cc"),
        ],
        &[
            ("base", "xilem", None),
            ("base", "accesskit", None),
            ("accesskit", "accesskit_consumer", None),
            ("base", "cc", Some("build")),
        ],
    );
    assert_eq!(
        violations(&metadata),
        [
            format!("base reaches accesskit_consumer, which comes from {FORK}"),
            format!("base reaches cc, which comes from {FORK}"),
            format!("base reaches xilem, which comes from {FORK}"),
        ]
    );
}

#[test]
fn an_unpublished_workspace_crate_or_an_outside_path_is_caught() {
    let metadata = workspace(
        &["base", "lab"],
        &[local("base"), unpublished("lab"), local("vendored")],
        &[("base", "lab", None), ("base", "vendored", None)],
    );
    assert_eq!(
        violations(&metadata),
        [
            "base reaches lab, which is not published",
            "base reaches vendored, which comes from a path outside the workspace",
        ]
    );
}

#[test]
fn unpublished_crates_and_dev_dependencies_may_use_forks() {
    let metadata = workspace(
        &["base", "lab"],
        &[
            local("base"),
            unpublished("lab"),
            from_crates_io("serde"),
            from_fork("xilem"),
        ],
        &[
            ("base", "serde", None),
            ("base", "xilem", Some("dev")),
            ("base", "lab", Some("dev")),
            ("lab", "xilem", None),
            ("lab", "base", None),
        ],
    );
    assert_eq!(violations(&metadata), Vec::<String>::new());
}
